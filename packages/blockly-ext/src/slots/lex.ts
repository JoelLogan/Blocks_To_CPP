/**
 * The expression-slot lexer (docs/plans/m3-contracts/expr-slots.md §2.1, decision EXP-1): typed
 * text to the token list a slot stores (03 §3.4), with names resolved to symbol IDs against the
 * symbols in scope.
 *
 * It runs in the editor, synchronously, on every keystroke, for the colouring; the core's parser
 * (`slot_parse`, and the analysis for the whole document) then checks every token, as it checks a
 * project file's. So the lexer is no trust boundary: it only has to make tokens a file may hold
 * (every token passes `isTokenJson`) and never resolve a name C++ would not find. Whatever it
 * cannot read becomes a `text` token, and the slot a draft.
 *
 * Pure: no Blockly, no services. The caller passes the scope.
 */
import type { TokenJson } from '../generated/catalog';
import type { SymbolInfo } from '../services';
import { MAX_EXPR_TOKENS } from '../shadows/tokens';
import { isBidiControl, placeholderFor } from '../text';
import { parseType, type StaticType } from '../types/static-type';
import { isLibraryMember, isLibraryName } from './library';

/** The longest slot text the lexer reads, in UTF-16 code units (§2.1). */
export const MAX_SLOT_CHARS = 2000;

/** The longest Quick Insert line the lexer reads, in UTF-16 code units (§2.7). */
export const MAX_LINE_CHARS = 200;

/** The longest part of a name (08 §8.4.1: `^[A-Za-z][A-Za-z0-9_]{0,63}$`). */
const MAX_NAME_PART = 64;

/** What is visible where the slot is. */
export interface LexScope {
  /** The symbols visible at the slot (`SymbolProvider.symbolsAt(block, input)`). */
  readonly symbols: readonly SymbolInfo[];
  /** Whether unqualified standard names are visible (Textbook style, or `use namespace std` here). */
  readonly stdVisible: boolean;
  /**
   * The namespace symbol ID a definition (a function, global, struct or enum) is declared in, or
   * `null` at global scope. `SymbolInfo` does not say it, so without this function a name
   * qualified by a user namespace (`geo::area`, `::count`) finds nothing and is a `text` token;
   * plain names, enumerators (`Color::red`) and library names are found either way.
   */
  readonly namespaceOf?: (id: string) => string | null;
  /**
   * The namespace symbol ID the slot is in (the innermost one), or `null` (or absent) at global
   * scope: where C++'s lookup of a plain name starts (06 §6.14.2).
   */
  readonly namespaceAt?: string | null;
  /**
   * The user namespaces (symbol IDs) that a *use namespace* block nominates where the slot is: their
   * members are found with the global namespace's.
   */
  readonly nominated?: readonly string[];
  /**
   * The names of a namespace's path, outermost first (`['geo', 'inner']`), by any symbol ID of one
   * of its *namespace* blocks, or null when it is not known. Without it (or for an ID it does not
   * know) the path is read from the namespace symbols in `symbols`, which list each top-level
   * namespace by one block only.
   */
  readonly namespaceNames?: (id: string) => readonly string[] | null;
}

/** An entity a plain name typed in a slot may mean (06 §6.14.11). */
export interface NameCandidate {
  /** The qualified spelling that picks it: `::max`, `geo::max`, `std::max`. */
  readonly spelling: string;
  /** The token that stands for it: a `ref`, or a library `kw`. */
  readonly token: TokenJson;
}

/** A plain name that several entities share where it is typed (`B2C-E0216`). */
export interface Ambiguity {
  /** The index of its `text` token. */
  readonly index: number;
  readonly name: string;
  /** What it may mean, user definitions by their spelling, then the library name. */
  readonly candidates: readonly NameCandidate[];
}

/** The lexer's answer. */
export interface Lexed {
  readonly tokens: TokenJson[];
  /** Per token, its character range in the text (for colouring and squiggles). */
  readonly spans: readonly (readonly [number, number])[];
  /** True when a token is `text` (unknown name, unterminated literal, stray character). */
  readonly draft: boolean;
  /** The plain names stored as `text` because several entities share them (absent: none). */
  readonly ambiguous?: readonly Ambiguity[];
}

/**
 * Where the text is typed: `slot`, an expression slot (at most {@link MAX_SLOT_CHARS}), or `line`,
 * a Quick Insert line (at most {@link MAX_LINE_CHARS}). Both make the same tokens: the statement
 * operators (`=`, `+=`, `++`, `;`, `{`, …) are `op` tokens in a slot too, so that the parser
 * explains them.
 */
