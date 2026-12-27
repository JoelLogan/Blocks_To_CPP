import { afterEach, describe, expect, it } from 'vitest';

import type { TokenJson } from '../generated/catalog';
import type { SymbolInfo } from '../services';
import { MAX_EXPR_TOKENS, isTokenJson, tokensDisplay } from '../shadows/tokens';
import { resetEditorServices, setEditorServices } from '../services';
import {
  CPP_KEYWORDS,
  MAX_LINE_CHARS,
  MAX_SLOT_CHARS,
  OPERATORS,
  ambiguousNameMessage,
  lexSlot,
  nameCandidates,
  type LexScope,
} from './lex';
import { LIBRARY_FUNCTIONS } from './library';
import { slotText } from './spans';

/** A symbol of the test scope. */
function symbol(
  name: string,
  kind: SymbolInfo['kind'],
  type: SymbolInfo['type'] = 'int',
  extra: Partial<SymbolInfo> = {},
): SymbolInfo {
  return { id: `sym_${name}`, name, kind, type, module: 'mod_main', declBlock: 'b1', ...extra };
}

const POINT = { ref: 'sym_Point' };
const SYMBOLS: SymbolInfo[] = [
  symbol('a', 'variable'),
  symbol('b', 'variable'),
  symbol('total', 'variable'),
  symbol('bonus', 'parameter'),
  symbol('i', 'loopVariable'),
  symbol('count', 'global'),
  symbol('f', 'function', 'int', { returns: 'int' }),
  symbol('origin', 'function', POINT, { returns: POINT }),
  symbol('p', 'variable', POINT),
  symbol('Point', 'struct', POINT, { fields: ['sym_x', 'sym_y'] }),
  symbol('x', 'field', 'int', { owner: 'sym_Point' }),
  symbol('y', 'field', 'int', { owner: 'sym_Point' }),
  symbol('Color', 'enum', { ref: 'sym_Color' }, { values: ['sym_red'] }),
  symbol('red', 'enumerator', { ref: 'sym_Color' }, { owner: 'sym_Color' }),
  symbol('v', 'variable', { 'std::vector': POINT }),
  symbol('m', 'variable', { 'std::map': ['std::string', POINT] }),
  symbol('s', 'variable', 'std::string'),
  symbol('geo', 'namespace', 'error'),
  symbol('inner', 'namespace', 'error', { parent: 'sym_geo' }),
  symbol('area', 'function', 'double', { returns: 'double' }),
  symbol('Shape', 'enum', { ref: 'sym_Shape' }, { values: ['sym_round'] }),
  symbol('round', 'enumerator', { ref: 'sym_Shape' }, { owner: 'sym_Shape' }),
];
const NAMESPACES = new Map<string, string>([
  ['sym_area', 'sym_geo'],
  ['sym_Shape', 'sym_inner'],
]);
const SCOPE: LexScope = { symbols: SYMBOLS, stdVisible: false };
const STD: LexScope = { symbols: SYMBOLS, stdVisible: true };
const WITH_NAMESPACES: LexScope = {
  symbols: SYMBOLS,
  stdVisible: false,
  namespaceOf: (id) => NAMESPACES.get(id) ?? null,
};

const tokens = (text: string, scope: LexScope = SCOPE) => lexSlot(text, scope).tokens;

