/** The internal expression shadows (src/shadows/). */
import * as Blockly from 'blockly/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import {
  B2C_CSS_CLASS,
  B2cSymbolRefField,
  EXPR_SHADOW_TYPE,
  EXPR_TEXT_FIELD,
  b2cLightTheme,
  ExprShadowError,
  TYPE_EXPRESSION_LABEL,
  TYPE_EXPRESSION_VALUE,
  ZELOS_OUTPUT_SHAPE,
  catalogBlock,
  exprShadowState,
  getTokenHighlight,
  isCatalogBlockType,
  isExprShadowType,
  readExprShadow,
  refreshSymbolNames,
  setTokenHighlight,
  tokensDisplay,
  type TokenJson,
  type TypeClass,
} from '../src';
import { MAX_TOOLTIP_CHARS } from '../src/shadows/render';
import { fakeSymbols, headlessWorkspace, renderedWorkspace, setUpBlocks, symbol } from './helpers';

beforeEach(() => {
  setUpBlocks();
});

/** Waits until Blockly has delivered its queued events (it fires them after a frame and a task). */
function blocklyEventsDelivered(): Promise<void> {
  return new Promise((resolve) => {
    requestAnimationFrame(() => {
      setTimeout(() => {
        setTimeout(resolve, 0);
      }, 0);
    });
  });
}

/** A `control.repeat` block whose TIMES input shows the shadow for `tokens`; returns the shadow. */
function shadowFor(
  tokens: readonly TokenJson[],
  {
    draft = false,
    check = 'integer',
    absent = false,
    workspace = headlessWorkspace(),
  }: {
    draft?: boolean;
    check?: TypeClass;
    absent?: boolean;
    workspace?: Blockly.Workspace;
  } = {},
): Blockly.Block {
  const parent = Blockly.serialization.blocks.append(
    {
      type: 'control.repeat',
      inputs: { TIMES: { shadow: exprShadowState(tokens, draft, check, absent) } },
    },
    workspace,
  );
  const shadow = parent.getInputTargetBlock('TIMES');
  if (shadow === null) {
    throw new Error('no shadow');
  }
  return shadow;
}

describe('exprShadowState', () => {
  it('makes an editable literal for one literal token and a dropdown for one reference', () => {
    expect(exprShadowState([{ num: '42' }], false, 'number', false)).toMatchObject({
      type: EXPR_SHADOW_TYPE.num,
      fields: { VALUE: '42' },
    });
    expect(exprShadowState([{ str: 'hi' }], false, 'any', false).type).toBe(EXPR_SHADOW_TYPE.str);
    expect(exprShadowState([{ chr: 'a' }], false, 'any', false).type).toBe(EXPR_SHADOW_TYPE.chr);
    expect(exprShadowState([{ kw: 'true' }], false, 'bool', true).type).toBe(EXPR_SHADOW_TYPE.kw);
    expect(exprShadowState([{ ref: 's_x' }], false, 'any', false)).toMatchObject({
      type: EXPR_SHADOW_TYPE.ref,
      fields: { VALUE: { ref: 's_x' } },
    });
  });

  it('makes a read-only shadow for everything else', () => {
    for (const tokens of [
      [],
      [{ op: '+' }],
      [{ text: 'x +' }],
      [{ ref: 's_a' }, { op: '<' }, { ref: 's_b' }],
    ] as TokenJson[][]) {
      expect(exprShadowState(tokens, false, 'any', false).type).toBe(EXPR_SHADOW_TYPE.tokens);
    }
    expect(exprShadowState([{ num: '1' }], true, 'any', false).type).toBe(EXPR_SHADOW_TYPE.tokens);
  });

  it('refuses token lists a project file could not hold', () => {
    expect(() =>
      exprShadowState([{ bogus: 'x' } as unknown as TokenJson], false, 'any', false),
    ).toThrow(ExprShadowError);
    expect(() => exprShadowState([{ ref: 'bad id!' }], false, 'any', false)).toThrow(
      ExprShadowError,
    );
    expect(() => exprShadowState([{ str: 'a\u0000' }], false, 'any', false)).toThrow(
      ExprShadowError,
    );
    expect(() =>
      exprShadowState(
        Array.from({ length: 513 }, () => ({ op: '+' })),
        false,
        'any',
        false,
      ),
    ).toThrow(ExprShadowError);
    expect(
      exprShadowState(
        Array.from({ length: 512 }, () => ({ op: '+' })),
        false,
        'any',
        false,
      ).type,
    ).toBe(EXPR_SHADOW_TYPE.tokens);
  });

  it('copies the tokens it is given', () => {
    const tokens: TokenJson[] = [{ num: '1' }, { op: '+' }];
    const state = exprShadowState(tokens, false, 'any', false);
    (tokens[0] as { num: string }).num = '2';
    expect((state.extraState as { tokens: TokenJson[] }).tokens[0]).toEqual({ num: '1' });
  });
});

