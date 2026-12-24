/**
 * The expression slot editor (docs/plans/m3-contracts/expr-slots.md §2.2, R13b): typing into the
 * shadows, its keys, one undo step per edit, colours per token, squiggles, the tooltip, labels and
 * announcements, and axe on the open editor.
 */
import type { SlotParse, SlotParseRequest } from '@blocks2cpp/b2c-core-wasm';
import * as Blockly from 'blockly/core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
  ANNOUNCE_DELAY_MS,
  B2cSymbolRefField,
  DEFAULT_EDITOR_SERVICES,
  EXPR_SHADOW_TYPE,
  EXPR_TEXT_FIELD,
  SLOT_EDIT_EVENT,
  SLOT_VALUE_EVENT,
  TYPE_EXPRESSION_VALUE,
  exprShadowState,
  openSlotEditor,
  readExprShadow,
  TYPING_PAUSE_MS,
  getBlockDiagnostics,
  getSlotProblems,
  setBlockDiagnostics,
  setEditorServices,
  setSlotProblems,
  type SlotServices,
  type SymbolInfo,
  type TokenJson,
  type TypeClass,
} from '../src';
import { expectNoAxeViolations } from './axe';
import { renderedWorkspace, setUpBlocks, symbol } from './helpers';

beforeEach(() => {
  setUpBlocks();
});

afterEach(() => {
  Blockly.Events.setGroup(false);
});

/** Waits until Blockly has delivered its queued events (it fires them after a task). */
function delivered(): Promise<void> {
  return new Promise((resolve) => {
    setTimeout(() => {
      setTimeout(resolve, 0);
    }, 0);
  });
}

const SCORE = symbol('s_score', 'score');
const BONUS = symbol('s_bonus', 'bonus');
const TOTAL = symbol('s_total', 'total', 'function');

interface Setup {
  readonly workspace: Blockly.WorkspaceSvg;
  readonly parent: Blockly.BlockSvg;
  readonly announcements: string[];
  readonly parses: SlotParseRequest[];
  readonly events: Blockly.Events.Abstract[];
}

/**
 * A rendered `control.repeat` whose TIMES slot shows `tokens`, with `score`, `bonus` and `total` in
 * scope there and a parser that refuses a token list with a `text` token (as the core does) and
 * otherwise accepts it.
 */
async function setUp(
  tokens: readonly TokenJson[],
  options: { check?: TypeClass; slots?: Partial<SlotServices>; absent?: boolean } = {},
): Promise<Setup> {
  const workspace = renderedWorkspace();
  const announcements: string[] = [];
  const parses: SlotParseRequest[] = [];
  const symbols: readonly SymbolInfo[] = [SCORE, BONUS, TOTAL];
  const names: Record<string, string> = { s_score: 'score', s_bonus: 'bonus', s_total: 'total' };
  setEditorServices({
    ...DEFAULT_EDITOR_SERVICES,
    symbols: {
      symbolsAt: (_blockId, input) => (input === 'TIMES' ? symbols : []),
      nameOf: (id) => names[id] ?? null,
    },
    types: {
      outputTypeOf: () => null,
      symbol: (id) => symbols.find((info) => info.id === id) ?? null,
    },
    slots: {
      parse: (request): SlotParse => {
        parses.push(request);
        const at = request.tokens.findIndex((token) => 'text' in token);
        if (at >= 0) {
          const token = request.tokens[at] as { text: string };
          return {
            ok: false,
            code: 'B2C-E0441',
            start: at,
            end: at + 1,
            message: `\`${token.text}\` isn't understood here.`,
          };
        }
        return request.tokens.length === 0
          ? { ok: false, code: 'B2C-E0440', start: 0, end: 0, message: 'The slot is empty.' }
          : { ok: true, tree: { k: 'num', start: 0, end: request.tokens.length } };
      },
      announce: (_workspace, text) => {
        announcements.push(text);
        return true;
      },
      ...options.slots,
    },
  });
  const parent = Blockly.serialization.blocks.append(
    {
      type: 'control.repeat',
      inputs: {
        TIMES: {
          shadow: exprShadowState(
            tokens,
            false,
            options.check ?? 'integer',
            options.absent ?? false,
          ),
        },
      },
    },
    workspace,
  ) as Blockly.BlockSvg;
  await Blockly.renderManagement.finishQueuedRenders();
  await delivered();
  workspace.clearUndo();
  const events: Blockly.Events.Abstract[] = [];
  workspace.addChangeListener((event) => {
    events.push(event);
  });
  return { workspace, parent, announcements, parses, events };
}