describe('lexSlot', () => {
  it('makes every kind of token, with each token’s range in the text', () => {
    const lexed = lexSlot('score+ total * 2 == "hi" && c != \'x\' or true', SCOPE);
    expect(lexed.tokens).toEqual([
      { text: 'score' },
      { op: '+' },
      { ref: 'sym_total' },
      { op: '*' },
      { num: '2' },
      { op: '==' },
      { str: 'hi' },
      { op: '&&' },
      { text: 'c' },
      { op: '!=' },
      { chr: 'x' },
      { op: 'or' },
      { kw: 'true' },
    ]);
    expect(lexed.draft).toBe(true);
    expect(lexed.spans.slice(0, 7)).toEqual([
      [0, 5],
      [5, 6],
      [7, 12],
      [13, 14],
      [15, 16],
      [17, 19],
      [20, 24],
    ]);
    expect(lexSlot('  total * 2 + bonus  ', SCOPE)).toEqual({
      tokens: [{ ref: 'sym_total' }, { op: '*' }, { num: '2' }, { op: '+' }, { ref: 'sym_bonus' }],
      spans: [
        [2, 7],
        [8, 9],
        [10, 11],
        [12, 13],
        [14, 19],
      ],
      draft: false,
    });
    expect(lexSlot('', SCOPE)).toEqual({ tokens: [], spans: [], draft: false });
  });

  it('unescapes literals and makes a bad one text', () => {
    expect(tokens(String.raw`"a\nb\tc\\d\"e\'f" '\'' '\\' '"' "'"`)).toEqual([
      { str: 'a\nb\tc\\d"e\'f' },
      { chr: "'" },
      { chr: '\\' },
      { chr: '"' },
      { str: "'" },
    ]);
    expect(tokens('"tab\there" \'\'')).toEqual([{ str: 'tab\there' }, { chr: '' }]);
    // An unknown escape, NUL and a carriage return (which a project file cannot hold) make the
    // literal text, up to its closing quote.
    for (const bad of [
      String.raw`"a\qb"`,
      String.raw`"a\0b"`,
      String.raw`"a\rb"`,
      String.raw`'\x'`,
    ]) {
      expect(lexSlot(`${bad} + 1`, SCOPE)).toMatchObject({
        tokens: [{ text: bad }, { op: '+' }, { num: '1' }],
        draft: true,
      });
    }
    // An unterminated literal is text to the end; a raw line break ends the literal.
    expect(tokens('a + "abc')).toEqual([{ ref: 'sym_a' }, { op: '+' }, { text: '"abc' }]);
    expect(tokens("'a")).toEqual([{ text: "'a" }]);
    expect(tokens('"ab\ncd" + 1')).toEqual([{ text: '"ab' }, { text: 'cd' }, { text: '" + 1' }]);
    // Characters a file refuses are never stored: the literal is text, shown by placeholders.
    expect(tokens('"a\u0000b"')).toEqual([{ text: '"a⟨U+0000⟩b"' }]);
    expect(tokens('"a\u202eb"')).toEqual([{ text: '"a⟨U+202E⟩b"' }]);
    expect(tokens('"a\u0007b"')).toEqual([{ text: '"a⟨U+0007⟩b"' }]);
    // Format characters other than bidi controls are text a file holds: kept in literals.
    expect(tokens('"a\u200bb" "😀"')).toEqual([{ str: 'a\u200bb' }, { str: '😀' }]);
  });

  it('makes prefixed, raw and user-defined literals text', () => {
    for (const literal of [
      'u8"x"',
      'u"x"',
      'U"x"',
      'L"x"',
      "L'x'",
      'R"(x)"',
      'LR"(x)"',
      '"abc"s',
      "'a'_c",
    ]) {
      expect(lexSlot(literal, SCOPE)).toMatchObject({ tokens: [{ text: literal }], draft: true });
    }
    expect(tokens('u + L')).toEqual([{ text: 'u' }, { op: '+' }, { text: 'L' }]);
  });

  it('reads numbers as C++ pp-numbers, signs as operators', () => {
    const numbers = [
      '0',
      '42',
      "1'000'000",
      '0x2A',
      '0b1010',
      '1.5e-3',
      '1E+5',
      '.5',
      '2.',
      '2.5f',
      '10u',
      '10ULL',
      '017',
      '1.2.3',
      '0x1p-3',
      '12_km',
    ];
    for (const number of numbers) {
      expect(tokens(number)).toEqual([{ num: number }]);
    }
    expect(tokens('-5 - -2.5')).toEqual([
      { op: '-' },
      { num: '5' },
      { op: '-' },
      { op: '-' },
      { num: '2.5' },
    ]);
    expect(tokens("1'")).toEqual([{ num: '1' }, { text: "'" }]);
    expect(tokens('1e+')).toEqual([{ num: '1e+' }]);
  });

  it('reads every operator, longest first', () => {
    for (const op of OPERATORS.filter((op) => op !== '::')) {
      expect(tokens(`a ${op} b`)[1], op).toEqual({ op });
    }
    expect(tokens('a<=>b<<=c>>=d->e')).toEqual([
      { ref: 'sym_a' },
      { op: '<=>' },
      { ref: 'sym_b' },
      { op: '<<=' },
      { text: 'c' },
      { op: '>>=' },
      { text: 'd' },
      { op: '->' },
      { text: 'e' },
    ]);
    expect(tokens('x++ + --y')).toEqual([
      { text: 'x' },
      { op: '++' },
      { op: '+' },
      { op: '--' },
      { text: 'y' },
    ]);
    expect(tokens('a = 1; { }')).toEqual([
      { ref: 'sym_a' },
      { op: '=' },
      { num: '1' },
      { op: ';' },
      { op: '{' },
      { op: '}' },
    ]);
    expect(lexSlot('a += 1', SCOPE, 'line').tokens).toEqual([
      { ref: 'sym_a' },
      { op: '+=' },
      { num: '1' },
    ]);
  });

  it('resolves names strictly: a symbol in scope, a keyword, or text', () => {
    expect(tokens('a + i * count - f(bonus)')).toEqual([
      { ref: 'sym_a' },
      { op: '+' },
      { ref: 'sym_i' },
      { op: '*' },
      { ref: 'sym_count' },
      { op: '-' },
      { ref: 'sym_f' },
      { op: '(' },
      { ref: 'sym_bonus' },
      { op: ')' },
    ]);
    // Fields, enumerators and namespaces are not found by a plain name.
    expect(tokens('x red geo')).toEqual([{ text: 'x' }, { text: 'red' }, { text: 'geo' }]);
    // Types are.
    expect(tokens('Point Color')).toEqual([{ ref: 'sym_Point' }, { ref: 'sym_Color' }]);
    expect(lexSlot('scroe * 2', SCOPE)).toMatchObject({
      tokens: [{ text: 'scroe' }, { op: '*' }, { num: '2' }],
      draft: true,
    });
    // Names follow 08 §8.4.1: a letter first, at most 64 characters.
    expect(tokens('_a')).toEqual([{ text: '_a' }]);
    expect(tokens(`${'q'.repeat(64)} ${'q'.repeat(65)}`)).toEqual([
      { text: 'q'.repeat(64) },
      { text: 'q'.repeat(65) },
    ]);
    expect(tokens('a1_b')).toEqual([{ text: 'a1_b' }]);
  });

  it('makes C++ keywords kw and the word operators op', () => {
    for (const keyword of CPP_KEYWORDS) {
      const expected = ['and', 'or', 'not'].includes(keyword) ? { op: keyword } : { kw: keyword };
      expect(tokens(keyword)).toEqual([expected]);
    }
    expect(tokens('static_cast<int>(a) not p')).toEqual([
      { kw: 'static_cast' },
      { op: '<' },
      { kw: 'int' },
      { op: '>' },
      { op: '(' },
      { ref: 'sym_a' },
      { op: ')' },
      { op: 'not' },
      { ref: 'sym_p' },
    ]);
  });

  it('reads library names from the closed table, unqualified only where std is visible', () => {
    for (const { name } of LIBRARY_FUNCTIONS) {
      expect(tokens(name)).toEqual([{ kw: name }]);
      expect(tokens(name.slice('std::'.length), STD)).toEqual([{ kw: name }]);
      expect(tokens(name.slice('std::'.length))[0]).toHaveProperty('text');
    }
    expect(tokens('std :: sqrt(2)')).toEqual([
      { kw: 'std::sqrt' },
      { op: '(' },
      { num: '2' },
      { op: ')' },
    ]);
    expect(tokens('::std::pow')).toEqual([{ kw: 'std::pow' }]);
    expect(tokens('std::string string')).toEqual([{ kw: 'std::string' }, { text: 'string' }]);
    expect(tokens('string', STD)).toEqual([{ kw: 'std::string' }]);
    // Not in the table: text, whatever std holds.
    expect(tokens('std::cout std::vector std::sort std', STD)).toEqual([
      { text: 'std::cout' },
      { text: 'std::vector' },
      { text: 'std::sort' },
      { text: 'std' },
    ]);
    // A symbol in scope comes first: `round` is not one, an enumerator is not found plainly.
    expect(tokens('round', STD)).toEqual([{ kw: 'std::round' }]);
  });

  it('reads enumerators and namespace-qualified names', () => {
    expect(tokens('Color::red')).toEqual([{ ref: 'sym_red' }]);
    expect(tokens('Color :: red')).toEqual([{ ref: 'sym_red' }]);
    expect(tokens('Color::blue Point::x')).toEqual([{ text: 'Color::blue' }, { text: 'Point::x' }]);
    // Without knowing where definitions are, a namespace-qualified name finds nothing.
    expect(tokens('geo::area, ::count, geo::inner::Shape::round')).toEqual([
      { text: 'geo::area' },
      { op: ',' },
      { text: '::count' },
      { op: ',' },
      { text: 'geo::inner::Shape::round' },
    ]);
    expect(tokens('geo::area, ::count, geo::inner::Shape::round', WITH_NAMESPACES)).toEqual([
      { ref: 'sym_area' },
      { op: ',' },
      { ref: 'sym_count' },
      { op: ',' },
      { ref: 'sym_round' },
    ]);
    expect(
      tokens('inner::Shape::round, ::area, geo::count, Shape::round', WITH_NAMESPACES),
    ).toEqual([
      { text: 'inner::Shape::round' },
      { op: ',' },
      { text: '::area' },
      { op: ',' },
      { text: 'geo::count' },
      { op: ',' },
      // An enum found by its plain name, as the scope lists it.
      { ref: 'sym_round' },
    ]);
    // As in C++, spaces around `::` do not end a name.
    expect(tokens('a :: b')).toEqual([{ text: 'a :: b' }]);
    expect(tokens('Color::red ::count')).toEqual([{ text: 'Color::red ::count' }]);
    expect(tokens('a ::')).toEqual([{ ref: 'sym_a' }, { op: '::' }]);
  });

  it('reads members by the left operand’s type', () => {
    expect(tokens('p.x + p.y * p.z')).toEqual([
      { ref: 'sym_p' },
      { op: '.' },
      { ref: 'sym_x' },
      { op: '+' },
      { ref: 'sym_p' },
      { op: '.' },
      { ref: 'sym_y' },
      { op: '*' },
      { ref: 'sym_p' },
      { op: '.' },
      { text: 'z' },
    ]);
    expect(tokens('v[i].x origin().y m.at(s).x v.front().x p->x')).toEqual([
      { ref: 'sym_v' },
      { op: '[' },
      { ref: 'sym_i' },
      { op: ']' },
      { op: '.' },
      { ref: 'sym_x' },
      { ref: 'sym_origin' },
      { op: '(' },
      { op: ')' },
      { op: '.' },
      { ref: 'sym_y' },
      { ref: 'sym_m' },
      { op: '.' },
      { kw: 'at' },
      { op: '(' },
      { ref: 'sym_s' },
      { op: ')' },
      { op: '.' },
      { ref: 'sym_x' },
      { ref: 'sym_v' },
      { op: '.' },
      { kw: 'front' },
      { op: '(' },
      { op: ')' },
      { op: '.' },
      { ref: 'sym_x' },
      { ref: 'sym_p' },
      { op: '->' },
      { ref: 'sym_x' },
    ]);
    expect(tokens('v.size() s.substr(0, 1).length() s[0] (p).x a.x v.reserve')).toEqual([
      { ref: 'sym_v' },
      { op: '.' },
      { kw: 'size' },
      { op: '(' },
      { op: ')' },
      { ref: 'sym_s' },
      { op: '.' },
      { kw: 'substr' },
      { op: '(' },
      { num: '0' },
      { op: ',' },
      { num: '1' },
      { op: ')' },
      { op: '.' },
      { kw: 'length' },
      { op: '(' },
      { op: ')' },
      { ref: 'sym_s' },
      { op: '[' },
      { num: '0' },
      { op: ']' },
      // A parenthesised operand's type is not worked out: its member is text.
      { op: '(' },
      { ref: 'sym_p' },
      { op: ')' },
      { op: '.' },
      { text: 'x' },
      { ref: 'sym_a' },
      { op: '.' },
      { text: 'x' },
      { ref: 'sym_v' },
      { op: '.' },
      { text: 'reserve' },
    ]);
    expect(tokens('p.Point::x')).toEqual([{ ref: 'sym_p' }, { op: '.' }, { text: 'Point::x' }]);
  });

  it('makes comments, stray and invisible characters text', () => {
    expect(tokens('a // the rest')).toEqual([{ ref: 'sym_a' }, { text: '// the rest' }]);
    expect(tokens('a /* x */ + b')).toEqual([{ ref: 'sym_a' }, { text: '/* x */ + b' }]);
    expect(tokens('# @ $a \\ `')).toEqual([
      { text: '#' },
      { text: '@' },
      { text: '$' },
      { ref: 'sym_a' },
      { text: '\\' },
      { text: '`' },
    ]);
    expect(tokens('café + é1 + a')).toEqual([
      { text: 'café' },
      { op: '+' },
      { text: 'é1' },
      { op: '+' },
      { ref: 'sym_a' },
    ]);
    expect(tokens('a \u202e b \u200b \u0000')).toEqual([
      { ref: 'sym_a' },
      { text: '⟨U+202E⟩' },
      { ref: 'sym_b' },
      { text: '\u200b' },
      { text: '⟨U+0000⟩' },
    ]);
    expect(tokens('\ud800 a')).toEqual([{ text: '⟨U+D800⟩' }, { ref: 'sym_a' }]);
    expect(tokens('a\u00a0b')).toEqual([{ text: 'a\u00a0b' }]);
  });

  it('keeps to the length and token limits', () => {
    const long = `a + ${'1'.repeat(MAX_SLOT_CHARS)}`;
    const lexed = lexSlot(long, SCOPE);
    expect(lexed.tokens.slice(0, 2)).toEqual([{ ref: 'sym_a' }, { op: '+' }]);
    expect(lexed.tokens[2]).toEqual({ text: '1'.repeat(MAX_SLOT_CHARS) });
    expect(lexed.draft).toBe(true);
    expect(lexSlot('1'.repeat(MAX_SLOT_CHARS), SCOPE).tokens).toEqual([
      { num: '1'.repeat(MAX_SLOT_CHARS) },
    ]);
    expect(lexSlot(`1 + "${'x'.repeat(MAX_LINE_CHARS)}"`, SCOPE, 'line').tokens[2]).toEqual({
      text: `"${'x'.repeat(MAX_LINE_CHARS - 1)}`,
    });

    const exact = Array.from({ length: MAX_EXPR_TOKENS }, () => 'a').join(' ');
    expect(lexSlot(exact, SCOPE)).toMatchObject({ draft: false });
    expect(lexSlot(exact, SCOPE).tokens).toHaveLength(MAX_EXPR_TOKENS);
    const over = lexSlot(`${exact} + b`, SCOPE);
    expect(over.tokens).toHaveLength(MAX_EXPR_TOKENS);
    expect(over.tokens.at(-1)).toEqual({ text: 'a + b' });
    expect(over.draft).toBe(true);
    expect(over.spans.at(-1)).toEqual([2 * (MAX_EXPR_TOKENS - 1), exact.length + 4]);
  });
});

