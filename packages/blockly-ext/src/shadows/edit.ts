/**
 * The expression editor of the slots (docs/plans/m3-contracts/expr-slots.md §2.2, decision EXP-2):
 * typing into any value or boolean input that holds tokens.
 *
 * - **Where.** Every expression shadow opens it: the several-token shadow's field
 *   (`B2cExprField`), the number, text and character shadows' fields (seeded with the literal as
 *   the slot shows it: `5`, `"hi"`, `'a'`), and the reference and keyword shadows through their
 *   menu's first item *Type an expression…* or a printable key ({@link openSlotEditor}).
 * - **Typing.** The editor is Blockly's `<input>` over a mirror (`aria-hidden`) that shows the same
 *   text coloured by token kind, so caret, selection, IME and the clipboard are the browser's. Each
 *   input event lexes the text (`lexSlot`, with the symbols in scope at the slot), asks the core's
 *   `slot_parse` whether it parses, recolours, underlines the problem, and makes the tokens the
 *   slot's live value ({@link setLiveSlotValue}), so the preview and the analysis follow the typing.
 *   The block is not drawn per keystroke (R13p): Blockly 12 draws a block again with every block
 *   above it in its stack, most of a second at the end of a 1,000-block `main`. The input's box
 *   grows with the text, and the slot is sized, its block's badge and the slot's marks drawn, when
 *   typing pauses ({@link TYPING_PAUSE_MS}) and when the editor closes (./live.ts `holdDrawing`).
 * - **Ending.** Enter, Tab or a click elsewhere commits the edit as one undo step
 *   ({@link SlotEditEvent}, in the editor's event group); Escape restores what the edit began with.
 *   An edit that ends with the tokens unchanged makes no undo step.
 * - **Drafts** (decision EXP-3). The slot is a draft when a token is `text` or `slot_parse` refuses
 *   the tokens.
 * - **Shadows.** After an edit the input shows the shadow a project file with those tokens would
 *   show (`exprShadowState`): one literal or reference stays (or becomes) an editable literal or a
 *   reference menu, anything else the several-token shadow.
 * - **Accessibility** (04 §4.7, §4.8). The input is labelled *Expression for A in “add”*, has
 *   `aria-invalid` and `aria-describedby` for its first problem, and the editor's announcer says
 *   *Expression has an error: …* once per new message, when typing pauses.
 */
import * as Blockly from 'blockly/core';

import { catalogBlock } from '../blocks/catalog';
import {
  EXPR_TEXT_FIELD,
  TOKEN_ERROR_CLASS,
  tokenKind,
  tokenKindClass,
  type SlotProblem,
} from '../fields/expr';
import { B2cDropdownField } from '../fields/dropdown';
import { B2cSymbolRefField } from '../fields/symbol-ref';
import { B2cTextInputBase, type InlineEditor } from '../fields/text-input-base';
import type { TokenJson, TypeClass } from '../generated/catalog';
import {
  announceSlot,
  nameOf,
  parseSlot,
  slotLabel,
  slotNamespaceOf,
  slotNamespaces,
  slotStdVisible,
  symbolsAt,
  type SymbolInfo,
} from '../services';
import {
  AMBIGUOUS_NAME_CODE,
  ambiguousNameMessage,
  lexSlot,
  MAX_SLOT_CHARS,
  type LexScope,
  type Lexed,
} from '../slots/lex';
import { slotText } from '../slots/spans';
import { drawHeld, holdDrawing, liveSlotValue, setLiveSlotValue, type LiveSlotValue } from './live';
import { renderTokens, type ExprShadowBlock } from './render';
import { exprShadowState, isExprShadowExtra, readExprShadow } from './state';
import { copyTokens, tokenParts, tokensEqual } from './tokens';
import { EXPR_SHADOW_TYPE, EXPR_VALUE_FIELD, isExprShadowType } from './types';

/** The event type of {@link SlotEditEvent}. */
export const SLOT_EDIT_EVENT = 'b2c_slot_edit';

/** The event type of {@link SlotValueEvent}. */
export const SLOT_VALUE_EVENT = 'b2c_slot_value';

/**
 * How long typing pauses, in milliseconds, before the slot and its block are drawn for what was
 * typed (R13p) and a new problem is announced.
 */
export const TYPING_PAUSE_MS = 700;

/** How long typing pauses before a new problem is announced, in milliseconds. */
export const ANNOUNCE_DELAY_MS = TYPING_PAUSE_MS;

/** What a slot holds: its tokens, whether they are a draft, and whether the input is absent. */
export interface SlotValue {
  readonly tokens: readonly TokenJson[];
  readonly draft: boolean;
  readonly absent: boolean;
}