export type LexMode = 'slot' | 'line';

/**
 * C++ keywords (up to C++26), alternative tokens and contextual keywords: the same list as
 * `KEYWORDS` in crates/b2c-ir/src/text.rs (lex.test.ts compares them). `and`, `or` and `not` are
 * `op` tokens (the parser reads them as operators); every other one is a `kw` token, which the
 * parser accepts (`true`, `false`, `static_cast`, a cast's type) or explains.
 */
export const CPP_KEYWORDS: ReadonlySet<string> = new Set([
  'alignas',
  'alignof',
  'and',
  'and_eq',
  'asm',
  'auto',
  'bitand',
  'bitor',
  'bool',
  'break',
  'case',
  'catch',
  'char',
  'char16_t',
  'char32_t',
  'char8_t',
  'class',
  'co_await',
  'co_return',
  'co_yield',
  'compl',
  'concept',
  'const',
  'const_cast',
  'consteval',
  'constexpr',
  'constinit',
  'continue',
  'contract_assert',
  'decltype',
  'default',
  'delete',
  'do',
  'double',
  'dynamic_cast',
  'else',
  'enum',
  'explicit',
  'export',
  'extern',
  'false',
  'final',
  'float',
  'for',
  'friend',
  'goto',
  'if',
  'import',
  'inline',
  'int',
  'long',
  'module',
  'mutable',
  'namespace',
  'new',
  'noexcept',
  'not',
  'not_eq',
  'nullptr',
  'operator',
  'or',
  'or_eq',
  'override',
  'private',
  'protected',
  'public',
  'register',
  'reinterpret_cast',
  'requires',
  'return',
  'short',
  'signed',
  'sizeof',
  'static',
  'static_assert',
  'static_cast',
  'struct',
  'switch',
  'template',
  'this',
  'thread_local',
  'throw',
  'true',
  'try',
  'typedef',
  'typeid',
  'typename',
  'union',
  'unsigned',
  'using',
  'virtual',
  'void',
  'volatile',
  'wchar_t',
  'while',
  'xor',
  'xor_eq',
]);

/** The keywords the parser reads as operators. */
const WORD_OPERATORS: ReadonlySet<string> = new Set(['and', 'or', 'not']);

/**
 * The operators and punctuation, longest first: 03 §3.4's, `<=>`, and the statement operators of a
 * Quick Insert line. The lexer never makes an `op` outside this list.
 */
export const OPERATORS: readonly string[] = [
  '<=>',
  '<<=',
  '>>=',
  '==',
  '!=',
  '<=',
  '>=',
  '&&',
  '||',
  '<<',
  '>>',
  '->',
  '::',
  '++',
  '--',
  '+=',
  '-=',
  '*=',
  '/=',
  '%=',
  '&=',
  '|=',
  '^=',
  '+',
  '-',
  '*',
  '/',
  '%',
  '<',
  '>',
  '!',
  '~',
  '&',
  '|',
  '^',
  '?',
  ':',
  '(',
  ')',
  '[',
  ']',
  '{',
  '}',
  ',',
  '.',
  '=',
  ';',
];

/** The kinds of local a plain name finds before any definition. */
const LOCAL_KINDS: ReadonlySet<SymbolInfo['kind']> = new Set([
  'variable',
  'parameter',
  'loopVariable',
]);
/** The kinds a namespace can qualify. */
const DEFINITION_KINDS: ReadonlySet<SymbolInfo['kind']> = new Set([
  'function',
  'global',
  'struct',
  'enum',
]);

/** The literal prefixes C++ allows before `"` or `'` (`u8"…"`, `R"(…)"`, `L'x'`). */
const LITERAL_PREFIXES: ReadonlySet<string> = new Set([
  'u8',
  'u',
  'U',
  'L',
  'R',
  'u8R',
  'uR',
  'UR',
  'LR',
]);

const isDigit = (unit: number): boolean => unit >= 0x30 && unit <= 0x39;
const isLetter = (unit: number): boolean =>
  (unit >= 0x41 && unit <= 0x5a) || (unit >= 0x61 && unit <= 0x7a);