/** The slot's shadow now. */
function slotOf(setup: Setup): Blockly.BlockSvg {
  const shadow = setup.parent.getInputTargetBlock('TIMES');
  if (!(shadow instanceof Blockly.BlockSvg)) {
    throw new Error('no shadow');
  }
  return shadow;
}

/** The open editor's input. */
function editorInput(): HTMLInputElement {
  const input = Blockly.WidgetDiv.getDiv()?.querySelector('input');
  if (!(input instanceof HTMLInputElement)) {
    throw new Error('no editor is open');
  }
  return input;
}

/** Opens the editor of the slot's shadow (by its field, as a click does). */
function open(setup: Setup): HTMLInputElement {
  const shadow = slotOf(setup);
  const field = shadow.getField(EXPR_TEXT_FIELD) ?? shadow.getField('VALUE');
  field?.showEditor();
  return editorInput();
}

/** Types `text` as the input's whole content. */
function type(input: HTMLInputElement, text: string): void {
  input.value = text;
  input.dispatchEvent(new Event('input'));
}

/** Presses `key` in the input. */
function press(input: HTMLInputElement, key: string): void {
  input.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
}

/** The mirror's coloured parts: [text, classes]. */
function mirrorParts(): [string, string][] {
  const mirror = Blockly.WidgetDiv.getDiv()?.querySelector('.b2c-expr-mirror');
  return [...(mirror?.querySelectorAll('span') ?? [])].map((span) => [
    span.textContent,
    span.className,
  ]);
}

const SCORE_TIMES_2_PLUS_BONUS: TokenJson[] = [
  { ref: 's_score' },
  { op: '*' },
  { num: '2' },
  { op: '+' },
  { ref: 's_bonus' },
];