const EMPTY_VALUE: SlotValue = Object.freeze({
  tokens: Object.freeze([]),
  draft: false,
  absent: false,
});

/** Whether two slot values are the same. */
function sameValue(a: SlotValue, b: SlotValue): boolean {
  return a.draft === b.draft && a.absent === b.absent && tokensEqual(a.tokens, b.tokens);
}

/** Whether `block` is an expression shadow with its state. */
function asShadow(block: Blockly.Block | null): ExprShadowBlock | null {
  if (block === null || !block.isShadow() || !isExprShadowType(block.type)) {
    return null;
  }
  return isExprShadowExtra((block as unknown as Partial<ExprShadowBlock>).b2cExpr)
    ? (block as ExprShadowBlock)
    : null;
}

/** The block and input a shadow is the slot of, or null (a shadow on its own). */
function placeOf(shadow: Blockly.Block): { parent: Blockly.Block; input: string } | null {
  const parent = shadow.getParent();
  const input = parent?.getInputWithBlock(shadow)?.name;
  return parent === null || input === undefined ? null : { parent, input };
}

/** The type class of an input's shadow, from the shadow or its saved state. */
function checkOf(connection: Blockly.Connection, shadow: ExprShadowBlock | null): TypeClass {
  if (shadow !== null) {
    return shadow.b2cExpr.check;
  }
  const state = connection.getShadowState(true);
  const extra: unknown = state?.extraState;
  return isExprShadowExtra(extra) ? extra.check : 'any';
}

/** The several-token shadow's state for a value, whatever the tokens are. */
function tokensState(value: SlotValue, check: TypeClass): Blockly.serialization.blocks.State {
  return {
    type: EXPR_SHADOW_TYPE.tokens,
    extraState: {
      check,
      absent: value.absent,
      draft: value.draft,
      tokens: copyTokens(value.tokens),
    },
  };
}

/** Whether a shadow reads back as `value`. */
function readsBack(block: Blockly.Block | null, value: SlotValue): boolean {
  const read = block === null ? null : readExprShadow(block);
  return (
    read !== null &&
    read.draft === value.draft &&
    read.absent === value.absent &&
    tokensEqual(read.tokens, value.tokens)
  );
}

/** Runs `change` without recording its Blockly events for undo (they are still fired). */
function unrecorded<T>(change: () => T): T {
  const record = Blockly.Events.getRecordUndo();
  Blockly.Events.setRecordUndo(false);
  try {
    return change();
  } finally {
    Blockly.Events.setRecordUndo(record);
  }
}

/** Gives a one-token or several-token shadow `value` in place; whether it then reads back so. */
function updateInPlace(
  shadow: ExprShadowBlock,
  value: SlotValue,
  state: Blockly.serialization.blocks.State,
): boolean {
  if (shadow.type === EXPR_SHADOW_TYPE.tokens) {
    shadow.b2cExpr = Object.freeze({
      check: shadow.b2cExpr.check,
      absent: value.absent,
      draft: value.draft,
      tokens: Object.freeze(copyTokens(value.tokens)),
    });
    renderTokens(shadow);
    return true;
  }
  const field = shadow.getField(EXPR_VALUE_FIELD);
  const next: unknown = state.fields?.[EXPR_VALUE_FIELD];
  if (field === null || next === undefined) {
    return false;
  }
  Blockly.Events.disable();
  try {
    if (field instanceof B2cSymbolRefField) {
      field.loadState(next);
    } else {
      field.setValue(next);
    }
  } finally {
    Blockly.Events.enable();
  }
  renderTokens(shadow);
  return readsBack(shadow, value);
}

/** Tells the editor's listeners that a slot changed without an undoable event of its own. */
function announceChange(parent: Blockly.Block): void {
  if (Blockly.Events.isEnabled()) {
    Blockly.Events.fire(new SlotValueEvent(parent));
  }
}

/**
 * Puts `value` into input `input` of `parent`: in its shadow when the shadow a project file would
 * show for it is of the same type, else as a new shadow of that type (a several-token one when no
 * editable shadow reads the value back exactly). The shadow's own Blockly events are fired but
 * never recorded for undo; the caller's {@link SlotEditEvent} is. Returns the slot's shadow now.
 */