const isWordUnit = (unit: number): boolean => isLetter(unit) || isDigit(unit) || unit === 0x5f;
/** C++'s whitespace: space, tab, line feed, vertical tab, form feed, carriage return. */
const isSpace = (unit: number): boolean => unit === 0x20 || (unit >= 0x09 && unit <= 0x0d);
/** A unit that continues a run of unreadable text: a name's or anything outside ASCII. */
const isStrayRun = (unit: number): boolean => isWordUnit(unit) || unit >= 0x80;

/** A name part as 08 §8.4.1 allows it. */
const NAME_PART = new RegExp(`^[A-Za-z][A-Za-z0-9_]{0,${String(MAX_NAME_PART - 1)}}$`, 'u');

/** Whether a name part follows 08 §8.4.1. */
function isNamePart(part: string): boolean {
  return NAME_PART.test(part);
}

/**
 * `text` with every character a project file refuses replaced by its placeholder (`⟨U+202E⟩`): NUL,
 * the C0 controls but tab and newline, the bidi controls and lone surrogates, so a `text` token is
 * always one a file may hold.
 */
function cleanText(text: string): string {
  let out = '';
  for (let index = 0; index < text.length; index++) {
    const unit = text.charCodeAt(index);
    if (unit >= 0xd800 && unit <= 0xdbff) {
      const next = index + 1 < text.length ? text.charCodeAt(index + 1) : 0;
      if (next >= 0xdc00 && next <= 0xdfff) {
        out += text.slice(index, index + 2);
        index++;
        continue;
      }
    }
    const refused =
      (unit < 0x20 && unit !== 0x09 && unit !== 0x0a) ||
      isBidiControl(unit) ||
      (unit >= 0xd800 && unit <= 0xdfff);
    out += refused ? placeholderFor(unit) : text.charAt(index);
  }
  return out;
}

/** A token before its names are resolved. */
type Raw =
  | { readonly kind: 'num' | 'str' | 'chr' | 'op' | 'text'; readonly text: string }
  /** A name: its parts, with `''` first for a leading `::`. */
  | { readonly kind: 'name'; readonly parts: readonly string[] };

interface Scanned {
  readonly raw: Raw;
  readonly start: number;
  readonly end: number;
}

/** What a literal's body reads as: its value, or the end of a literal that is `text`. */
type LiteralBody = { readonly value: string; readonly end: number } | { readonly bad: number };

/** The escapes a literal may hold, by the character after the backslash, with what each stands for. */
const ESCAPES: ReadonlyMap<string, string> = new Map([
  ['n', '\n'],
  ['t', '\t'],
  ['\\', '\\'],
  ['"', '"'],
  ["'", "'"],
]);

/**
 * Reads a literal from the quote at `start` to its closing quote. The escapes `\n \t \\ \" \'`
 * give their characters; any other escape (`\0` and `\r` among them: a project file holds neither
 * NUL nor a carriage return), a raw line break, a refused character or the end of the text makes
 * the literal `text`, up to its closing quote (or the end).
 */
function literal(text: string, start: number, quote: string): LiteralBody {
  let value = '';
  let bad = false;
  let index = start + 1;
  while (index < text.length) {
    const c = text.charAt(index);
    const unit = text.charCodeAt(index);
    if (c === quote) {
      return bad ? { bad: index + 1 } : { value, end: index + 1 };
    }
    if (c === '\\') {
      const next = text.charAt(index + 1);
      const escaped = ESCAPES.get(next);
      if (escaped === undefined) {
        bad = true;
      } else {
        value += escaped;
      }
      index += next === '' ? 1 : 2;
      continue;
    }
    if (unit === 0x0a || unit === 0x0d) {
      // A raw line break ends the literal: the rest of the line is `text`.
      return { bad: index };
    }
    if (
      (unit < 0x20 && unit !== 0x09) ||
      isBidiControl(unit) ||
      (unit >= 0xdc00 && unit <= 0xdfff)
    ) {
      bad = true;
    } else if (unit >= 0xd800 && unit <= 0xdbff) {
      const next = text.charCodeAt(index + 1);
      if (next >= 0xdc00 && next <= 0xdfff) {
        value += text.slice(index, index + 2);
        index += 2;
        continue;
      }
      bad = true;
    } else {
      value += c;
    }
    index++;
  }
  return { bad: text.length };
}