describe('typing into a slot', () => {
  it('lexes as you type, colours each token, and makes the tokens the slot’s live value', async () => {
    const setup = await setUp([{ num: '1' }, { op: '+' }, { num: '2' }]);
    const input = open(setup);
    expect(input.value).toBe('1 + 2');
    type(input, 'score * 2 + bonus');
    expect(mirrorParts()).toEqual([
      ['score', 'b2c-tok-var'],
      ['*', 'b2c-tok-op'],
      ['2', 'b2c-tok-num'],
      ['+', 'b2c-tok-op'],
      ['bonus', 'b2c-tok-var'],
    ]);
    // The document read from the canvas follows the typing, before the edit is committed.
    expect(readExprShadow(slotOf(setup))).toEqual({
      tokens: SCORE_TIMES_2_PLUS_BONUS,
      draft: false,
      absent: false,
    });
    await delivered();
    expect(setup.events.some((event) => event.type === SLOT_VALUE_EVENT)).toBe(true);
    expect(setup.workspace.getUndoStack()).toEqual([]);
    expect(setup.parses.at(-1)?.names).toEqual(['score', 'bonus']);
  });

  it('commits with Enter as one undo step, which undo and redo take away and put back', async () => {
    const setup = await setUp([{ num: '1' }, { op: '+' }, { num: '2' }]);
    const input = open(setup);
    type(input, 'score *');
    type(input, 'score * 2 + bonus');
    press(input, 'Enter');
    expect(Blockly.WidgetDiv.isVisible()).toBe(false);
    expect(readExprShadow(slotOf(setup))?.tokens).toEqual(SCORE_TIMES_2_PLUS_BONUS);
    await delivered();
    const stack = setup.workspace.getUndoStack();
    expect(stack.map((event) => event.type)).toEqual([SLOT_EDIT_EVENT]);

    setup.workspace.undo(false);
    expect(readExprShadow(slotOf(setup))).toEqual({
      tokens: [{ num: '1' }, { op: '+' }, { num: '2' }],
      draft: false,
      absent: false,
    });
    setup.workspace.undo(true);
    expect(readExprShadow(slotOf(setup))?.tokens).toEqual(SCORE_TIMES_2_PLUS_BONUS);
  });

  it('restores what the edit began with on Escape, without an undo step', async () => {
    const setup = await setUp([{ num: '1' }, { op: '+' }, { num: '2' }]);
    const input = open(setup);
    type(input, 'score - 1');
    press(input, 'Escape');
    expect(readExprShadow(slotOf(setup))?.tokens).toEqual([
      { num: '1' },
      { op: '+' },
      { num: '2' },
    ]);
    await delivered();
    expect(setup.workspace.getUndoStack()).toEqual([]);
  });

  it('makes no undo step for an edit that ends with the tokens unchanged', async () => {
    const setup = await setUp(SCORE_TIMES_2_PLUS_BONUS);
    const input = open(setup);
    type(input, 'score*2+bonus');
    press(input, 'Enter');
    await delivered();
    expect(setup.workspace.getUndoStack()).toEqual([]);
  });

  it('ends the edit with Tab when no other text field follows', async () => {
    const setup = await setUp([{ num: '1' }, { op: '+' }, { num: '2' }]);
    const input = open(setup);
    type(input, 'bonus + 1');
    press(input, 'Tab');
    expect(Blockly.WidgetDiv.isVisible()).toBe(false);
    expect(readExprShadow(slotOf(setup))?.tokens).toEqual([
      { ref: 's_bonus' },
      { op: '+' },
      { num: '1' },
    ]);
  });

  it('keeps an unknown name as a draft, underlined, and its message on the input', async () => {
    const setup = await setUp([{ num: '1' }, { op: '+' }, { num: '2' }]);
    const input = open(setup);
    type(input, 'scroe * 2');
    expect(mirrorParts()).toEqual([
      ['scroe', 'b2c-tok-text b2c-tok-error'],
      ['*', 'b2c-tok-op'],
      ['2', 'b2c-tok-num'],
    ]);
    expect(input.getAttribute('aria-invalid')).toBe('true');
    const described = input.getAttribute('aria-describedby') ?? '';
    expect(document.getElementById(described)?.textContent).toBe("`scroe` isn't understood here.");
    press(input, 'Enter');
    const shadow = slotOf(setup);
    expect(readExprShadow(shadow)).toEqual({
      tokens: [{ text: 'scroe' }, { op: '*' }, { num: '2' }],
      draft: true,
      absent: false,
    });
    // Until the analysis answers, the core's problem is shown on the block.
    await Blockly.renderManagement.finishQueuedRenders();
    const errors = shadow.getSvgRoot().querySelectorAll('tspan.b2c-tok-error');
    expect([...errors].map((span) => span.textContent)).toEqual(['scroe']);
    expect(shadow.getTooltip().split('\n')[0]).toBe("`scroe` isn't understood here.");
  });

  it('announces a new problem once typing pauses, once per message', async () => {
    const setup = await setUp([{ num: '1' }, { op: '+' }, { num: '2' }]);
    const input = open(setup);
    type(input, 's');
    type(input, 'sc');
    type(input, 'scroe');
    expect(setup.announcements).toEqual([]);
    await new Promise((resolve) => setTimeout(resolve, ANNOUNCE_DELAY_MS + 50));
    expect(setup.announcements).toEqual([
      "Expression has an error: `scroe` isn't understood here.",
    ]);
    type(input, 'scroe ');
    await new Promise((resolve) => setTimeout(resolve, ANNOUNCE_DELAY_MS + 50));
    expect(setup.announcements).toHaveLength(1);
    press(input, 'Escape');
  });

  it('labels the input by the slot and the block', async () => {
    const setup = await setUp([{ num: '1' }, { op: '+' }, { num: '2' }]);
    expect(open(setup).getAttribute('aria-label')).toBe('Expression for TIMES in “repeat times”');
    press(editorInput(), 'Escape');
    const named = await setUp([{ num: '1' }, { op: '+' }, { num: '2' }], {
      slots: { label: (_parent, input) => `Expression for ${input} in “repeat”` },
    });
    expect(open(named).getAttribute('aria-label')).toBe('Expression for TIMES in “repeat”');
  });

  it('has no axe violations while open', async () => {
    const setup = await setUp([{ num: '1' }, { op: '+' }, { num: '2' }]);
    type(open(setup), 'scroe + 1');
    const div = Blockly.WidgetDiv.getDiv();
    if (div === null) {
      throw new Error('no widget div');
    }
    expect(div.querySelector('.b2c-expr-mirror')?.getAttribute('aria-hidden')).toBe('true');
    await expectNoAxeViolations(div);
  });
});