describe('shadows in a workspace', () => {
  it('are internal: never catalog blocks, and shadows in their input', () => {
    for (const type of Object.values(EXPR_SHADOW_TYPE)) {
      expect(isExprShadowType(type)).toBe(true);
      expect(isCatalogBlockType(type)).toBe(false);
    }
    expect(isExprShadowType('math.number')).toBe(false);
    expect(shadowFor([{ num: '10' }]).isShadow()).toBe(true);
  });

  it('read back what they were made from, including absent and draft', () => {
    const cases: { tokens: TokenJson[]; draft: boolean; absent: boolean }[] = [
      { tokens: [{ num: '007' }], draft: false, absent: true },
      { tokens: [{ str: 'Hello, world!' }], draft: false, absent: false },
      { tokens: [{ chr: 'x' }], draft: false, absent: false },
      { tokens: [{ kw: 'false' }], draft: false, absent: true },
      { tokens: [{ ref: 's_guess' }], draft: false, absent: false },
      {
        tokens: [{ ref: 's_guess' }, { op: '<' }, { ref: 's_secret' }],
        draft: false,
        absent: false,
      },
      { tokens: [{ num: '1' }, { op: '+' }], draft: true, absent: false },
      { tokens: [{ text: 'guess <' }], draft: true, absent: false },
      { tokens: [], draft: false, absent: false },
    ];
    for (const { tokens, draft, absent } of cases) {
      const shadow = shadowFor(tokens, { draft, absent });
      expect(readExprShadow(shadow), JSON.stringify(tokens)).toEqual({ tokens, draft, absent });
      // And again after Blockly saves and loads the parent (copy, duplicate, undo of a delete).
      const parent = shadow.getParent();
      const saved = parent === null ? null : Blockly.serialization.blocks.save(parent);
      if (saved === null) {
        throw new Error('nothing saved');
      }
      const copy = Blockly.serialization.blocks.append(saved, shadow.workspace);
      const copied = copy.getInputTargetBlock('TIMES');
      expect(copied === null ? null : readExprShadow(copied)).toEqual({ tokens, draft, absent });
    }
  });

  it('round-trip every expression slot of the example projects', () => {
    const files = import.meta.glob('../../../examples/*.b2c', {
      query: '?raw',
      import: 'default',
      eager: true,
    });
    const slots: { tokens: TokenJson[]; draft: boolean }[] = [];
    const visit = (value: unknown): void => {
      if (Array.isArray(value)) {
        value.forEach(visit);
      } else if (typeof value === 'object' && value !== null) {
        const record = value as Record<string, unknown>;
        if (Array.isArray(record['expr'])) {
          slots.push({ tokens: record['expr'] as TokenJson[], draft: record['draft'] === true });
        }
        Object.values(record).forEach(visit);
      }
    };
    for (const text of Object.values(files)) {
      visit(JSON.parse(text));
    }
    expect(Object.keys(files).length).toBeGreaterThanOrEqual(15);
    expect(slots.length).toBeGreaterThan(50);
    const workspace = headlessWorkspace();
    for (const { tokens, draft } of slots) {
      const shadow = shadowFor(tokens, { draft, workspace });
      expect(readExprShadow(shadow)).toEqual({ tokens, draft, absent: false });
    }
  });

  it('keep a typed negative number an editable literal after a reload', () => {
    // Typed into the number shadow, `-1` is saved as one `num` token, sign included (03 §3.4)…
    const shadow = shadowFor([{ num: '1' }], { workspace: renderedWorkspace() });
    const field = shadow.getField('VALUE');
    if (field === null) {
      throw new Error('no VALUE field');
    }
    field.showEditor();
    const input = document.querySelector<HTMLInputElement>('.blocklyWidgetDiv input');
    if (input === null) {
      throw new Error('no editor is open');
    }
    input.value = '-1';
    input.dispatchEvent(new Event('input'));
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    const saved = readExprShadow(shadow);
    expect(saved).toEqual({ tokens: [{ num: '-1' }], draft: false, absent: false });

    // …and loads again as the same editable literal, not as a read-only expression.
    const reloaded = shadowFor(saved?.tokens ?? [], { workspace: renderedWorkspace() });
    expect(reloaded.type).toBe(EXPR_SHADOW_TYPE.num);
    expect(reloaded.getFieldValue('VALUE')).toBe('-1');
    expect(reloaded.getField('VALUE')?.isCurrentlyEditable()).toBe(true);
    expect(readExprShadow(reloaded)).toEqual(saved);

    // Blockly's own save and load (copy, duplicate, undo of a delete) keep it too.
    const parent = reloaded.getParent();
    const state = parent === null ? null : Blockly.serialization.blocks.save(parent);
    if (state === null) {
      throw new Error('nothing saved');
    }
    const copy = Blockly.serialization.blocks.append(state, reloaded.workspace);
    const copied = copy.getInputTargetBlock('TIMES');
    expect(copied?.type).toBe(EXPR_SHADOW_TYPE.num);
    expect(copied === null ? null : readExprShadow(copied)).toEqual(saved);
  });

  it('stay absent until the value changes', () => {
    const shadow = shadowFor([{ num: '10' }], { absent: true });
    expect(readExprShadow(shadow)?.absent).toBe(true);
    shadow.setFieldValue('12', 'VALUE');
    expect(readExprShadow(shadow)).toEqual({
      tokens: [{ num: '12' }],
      draft: false,
      absent: false,
    });
    shadow.setFieldValue('10', 'VALUE');
    expect(readExprShadow(shadow)?.absent).toBe(true);
  });

  it('take the outline of their input: hexagonal for bool, round otherwise', () => {
    expect(shadowFor([{ kw: 'true' }], { check: 'bool' }).getOutputShape()).toBe(
      ZELOS_OUTPUT_SHAPE.hexagonal,
    );
    expect(shadowFor([{ num: '1' }], { check: 'integer' }).getOutputShape()).toBe(
      ZELOS_OUTPUT_SHAPE.round,
    );
    expect(shadowFor([{ op: '+' }], { check: 'any' }).getOutputShape()).toBe(
      ZELOS_OUTPUT_SHAPE.round,
    );
  });

  it('list the variables in scope at their slot (the parent block and input)', () => {
    const workspace = headlessWorkspace();
    const shadow = shadowFor([{ ref: 's_a' }], { workspace });
    const parentId = shadow.getParent()?.id ?? '';
    const queries = fakeSymbols(
      { [`${parentId}/TIMES`]: [symbol('s_a', 'a'), symbol('s_f', 'f', 'function')] },
      { s_a: 'a' },
    );
    const field = shadow.getField('VALUE');
    expect(field instanceof B2cSymbolRefField && field.menuOptions()).toEqual([
      [TYPE_EXPRESSION_LABEL, TYPE_EXPRESSION_VALUE],
      Blockly.FieldDropdown.SEPARATOR,
      ['a', 's_a'],
    ]);
    expect(queries).toEqual([`${parentId}/TIMES`]);
  });

  it('ignore malformed extra state', () => {
    const workspace = headlessWorkspace();
    const block = Blockly.serialization.blocks.append(
      {
        type: EXPR_SHADOW_TYPE.tokens,
        extraState: { check: 'nonsense', absent: false, draft: false, tokens: [] },
      },
      workspace,
    );
    expect(readExprShadow(block)).toEqual({ tokens: [], draft: false, absent: false });
    expect(readExprShadow(workspace.newBlock('math.number'))).toBeNull();
  });
});

