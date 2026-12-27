/**
 * The expression slots' quick fixes (docs/spec/04-user-interface.md §4.4, docs/plans/m3-contracts/
 * expr-slots.md §2.2, decision EXP-13; 06 §6.14.11): a name typed in a slot that nothing in scope
 * declares (`B2C-E0441` at one `text` token) and that is within two edits of exactly one symbol in
 * scope offers *Use “score”*, which puts that symbol's reference in its place as one undo step;
 * none is offered when two names are as close. A name that several entities share there
 * (`B2C-E0216`) offers one fix per candidate, *Use “::max”*, *Use “std::max”*, each putting
 * that candidate's reference (or library name) in its place, which the slot then shows in that
 * spelling.
 */
import {
  AMBIGUOUS_NAME_CODE,
  nameCandidates,
  readExprShadow,
  setSlotTokens,
  slotLexScope,
  type LexScope,
  type SymbolInfo,
  type TokenJson,
} from '@blocks2cpp/blockly-ext';
import type { Diagnostic } from '@blocks2cpp/ipc-types';
import * as Blockly from 'blockly/core';

/** The code of a `text` token (or a draft) in a slot. */
export const SLOT_DRAFT_CODE = 'B2C-E0441';

/** The most edits between the typed name and the symbol's (decision EXP-13). */
export const MAX_NAME_EDITS = 2;

/** A name as a slot's lexer reads one (08 §8.4.1), unqualified. */
const NAME = /^[A-Za-z][A-Za-z0-9_]{0,63}$/;

/** The kinds of symbol a plain name in an expression can mean. */
const VALUE_KINDS: ReadonlySet<string> = new Set([
  'variable',
  'parameter',
  'loopVariable',
  'global',
  'function',
  'enumerator',
]);

/**
 * The edit distance (insertions, deletions, substitutions and swaps of neighbours) between `a` and
 * `b`, or `limit + 1` once it is sure to be more than `limit`.
 */
export function editDistance(a: string, b: string, limit = MAX_NAME_EDITS): number {
  if (Math.abs(a.length - b.length) > limit) {
    return limit + 1;
  }
  let before: number[] = [];
  let previous = Array.from({ length: b.length + 1 }, (_, index) => index);
  for (let i = 1; i <= a.length; i++) {
    const row = [i];
    let best = i;
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      let value = Math.min(
        (previous[j] ?? 0) + 1,
        (row[j - 1] ?? 0) + 1,
        (previous[j - 1] ?? 0) + cost,
      );
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) {
        value = Math.min(value, (before[j - 2] ?? 0) + 1);
      }
      row.push(value);
      best = Math.min(best, value);
    }
    if (best > limit) {
      return limit + 1;
    }
    before = previous;
    previous = row;
  }
  return Math.min(previous[b.length] ?? limit + 1, limit + 1);
}

/**
 * The one symbol of `symbols` whose name is nearest to `typed`, within {@link MAX_NAME_EDITS}, or
 * null when none is that near or two names are as near. A symbol named exactly `typed` is not
 * offered (the name is found, so something else is wrong).
 */
export function nearestName(typed: string, symbols: readonly SymbolInfo[]): SymbolInfo | null {
  let best: SymbolInfo | null = null;
  let bestDistance = MAX_NAME_EDITS + 1;
  let tie = false;
  const seen = new Set<string>();
  for (const symbol of symbols) {
    if (!VALUE_KINDS.has(symbol.kind) || seen.has(symbol.id)) {
      continue;
    }
    seen.add(symbol.id);
    const distance = editDistance(typed, symbol.name);
    if (distance === 0 || distance > MAX_NAME_EDITS) {
      continue;
    }
    if (distance < bestDistance) {
      best = symbol;
      bestDistance = distance;
      tie = false;
    } else if (distance === bestDistance && symbol.name !== best?.name) {
      tie = true;
    }
  }
  return tie ? null : best;
}

/** What the fix needs from the editor. */
export interface SlotFixContext {
  /** The canvas of the module shown. */
  readonly workspace: Blockly.WorkspaceSvg;
  /** The ID of the module shown. */
  readonly moduleId: string;
  /** The symbols visible at input `input` of block `blockId`. */
  readonly symbolsAt: (blockId: string, input: string) => readonly SymbolInfo[];
  /**
   * The scope the slot's lexer resolves names in at input `input` of `block` (by default the slot
   * services' answer, as when typing there).
   */
  readonly scopeAt?: (block: Blockly.Block, input: string) => LexScope;
}

