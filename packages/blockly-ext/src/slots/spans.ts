/**
 * Stored tokens back to slot text (docs/plans/m3-contracts/expr-slots.md §2.1, §2.2): the text the
 * slot editor opens with and the character range of each token in it, so that a diagnostic's token
 * range (`Part::Tokens`) can be underlined and the tokens coloured. The text is spaced as
 * `tokensDisplay` spaces a slot (spacing is never stored, decision EXP-12), and {@link lexSlot}
 * gives the same tokens back for it in the same scope: literals are written with their escapes,
 * references by the name that finds them (`Color::red` for an enumerator).
 */
import type { TokenJson } from '../generated/catalog';
import type { SymbolInfo } from '../services';
import { spaceAt, tokenParts } from '../shadows/tokens';
import { missingSymbolLabel } from '../fields/symbol-ref';
import type { LexScope } from './lex';

/** Slot text with the character range of each token in it. */
export interface SlotText {
  readonly text: string;
  /** Per token, its range in `text` (`[start, end)`, UTF-16 code units). */
  readonly spans: readonly (readonly [number, number])[];
}

/** A literal's value as C++ writes it between its quotes. */
function escaped(value: string, quote: string): string {
  let out = '';
  for (const c of value) {
    out +=
      c === '\\'
        ? '\\\\'
        : c === quote
          ? `\\${quote}`
          : c === '\n'
            ? '\\n'
            : c === '\t'
              ? '\\t'
              : c;
  }
  return out;
}

/** How a reference reads: the name that finds its symbol in `scope`. */
function refText(
  id: string,
  byId: ReadonlyMap<string, SymbolInfo>,
  fallback: (id: string) => string | null,
): string {
  const symbol = byId.get(id);
  if (symbol === undefined) {
    return fallback(id) ?? missingSymbolLabel(id);
  }
  if (symbol.kind === 'enumerator' && symbol.owner !== undefined) {
    const owner = byId.get(symbol.owner);
    if (owner !== undefined) {
      return `${owner.name}::${symbol.name}`;
    }
  }
  return symbol.name;
}

/**
 * The text of a token list and each token's range in it.
 *
 * `nameOf` names a reference whose symbol is not in `scope.symbols` (by default none is named, and
 * it reads `missing (sym_…)`); such a reference does not lex back to itself.
 */
export function slotText(
  tokens: readonly TokenJson[],
  scope: LexScope,
  nameOf: (id: string) => string | null = () => null,
): SlotText {
  const byId = new Map<string, SymbolInfo>();
  for (const symbol of scope.symbols) {
    if (!byId.has(symbol.id)) {
      byId.set(symbol.id, symbol);
    }
  }
  let text = '';
  const spans: [number, number][] = [];
  tokens.forEach((token, index) => {
    if (index > 0 && spaceAt(tokens, index)) {
      text += ' ';
    }
    const { kind, text: value } = tokenParts(token);
    const shown =
      kind === 'str'
        ? `"${escaped(value, '"')}"`
        : kind === 'chr'
          ? `'${escaped(value, "'")}'`
          : kind === 'ref'
            ? refText(value, byId, nameOf)
            : value;
    spans.push([text.length, text.length + shown.length]);
    text += shown;
  });
  return { text, spans };
}

/**
 * The character range in a slot's text that covers tokens `start` to `end` (exclusive), from
 * their spans: what a diagnostic's token range underlines. `null` for an empty or invalid range.
 */
export function tokenRangeSpan(
  spans: readonly (readonly [number, number])[],
  start: number,
  end: number,
): readonly [number, number] | null {
  const first = spans[start];
  const last = spans[end - 1];
  if (end <= start || first === undefined || last === undefined) {
    return null;
  }
  return [first[0], last[1]];
}
