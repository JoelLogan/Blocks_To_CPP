/**
 * Marks on the part of a block a diagnostic points at (docs/spec/04-user-interface.md §4.4): a
 * field is outlined and underlined, the block in an input (often an expression shadow) is
 * outlined, and a token range is underlined in the expression shadow that shows it: every range a
 * diagnostic of the block names, with its message in the slot's tooltip
 * (docs/plans/m3-contracts/expr-slots.md §2.2). The marks are kept per block and changed by
 * difference, so an unchanged diagnostic touches nothing.
 */
import * as Blockly from 'blockly/core';

import type { SlotProblem } from '../fields/expr';
import { setSlotProblems, setTokenHighlight } from '../shadows/state';
import { isExprShadowType } from '../shadows/types';
import { DIAGNOSTIC_CSS_CLASS } from './css';
import { type BlockDiagnosticItem, SEVERITY_ORDER, type Severity, usableItems } from './summary';

/** One applied mark: what it is on, and how to take it off again. */
interface AppliedMark {
  /** The field or block the mark is on; a new object under the same key is a new mark. */
  readonly target: object;
  readonly remove: () => void;
}

/** A mark wanted on a block: its key, what it goes on, and how to put it there. */
interface WantedMark {
  readonly target: object;
  readonly apply: () => () => void;
}

const marksByBlock = new WeakMap<Blockly.Block, Map<string, AppliedMark>>();

/** Whether a block has been disposed of (its marks need no undoing). */
function isGone(block: Blockly.Block): boolean {
  return block.isDeadOrDying();
}

function markField(field: Blockly.Field, severity: Severity): (() => void) | null {
  const root = field.getSvgRoot();
  if (root === null) {
    return null;
  }
  const className = DIAGNOSTIC_CSS_CLASS.field[severity];
  Blockly.utils.dom.addClass(root, className);
  return () => {
    Blockly.utils.dom.removeClass(root, className);
  };
}

function markBlock(block: Blockly.Block, severity: Severity): (() => void) | null {
  if (!(block instanceof Blockly.BlockSvg)) {
    return null;
  }
  const className = DIAGNOSTIC_CSS_CLASS.input[severity];
  block.addClass(className);
  return () => {
    if (!isGone(block)) {
      block.removeClass(className);
    }
  };
}

/**
 * Underlines the token ranges of `problems` in an expression shadow (the first, most serious one
 * also marked as the highlighted range), lists their messages in its tooltip, and outlines it.
 */
function markTokens(
  shadow: Blockly.Block,
  problems: readonly SlotProblem[],
  severity: Severity,
): () => void {
  const first = problems[0];
  setTokenHighlight(shadow, first === undefined ? null : { start: first.start, end: first.end });
  setSlotProblems(shadow, problems);
  const unmark = markBlock(shadow, severity);
  return () => {
    if (!isGone(shadow)) {
      setTokenHighlight(shadow, null);
      setSlotProblems(shadow, []);
    }
    unmark?.();
  };
}

/** A slot's problems as a key: a changed list is a new mark. */
function problemsKey(problems: readonly SlotProblem[]): string {
  return JSON.stringify(problems.map((p) => [p.start, p.end, p.severity, p.code, p.message]));
}

/** The block connected to a value or statement input, or null. */
function blockIn(block: Blockly.Block, inputName: string): Blockly.Block | null {
  return block.getInput(inputName)?.connection?.targetBlock() ?? null;
}

/** A mark someone asked for, not yet made: its severity and how to make it. */
interface MarkRequest {
  readonly severity: Severity;
  readonly make: (severity: Severity) => WantedMark | null;
}

/**
 * Records a mark under `key`. When two items point at the same part, the first of the most
 * serious ones decides what is marked (for a token slot: which range), at that severity.
 */
function want(
  wanted: Map<string, MarkRequest>,
  key: string,
  severity: Severity,
  make: (severity: Severity) => WantedMark | null,
): void {
  const known = wanted.get(key);
  if (known === undefined) {
    wanted.set(key, { severity, make });
  } else if (SEVERITY_ORDER[severity] > SEVERITY_ORDER[known.severity]) {
    wanted.set(key, { severity, make });
  }
}