/** The text the slot's field has drawn in the block (Blockly draws spaces as no-break spaces). */
function drawnText(setup: Setup): string | undefined {
  const text = slotOf(setup).getField(EXPR_TEXT_FIELD)?.getSvgRoot()?.querySelector('text');
  return text?.textContent.replace(/\u00a0/g, ' ');
}

/** Waits until typing has paused and Blockly has drawn what that queued. */
async function paused(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, TYPING_PAUSE_MS + 50));
  await Blockly.renderManagement.finishQueuedRenders();
}

/**
 * The slot's block below another one, as a slot at the end of a long stack is, and a spy on
 * Blockly's drawing of each block (`renderEfficiently`, which a drawing of the stack calls on every
 * block of it), cleared.
 */
async function inStack(setup: Setup): Promise<{
  readonly above: Blockly.BlockSvg;
  readonly drawn: () => readonly Blockly.BlockSvg[];
}> {
  const above = Blockly.serialization.blocks.append(
    {
      type: 'control.repeat',
      inputs: { TIMES: { shadow: exprShadowState([{ num: '3' }], false, 'integer', false) } },
    },
    setup.workspace,
  ) as Blockly.BlockSvg;
  above.nextConnection.connect(setup.parent.previousConnection);
  await Blockly.renderManagement.finishQueuedRenders();
  const spy = vi.spyOn(Blockly.BlockSvg.prototype, 'renderEfficiently');
  return { above, drawn: () => spy.mock.contexts as Blockly.BlockSvg[] };
}