/** The end of a C++ pp-number starting at `start`. */
function ppNumberEnd(text: string, start: number): number {
  let index = start + 1;
  while (index < text.length) {
    const unit = text.charCodeAt(index);
    const previous = text.charAt(index - 1);
    if (isWordUnit(unit) || unit === 0x2e) {
      index++;
    } else if ((unit === 0x2b || unit === 0x2d) && 'eEpP'.includes(previous)) {
      index++;
    } else if (unit === 0x27 && isWordUnit(text.charCodeAt(index + 1))) {
      index++;
    } else {
      break;
    }
  }
  return index;
}

/** The index of the first non-space unit at or after `index`. */
function skipSpaces(text: string, index: number): number {
  let at = index;
  while (at < text.length && isSpace(text.charCodeAt(at))) {
    at++;
  }
  return at;
}

/** The end of the word (letters, digits, `_`) starting at `start`. */
function wordEnd(text: string, start: number): number {
  let index = start;
  while (index < text.length && isWordUnit(text.charCodeAt(index))) {
    index++;
  }
  return index;
}

/** The end of a run of unreadable text starting at `start`: a name's units and non-ASCII. */
function strayEnd(text: string, start: number): number {
  let index = start + 1;
  while (index < text.length && isStrayRun(text.charCodeAt(index))) {
    index++;
  }
  return index;
}

/** Scans one token at `start` (not a space). */
function scan(text: string, start: number): Scanned {
  const c = text.charAt(start);
  const unit = text.charCodeAt(start);
  const rest = (end: number, kind: 'text' = 'text'): Scanned => ({
    raw: { kind, text: cleanText(text.slice(start, end)) },
    start,
    end,
  });

  // Comments are not tokens a slot can hold: the rest is `text`.
  if (text.startsWith('//', start) || text.startsWith('/*', start)) {
    return rest(text.length);
  }
  if (isDigit(unit) || (c === '.' && isDigit(text.charCodeAt(start + 1)))) {
    const end = ppNumberEnd(text, start);
    return { raw: { kind: 'num', text: text.slice(start, end) }, start, end };
  }
  if (c === '"' || c === "'") {
    return quoted(text, start, start);
  }
  if (isLetter(unit) || c === '_') {
    return name(text, start);
  }
  if (text.startsWith('::', start)) {
    const after = skipSpaces(text, start + 2);
    if (isLetter(text.charCodeAt(after)) || text.charAt(after) === '_') {
      return name(text, start);
    }
  }
  for (const op of OPERATORS) {
    if (text.startsWith(op, start)) {
      return { raw: { kind: 'op', text: op }, start, end: start + op.length };
    }
  }
  // A stray character (`#`, `@`, `$`, `\`, a non-ASCII letter or symbol): it and the name or
  // non-ASCII run that follows.
  return rest(unit >= 0x80 ? strayEnd(text, start) : start + 1);
}

/** A literal whose quote is at `quote` (after a prefix starting at `start`, if any). */
function quoted(text: string, start: number, quote: number): Scanned {
  const body = literal(text, quote, text.charAt(quote));
  if ('bad' in body || start !== quote) {
    // A bad literal, or one with a prefix (u8"…", L'…', a raw string): `text`.
    const end = 'bad' in body ? body.bad : body.end;
    return { raw: { kind: 'text', text: cleanText(text.slice(start, end)) }, start, end };
  }
  // A user-defined literal (`"abc"s`) is `text` with its suffix.
  if (isStrayRun(text.charCodeAt(body.end))) {
    const end = strayEnd(text, body.end);
    return { raw: { kind: 'text', text: cleanText(text.slice(start, end)) }, start, end };
  }
  const kind = text.charAt(quote) === '"' ? 'str' : 'chr';
  return { raw: { kind, text: body.value }, start, end: body.end };
}

/** A name at `start`, with any `::` parts (spaces allowed around `::`, as in C++). */
function name(text: string, start: number): Scanned {
  const parts: string[] = [];
  let index = start;
  if (text.startsWith('::', start)) {
    parts.push('');
    index = skipSpaces(text, start + 2);
  }
  for (;;) {
    const end = wordEnd(text, index);
    // A name that runs into non-ASCII (`café`) is unreadable as a whole.
    if (end < text.length && text.charCodeAt(end) >= 0x80) {
      return {
        raw: { kind: 'text', text: cleanText(text.slice(start, strayEnd(text, end))) },
        start,
        end: strayEnd(text, end),
      };
    }
    const word = text.slice(index, end);
    // A literal prefix: `u8"…"`, `L'x'`, `R"(…)"`.
    const quote = text.charAt(end);
    if (parts.length === 0 && LITERAL_PREFIXES.has(word) && (quote === '"' || quote === "'")) {
      return quoted(text, start, end);
    }
    parts.push(word);
    const colons = skipSpaces(text, end);
    const next = skipSpaces(text, colons + 2);
    const continues =
      text.startsWith('::', colons) &&
      (isLetter(text.charCodeAt(next)) || text.charAt(next) === '_');
    if (!continues) {
      return { raw: { kind: 'name', parts }, start, end };
    }
    index = next;
  }
}