export function applySlotValue(
  parent: Blockly.Block,
  input: string,
  value: SlotValue,
): ExprShadowBlock | null {
  const connection = parent.getInput(input)?.connection ?? null;
  if (connection === null) {
    return null;
  }
  const target = connection.targetBlock();
  const shadow = asShadow(target);
  const check = checkOf(connection, shadow);
  const state = exprShadowState(value.tokens, value.draft, check, value.absent);
  if (shadow !== null && shadow.type === state.type && updateInPlace(shadow, value, state)) {
    return shadow;
  }
  unrecorded(() => {
    connection.setShadowState(state);
    if (target === null || target.isShadow()) {
      if (!readsBack(connection.targetBlock(), value)) {
        connection.setShadowState(tokensState(value, check));
      }
    }
  });
  return asShadow(connection.targetBlock());
}

/**
 * A slot's tokens were edited (typed in the expression editor, or put back by undo). One event
 * for the whole edit, on the slot's block, so one undo takes the edit back, whatever shadow the
 * slot shows before and after.
 */
export class SlotEditEvent extends Blockly.Events.BlockBase {
  override type = SLOT_EDIT_EVENT;
  /** The value input whose slot changed. */
  input: string;
  /** What the slot held before the edit. */
  oldValue: SlotValue;
  /** What it holds after. */
  newValue: SlotValue;

  constructor(
    block?: Blockly.Block,
    input = '',
    oldValue: SlotValue = EMPTY_VALUE,
    newValue: SlotValue = EMPTY_VALUE,
  ) {
    super(block);
    this.input = input;
    this.oldValue = oldValue;
    this.newValue = newValue;
  }

  override isNull(): boolean {
    return sameValue(this.oldValue, this.newValue);
  }

  /** Puts the value back (undo) or again (redo). */
  override run(forward: boolean): void {
    const id = this.blockId;
    const block = id === undefined ? null : this.getEventWorkspace_().getBlockById(id);
    if (block === null) {
      console.warn('The expression slot to restore is gone');
      return;
    }
    const shadow = applySlotValue(block, this.input, forward ? this.newValue : this.oldValue);
    if (shadow !== null) {
      shadow.b2cParseProblem = null;
    }
    announceChange(block);
  }
}

/**
 * A slot's value changed without an undo step of its own: typing before the edit is committed, an
 * edit dropped with Escape, or an undo. The editor's listeners read the canvas again.
 */
export class SlotValueEvent extends Blockly.Events.BlockBase {
  override type = SLOT_VALUE_EVENT;
  override recordUndo = false;
}

/**
 * Commits an edit of `shadow`'s slot from `before` to `after`, as one {@link SlotEditEvent} in
 * event group `group`, and shows `problem` (the core's answer for the new tokens) until the
 * analysis answers. An unchanged value makes no event; the slot still gets the shadow that shows
 * it. Returns the slot's shadow now.
 */
export function commitSlotEdit(
  shadow: ExprShadowBlock,
  before: SlotValue,
  after: LiveSlotValue,
  group: string,
  problem: SlotProblem | null,
): ExprShadowBlock | null {
  const place = placeOf(shadow);
  if (place === null) {
    return null;
  }
  const changed = before.draft !== after.draft || !tokensEqual(before.tokens, after.tokens);
  const value: SlotValue = changed
    ? { tokens: copyTokens(after.tokens), draft: after.draft, absent: false }
    : before;
  const next = applySlotValue(place.parent, place.input, value);
  if (next !== null) {
    next.b2cParseProblem = changed ? problem : null;
    renderTokens(next);
  }
  if (changed && Blockly.Events.isEnabled()) {
    const event = new SlotEditEvent(place.parent, place.input, before, value);
    event.group = group;
    Blockly.Events.fire(event);
  }
  return next;
}

/**
 * Gives input `input` of `parent` the tokens `tokens`, as an edit of its slot would (a quick fix's
 * change, such as *Use “score”*): a draft when a token is `text` or the core's `slot_parse` refuses
 * them, one {@link SlotEditEvent} in the current event group. Returns the slot's shadow, or null
 * when the input holds no expression shadow.
 */
export function setSlotTokens(
  parent: Blockly.Block,
  input: string,
  tokens: readonly TokenJson[],
): ExprShadowBlock | null {
  const shadow = asShadow(parent.getInputTargetBlock(input));
  const before = shadow === null ? null : readExprShadow(shadow);
  if (shadow === null || before === null) {
    return null;
  }
  const names: (string | null)[] = [];
  for (const token of tokens) {
    if ('ref' in token) {
      names.push(nameOf(token.ref));
    }
  }
  const parse = parseSlot({ tokens, names });
  const draft = tokens.some((token) => 'text' in token) || (parse !== null && !parse.ok);
  const problem: SlotProblem | null =
    parse === null || parse.ok
      ? null
      : {
          start: parse.start,
          end: parse.end,
          code: parse.code,
          message: parse.message,
          severity: 'error',
        };
  return commitSlotEdit(shadow, before, { tokens, draft }, Blockly.Events.getGroup(), problem);
}