/** A small seeded random number generator (mulberry32), so property tests are reproducible. */
function seededRandom(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function pick<T>(random: () => number, items: readonly T[]): T {
  const item = items[Math.floor(random() * items.length)];
  if (item === undefined) {
    throw new Error('empty');
  }
  return item;
}

const VALUE_NAMES = ['a', 'b', 'total', 'bonus', 'i', 'count', 'f', 'p', 's', 'v', 'Point'];
const NUMBERS = ['0', '7', '42', '2.5', "1'000", '0x1F', '0b101', '1e-3', '3.0e+2', '10u', '017'];
const PLAIN_TEXT = ['', 'hi', 'a b', 'Grüße', '😀', '(1 + 2)', '#!', '//'];
const LIBRARY = LIBRARY_FUNCTIONS.map((entry) => entry.name);
/** Operators whose neighbours never merge with them when shown spaced (not `::`, `.`, `->`). */
const SAFE_OPERATORS = OPERATORS.filter((op) => !['::', '.', '->'].includes(op));
const KEYWORDS = [...CPP_KEYWORDS].filter((word) => !['and', 'or', 'not'].includes(word));

/** A random token the lexer can make, with literals `tokensDisplay` shows as typed. */
function randomToken(random: () => number, escapes: boolean): TokenJson {
  const roll = random();
  if (roll < 0.25) {
    return { ref: `sym_${pick(random, VALUE_NAMES)}` };
  }
  if (roll < 0.5) {
    return { op: pick(random, [...SAFE_OPERATORS, 'and', 'or', 'not']) };
  }
  if (roll < 0.62) {
    return { num: pick(random, NUMBERS) };
  }
  if (roll < 0.72) {
    const text = pick(
      random,
      escapes
        ? [...PLAIN_TEXT, 'say "hi"', 'a\\b', 'line\nbreak', 'tab\t', "it's", 'x\u200by']
        : PLAIN_TEXT,
    );
    return { str: text };
  }
  if (roll < 0.8) {
    return {
      chr: pick(
        random,
        escapes ? ['a', ' ', '"', "'", '\\', '\n', '\t', 'é'] : ['a', ' ', '"', 'é'],
      ),
    };
  }
  if (roll < 0.9) {
    return { kw: pick(random, KEYWORDS) };
  }
  return { kw: pick(random, LIBRARY) };
}

describe('lexSlot, names that several entities share (B2C-E0216)', () => {
  /** A scope of definitions named `max` and `area`, by namespace, and the namespaces. */
  const DEFS: SymbolInfo[] = [
    symbol('geo', 'namespace', 'error'),
    symbol('shapes', 'namespace', 'error'),
    symbol('inner', 'namespace', 'error', { parent: 'sym_geo' }),
    { ...symbol('max', 'function', 'int', { returns: 'int' }), id: 'max_global' },
    { ...symbol('max', 'function', 'int', { returns: 'int' }), id: 'max_geo' },
    { ...symbol('area', 'function', 'int', { returns: 'int' }), id: 'area_global' },
    { ...symbol('area', 'function', 'int', { returns: 'int' }), id: 'area_geo' },
    { ...symbol('area', 'function', 'int', { returns: 'int' }), id: 'area_shapes' },
    { ...symbol('sqrt', 'global', 'int'), id: 'sqrt_inner' },
  ];
  const WHERE = new Map<string, string>([
    ['max_geo', 'sym_geo'],
    ['area_geo', 'sym_geo'],
    ['area_shapes', 'sym_shapes'],
    ['sqrt_inner', 'sym_inner'],
  ]);
  const at = (extra: Partial<LexScope> = {}, symbols: SymbolInfo[] = DEFS): LexScope => ({
    symbols,
    stdVisible: false,
    namespaceOf: (id) => WHERE.get(id) ?? null,
    ...extra,
  });
  const only = (ids: readonly string[]) =>
    DEFS.filter((s) => s.kind === 'namespace' || ids.includes(s.id));

  it('makes a user function and std::max ambiguous where std is visible', () => {
    const scope = at({ stdVisible: true }, only(['max_global']));
    const lexed = lexSlot('max(1, 2)', scope);
    expect(lexed.tokens[0]).toEqual({ text: 'max' });
    expect(lexed.draft).toBe(true);
    expect(lexed.ambiguous).toEqual([
      {
        index: 0,
        name: 'max',
        candidates: [
          { spelling: '::max', token: { ref: 'max_global' } },
          { spelling: 'std::max', token: { kw: 'std::max' } },
        ],
      },
    ]);
    // Without std the user's is the only one.
    expect(lexSlot('max(1, 2)', at({}, only(['max_global']))).tokens[0]).toEqual({
      ref: 'max_global',
    });
    // Written in full, each is found.
    expect(lexSlot('::max(1, 2) + std::max(1, 2)', scope).tokens).toEqual([
      { ref: 'max_global' },
      { op: '(' },
      { num: '1' },
      { op: ',' },
      { num: '2' },
      { op: ')' },
      { op: '+' },
      { kw: 'std::max' },
      { op: '(' },
      { num: '1' },
      { op: ',' },
      { num: '2' },
      { op: ')' },
    ]);
  });

  it('finds a nominated namespace’s members with the global namespace’s', () => {
    const scope = at({ nominated: ['sym_geo'] }, only(['area_global', 'area_geo']));
    expect(lexSlot('area', scope).ambiguous?.[0]?.candidates.map((c) => c.spelling)).toEqual([
      '::area',
      'geo::area',
    ]);
    // Not nominated: C++ finds `::area`, not `geo::area`.
    expect(lexSlot('area', at({}, only(['area_global', 'area_geo']))).tokens).toEqual([
      { ref: 'area_global' },
    ]);
    // A nested namespace is never nominated.
    expect(lexSlot('sqrt', at({ nominated: ['sym_inner'], stdVisible: true })).tokens).toEqual([
      { kw: 'std::sqrt' },
    ]);
  });

  it('lets an enclosing namespace hide the global one, and a local every definition', () => {
    // Inside `geo`, `geo::max` hides `::max` and `std::max`.
    const inside = at({ namespaceAt: 'sym_geo', stdVisible: true });
    expect(lexSlot('max', inside).tokens).toEqual([{ ref: 'max_geo' }]);
    // In `geo::inner` too.
    expect(lexSlot('max', at({ namespaceAt: 'sym_inner', stdVisible: true })).tokens).toEqual([
      { ref: 'max_geo' },
    ]);
    // A local hides them all.
    const withLocal = at({ stdVisible: true }, [
      ...DEFS,
      { ...symbol('max', 'variable'), id: 'max_local' },
    ]);
    expect(lexSlot('max', withLocal)).toMatchObject({
      tokens: [{ ref: 'max_local' }],
      draft: false,
    });
    expect(lexSlot('max', withLocal).ambiguous).toBeUndefined();
  });

  it('tells namespaces apart by their names, as the scope’s namespaceNames gives them', () => {
    // `geo` opened again in a second block (`sym_geo2`), which the scope does not list.
    const where = new Map([...WHERE, ['max_geo', 'sym_geo2']]);
    const scope = at({
      namespaceAt: 'sym_geo2',
      stdVisible: true,
      namespaceOf: (id) => where.get(id) ?? null,
      namespaceNames: (id) => (id === 'sym_geo2' || id === 'sym_geo' ? ['geo'] : null),
    });
    expect(lexSlot('max geo::max', scope).tokens).toEqual([{ ref: 'max_geo' }, { ref: 'max_geo' }]);
  });

  it('makes names that lookup does not reach ambiguous when several namespaces declare them', () => {
    const scope = at({}, only(['area_geo', 'area_shapes']));
    expect(lexSlot('area', scope).ambiguous?.[0]?.candidates.map((c) => c.spelling)).toEqual([
      'geo::area',
      'shapes::area',
    ]);
    // One alone is found, as before (the generated code qualifies it).
    expect(lexSlot('area', at({}, only(['area_geo']))).tokens).toEqual([{ ref: 'area_geo' }]);
  });

  it('lists every candidate in the analysis’s order and says so in the analysis’s words', () => {
    const scope = at({ stdVisible: true, nominated: ['sym_geo'] }, only(['max_global', 'max_geo']));
    const candidates = nameCandidates('max', scope);
    expect(candidates.map((c) => c.spelling)).toEqual(['::max', 'geo::max', 'std::max']);
    expect(ambiguousNameMessage('max', ['::max', 'std::max'])).toBe(
      "`max` could mean `::max` or `std::max`: both are visible here, so C++ can't tell which one you mean. Write the one you mean.",
    );
    expect(ambiguousNameMessage('max', ['::max', 'geo::max', 'std::max'])).toBe(
      "`max` could mean `::max`, `geo::max` or `std::max`: all of them are visible here, so C++ can't tell which one you mean. Write the one you mean.",
    );
  });

  it('writes a reference back in the spelling that finds it again', () => {
    const scope = at({ stdVisible: true, nominated: ['sym_geo'] }, only(['max_global', 'max_geo']));
    const list: TokenJson[] = [
      { ref: 'max_global' },
      { op: '+' },
      { ref: 'max_geo' },
      { op: '+' },
      { kw: 'std::max' },
    ];
    const { text } = slotText(list, scope);
    expect(text).toBe('::max + geo::max + std::max');
    expect(lexSlot(text, scope).tokens).toEqual(list);
    // A name lookup finds alone stays plain.
    expect(slotText([{ ref: 'max_global' }], at({}, only(['max_global']))).text).toBe('max');
  });
});

describe('lexSlot, properties', () => {
  afterEach(() => {
    resetEditorServices();
  });

  it('gives back the tokens a slot shows, for random token lists', () => {
    setEditorServices({
      symbols: {
        symbolsAt: () => SYMBOLS,
        nameOf: (id) => SYMBOLS.find((s) => s.id === id)?.name ?? null,
      },
      types: { outputTypeOf: () => null, symbol: () => null },
    });
    const random = seededRandom(0x13a);
    for (let round = 0; round < 500; round++) {
      const list = Array.from({ length: Math.floor(random() * 25) }, () =>
        randomToken(random, false),
      );
      const lexed = lexSlot(tokensDisplay(list), SCOPE);
      expect(lexed.tokens, tokensDisplay(list)).toEqual(list);
      expect(lexed.draft).toBe(false);
    }
  });

  it('gives back any token list from its slot text, with spans that match', () => {
    const random = seededRandom(0x13b);
    for (let round = 0; round < 500; round++) {
      const list = Array.from({ length: Math.floor(random() * 25) }, () =>
        randomToken(random, true),
      );
      list.push({ ref: 'sym_red' }, { ref: 'sym_p' }, { op: '.' }, { ref: 'sym_x' });
      const { text, spans } = slotText(list, SCOPE);
      const lexed = lexSlot(text, SCOPE);
      expect(lexed.tokens, text).toEqual(list);
      expect(lexed.spans).toEqual(spans);
    }
  });

  it('never throws on random text, and makes at most 512 tokens a file may hold', () => {
    const random = seededRandom(0x13c);
    const alphabet = [
      'a',
      'p',
      'x',
      ' ',
      '"',
      "'",
      '\\',
      '.',
      ':',
      '1',
      'e',
      '+',
      '-',
      '(',
      ')',
      '/',
      '*',
      '\n',
      '\u0000',
      '\u202e',
      '\ud800',
      'é',
      '😀',
      'std',
      '::',
      'u8',
      '_',
    ];
    for (let round = 0; round < 500; round++) {
      const length = round === 0 ? 5000 : Math.floor(random() * 300);
      let text = '';
      for (let index = 0; index < length; index++) {
        text += pick(random, alphabet);
      }
      const scope = round % 2 === 0 ? STD : WITH_NAMESPACES;
      for (const mode of ['slot', 'line'] as const) {
        const lexed = lexSlot(text, scope, mode);
        expect(lexed.tokens.length).toBeLessThanOrEqual(MAX_EXPR_TOKENS);
        expect(lexed.spans).toHaveLength(lexed.tokens.length);
        expect(lexed.tokens.every(isTokenJson), text).toBe(true);
        expect(lexed.draft).toBe(lexed.tokens.some((token) => 'text' in token));
        let previous = 0;
        for (const [start, end] of lexed.spans) {
          expect(start).toBeGreaterThanOrEqual(previous);
          expect(end).toBeGreaterThan(start);
          expect(end).toBeLessThanOrEqual(text.length);
          previous = end;
        }
      }
    }
  });

  it('uses the same keyword list as the analyser (b2c-ir KEYWORDS)', () => {
    const files = import.meta.glob('../../../../crates/b2c-ir/src/text.rs', {
      query: '?raw',
      import: 'default',
      eager: true,
    });
    const source = Object.values(files)[0] ?? '';
    const start = source.indexOf('const KEYWORDS: &[&str] = &[');
    expect(start).toBeGreaterThanOrEqual(0);
    const list = [...source.slice(start, source.indexOf('];', start)).matchAll(/"([^"]*)"/g)].map(
      (match) => match[1] ?? '',
    );
    expect([...CPP_KEYWORDS].sort()).toEqual(list.sort());
  });
});
