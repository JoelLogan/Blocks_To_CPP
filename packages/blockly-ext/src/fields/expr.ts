/**
 * `B2cExprField`, the field of an editable expression slot (docs/plans/m3-contracts/expr-slots.md
 * §2.2, decision EXP-2): the several-token shadow `b2c.expr.tokens` shows its tokens with one
 * colour per kind (numbers, text, variables, functions, types, fields, enumerators, library names,
 * operators, keywords, and what is not understood), and underlines the tokens a diagnostic names.
 * Its editor is the expression editor of ../shadows/edit.ts, which the one-token shadows open too.
 *
 * The field holds no value of its own (it is not saved): what it shows is the shadow's tokens
 * (`ExprShadowBlock.b2cExpr`), and an edit is committed to the shadow as one undo step.
 *
 * The text is drawn as SVG `tspan`s with text nodes only, never markup
 * (docs/security/custom-field-review-checklist.md).
 */
import type * as Blockly from 'blockly/core';

import type { TokenJson } from '../generated/catalog';
import { getEditorServices, type SymbolInfo } from '../services';
import { spaceAt, tokenDisplay, tokenParts } from '../shadows/tokens';
import { isLibraryMember, isLibraryName } from '../slots/library';
import { truncateForDisplay } from '../text';
import type { SlotTokenKind } from '../theme/themes';
import { B2cTextInputBase, type InlineEditorFactory } from './text-input-base';

/** The name of the expression field on the several-token shadow. */
export const EXPR_TEXT_FIELD = 'EXPR';

/** The longest expression shown in a block; the tooltip shows more of it. */
export const MAX_SHOWN_CHARS = 48;

/** The CSS class of a kind of slot text (`b2c-tok-num`, …). */
export function tokenKindClass(kind: SlotTokenKind): string {
  return `b2c-tok-${kind}`;
}

/** The CSS class of the tokens a diagnostic names (a wavy underline). */
export const TOKEN_ERROR_CLASS = 'b2c-tok-error';

/** The CSS class of the tokens a Problems row points at (an underline). */
export const TOKEN_MARK_CLASS = 'b2c-tok-mark';

/** A problem of a slot, at tokens `start` to `end` (exclusive). */
export interface SlotProblem {
  readonly start: number;
  readonly end: number;
  readonly code: string;
  readonly message: string;
  readonly severity: 'error' | 'warning' | 'info';
}

/** What the field reads from its shadow (`ExprShadowBlock`, ../shadows/render.ts). */
export interface ExprFieldSource {
  readonly b2cExpr: { readonly tokens: readonly TokenJson[] };
  /** The token range a Problems row points at, or null. */
  readonly b2cHighlight: { readonly start: number; readonly end: number } | null;
}

/** The analysis's symbol of a reference, or null (the oracle's answer, guarded). */
function symbolOf(id: string): SymbolInfo | null {
  try {
    return getEditorServices().types.symbol?.(id) ?? null;
  } catch {
    return null;
  }
}

/**
 * How a token is coloured: by its kind, a reference by its symbol's kind (from the latest analysis;
 * a symbol it does not know reads as a variable) and a keyword that names a library function or
 * member as `lib`.
 */
export function tokenKind(
  token: TokenJson,
  symbol: (id: string) => SymbolInfo | null = symbolOf,
): SlotTokenKind {
  const { kind, text } = tokenParts(token);
  switch (kind) {
    case 'num':
    case 'str':
    case 'chr':
    case 'op':
    case 'text':
      return kind;
    case 'kw':
      return isLibraryName(text) || isLibraryMember(text) ? 'lib' : 'kw';
    case 'ref':
      switch (symbol(text)?.kind) {
        case 'function':
          return 'fn';
        case 'struct':
        case 'enum':
        case 'namespace':
          return 'type';
        case 'field':
          return 'field';
        case 'enumerator':
          return 'enum';
        default:
          return 'var';
      }
  }
}

/** One token's part of a shown expression: its range in the text and its classes. */
export interface ShownToken {
  readonly start: number;
  readonly end: number;
  readonly index: number;
  readonly kind: SlotTokenKind;
}

/** An expression as a block shows it: the text, cut to `max` characters, and each token's part. */
export interface ShownExpression {
  readonly text: string;
  readonly tokens: readonly ShownToken[];
}

/**
 * The text of `tokens` as the block shows it (`tokensDisplay`'s spacing and names, invisible
 * characters as placeholders), cut with `…` after `max` characters, with each shown token's range.
 */
export function shownExpression(
  tokens: readonly TokenJson[],
  max = MAX_SHOWN_CHARS,
  symbol: (id: string) => SymbolInfo | null = symbolOf,
): ShownExpression {
  let text = '';
  const parts: ShownToken[] = [];
  tokens.forEach((token, index) => {
    if (index > 0 && spaceAt(tokens, index)) {
      text += ' ';
    }
    const shown = tokenDisplay(token);
    parts.push({
      start: text.length,
      end: text.length + shown.length,
      index,
      kind: tokenKind(token, symbol),
    });
    text += shown;
  });
  const cut = truncateForDisplay(text, max);
  if (cut === text) {
    return { text, tokens: parts };
  }
  const kept = cut.length - 1;
  return {
    text: cut,
    tokens: parts
      .filter((part) => part.start < kept)
      .map((part) => ({ ...part, end: Math.min(part.end, kept) })),
  };
}