/** The field of a shadow that opens the expression editor, or null. */
function editorField(shadow: Blockly.Block): B2cTextInputBase | null {
  const field = shadow.getField(EXPR_TEXT_FIELD) ?? shadow.getField(EXPR_VALUE_FIELD) ?? null;
  return field instanceof B2cTextInputBase ? field : null;
}

/**
 * The scope the lexer resolves names in, at input `input` of `parent`: the symbols there, whether
 * `std` is visible, where definitions are, the namespace the block is in and the namespaces
 * nominated there (the slot services' answers).
 */
export function slotLexScope(parent: Blockly.Block, input: string): LexScope {
  const namespaceOf = slotNamespaceOf();
  return {
    symbols: symbolsAt(parent.id, input),
    stdVisible: slotStdVisible(parent.id, input),
    ...(namespaceOf === undefined ? {} : { namespaceOf }),
    ...slotNamespaces(parent.id),
  };
}

/** The friendly name of a block for a label: its catalog label without its arguments. */
function blockName(block: Blockly.Block): string {
  const label = catalogBlock(block.type)?.label.friendly;
  const words = label
    ?.replace(/%[A-Za-z_][A-Za-z0-9_]*|…/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
  return words === undefined || words === '' ? block.type : words;
}

/** The accessible name of the editor of input `input` of `parent`. */
export function editorLabel(parent: Blockly.Block, input: string): string {
  return slotLabel(parent, input) ?? `Expression for ${input} in “${blockName(parent)}”`;
}

/** The text of an empty or edited slot, quoting the problem for the screen reader. */
function errorAnnouncement(message: string): string {
  return `Expression has an error: ${message}`;
}

/** Whether an input refuses a UTF-16 unit: NUL and the C0 controls but tab, as every text field. */
function refused(unit: number): boolean {
  return unit < 0x20 && unit !== 0x09;
}

/** `text` without the characters an input refuses. */
function withoutRefused(text: string): string {
  let out = '';
  for (let index = 0; index < text.length; index++) {
    if (!refused(text.charCodeAt(index))) {
      out += text.charAt(index);
    }
  }
  return out;
}

let nextMessageId = 1;

/**
 * The range inside the quotes of `text` when `tokens` is one text or character literal and
 * `text` is it as the editor shows it (`"hi"`, `'a'`), else null.
 */
export function quotedInner(
  tokens: readonly TokenJson[],
  text: string,
): { readonly start: number; readonly end: number } | null {
  const only = tokens.length === 1 ? tokens[0] : undefined;
  if (only === undefined) {
    return null;
  }
  const { kind } = tokenParts(only);
  const quote = kind === 'str' ? '"' : kind === 'chr' ? "'" : null;
  if (quote === null || text.length < 2 || !text.startsWith(quote) || !text.endsWith(quote)) {
    return null;
  }
  return { start: 1, end: text.length - 1 };
}

/** The editor open on each field, while it is open. */
const openEditors = new WeakMap<B2cTextInputBase, SlotEditor>();

/** The expression editor of one slot while it is open (see the module comment). */
class SlotEditor implements InlineEditor {
  readonly initialText: string;
  private readonly before: SlotValue;
  private readonly scope: LexScope;
  private readonly byId: ReadonlyMap<string, SymbolInfo>;
  /** The editor's event group (Blockly opens one when the editor opens). */
  private group = '';
  private readonly focusedShadow: boolean;
  private input: HTMLInputElement | null = null;
  private mirror: HTMLElement | null = null;
  private message: HTMLElement | null = null;
  private live: LiveSlotValue | null = null;
  private problem: SlotProblem | null = null;
  private announced: string | null = null;
  private announceTimer: ReturnType<typeof setTimeout> | null = null;
  /** When typing pauses, the held drawing is done ({@link drawPaused}). */
  private drawTimer: ReturnType<typeof setTimeout> | null = null;
  /** When the last keystroke changed the text (`performance.now()`). */
  private typedAt = 0;
  /** Whether the field has text typed that it has not been sized for. */
  private unsized = false;
  private cancelled = false;
  private composing = false;

  private readonly field: B2cTextInputBase;
  private readonly shadow: ExprShadowBlock;
  private readonly place: { parent: Blockly.Block; input: string };

  constructor(
    field: B2cTextInputBase,
    shadow: ExprShadowBlock,
    place: { parent: Blockly.Block; input: string },
  ) {
    this.field = field;
    this.shadow = shadow;
    this.place = place;
    const read = readExprShadow(shadow);
    this.before = read ?? EMPTY_VALUE;
    this.scope = slotLexScope(place.parent, place.input);
    const byId = new Map<string, SymbolInfo>();
    for (const symbol of this.scope.symbols) {
      if (!byId.has(symbol.id)) {
        byId.set(symbol.id, symbol);
      }
    }
    this.byId = byId;
    this.initialText = slotText(this.before.tokens, this.scope, nameOf).text;
    const focused = Blockly.getFocusManager().getFocusedNode();
    this.focusedShadow =
      (focused as unknown) === shadow ||
      (focused instanceof Blockly.Field && focused.getSourceBlock() === shadow);
  }

  attach(input: HTMLInputElement, div: HTMLElement): void {
    openEditors.set(this.field, this);
    this.input = input;
    this.group = Blockly.Events.getGroup();
    const document = input.ownerDocument;
    input.classList.add('b2c-expr-input');
    input.maxLength = MAX_SLOT_CHARS;
    input.setAttribute('aria-label', editorLabel(this.place.parent, this.place.input));
    input.setAttribute('aria-invalid', 'false');
    const constants = this.field.getConstants();
    for (const element of [input, div]) {
      if (constants !== null) {
        element.style.fontFamily = constants.FIELD_TEXT_FONTFAMILY;
        element.style.fontWeight = constants.FIELD_TEXT_FONTWEIGHT;
      }
    }
    const mirror = document.createElement('div');
    mirror.className = 'b2c-expr-mirror';
    mirror.setAttribute('aria-hidden', 'true');
    const message = document.createElement('div');
    message.className = 'b2c-expr-message';
    message.id = `b2c-expr-message-${String(nextMessageId++)}`;
    div.classList.add('b2c-expr-editor');
    div.prepend(mirror);
    div.append(message);
    this.mirror = mirror;
    this.message = message;
    holdDrawing(this.place.parent, this.wake);
    holdDrawing(this.shadow, this.wake);
    input.addEventListener('input', this.onInput);
    input.addEventListener('compositionstart', this.onCompositionStart);
    input.addEventListener('compositionend', this.onCompositionEnd);
    for (const type of ['scroll', 'keyup', 'select', 'click']) {
      input.addEventListener(type, this.followScroll);
    }
    this.update(input.value, false);
  }

  /**
   * A slot that holds one text or character literal opens with the characters inside its quotes
   * selected, so typing replaces the words and keeps the quotes (`"hi"` → `"Hello"`): a slot takes
   * C++ (03 §3.4), and the quotes are what make the words text. Ctrl+A selects them too.
   */
  opened(input: HTMLInputElement): void {
    const inner = quotedInner(this.before.tokens, input.value);
    if (inner !== null) {
      input.setSelectionRange(inner.start, inner.end);
    }
  }

  keyDown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      this.cancelled = true;
    }
  }

  /**
   * Types what a printable key that opened the editor typed, caret after it: in place of the
   * words inside the quotes of a lone text or character literal (as {@link opened} selects
   * them), else in place of everything.
   */
  type(text: string): void {
    const input = this.input;
    if (input === null) {
      return;
    }
    const inner = quotedInner(this.before.tokens, input.value);
    const start = inner?.start ?? 0;
    const end = inner?.end ?? input.value.length;
    input.value = input.value.slice(0, start) + text + input.value.slice(end);
    input.setSelectionRange(start + text.length, start + text.length);
    input.dispatchEvent(new Event('input'));
  }

  finish(): void {
    if (openEditors.get(this.field) === this) {
      openEditors.delete(this.field);
    }
    if (this.announceTimer !== null) {
      clearTimeout(this.announceTimer);
      this.announceTimer = null;
    }
    if (this.drawTimer !== null) {
      clearTimeout(this.drawTimer);
      this.drawTimer = null;
    }
    // What waited is drawn now, with the commit below (Blockly draws once for both).
    drawHeld(this.place.parent, true);
    drawHeld(this.shadow, true);
    const input = this.input;
    if (input !== null) {
      input.removeEventListener('input', this.onInput);
      input.removeEventListener('compositionstart', this.onCompositionStart);
      input.removeEventListener('compositionend', this.onCompositionEnd);
    }
    Blockly.WidgetDiv.getDiv()?.classList.remove('b2c-expr-editor');
    const typed = this.live !== null;
    setLiveSlotValue(this.shadow, null);
    const after: LiveSlotValue = this.cancelled || this.live === null ? this.before : this.live;
    const next = commitSlotEdit(this.shadow, this.before, after, this.group, this.problem);
    if (typed && (this.cancelled || next === null)) {
      // The canvas no longer holds what was typed: its listeners read it again.
      announceChange(this.place.parent);
    }
    if (next !== null && next !== this.shadow && this.focusedShadow) {
      // The slot shows a new shadow: give it the keyboard focus the old one had, once Blockly has
      // given the focus back after closing the editor.
      queueMicrotask(() => {
        if (!next.isDeadOrDying() && next instanceof Blockly.BlockSvg) {
          const field = editorField(next) ?? next.getField(EXPR_VALUE_FIELD);
          Blockly.getFocusManager().focusNode(field ?? next);
        }
      });
    }
  }

  private readonly onCompositionStart = (): void => {
    this.composing = true;
  };

  private readonly onCompositionEnd = (): void => {
    this.composing = false;
    if (this.input !== null) {
      this.update(this.input.value, true);
    }
  };

  private readonly onInput = (event: Event): void => {
    const input = this.input;
    if (input === null || this.composing || ('isComposing' in event && event.isComposing)) {
      return;
    }
    const clean = withoutRefused(input.value);
    if (clean !== input.value) {
      const caret = Math.max(
        0,
        (input.selectionStart ?? clean.length) - (input.value.length - clean.length),
      );
      input.value = clean;
      input.setSelectionRange(caret, caret);
    }
    this.update(clean, true);
  };

  private readonly followScroll = (): void => {
    if (this.mirror !== null && this.input !== null) {
      this.mirror.scrollLeft = this.input.scrollLeft;
    }
  };

  /** The display name of each reference, in token order, for the core's messages. */
  private names(tokens: readonly TokenJson[]): (string | null)[] {
    const names: (string | null)[] = [];
    for (const token of tokens) {
      const { kind, text } = tokenParts(token);
      if (kind === 'ref') {
        names.push(this.byId.get(text)?.name ?? nameOf(text));
      }
    }
    return names;
  }

  /** Lexes and parses `text`, recolours it, and (when `typed`) makes it the slot's live value. */
  private update(text: string, typed: boolean): void {
    const lexed = signedNumber(this.shadow, lexSlot(text, this.scope, 'slot'));
    const parse = parseSlot({ tokens: lexed.tokens, names: this.names(lexed.tokens) });
    // A name that several entities share is `text`, which `slot_parse` calls unfinished: say what
    // the analysis will say (`B2C-E0216`).
    const shared =
      parse === null || parse.ok
        ? undefined
        : lexed.ambiguous?.find(
            (name) => name.index === parse.start && parse.end === parse.start + 1,
          );
    this.problem =
      parse === null || parse.ok
        ? null
        : shared === undefined
          ? {
              start: parse.start,
              end: parse.end,
              code: parse.code,
              message: parse.message,
              severity: 'error',
            }
          : {
              start: parse.start,
              end: parse.end,
              code: AMBIGUOUS_NAME_CODE,
              message: ambiguousNameMessage(
                shared.name,
                shared.candidates.map((candidate) => candidate.spelling),
              ),
              severity: 'error',
            };
    const draft = lexed.draft || (parse !== null && !parse.ok);
    if (typed) {
      const previous = this.live ?? liveSlotValue(this.shadow) ?? this.before;
      this.live = { tokens: lexed.tokens, draft };
      setLiveSlotValue(this.shadow, this.live);
      if (previous.draft !== draft || !tokensEqual(previous.tokens, lexed.tokens)) {
        announceChange(this.place.parent);
      }
      this.field.growEditor();
      this.unsized = true;
      this.typedAt = performance.now();
      this.scheduleDrawing(TYPING_PAUSE_MS);
      this.scheduleAnnouncement();
    }
    this.paint(text, lexed.tokens, lexed.spans);
    this.describe();
  }

  /** The token range underlined: the problem's, or the token before an empty one. */
  private problemRange(): { start: number; end: number } | null {
    const problem = this.problem;
    if (problem === null) {
      return null;
    }
    return problem.end > problem.start
      ? { start: problem.start, end: problem.end }
      : problem.start > 0
        ? { start: problem.start - 1, end: problem.start }
        : null;
  }

  /** Shows `text` in the mirror, each token in a `span` with its kind's class. */
  private paint(
    text: string,
    tokens: readonly TokenJson[],
    spans: readonly (readonly [number, number])[],
  ): void {
    const mirror = this.mirror;
    if (mirror === null) {
      return;
    }
    const document = mirror.ownerDocument;
    const range = this.problemRange();
    const children: Node[] = [];
    let at = 0;
    spans.forEach(([start, end], index) => {
      const token = tokens[index];
      if (token === undefined || start < at) {
        return;
      }
      if (start > at) {
        children.push(document.createTextNode(text.slice(at, start)));
      }
      const span = document.createElement('span');
      const kind = tokenKind(token, (id) => this.byId.get(id) ?? null);
      span.className = tokenKindClass(kind);
      if (range !== null && index >= range.start && index < range.end) {
        span.classList.add(TOKEN_ERROR_CLASS);
      }
      span.textContent = text.slice(start, end);
      children.push(span);
      at = end;
    });
    if (at < text.length) {
      children.push(document.createTextNode(text.slice(at)));
    }
    mirror.replaceChildren(...children);
    this.followScroll();
  }

  /** Marks the input invalid and describes it by its problem's message, or clears both. */
  private describe(): void {
    const input = this.input;
    const message = this.message;
    if (input === null || message === null) {
      return;
    }
    const problem = this.problem;
    input.setAttribute('aria-invalid', problem === null ? 'false' : 'true');
    message.textContent = problem?.message ?? '';
    if (problem === null) {
      input.removeAttribute('aria-describedby');
    } else {
      input.setAttribute('aria-describedby', message.id);
    }
  }

  /** Something waits to be drawn (a mark, a badge): drawn when typing pauses, if no draw is due. */
  private readonly wake = (): void => {
    if (this.drawTimer === null && this.input !== null) {
      this.scheduleDrawing(Math.max(0, this.typedAt + TYPING_PAUSE_MS - performance.now()));
    }
  };

  /** Does the held drawing in `delay` milliseconds, in place of a drawing already due. */
  private scheduleDrawing(delay: number): void {
    if (this.drawTimer !== null) {
      clearTimeout(this.drawTimer);
    }
    this.drawTimer = setTimeout(this.drawPaused, delay);
  }

  /**
   * Typing has paused: draws what waited on the block (its badge, which marks the slot's tokens)
   * and on the slot, and sizes the field and the box to the text, one drawing of the stack.
   */
  private readonly drawPaused = (): void => {
    this.drawTimer = null;
    if (this.input === null || openEditors.get(this.field) !== this) {
      return;
    }
    drawHeld(this.place.parent, false);
    drawHeld(this.shadow, false);
    if (this.unsized) {
      this.unsized = false;
      this.field.refreshEditor();
    }
  };

  /** Announces a new problem once typing has paused, once per message. */
  private scheduleAnnouncement(): void {
    if (this.announceTimer !== null) {
      clearTimeout(this.announceTimer);
    }
    this.announceTimer = setTimeout(() => {
      this.announceTimer = null;
      const message = this.problem?.message ?? null;
      if (message !== null && message !== this.announced) {
        this.announced = message;
        announceSlot(this.place.parent.workspace, errorAnnouncement(message));
      }
    }, ANNOUNCE_DELAY_MS);
  }
}