describe('the cost of a keystroke (R13p)', () => {
  it('draws no block while typing, then sizes the slot to the text once typing pauses', async () => {
    const setup = await setUp([{ num: '1' }, { op: '+' }, { num: '2' }]);
    const { above, drawn } = await inStack(setup);
    const input = open(setup);
    await Blockly.renderManagement.finishQueuedRenders();
    const before = drawn().length;
    type(input, 's');
    type(input, 'score');
    type(input, 'score * 2 + bonus');
    await Blockly.renderManagement.finishQueuedRenders();
    await delivered();
    // Nothing is drawn per keystroke: not the slot, its block, or the stack above it.
    expect(drawn().slice(before)).toEqual([]);
    expect(drawnText(setup)).toBe('1 + 2');
    // The document read from the canvas follows the typing all the same.
    expect(readExprShadow(slotOf(setup))?.tokens).toEqual(SCORE_TIMES_2_PLUS_BONUS);
    await paused();
    const atPause = drawn().slice(before);
    expect(atPause.filter((block) => block === slotOf(setup))).toHaveLength(1);
    expect(atPause.filter((block) => block === setup.parent)).toHaveLength(1);
    // (Blockly 12.5.1 draws the stack above it then too, once: the render patch of M3-2 would not.)
    expect(atPause.filter((block) => block === above).length).toBeLessThanOrEqual(1);
    expect(drawnText(setup)).toBe('score * 2 + bonus');
    // A pause with nothing new typed draws nothing.
    const after = drawn().length;
    await paused();
    expect(drawn().length).toBe(after);
    press(input, 'Escape');
  });

  it('grows the editor’s box with the text before the slot is sized', async () => {
    const setup = await setUp([{ num: '1' }]);
    const input = open(setup);
    const div = Blockly.WidgetDiv.getDiv();
    if (div === null) {
      throw new Error('no widget div');
    }
    div.style.width = '40px';
    Object.defineProperty(input, 'clientWidth', { configurable: true, get: () => 30 });
    Object.defineProperty(input, 'scrollWidth', { configurable: true, get: () => 130 });
    type(input, 'score * 2 + bonus');
    expect(div.style.width).toBe('140px');
    // Text that fits leaves the box as it is.
    Object.defineProperty(input, 'scrollWidth', { configurable: true, get: () => 30 });
    type(input, 'score');
    expect(div.style.width).toBe('140px');
    press(input, 'Escape');
  });

  it('keeps the analysis’s marks and badge off the drawing until typing pauses', async () => {
    const setup = await setUp([{ num: '1' }, { op: '+' }, { num: '2' }]);
    const { drawn } = await inStack(setup);
    const input = open(setup);
    type(input, 'score * 2');
    await paused();
    const before = drawn().length;
    const problem = {
      start: 0,
      end: 1,
      code: 'B2C-E0301',
      message: 'Not a number.',
      severity: 'error' as const,
    };
    setBlockDiagnostics(setup.parent, [
      {
        code: problem.code,
        severity: 'error',
        message: problem.message,
        primary: { part: { kind: 'tokens', input: 'TIMES', start: 0, end: 1 } },
      },
    ]);
    setSlotProblems(slotOf(setup), [problem]);
    await Blockly.renderManagement.finishQueuedRenders();
    expect(drawn().slice(before)).toEqual([]);
    // What the analysis said is known at once (the tooltip, Problems), drawn at the pause.
    expect(getSlotProblems(slotOf(setup))).toEqual([problem]);
    expect(slotOf(setup).getTooltip().split('\n')[0]).toBe('Not a number.');
    expect(getBlockDiagnostics(setup.parent)).toBeNull();
    await paused();
    expect(getBlockDiagnostics(setup.parent)?.severity).toBe('error');
    expect(drawn().slice(before)).toContain(setup.parent);
    press(input, 'Escape');
  });

  it('shows what was held as soon as the editor closes', async () => {
    const setup = await setUp([{ num: '1' }, { op: '+' }, { num: '2' }]);
    const input = open(setup);
    type(input, 'score * 2');
    setBlockDiagnostics(setup.parent, [
      { code: 'B2C-E0301', severity: 'warning', message: 'Check this.' },
    ]);
    expect(getBlockDiagnostics(setup.parent)).toBeNull();
    press(input, 'Enter');
    expect(getBlockDiagnostics(setup.parent)?.severity).toBe('warning');
    await Blockly.renderManagement.finishQueuedRenders();
    expect(drawnText(setup)).toBe('score * 2');
  });
});