/** A symbol's static type, or `null` when it has none the lexer can read. */
function typeOf(symbol: SymbolInfo | undefined, returns = false): StaticType | null {
  if (symbol === undefined) {
    return null;
  }
  return parseType(returns ? symbol.returns : symbol.type);
}

/** The type of an item of a value of type `type` (by `[ ]`, `.at`, `.front`, `.top`). */
function itemType(type: StaticType | null): StaticType | null {
  if (type === null) {
    return null;
  }
  if (type.kind === 'prim' && type.name === 'std::string') {
    return { kind: 'prim', name: 'char' };
  }
  if (type.kind !== 'lib') {
    return null;
  }
  return (type.name === 'std::map' ? type.args[1] : type.args[0]) ?? null;
}

/** The code of a name typed in a slot that several entities share (06 §6.14.11). */
export const AMBIGUOUS_NAME_CODE = 'B2C-E0216';

/**
 * The message of `B2C-E0216`: `name` could mean each of `spellings`. The same words as the
 * analysis's (crates/b2c-lang/src/slot_messages.rs `ambiguous_name_message`).
 */
export function ambiguousNameMessage(name: string, spellings: readonly string[]): string {
  const quoted = spellings.map((spelling) => `\`${spelling}\``);
  const last = quoted.at(-1) ?? '';
  const list = `${quoted.slice(0, -1).join(', ')} or ${last}`;
  const which = quoted.length > 2 ? 'all of them are' : 'both are';
  return `\`${name}\` could mean ${list}: ${which} visible here, so C++ can't tell which one you mean. Write the one you mean.`;
}

/**
 * The names of a namespace's path, outermost first (`null`: the global namespace): the scope's
 * `namespaceNames` when it knows the namespace, else by the namespace symbols the scope lists.
 */
function namespacePath(
  id: string | null,
  byId: ReadonlyMap<string, SymbolInfo>,
  names?: LexScope['namespaceNames'],
): string[] {
  if (id === null) {
    return [];
  }
  const known = names?.(id) ?? null;
  if (known !== null && known.length > 0) {
    return known.slice();
  }
  const path: string[] = [];
  const seen = new Set<string>();
  for (let at: string | null = id; at !== null && !seen.has(at);) {
    seen.add(at);
    const space = byId.get(at);
    // A namespace the scope does not list: its ID stands for its name, apart from every other.
    path.unshift(space?.kind === 'namespace' ? space.name : `#${at}`);
    at = space?.parent ?? null;
  }
  return path;
}

/** The qualified spelling that picks a definition: `::max`, `geo::max`, `geo::inner::max`. */
export function qualifiedSpelling(symbol: SymbolInfo, scope: LexScope): string {
  const byId = new Map(scope.symbols.map((info) => [info.id, info]));
  const namespaceOf = scope.namespaceOf;
  const path =
    namespaceOf === undefined
      ? []
      : namespacePath(namespaceOf(symbol.id), byId, scope.namespaceNames);
  return path.length === 0 ? `::${symbol.name}` : `${path.join('::')}::${symbol.name}`;
}

/**
 * What a plain name typed in a slot may mean, as C++'s unqualified lookup finds it (06 §6.14.2,
 * §6.14.11): a local of that name (it hides every definition); else, from the namespace the slot
 * is in out to the global namespace, the definitions of the first namespace that has the name,
 * the global namespace together with the nominated namespaces and, where `std` is visible, the
 * library table's `std::` name. When lookup finds nothing, every definition of that name in scope
 * (a namespace's member outside it, which a block's menu lists too). One candidate is what the
 * name means; several make it ambiguous (`B2C-E0216`); none, unknown. A function with its
 * overloads is one candidate. User definitions come in the order of their spellings, then the
 * library name: the analysis's order (crates/b2c-lang/src/lower/lookup.rs `typed_candidates`).
 */