/**
 * A number shadow keeps a typed signed number as one `num` token, sign included, as its number
 * field always has (03 §3.4: a `num` may start with one `-` or `+`, which lowering applies as a
 * unary operator): `-1` there is `{"num": "-1"}`, not `-` and `1`.
 */
function signedNumber(shadow: Blockly.Block, lexed: Lexed): Lexed {
  const [sign, number] = lexed.tokens;
  const [signSpan, numberSpan] = lexed.spans;
  if (
    shadow.type !== EXPR_SHADOW_TYPE.num ||
    lexed.tokens.length !== 2 ||
    sign === undefined ||
    number === undefined ||
    signSpan === undefined ||
    numberSpan === undefined ||
    !('op' in sign) ||
    (sign.op !== '-' && sign.op !== '+') ||
    !('num' in number) ||
    signSpan[1] !== numberSpan[0]
  ) {
    return lexed;
  }
  return {
    tokens: [{ num: `${sign.op}${number.num}` }],
    spans: [[signSpan[0], numberSpan[1]]],
    draft: lexed.draft,
  };
}

/**
 * The expression editor of a shadow's field (an `InlineEditorFactory`), or null for a field that
 * is not a slot's: in the toolbox's flyout, or on a shadow with no block around it.
 */
export function slotInlineEditor(field: B2cTextInputBase): InlineEditor | null {
  const shadow = asShadow(field.getSourceBlock());
  if (shadow === null || shadow.isInFlyout) {
    return null;
  }
  const place = placeOf(shadow);
  return place === null ? null : new SlotEditor(field, shadow, place);
}