describe('the one-token shadows', () => {
  it('open the expression editor seeded with the literal as the slot shows it', async () => {
    for (const [tokens, text] of [
      [[{ num: '5' }], '5'],
      [[{ str: 'hi "you"' }], '"hi \\"you\\""'],
      [[{ chr: 'a' }], "'a'"],
    ] as const) {
      const setup = await setUp(tokens);
      const input = open(setup);
      expect(input.value).toBe(text);
      press(input, 'Escape');
    }
  });

  it('select the words inside a text or character literal’s quotes, so typing keeps them', async () => {
    for (const [tokens, start, end] of [
      [[{ num: '5' }], 0, 1],
      [[{ str: 'hi' }], 1, 3],
      [[{ chr: 'a' }], 1, 2],
    ] as const) {
      const setup = await setUp(tokens);
      const input = open(setup);
      expect([input.selectionStart, input.selectionEnd]).toEqual([start, end]);
      press(input, 'Escape');
    }
  });

  it('type a printable key inside a text literal’s quotes', async () => {
    const setup = await setUp([{ str: 'hi' }]);
    expect(openSlotEditor(slotOf(setup), 'H')).toBe(true);
    const input = editorInput();
    expect(input.value).toBe('"H"');
    expect([input.selectionStart, input.selectionEnd]).toEqual([2, 2]);
    press(input, 'Enter');
    expect(readExprShadow(slotOf(setup))?.tokens).toEqual([{ str: 'H' }]);
  });

  it('keep their type for one literal of their kind, a signed number included', async () => {
    const setup = await setUp([{ num: '5' }]);
    const shadow = slotOf(setup);
    const input = open(setup);
    type(input, '-12');
    press(input, 'Enter');
    expect(slotOf(setup)).toBe(shadow);
    expect(readExprShadow(shadow)?.tokens).toEqual([{ num: '-12' }]);
    expect(shadow.getFieldValue('VALUE')).toBe('-12');
  });

  it('become the several-token shadow for anything else, and come back with undo', async () => {
    const setup = await setUp([{ num: '5' }]);
    const input = open(setup);
    type(input, 'score + 5');
    press(input, 'Enter');
    expect(slotOf(setup).type).toBe(EXPR_SHADOW_TYPE.tokens);
    expect(readExprShadow(slotOf(setup))?.tokens).toEqual([
      { ref: 's_score' },
      { op: '+' },
      { num: '5' },
    ]);
    await delivered();
    expect(setup.workspace.getUndoStack().map((event) => event.type)).toEqual([SLOT_EDIT_EVENT]);
    setup.workspace.undo(false);
    expect(slotOf(setup).type).toBe(EXPR_SHADOW_TYPE.num);
    expect(slotOf(setup).getFieldValue('VALUE')).toBe('5');
  });

  it('stay absent while an edit leaves the default unchanged', async () => {
    const setup = await setUp([{ num: '10' }], { absent: true });
    const input = open(setup);
    type(input, '10');
    expect(readExprShadow(slotOf(setup))?.absent).toBe(true);
    press(input, 'Enter');
    expect(readExprShadow(slotOf(setup))?.absent).toBe(true);
  });
});