export function nameCandidates(word: string, scope: LexScope): NameCandidate[] {
  const byId = new Map<string, SymbolInfo>();
  for (const symbol of scope.symbols) {
    if (!byId.has(symbol.id)) {
      byId.set(symbol.id, symbol);
    }
  }
  const local = scope.symbols.find(
    (symbol) => symbol.name === word && LOCAL_KINDS.has(symbol.kind),
  );
  if (local !== undefined) {
    return [{ spelling: word, token: { ref: local.id } }];
  }
  const namespaceOf = scope.namespaceOf;
  // The definitions of the name by their namespace's path (`''`: the global namespace).
  const groups = new Map<string, { path: string[]; symbol: SymbolInfo }>();
  for (const symbol of scope.symbols) {
    if (symbol.name !== word || !DEFINITION_KINDS.has(symbol.kind)) {
      continue;
    }
    const path =
      namespaceOf === undefined
        ? []
        : namespacePath(namespaceOf(symbol.id), byId, scope.namespaceNames);
    const key = path.join('::');
    if (!groups.has(key)) {
      groups.set(key, { path, symbol });
    }
  }
  const candidate = ({ path, symbol }: { path: string[]; symbol: SymbolInfo }): NameCandidate => ({
    spelling: path.length === 0 ? `::${word}` : `${path.join('::')}::${word}`,
    token: { ref: symbol.id },
  });
  const sorted = (keys: Iterable<string>): NameCandidate[] =>
    [...new Set(keys)]
      .flatMap((key) => {
        const group = groups.get(key);
        return group === undefined ? [] : [candidate(group)];
      })
      .sort((a, b) => (a.spelling < b.spelling ? -1 : a.spelling > b.spelling ? 1 : 0));
  const library = `std::${word}`;
  const standard = scope.stdVisible && isLibraryName(library);
  const enclosing = namespacePath(scope.namespaceAt ?? null, byId, scope.namespaceNames);
  const nominated = (scope.nominated ?? [])
    .map((id) => namespacePath(id, byId, scope.namespaceNames))
    .filter((path) => path.length === 1)
    .map((path) => path.join('::'));
  for (let depth = enclosing.length; depth >= 0; depth--) {
    const key = enclosing.slice(0, depth).join('::');
    const keys = depth === 0 ? [key, ...nominated] : [key];
    const found = sorted(keys);
    if (depth === 0 && standard) {
      found.push({ spelling: library, token: { kw: library } });
    }
    if (found.length > 0) {
      return found;
    }
  }
  return sorted(groups.keys());
}

/** Resolves names to tokens, left to right, keeping what the member lookup needs. */
class Resolver {
  readonly tokens: TokenJson[] = [];
  readonly ambiguous: Ambiguity[] = [];
  /** Per token, the symbol a `ref` token names. */
  private readonly symbols: (SymbolInfo | undefined)[] = [];
  private readonly byId = new Map<string, SymbolInfo>();
  private readonly scope: LexScope;

  constructor(scope: LexScope) {
    this.scope = scope;
    for (const symbol of scope.symbols) {
      if (!this.byId.has(symbol.id)) {
        this.byId.set(symbol.id, symbol);
      }
    }
  }

  push(token: TokenJson, symbol?: SymbolInfo): void {
    this.tokens.push(token);
    this.symbols.push(symbol);
  }

  /** The token for a name, given the token before it. */
  name(parts: readonly string[], spelled: string): { token: TokenJson; symbol?: SymbolInfo } {
    const text = { token: { text: cleanText(spelled) } };
    const previous = this.tokens.at(-1);
    const member =
      previous !== undefined && 'op' in previous && (previous.op === '.' || previous.op === '->');
    if (member) {
      const [only] = parts;
      return parts.length === 1 && only !== undefined && isNamePart(only)
        ? (this.member(only) ?? text)
        : text;
    }
    if (parts.slice(parts[0] === '' ? 1 : 0).some((part) => !isNamePart(part))) {
      return text;
    }
    if (parts.length === 1) {
      return this.plain(parts[0] ?? '') ?? text;
    }
    return this.qualified(parts) ?? text;
  }

  /** A plain name: a keyword, a symbol in scope, or a library name where `std` is visible. */
  private plain(word: string): { token: TokenJson; symbol?: SymbolInfo } | null {
    if (WORD_OPERATORS.has(word)) {
      return { token: { op: word } };
    }
    if (CPP_KEYWORDS.has(word)) {
      return { token: { kw: word } };
    }
    const candidates = nameCandidates(word, this.scope);
    const [only] = candidates;
    if (candidates.length > 1) {
      // Several entities share the name (`B2C-E0216`): it stays text until it is written in full.
      this.ambiguous.push({ index: this.tokens.length, name: word, candidates });
      return null;
    }
    if (only === undefined) {
      return null;
    }
    const symbol = 'ref' in only.token ? this.byId.get(only.token.ref) : undefined;
    return symbol === undefined ? { token: only.token } : { token: only.token, symbol };
  }