/**
 * Opens the expression editor on an expression shadow, with `typed` as its text when given (a
 * printable key typed on the slot). A reference or keyword shadow shows its tokens in the
 * several-token shadow while the editor is open; the edit's end gives the slot the shadow its
 * tokens then need, the reference or keyword menu again when they are unchanged. Whether the editor
 * opened.
 */
export function openSlotEditor(block: Blockly.Block, typed: string | null = null): boolean {
  let shadow = asShadow(block);
  if (shadow === null || shadow.isInFlyout || !shadow.isEditable()) {
    return false;
  }
  if (shadow.type === EXPR_SHADOW_TYPE.ref || shadow.type === EXPR_SHADOW_TYPE.kw) {
    const place = placeOf(shadow);
    const connection = place?.parent.getInput(place.input)?.connection ?? null;
    const value = readExprShadow(shadow);
    if (connection === null || value === null) {
      return false;
    }
    const check = shadow.b2cExpr.check;
    unrecorded(() => {
      connection.setShadowState(tokensState(value, check));
    });
    shadow = asShadow(connection.targetBlock());
    if (shadow === null) {
      return false;
    }
  }
  const field = editorField(shadow);
  if (field === null) {
    return false;
  }
  field.showEditor();
  const editor = openEditors.get(field) ?? null;
  if (typed !== null && editor !== null && field.editorInput() !== null) {
    editor.type(typed);
  }
  return field.editorInput() !== null;
}