describe('the reference and keyword shadows', () => {
  it('open the editor with a printable key typed, and keep the menu for one reference', async () => {
    const setup = await setUp([{ ref: 's_score' }]);
    const shadow = slotOf(setup);
    shadow
      .getSvgRoot()
      .dispatchEvent(new KeyboardEvent('keydown', { key: 'b', bubbles: true, cancelable: true }));
    const input = editorInput();
    expect(input.value).toBe('b');
    type(input, 'bonus');
    press(input, 'Enter');
    const now = slotOf(setup);
    expect(now.type).toBe(EXPR_SHADOW_TYPE.ref);
    expect(readExprShadow(now)?.tokens).toEqual([{ ref: 's_bonus' }]);
    await delivered();
    setup.workspace.undo(false);
    expect(readExprShadow(slotOf(setup))?.tokens).toEqual([{ ref: 's_score' }]);
    expect(slotOf(setup).type).toBe(EXPR_SHADOW_TYPE.ref);
  });

  it('offer *Type an expression…* first in their menu, which opens the editor', async () => {
    const setup = await setUp([{ ref: 's_score' }]);
    const field = slotOf(setup).getField('VALUE');
    if (!(field instanceof B2cSymbolRefField)) {
      throw new Error('no reference field');
    }
    expect(field.menuOptions()[0]).toEqual(['Type an expression…', TYPE_EXPRESSION_VALUE]);
    field.setValue(TYPE_EXPRESSION_VALUE);
    expect(field.getValue()).toBe('s_score');
    await delivered();
    const input = editorInput();
    expect(input.value).toBe('score');
    // Escape gives the slot its menu back, unchanged.
    press(input, 'Escape');
    expect(slotOf(setup).type).toBe(EXPR_SHADOW_TYPE.ref);
    expect(readExprShadow(slotOf(setup))?.tokens).toEqual([{ ref: 's_score' }]);
    await delivered();
    expect(setup.workspace.getUndoStack()).toEqual([]);
  });

  it('keyword shadows open the editor too', async () => {
    const setup = await setUp([{ kw: 'true' }], { check: 'bool' });
    expect(openSlotEditor(slotOf(setup), 'n')).toBe(true);
    const input = editorInput();
    type(input, 'not true');
    press(input, 'Enter');
    expect(readExprShadow(slotOf(setup))?.tokens).toEqual([{ op: 'not' }, { kw: 'true' }]);
  });
});

describe('problems on a slot', () => {
  it('underline each range the analysis names and list the messages in the tooltip', async () => {
    const setup = await setUp(SCORE_TIMES_2_PLUS_BONUS);
    const shadow = slotOf(setup);
    setSlotProblems(shadow, [
      { start: 4, end: 5, code: 'B2C-E0302', message: 'bonus is text.', severity: 'error' },
      { start: 0, end: 1, code: 'B2C-W0001', message: 'score is unused.', severity: 'warning' },
      { start: 7, end: 9, code: 'B2C-E0302', message: 'Outside.', severity: 'error' },
    ]);
    await Blockly.renderManagement.finishQueuedRenders();
    const errors = [...shadow.getSvgRoot().querySelectorAll('tspan.b2c-tok-error')];
    expect(errors.map((span) => span.textContent)).toEqual(['score', 'bonus']);
    expect(shadow.getTooltip().split('\n').slice(0, 3)).toEqual([
      'bonus is text.',
      'score is unused.',
      'score * 2 + bonus',
    ]);
    setSlotProblems(shadow, []);
    await Blockly.renderManagement.finishQueuedRenders();
    expect(shadow.getSvgRoot().querySelectorAll('tspan.b2c-tok-error')).toHaveLength(0);
    expect(shadow.getTooltip()).toBe('score * 2 + bonus');
  });

  it('colour the block’s text by token kind, without a change event', async () => {
    const setup = await setUp([
      { ref: 's_total' },
      { op: '(' },
      { str: 'a' },
      { op: ')' },
      { op: '+' },
      { kw: 'std::sqrt' },
    ]);
    const spans = [...slotOf(setup).getSvgRoot().querySelectorAll('tspan')];
    expect(spans.map((span) => [span.textContent, span.getAttribute('class')])).toEqual([
      ['total', 'b2c-tok-fn'],
      ['(', 'b2c-tok-op'],
      ['"a"', 'b2c-tok-str'],
      [')', 'b2c-tok-op'],
      ['+', 'b2c-tok-op'],
      ['std::sqrt', 'b2c-tok-lib'],
    ]);
    // Each span sits on the field's baseline (SVG 1.1 does not inherit it, and WebKit follows it).
    const text = spans[0]?.parentElement;
    expect(text?.getAttribute('dominant-baseline')).toBe('central');
    for (const span of spans) {
      expect(span.getAttribute('dominant-baseline')).toBe('central');
    }
    await delivered();
    expect(setup.events).toEqual([]);
  });
});