  /** `std::sqrt`, `Color::red`, `geo::area`, `geo::Color::red`, `::count`. */
  private qualified(parts: readonly string[]): { token: TokenJson; symbol?: SymbolInfo } | null {
    const global = parts[0] === '';
    const names = global ? parts.slice(1) : parts;
    if (names[0] === 'std') {
      const qualified = names.join('::');
      return isLibraryName(qualified) ? { token: { kw: qualified } } : null;
    }
    const last = names.at(-1) ?? '';
    // An enumerator: `Enum::value`, the enum itself found like any type.
    if (names.length >= 2) {
      const owner = names.at(-2) ?? '';
      const enums = this.definitions(owner, names.slice(0, -2), global, 'enum');
      for (const type of enums) {
        const value = this.scope.symbols.find(
          (symbol) =>
            symbol.kind === 'enumerator' && symbol.owner === type.id && symbol.name === last,
        );
        if (value !== undefined) {
          return { token: { ref: value.id }, symbol: value };
        }
      }
    }
    // A definition in a namespace (or at global scope, for `::name`).
    const found = this.definitions(last, names.slice(0, -1), global, null)[0];
    return found === undefined ? null : { token: { ref: found.id }, symbol: found };
  }

  /**
   * The definitions named `word` of kind `kind` (any definition kind for `null`) whose namespaces
   * are `path` (a leading `::` when `global`). With no namespaces written, any visible one; with
   * some, only when the scope knows where definitions are.
   */
  private definitions(
    word: string,
    path: readonly string[],
    global: boolean,
    kind: SymbolInfo['kind'] | null,
  ): SymbolInfo[] {
    const named = this.scope.symbols.filter(
      (symbol) =>
        symbol.name === word &&
        (kind === null ? DEFINITION_KINDS.has(symbol.kind) : symbol.kind === kind),
    );
    if (path.length === 0 && !global) {
      return named;
    }
    const namespaceOf = this.scope.namespaceOf;
    if (namespaceOf === undefined) {
      return [];
    }
    return named.filter((symbol) => this.inNamespaces(namespaceOf(symbol.id), path));
  }

  /** Whether the namespace `id` (null: global scope) is the path of names `path`, outermost first. */
  private inNamespaces(id: string | null, path: readonly string[]): boolean {
    const found = namespacePath(id, this.byId, this.scope.namespaceNames);
    return found.length === path.length && found.every((name, index) => name === path[index]);
  }

  /** A name after `.` or `->`: a field of the left operand's struct, or a library member. */
  private member(word: string): { token: TokenJson; symbol?: SymbolInfo } | null {
    const left = this.typeEndingAt(this.tokens.length - 2);
    if (left?.kind === 'named') {
      const field = this.scope.symbols.find(
        (symbol) => symbol.kind === 'field' && symbol.owner === left.id && symbol.name === word,
      );
      if (field !== undefined) {
        return { token: { ref: field.id }, symbol: field };
      }
    }
    return isLibraryMember(word) ? { token: { kw: word } } : null;
  }

  /**
   * The static type of the operand that ends with token `end`: a variable, a field, an item
   * (`[ ]`), a call's result (a function, `.at`, `.front`, `.top`, `.substr`), or `null`.
   */
  private typeEndingAt(end: number): StaticType | null {
    const token = this.tokens[end];
    if (token === undefined) {
      return null;
    }
    if ('ref' in token) {
      const symbol = this.symbols[end];
      return symbol === undefined || symbol.kind === 'function' ? null : typeOf(symbol);
    }
    if (!('op' in token) || (token.op !== ')' && token.op !== ']')) {
      return null;
    }
    const open = this.opening(end);
    if (open === null) {
      return null;
    }
    if (token.op === ']') {
      return itemType(this.typeEndingAt(open - 1));
    }
    const callee = this.tokens[open - 1];
    if (callee === undefined) {
      return null;
    }
    if ('ref' in callee) {
      const symbol = this.symbols[open - 1];
      return symbol?.kind === 'function' ? typeOf(symbol, true) : null;
    }
    const dot = this.tokens[open - 2];
    if ('kw' in callee && dot !== undefined && 'op' in dot && (dot.op === '.' || dot.op === '->')) {
      if (callee.kw === 'substr') {
        return { kind: 'prim', name: 'std::string' };
      }
      if (callee.kw === 'at' || callee.kw === 'front' || callee.kw === 'top') {
        return itemType(this.typeEndingAt(open - 3));
      }
    }
    return null;
  }