/** Whether a key types a character (no modifier but Shift, and not the space bar). */
function isPrintable(event: KeyboardEvent): boolean {
  return (
    event.key.length === 1 &&
    event.key !== ' ' &&
    !event.ctrlKey &&
    !event.metaKey &&
    !event.altKey &&
    !event.isComposing
  );
}

/**
 * Whether a key is one of the editor's keyboard shortcuts (`M` moves the block a slot is in, `T`
 * opens the toolbox): those keep their meaning on a slot too, and Enter opens its editor.
 */
function isShortcut(event: KeyboardEvent): boolean {
  // Blockly's shortcut registry is keyed by key codes, as it reads key events.
  // eslint-disable-next-line @typescript-eslint/no-deprecated -- the registry's key.
  const code = event.keyCode;
  if (code === 0) {
    return false;
  }
  const registry = Blockly.ShortcutRegistry.registry;
  const key = registry.createSerializedKey(
    code,
    event.shiftKey ? [Blockly.utils.KeyCodes.SHIFT] : null,
  );
  return (registry.getShortcutNamesByKeyCode(key) ?? []).length > 0;
}

/**
 * Lets the keyboard open a rendered shadow's editor (04 §4.7): a printable key typed while the
 * shadow or its field has the keyboard focus opens the expression editor with that key typed (but
 * for the editor's own one-key shortcuts, {@link isShortcut}), and
 * Enter on the shadow itself opens its editor (its menu, for a reference or keyword). Enter on the
 * field is the keyboard navigation's, which opens the field's editor.
 */
