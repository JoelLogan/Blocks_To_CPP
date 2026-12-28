/**
 * How an expression shadow shows its state: the several-token shadow's text (its `B2cExprField`)
 * and draft mark, and every shadow's tooltip with the messages of its problems
 * (docs/plans/m3-contracts/expr-slots.md §2.2).
 *
 * Display state is never saved: it changes without Blockly events, so relabelling (after a rename,
 * or when a project opens) is never an undo step and reports no change.
 */
import * as Blockly from 'blockly/core';

import { EXPR_TEXT_FIELD, type SlotProblem } from '../fields/expr';
import { truncateForDisplay } from '../text';
import { deferDrawing } from './live';
import { tokensDisplay } from './tokens';
import { EXPR_SHADOW_TYPE, type ExprShadowExtra, type TokenRange } from './types';

/** A shadow block with its expression state. */
export interface ExprShadowBlock extends Blockly.Block {
  b2cExpr: ExprShadowExtra;
  /** The token range a Problems row points at, or null. */
  b2cHighlight: TokenRange | null;
  /** The problems the analysis reports at the slot's tokens. */
  b2cProblems: readonly SlotProblem[];
  /**
   * The core's `slot_parse` problem with the tokens an edit committed, shown until the analysis
   * answers for them (its problems are set), so a syntax error is underlined at once.
   */
  b2cParseProblem: SlotProblem | null;
}

/**
 * The longest expression text in a shadow's tooltip, in characters. The text comes from the
 * project file (up to 512 tokens of up to 64 KiB each), and Blockly wraps a tooltip before
 * showing it in time that grows much faster than its length, so an uncapped one could freeze the
 * window on hover.
 */
export const MAX_TOOLTIP_CHARS = 400;

/** The name of the draft mark of the several-token shadow. */
export const DRAFT_FIELD = 'DRAFT';

/** Whether a range selects tokens of a list of `length` tokens. */
export function isTokenRange(range: TokenRange, length: number): boolean {
  return (
    Number.isInteger(range.start) &&
    Number.isInteger(range.end) &&
    range.start >= 0 &&
    range.start < range.end &&
    range.end <= length
  );
}

/** The problems a shadow shows now: `slot_parse`'s until the analysis answers, then the analysis's. */
export function shownProblems(block: ExprShadowBlock): readonly SlotProblem[] {
  return block.b2cParseProblem === null ? block.b2cProblems : [block.b2cParseProblem];
}

/**
 * A shadow's tooltip: the messages of its problems, the first one first, then its expression and
 * whether it is a draft, capped at {@link MAX_TOOLTIP_CHARS}. A one-token shadow without problems
 * has none (its value is in sight).
 */
export function slotTooltip(block: ExprShadowBlock): string {
  const { tokens, draft } = block.b2cExpr;
  const problems = shownProblems(block);
  const several = block.type === EXPR_SHADOW_TYPE.tokens;
  if (!several && problems.length === 0) {
    return '';
  }
  const text = truncateForDisplay(tokensDisplay(tokens), MAX_TOOLTIP_CHARS);
  const expression = draft
    ? `${text}\nAn unfinished expression, kept as it is.`
    : text.length > 0
      ? text
      : 'An empty expression.';
  if (problems.length === 0) {
    return expression;
  }
  return truncateForDisplay(
    `${problems.map((problem) => problem.message).join('\n')}\n${expression}`,
    MAX_TOOLTIP_CHARS,
  );
}

/**
 * Shows a shadow's state again: the several-token shadow's text (with its colours and underlines)
 * and draft mark, and every shadow's tooltip. The tooltip changes at once; while the slot's editor
 * is open the text and mark are drawn when typing pauses or the editor closes.
 */
export function renderTokens(block: ExprShadowBlock): void {
  block.setTooltip(slotTooltip(block));
  // While the slot's editor is open, the editor shows the text: the block is drawn when typing
  // pauses or the editor closes (./live.ts).
  const later = (): void => {
    drawTokens(block);
  };
  if (deferDrawing(block, 'tokens', later)) {
    return;
  }
  drawTokens(block);
}

/** Draws a shadow's text and draft mark again (see {@link renderTokens}). */
function drawTokens(block: ExprShadowBlock): void {
  if (block.isDeadOrDying()) {
    return;
  }
  if (block.type === EXPR_SHADOW_TYPE.tokens) {
    block.getField(EXPR_TEXT_FIELD)?.forceRerender();
    block.getField(DRAFT_FIELD)?.setVisible(block.b2cExpr.draft);
  }
  if (block instanceof Blockly.BlockSvg) {
    // The text, and showing or hiding the draft mark, change the block's width.
    void block.queueRender();
  }
}