/**
 * The marks `items` want on `block`, by key. Items about blocks inside this one (`nested`) mark
 * nothing; a part the block does not have (a field or input that is not there) is skipped.
 */
function wantedMarks(
  block: Blockly.Block,
  items: readonly BlockDiagnosticItem[],
): Map<string, WantedMark> {
  const wanted = new Map<string, MarkRequest>();
  // Every token range per slot, most serious first, then in the diagnostics' order.
  const slotProblems = new Map<string, { shadow: Blockly.Block; problems: SlotProblem[] }>();
  for (const item of usableItems(items)) {
    const part = item.primary?.part;
    if (item.nested === true || part?.kind !== 'tokens') {
      continue;
    }
    const target = blockIn(block, part.input);
    if (target !== null && isExprShadowType(target.type)) {
      const entry = slotProblems.get(part.input) ?? { shadow: target, problems: [] };
      entry.problems.push({
        start: part.start,
        end: part.end,
        code: item.code,
        message: item.message,
        severity: item.severity,
      });
      slotProblems.set(part.input, entry);
    }
  }
  for (const item of items) {
    const part = item.primary?.part;
    if (item.nested === true || part === undefined || typeof part !== 'object') {
      continue;
    }
    switch (part.kind) {
      case 'field': {
        const field = block.getField(part.name);
        if (field !== null) {
          want(wanted, `field:${part.name}`, item.severity, (severity) => ({
            target: field,
            apply: () => markField(field, severity) ?? noop,
          }));
        }
        break;
      }
      case 'input': {
        const target = blockIn(block, part.name);
        if (target !== null) {
          want(wanted, `input:${part.name}`, item.severity, (severity) => ({
            target,
            apply: () => markBlock(target, severity) ?? noop,
          }));
        }
        break;
      }
      case 'tokens': {
        const target = blockIn(block, part.input);
        if (target === null) {
          break;
        }
        const slot = slotProblems.get(part.input);
        if (slot !== undefined) {
          // One mark per slot, at the most serious severity, with every range of the slot.
          const problems = slot.problems;
          want(
            wanted,
            `tokens:${part.input}:${problemsKey(problems)}`,
            item.severity,
            (severity) => ({
              target,
              apply: () => markTokens(target, problems, severity),
            }),
          );
        } else {
          // A block in the slot instead of tokens: mark the slot as a whole.
          want(wanted, `input:${part.input}`, item.severity, (severity) => ({
            target,
            apply: () => markBlock(target, severity) ?? noop,
          }));
        }
        break;
      }
      case 'whole':
        break;
    }
  }
  const result = new Map<string, WantedMark>();
  for (const [key, { severity, make }] of wanted) {
    const mark = make(severity);
    if (mark !== null) {
      // The severity is part of the key: a changed severity is a new mark.
      result.set(`${key}:${severity}`, mark);
    }
  }
  return result;
}

function noop(): void {
  // Nothing was marked, so there is nothing to remove.
}

/**
 * Puts the part marks of `items` on `block` and takes off the ones no longer wanted. With no
 * items, every mark goes. Safe on blocks without SVG (a headless workspace marks token ranges
 * only).
 */
export function syncPartMarks(block: Blockly.Block, items: readonly BlockDiagnosticItem[]): void {
  const applied = marksByBlock.get(block) ?? new Map<string, AppliedMark>();
  const wanted = isGone(block) ? new Map<string, WantedMark>() : wantedMarks(block, items);
  for (const [key, mark] of applied) {
    if (wanted.get(key)?.target !== mark.target) {
      mark.remove();
      applied.delete(key);
    }
  }
  for (const [key, mark] of wanted) {
    if (!applied.has(key)) {
      applied.set(key, { target: mark.target, remove: mark.apply() });
    }
  }
  if (applied.size === 0) {
    marksByBlock.delete(block);
  } else {
    marksByBlock.set(block, applied);
  }
}

/** The keys of the marks on a block (`field:NAME:severity`, …), for tests and diagnostics. */
export function partMarkKeys(block: Blockly.Block): string[] {
  return [...(marksByBlock.get(block)?.keys() ?? [])].sort();
}