/** Whether token `index` lies in one of `ranges`. */
export function inRanges(
  index: number,
  ranges: readonly { readonly start: number; readonly end: number }[],
): boolean {
  return ranges.some((range) => index >= range.start && index < range.end);
}

/** Options of an expression field. */
export interface ExprFieldConfig {
  /** Makes the field's editor (the expression editor, ../shadows/edit.ts). */
  readonly editor?: InlineEditorFactory;
  /** The token ranges to underline as errors now (the shadow's problems). */
  readonly problems?: () => readonly SlotProblem[];
}

const SVG_NS = 'http://www.w3.org/2000/svg';

/** The editable text of a several-token expression shadow. */
export class B2cExprField extends B2cTextInputBase {
  /** The shadow's state is saved with the shadow (its extra state), not with this field. */
  override SERIALIZABLE = false;
  private readonly problems: () => readonly SlotProblem[];

  constructor(config: ExprFieldConfig = {}) {
    super('', 'Expression', config.editor === undefined ? {} : { inlineEditor: config.editor });
    this.problems = config.problems ?? (() => []);
    this.setSpellcheck(false);
    // The text is cut by shownExpression, with the same limit.
    this.maxDisplayLength = MAX_SHOWN_CHARS + 1;
  }

  protected acceptsEntry(): boolean {
    return true;
  }

  /** The field's own value is always empty: the shadow holds the tokens. */
  protected override doClassValidation_(newValue?: unknown): string | null {
    return typeof newValue === 'string' ? '' : null;
  }

  /** The tokens of the shadow, or none before the field is on one. */
  private tokens(): readonly TokenJson[] {
    const block: (Blockly.Block & Partial<ExprFieldSource>) | null = this.getSourceBlock();
    return block?.b2cExpr?.tokens ?? [];
  }

  /** While editing, what is typed; otherwise the shadow's expression as shown. */
  protected override getText_(): string | null {
    if (this.isBeingEdited_ && this.htmlInput_) {
      return this.htmlInput_.value;
    }
    return shownExpression(this.tokens()).text;
  }

  /** Draws the text, then splits it into one coloured `tspan` per token (not while editing). */
  protected override render_(): void {
    const element = this.textElement_;
    const node = this.textContent_;
    if (element !== null && node !== null && node.parentNode !== element) {
      element.replaceChildren(node);
    }
    super.render_();
    if (element === null || node === null || this.isBeingEdited_) {
      return;
    }
    this.colourText(element, node.nodeValue ?? '');
  }

  /** Replaces the drawn text with the same text in `tspan`s with each token's classes. */
  private colourText(element: SVGTextElement, drawn: string): void {
    const shown = shownExpression(this.tokens());
    if (shown.text.length !== drawn.length) {
      return;
    }
    const block: (Blockly.Block & Partial<ExprFieldSource>) | null = this.getSourceBlock();
    const highlight = block?.b2cHighlight ?? null;
    const errors = this.problems();
    const document = element.ownerDocument;
    // SVG 1.1 does not inherit `dominant-baseline`, and WebKit follows it: without their own, the
    // spans sit on the alphabetic baseline, above the middle the field centres its text on.
    const baseline = element.getAttribute('dominant-baseline');
    const children: Node[] = [];
    let at = 0;
    for (const part of shown.tokens) {
      if (part.start > at) {
        children.push(document.createTextNode(drawn.slice(at, part.start)));
      }
      const span = document.createElementNS(SVG_NS, 'tspan');
      span.setAttribute('class', this.partClasses(part, highlight, errors));
      if (baseline !== null) {
        span.setAttribute('dominant-baseline', baseline);
      }
      span.append(document.createTextNode(drawn.slice(part.start, part.end)));
      children.push(span);
      at = part.end;
    }
    if (at < drawn.length) {
      children.push(document.createTextNode(drawn.slice(at)));
    }
    element.replaceChildren(...children);
  }

  private partClasses(
    part: ShownToken,
    highlight: { readonly start: number; readonly end: number } | null,
    errors: readonly SlotProblem[],
  ): string {
    const classes = [tokenKindClass(part.kind)];
    if (highlight !== null && inRanges(part.index, [highlight])) {
      classes.push(TOKEN_MARK_CLASS);
    }
    if (inRanges(part.index, errors)) {
      classes.push(TOKEN_ERROR_CLASS);
    }
    return classes.join(' ');
  }

  /** Builds the field from a definition: `{type: 'b2c_expr'}` (the shadows make it directly). */
  static override fromJson(): B2cExprField {
    return new this();
  }
}