/** A slot fix: its stable ID, its title, and the change. */
export interface SlotQuickFix {
  readonly id: string;
  readonly title: string;
  apply(): boolean;
}

/** The slot's block, input and token the diagnostic names, while it still holds that name. */
function target(
  diagnostic: Diagnostic,
  context: SlotFixContext,
  code: string = SLOT_DRAFT_CODE,
): {
  block: Blockly.BlockSvg;
  input: string;
  index: number;
  tokens: TokenJson[];
  name: string;
} | null {
  const part = diagnostic.primary.part;
  const id = diagnostic.primary.block;
  const module = diagnostic.primary.module;
  if (
    diagnostic.code !== code ||
    typeof part !== 'object' ||
    part.kind !== 'tokens' ||
    part.end !== part.start + 1 ||
    id === undefined ||
    (module !== undefined && module !== context.moduleId)
  ) {
    return null;
  }
  const block = context.workspace.getBlockById(id);
  if (!(block instanceof Blockly.BlockSvg) || block.isDeadOrDying()) {
    return null;
  }
  const shadow = block.getInputTargetBlock(part.input);
  const value = shadow === null ? null : readExprShadow(shadow);
  const token = value?.tokens[part.start];
  if (value === null || token === undefined || !('text' in token) || !NAME.test(token.text)) {
    return null;
  }
  return { block, input: part.input, index: part.start, tokens: value.tokens, name: token.text };
}

/** *Use “score”* for a misspelt name in a slot, or null when the diagnostic has none. */
export function useNameFix(diagnostic: Diagnostic, context: SlotFixContext): SlotQuickFix | null {
  const found = target(diagnostic, context);
  if (found === null) {
    return null;
  }
  const symbol = nearestName(found.name, context.symbolsAt(found.block.id, found.input));
  if (symbol === null) {
    return null;
  }
  return {
    id: `${diagnostic.code}:${found.block.id}:${found.input}:${String(found.index)}`,
    title: `Use “${symbol.name}”`,
    apply: () => replaceName(diagnostic, context, SLOT_DRAFT_CODE, found, { ref: symbol.id }),
  };
}

/**
 * Puts `token` in place of the name the diagnostic names, while the slot still holds it there, as
 * one undo step; whether it did.
 */
function replaceName(
  diagnostic: Diagnostic,
  context: SlotFixContext,
  code: string,
  found: { readonly name: string; readonly index: number },
  replacement: TokenJson,
): boolean {
  const now = target(diagnostic, context, code);
  if (now?.name !== found.name || now.index !== found.index) {
    return false;
  }
  const tokens = now.tokens.map((token, index) => (index === now.index ? replacement : token));
  const outer = Blockly.Events.getGroup();
  if (outer === '') {
    Blockly.Events.setGroup(true);
  }
  try {
    return setSlotTokens(now.block, now.input, tokens) !== null;
  } catch (error: unknown) {
    console.error('The quick fix could not be applied', error);
    return false;
  } finally {
    if (outer === '') {
      Blockly.Events.setGroup(false);
    }
  }
}

/**
 * *Use “::max”*, *Use “std::max”*: one fix per entity a name typed in a slot may mean
 * (`B2C-E0216`), in the message's order; none when the slot no longer holds the name or it is no
 * longer ambiguous there.
 */
export function ambiguousNameFixes(
  diagnostic: Diagnostic,
  context: SlotFixContext,
): SlotQuickFix[] {
  const found = target(diagnostic, context, AMBIGUOUS_NAME_CODE);
  if (found === null) {
    return [];
  }
  const scope = (context.scopeAt ?? slotLexScope)(found.block, found.input);
  const candidates = nameCandidates(found.name, scope);
  if (candidates.length < 2) {
    return [];
  }
  return candidates.map((candidate) => ({
    id: `${diagnostic.code}:${found.block.id}:${found.input}:${String(found.index)}:${candidate.spelling}`,
    title: `Use “${candidate.spelling}”`,
    apply: () => replaceName(diagnostic, context, AMBIGUOUS_NAME_CODE, found, candidate.token),
  }));
}