export function bindSlotKeys(block: Blockly.BlockSvg): void {
  Blockly.browserEvents.bind(block.getSvgRoot(), 'keydown', null, (event: Event) => {
    if (!(event instanceof KeyboardEvent) || Blockly.WidgetDiv.isVisible()) {
      return;
    }
    if (block.isInFlyout || !block.isEditable() || block.workspace.isReadOnly()) {
      return;
    }
    if (event.key === 'Enter' && event.target === block.getSvgRoot()) {
      const field = editorField(block);
      const menu = block.getField(EXPR_VALUE_FIELD);
      event.preventDefault();
      event.stopPropagation();
      if (field !== null) {
        openSlotEditor(block);
      } else if (menu instanceof B2cSymbolRefField || menu instanceof B2cDropdownField) {
        menu.showEditor();
      }
      return;
    }
    if (isPrintable(event) && !isShortcut(event)) {
      event.preventDefault();
      event.stopPropagation();
      openSlotEditor(block, event.key);
    }
  });
}

/**
 * What the reference and keyword shadows' *Type an expression…* item does: closes the menu at
 * once (so the keyboard focus it gives back does not leave the editor) and opens the editor with
 * the slot's text.
 */
export function typeExpressionFrom(field: Blockly.Field): void {
  setTimeout(() => {
    Blockly.DropDownDiv.hideWithoutAnimation();
    const block = field.getSourceBlock();
    if (block !== null && !block.isDeadOrDying()) {
      openSlotEditor(block);
    }
  }, 0);
}