/** The text a several-token shadow shows. */
function shownText(shadow: Blockly.Block): string {
  return shadow.getField(EXPR_TEXT_FIELD)?.getText() ?? '';
}

/** The drawn text of a rendered several-token shadow's tokens with class `className`. */
function drawnWith(shadow: Blockly.Block, className: string): string[] {
  const root = shadow.getField(EXPR_TEXT_FIELD)?.getSvgRoot();
  return [...(root?.querySelectorAll(`tspan.${className}`) ?? [])].map((span) => span.textContent);
}

describe('several-token expressions', () => {
  it('show tokens with references by their current names', () => {
    fakeSymbols({}, { s_guess: 'guess', s_secret: 'secret' });
    const tokens: TokenJson[] = [
      { ref: 's_guess' },
      { op: '<' },
      { ref: 's_secret' },
      { op: '+' },
      { num: '1' },
    ];
    expect(tokensDisplay(tokens)).toBe('guess < secret + 1');
    expect(
      tokensDisplay([
        { op: '(' },
        { str: 'a\u200b' },
        { op: ')' },
        { chr: 'c' },
        { ref: 's_gone' },
      ]),
    ).toBe(`("a⟨U+200B⟩") 'c' missing (s_gone)`);
  });

  it('follow renames when the names are refreshed', () => {
    const names: Record<string, string> = { s_guess: 'guess', s_secret: 'secret' };
    fakeSymbols({}, names);
    const shadow = shadowFor([{ ref: 's_guess' }, { op: '<' }, { ref: 's_secret' }]);
    expect(shownText(shadow)).toBe('guess < secret');
    names['s_guess'] = 'attempt';
    refreshSymbolNames(shadow.workspace);
    expect(shownText(shadow)).toBe('attempt < secret');
    expect(shadow.getTooltip()).toBe('attempt < secret');
  });

  it('relabel without a change event or an undo step (labels are never saved)', async () => {
    const names: Record<string, string> = { s_guess: 'guess', s_secret: 'secret' };
    fakeSymbols({}, names);
    const workspace = renderedWorkspace();
    const shadow = shadowFor([{ ref: 's_guess' }, { op: '<' }, { ref: 's_secret' }], {
      workspace,
    });
    await blocklyEventsDelivered();
    workspace.clearUndo();
    const events: Blockly.Events.Abstract[] = [];
    workspace.addChangeListener((event) => {
      events.push(event);
    });

    names['s_guess'] = 'attempt';
    refreshSymbolNames(workspace);
    setTokenHighlight(shadow, { start: 0, end: 1 });
    await blocklyEventsDelivered();

    await Blockly.renderManagement.finishQueuedRenders();
    expect(drawnWith(shadow, 'b2c-tok-mark')).toEqual(['attempt']);
    expect(events).toEqual([]);
    expect(workspace.getUndoStack()).toEqual([]);
    expect(Blockly.Events.isEnabled()).toBe(true);
  });

  it('relabel the blocks of the workspace’s flyout too, and lay the flyout out again', async () => {
    const names: Record<string, string> = { s_guess: 'guess' };
    fakeSymbols({}, names);
    const host = document.createElement('div');
    document.body.append(host);
    // A toolbox flyout whose getter is drawn once, as the toolbox keeps its blocks while what it
    // lists stays the same.
    const workspace = Blockly.inject(host, {
      renderer: 'zelos',
      theme: b2cLightTheme,
      sounds: false,
      toolbox: {
        kind: 'flyoutToolbox',
        contents: [{ kind: 'block', type: 'var.get', fields: { VAR: { ref: 's_guess' } } }],
      },
    });
    try {
      const flyout = workspace.getFlyout();
      const getter = flyout?.getWorkspace().getTopBlocks(false)[0];
      // The text Blockly drew, not the field's current text (which always asks for the name).
      const drawn = () => getter?.getField('VAR')?.getSvgRoot()?.textContent;
      expect(drawn()).toBe('guess');
      if (flyout === null) {
        throw new Error('no flyout');
      }
      const reflow = vi.spyOn(flyout, 'reflow');

      names['s_guess'] = 'attemptsSoFar';
      refreshSymbolNames(workspace);
      await Blockly.renderManagement.finishQueuedRenders();
      await Promise.resolve();
      expect(drawn()).toBe('attemptsSoFar');
      expect(reflow).toHaveBeenCalled();

      // A hidden flyout is left alone: it draws new blocks when it is shown.
      reflow.mockClear();
      flyout.hide();
      refreshSymbolNames(workspace);
      await Blockly.renderManagement.finishQueuedRenders();
      await Promise.resolve();
      expect(reflow).not.toHaveBeenCalled();
    } finally {
      workspace.dispose();
    }
  });

  it('mark the tokens a diagnostic points at', async () => {
    fakeSymbols({}, { s_a: 'a', s_b: 'b' });
    const shadow = shadowFor(
      [{ ref: 's_a' }, { op: '<' }, { ref: 's_b' }, { op: '+' }, { num: '1' }],
      { workspace: renderedWorkspace() },
    );
    setTokenHighlight(shadow, { start: 2, end: 3 });
    expect(getTokenHighlight(shadow)).toEqual({ start: 2, end: 3 });
    await Blockly.renderManagement.finishQueuedRenders();
    expect(drawnWith(shadow, 'b2c-tok-mark')).toEqual(['b']);
    setTokenHighlight(shadow, { start: 0, end: 9 });
    expect(getTokenHighlight(shadow)).toBeNull();
    await Blockly.renderManagement.finishQueuedRenders();
    expect(shownText(shadow)).toBe('a < b + 1');
    expect(drawnWith(shadow, 'b2c-tok-mark')).toEqual([]);
    setTokenHighlight(shadow, null);
    expect(getTokenHighlight(shadow)).toBeNull();
  });

  it('show drafts as such and keep long text short in the block', () => {
    const long: TokenJson[] = Array.from({ length: 60 }, (_, index) => ({ num: String(index) }));
    const shadow = shadowFor(long, { draft: true });
    expect(shadow.getField('DRAFT')?.isVisible()).toBe(true);
    expect(shownText(shadow).length).toBeLessThanOrEqual(48);
    expect(shadow.getTooltip()).toContain('An unfinished expression');
    expect(shadow.getTooltip()).toContain('59');
  });

  it('cap the tooltip, so a long text from a project file cannot freeze the window', () => {
    // One text token of 4,096 short words (well within the 64 KiB text limit): Blockly wraps a
    // tooltip before showing it, in time that grows much faster than its word count.
    const words = Array.from({ length: 4096 }, () => 'ab').join(' ');
    for (const draft of [false, true]) {
      const shadow = shadowFor([{ str: words }, { op: '+' }, { num: '1' }], { draft });
      const [expression = '', ...rest] = shadow.getTooltip().split('\n');
      expect(expression.length).toBe(MAX_TOOLTIP_CHARS);
      expect(expression.startsWith('"ab ab ab')).toBe(true);
      expect(expression.endsWith('…')).toBe(true);
      expect(rest).toEqual(draft ? ['An unfinished expression, kept as it is.'] : []);
      expect(shownText(shadow).length).toBeLessThanOrEqual(48);
    }
    // Text that fits is shown whole.
    expect(shadowFor([{ str: 'ab' }, { op: '+' }, { num: '1' }]).getTooltip()).toBe('"ab" + 1');
  });

  it('mark a one-token shadow as a whole when rendered', () => {
    const workspace = renderedWorkspace();
    const shadow = shadowFor([{ num: '5' }], { workspace });
    setTokenHighlight(shadow, { start: 0, end: 1 });
    expect(
      shadow instanceof Blockly.BlockSvg &&
        shadow.getSvgRoot().classList.contains(B2C_CSS_CLASS.tokenHighlight),
    ).toBe(true);
    setTokenHighlight(shadow, null);
    expect(
      shadow instanceof Blockly.BlockSvg &&
        shadow.getSvgRoot().classList.contains(B2C_CSS_CLASS.tokenHighlight),
    ).toBe(false);
    setTokenHighlight(workspace.newBlock('math.number'), { start: 0, end: 1 });
  });
});

describe('catalog defaults', () => {
  it('can all be shown as shadows', () => {
    for (const type of ['io.print', 'control.repeat', 'logic.not', 'math.random_int']) {
      for (const input of catalogBlock(type)?.inputs ?? []) {
        if (input.default.length > 0) {
          expect(() => exprShadowState(input.default, false, input.check, true)).not.toThrow();
        }
      }
    }
  });
});