  /** The index of the `(` or `[` that the `)` or `]` at `close` closes. */
  private opening(close: number): number | null {
    const closing = this.tokens[close];
    const shut = closing !== undefined && 'op' in closing ? closing.op : '';
    const open = shut === ')' ? '(' : '[';
    let depth = 0;
    for (let index = close; index >= 0; index--) {
      const token = this.tokens[index];
      if (token === undefined || !('op' in token)) {
        continue;
      }
      if (token.op === shut) {
        depth++;
      } else if (token.op === open) {
        depth--;
        if (depth === 0) {
          return index;
        }
      }
    }
    return null;
  }
}

/**
 * Lexes slot text into the tokens a slot stores (expr-slots.md §2.1).
 *
 * - Names follow 08 §8.4.1 and are joined with `::` into one qualified name. A name becomes
 *   `{"ref": id}` only for a symbol in `scope.symbols` with that name (strict, 03 §3.4); a name
 *   after `.` or `->` is a field of the left operand's struct or a library member; a library name
 *   is one `kw` with its qualified spelling (`std::sqrt`, unqualified only where `stdVisible`);
 *   C++ keywords are `kw` (`and`, `or`, `not` are `op`). Anything else is `text`.
 * - Numbers have the C++ pp-number shape and are one `num`, checked later (`B2C-E0310`); a sign is
 *   an operator. Text and character literals hold their value, unescaped.
 * - Whitespace is not stored. A comment, a stray character, an unknown escape, a raw line break or
 *   an unterminated literal is `text`.
 * - At most {@link MAX_SLOT_CHARS} (or {@link MAX_LINE_CHARS}) characters and
 *   {@link MAX_EXPR_TOKENS} tokens: past either, the rest is one `text` token (of at most that
 *   many characters).
 *
 * `draft` is true when a `text` token was made. Never throws, for any text.
 */
export function lexSlot(text: string, scope: LexScope, mode: LexMode = 'slot'): Lexed {
  const limit = mode === 'slot' ? MAX_SLOT_CHARS : MAX_LINE_CHARS;
  const resolver = new Resolver(scope);
  const spans: [number, number][] = [];
  let draft = false;
  let index = skipSpaces(text, 0);
  while (index < text.length) {
    const scanned = scan(text, index);
    const after = skipSpaces(text, scanned.end);
    const last = resolver.tokens.length === MAX_EXPR_TOKENS - 1 && after < text.length;
    if (scanned.end > limit || last) {
      // Past a limit: the rest is one `text` token, cut to the limit.
      let end = Math.min(text.length, scanned.start + limit);
      if (
        end < text.length &&
        end > 0 &&
        text.charCodeAt(end - 1) >= 0xd800 &&
        text.charCodeAt(end - 1) <= 0xdbff
      ) {
        end--;
      }
      resolver.push({ text: cleanText(text.slice(scanned.start, end).trimEnd()) });
      spans.push([scanned.start, end]);
      draft = true;
      break;
    }
    const raw = scanned.raw;
    if (raw.kind === 'name') {
      const resolved = resolver.name(raw.parts, text.slice(scanned.start, scanned.end));
      resolver.push(resolved.token, resolved.symbol);
      draft ||= 'text' in resolved.token;
    } else {
      resolver.push(makeRaw(raw.kind, raw.text));
      draft ||= raw.kind === 'text';
    }
    spans.push([scanned.start, scanned.end]);
    index = after;
  }
  return resolver.ambiguous.length === 0
    ? { tokens: resolver.tokens, spans, draft }
    : { tokens: resolver.tokens, spans, draft, ambiguous: resolver.ambiguous };
}

function makeRaw(kind: 'num' | 'str' | 'chr' | 'op' | 'text', text: string): TokenJson {
  switch (kind) {
    case 'num':
      return { num: text };
    case 'str':
      return { str: text };
    case 'chr':
      return { chr: text };
    case 'op':
      return { op: text };
    case 'text':
      return { text };
  }
}
