/**
 * Quick Insert's statements read by the compiler core (docs/plans/m3-contracts/expr-slots.md §2.4):
 * each answer built into its block with the right fields and slots, the editor's own checks, the
 * explanation and its span, and the cases W4's `parseLine.test.ts` read, against the real core's
 * `quickLine` (skipped without a build unless `B2C_REQUIRE_WASM` is set).
 */
import type { CoreWasm, SymbolInfo } from '@blocks2cpp/b2c-core-wasm';
import { beforeAll, describe, expect, it } from 'vitest';

import type { EditorMode } from '../gating';
import { realCoreOrSkip, setUpToolboxBlocks, symbolFixture } from '../toolbox/testing';
import { looksLikeStatement, readLine, type LineAnswer, type LineScope } from './line';

const core: CoreWasm | null = await realCoreOrSkip();

beforeAll(() => {
  setUpToolboxBlocks();
});

const SYMBOLS: SymbolInfo[] = [
  symbolFixture('s_x', 'x'),
  symbolFixture('s_y', 'y'),
  symbolFixture('s_ok', 'running', { type: 'bool' }),
  symbolFixture('s_name', 'name', { type: 'std::string' }),
  symbolFixture('s_v', 'v', { type: { 'std::vector': 'int' } }),
  symbolFixture('s_m', 'ages', { type: { 'std::map': ['std::string', 'int'] } }),
  symbolFixture('s_p', 'p', { type: { ref: 's_P' } }),
  symbolFixture('s_P', 'Point', {
    kind: 'struct',
    fields: ['s_px'],
    comparable: false,
    printable: false,
  }),
  symbolFixture('s_px', 'px', { kind: 'field', owner: 's_P' }),
  symbolFixture('s_f', 'area', { kind: 'function', params: [], returns: 'int' }),
  symbolFixture('s_g', 'greet', {
    kind: 'function',
    params: ['s_who', 's_count'],
    returns: 'void',
  }),
  symbolFixture('s_who', 'who', { kind: 'parameter', mode: 'copy', type: 'std::string' }),
  symbolFixture('s_count', 'count', { kind: 'parameter', mode: 'copy' }),
];

const BEGINNER: EditorMode = {
  labels: 'friendly',
  showAdvanced: false,
  standard: 'c++20',
  toolchain: null,
};

function scope(overrides: Partial<LineScope> = {}): LineScope {
  return { symbols: SYMBOLS, stdVisible: false, mode: null, ...overrides };
}

/** What `line` reads as, with the real core. */
function answer(line: string, overrides: Partial<LineScope> = {}): LineAnswer | null {
  return readLine(line, scope(overrides), (request) => {
    if (core === null) {
      throw new Error('no compiler core');
    }
    return core.quickLine(request);
  });
}

/** A line's block: its type, fields, declarations, mutator state and each input's tokens. */
function read(line: string, overrides: Partial<LineScope> = {}) {
  const found = answer(line, overrides);
  if (!found?.ok) {
    return found;
  }
  const { item } = found;
  const inputs: Record<string, unknown> = {};
  for (const [name, input] of Object.entries(item.inputs ?? {})) {
    const state = (input as { shadow?: { extraState?: { tokens?: unknown } } }).shadow;
    inputs[name] = state?.extraState?.tokens;
  }
  return {
    type: item.type,
    fields: item.fields,
    declares: item.declares,
    extra: item.extraState as unknown,
    inputs,
    title: found.title,
    body: found.body,
  };
}

/** Why `line` gives no block: its message and the characters it marks. */
function why(
  line: string,
  overrides: Partial<LineScope> = {},
): { message: string; marked: string } {
  const found = answer(line, overrides);
  if (found === null || found.ok) {
    throw new Error(`${line}: ${JSON.stringify(found)}`);
  }
  return { message: found.message, marked: line.slice(found.span[0], found.span[1]) };
}

describe.skipIf(core === null)('lines read by the core', () => {
  it('declare a variable (W4’s cases)', () => {
    expect(read('int total = 5')).toMatchObject({
      type: 'var.declare',
      fields: { TYPE: 'int', CONST: false },
      declares: { NAME: 'total' },
      inputs: { VALUE: [{ num: '5' }] },
      title: 'create total',
      body: null,
    });
    expect(read('string name2;', { stdVisible: true })).toMatchObject({
      fields: { TYPE: 'std::string' },
      declares: { NAME: 'name2' },
    });
    expect(read('const std::vector<int> w = {1, 2}')).toMatchObject({
      fields: { TYPE: '{"std::vector":"int"}', CONST: true },
      inputs: { VALUE: [{ op: '{' }, { num: '1' }, { op: ',' }, { num: '2' }, { op: '}' }] },
    });
    expect(read('Point q')).toMatchObject({ fields: { TYPE: '{"ref":"s_P"}' } });
    // A name C++ does not take, and an unknown name in the value, explain themselves.
    expect(why('int 9lives = 1')).toEqual({
      message: "`9lives` can't be used as a name: a name must start with a letter (A–Z or a–z).",
      marked: '9lives',
    });
    expect(why('int total = z').marked).toBe('z');
  });

  it('set and change a variable, a field or an item (W4’s cases)', () => {
    expect(read('x = y + 1')).toMatchObject({
      type: 'var.set',
      fields: { VAR: { ref: 's_x' } },
      inputs: { VALUE: [{ ref: 's_y' }, { op: '+' }, { num: '1' }] },
      title: 'set x',
    });
    expect(read('x += 2')).toMatchObject({
      type: 'var.change',
      fields: { VAR: { ref: 's_x' }, OP: 'add' },
      inputs: { BY: [{ num: '2' }] },
      title: 'change x',
    });
    expect(read('x %= 3')).toMatchObject({ fields: { OP: 'mod' } });
    expect(read('x++')).toMatchObject({ fields: { OP: 'add' }, inputs: { BY: [{ num: '1' }] } });
    expect(read('--x')).toMatchObject({ fields: { OP: 'sub' } });
    expect(read('name += "!"')).toMatchObject({ fields: { OP: 'append' } });
    expect(read('p.px = 3')).toMatchObject({
      type: 'type.set_field',
      fields: { VAR: { ref: 's_p' }, MEMBER: { ref: 's_px' } },
      inputs: { VALUE: [{ num: '3' }] },
      title: 'set px of p',
    });
    expect(read('v[0] = 3')).toMatchObject({
      type: 'coll.set_item',
      fields: { LIST: { ref: 's_v' }, CHECKED: false },
      inputs: { INDEX: [{ num: '0' }], VALUE: [{ num: '3' }] },
    });
    expect(why('z = 1')).toMatchObject({ marked: 'z' });
    expect(why('x == 1').message).toMatch(/^This line is a value, not a statement/u);
    // A reference of the wrong kind: the editor's check.
    expect(why('area = 3')).toEqual({
      message: '`area` is a function, not a variable.',
      marked: 'area',
    });
  });

  it('give change’s bitwise forms only where the mode offers them', () => {
    expect(read('x <<= 1')).toMatchObject({ fields: { OP: 'shl' } });
    expect(why('x <<= 1', { mode: BEGINNER }).message).toMatch(/Show advanced blocks/u);
    expect(read('x += 1', { mode: BEGINNER })).toMatchObject({ fields: { OP: 'add' } });
  });

  it('print, the Friendly way and with cout (W4’s cases)', () => {
    expect(read('print "hi", x')).toMatchObject({
      type: 'io.print',
      fields: { NEWLINE: true, STREAM: 'out' },
      extra: { itemCount: 2 },
      inputs: { ITEM0: [{ str: 'hi' }], ITEM1: [{ ref: 's_x' }] },
    });
    expect(read('cout << "a, b" << x << endl')).toMatchObject({
      fields: { NEWLINE: true },
      inputs: { ITEM0: [{ str: 'a, b' }], ITEM1: [{ ref: 's_x' }] },
    });
    expect(read('std::cout << x')).toMatchObject({ fields: { NEWLINE: false } });
    const many = `print ${Array.from({ length: 33 }, (_, index) => String(index)).join(', ')}`;
    expect(why(many).message).toMatch(/at most 32/u);
  });

  it('read loops, conditions, return, break and continue (W4’s cases)', () => {
    expect(read('repeat 10')).toMatchObject({
      type: 'control.repeat',
      inputs: { TIMES: [{ num: '10' }] },
      body: 'BODY',
    });
    expect(read('repeat 3 times')).toMatchObject({ inputs: { TIMES: [{ num: '3' }] } });
    expect(read('while running')).toMatchObject({
      type: 'control.while',
      inputs: { COND: [{ ref: 's_ok' }] },
    });
    expect(read('if (x > 3)')).toMatchObject({
      type: 'control.if',
      inputs: { COND0: [{ ref: 's_x' }, { op: '>' }, { num: '3' }] },
      body: 'DO0',
    });
    // The outer brackets go only when they are one pair around the whole condition.
    expect(read('if (x > 1) && (y < 2)')).toMatchObject({
      inputs: {
        COND0: [
          { op: '(' },
          { ref: 's_x' },
          { op: '>' },
          { num: '1' },
          { op: ')' },
          { op: '&&' },
          { op: '(' },
          { ref: 's_y' },
          { op: '<' },
          { num: '2' },
          { op: ')' },
        ],
      },
    });
    expect(read('if ((x > 1))')).toMatchObject({
      inputs: { COND0: [{ op: '(' }, { ref: 's_x' }, { op: '>' }, { num: '1' }, { op: ')' }] },
    });
    // Unbalanced brackets explain themselves, marking the bracket.
    expect(why('if x > 1)').marked).toBe(')');
    expect(read('return x')).toMatchObject({ type: 'func.return' });
    expect(read('return')).toMatchObject({ type: 'func.return' });
    expect(read('break;')).toMatchObject({ type: 'control.break', title: 'leave loop' });
    expect(read('continue')).toMatchObject({ type: 'control.continue' });
  });

  it('read counting loops and for-each', () => {
    expect(read('for (int i = 0; i < 10; ++i)')).toMatchObject({
      type: 'control.for_range',
      declares: { VAR: 'i' },
      fields: { DIRECTION: 'to' },
      inputs: { FROM: [{ num: '0' }], TO: [{ num: '10' }] },
      title: 'for i',
      body: 'BODY',
    });
    expect(read('for k = 10 down to 0 step 2')).toMatchObject({
      fields: { DIRECTION: 'down_to' },
      inputs: { STEP: [{ num: '2' }] },
    });
    expect(read('for (const auto& item : v)')).toMatchObject({
      type: 'coll.for_each',
      declares: { ITEM: 'item' },
      fields: { MODE: 'read_only' },
      inputs: { LIST: [{ ref: 's_v' }] },
    });
    expect(read('for (auto& [k, n] : ages)')).toMatchObject({
      type: 'coll.for_each_pair',
      fields: { MAP: { ref: 's_m' } },
      declares: { KEY: 'k', VALUE: 'n' },
    });
    expect(why('for (int i = 0; i > 10; ++i)').message).toMatch(/^A counting loop is/u);
  });

  it('call functions and the collection blocks', () => {
    expect(read('greet("Ada", 3)')).toMatchObject({
      type: 'func.call_stmt',
      fields: { FUNC: { ref: 's_g' } },
      extra: { argCount: 2 },
      inputs: { ARG0: [{ str: 'Ada' }], ARG1: [{ num: '3' }] },
      title: 'call greet',
    });
    expect(read('v.push_back(3)')).toMatchObject({
      type: 'coll.add',
      fields: { LIST: { ref: 's_v' } },
      inputs: { VALUE: [{ num: '3' }] },
      title: 'add to v',
    });
    expect(read('std::ranges::sort(v)')).toMatchObject({
      type: 'coll.sort',
      fields: { LIST: { ref: 's_v' }, ORDER: 'ascending' },
    });
    expect(why('v.reserve(10)')).toEqual({
      message: 'No block calls `v.reserve`; the generic member block comes with library packs.',
      marked: 'reserve',
    });
    expect(why('x(1)')).toEqual({ message: '`x` is a variable, not a function.', marked: 'x' });
  });

  it('explain a name that several entities share, as a slot does (B2C-E0216)', () => {
    const symbols = [
      ...SYMBOLS,
      symbolFixture('s_max', 'max', { kind: 'function', params: [], returns: 'int' }),
    ];
    expect(why('x = max()', { symbols, stdVisible: true })).toEqual({
      message:
        "`max` could mean `::max` or `std::max`: both are visible here, so C++ can't tell which one you mean. Write the one you mean.",
      marked: 'max',
    });
    // Written in full, each is read; without std the user's is the only one.
    expect(
      read('x = ::max()', { symbols, stdVisible: true, namespaceOf: () => null }),
    ).toMatchObject({
      type: 'var.set',
      inputs: { VALUE: [{ ref: 's_max' }, { op: '(' }, { op: ')' }] },
    });
    expect(read('x = max()', { symbols })).toMatchObject({
      type: 'var.set',
      inputs: { VALUE: [{ ref: 's_max' }, { op: '(' }, { op: ')' }] },
    });
    // A new variable of the name is no reference.
    expect(read('int max = 1', { symbols, stdVisible: true })).toMatchObject({
      type: 'var.declare',
    });
  });

  it('give nothing for an empty line, and explain an overlong one', () => {
    expect(answer('')).toBeNull();
    expect(answer('   ')).toBeNull();
    expect(why('x'.repeat(300)).message).toMatch(/up to 200 characters/u);
    // Without a core there is nothing to say.
    expect(readLine('x = 1', scope(), () => null)).toBeNull();
  });
});

describe('what looks like a statement', () => {
  it('is a line with a statement’s operator or word, not a search', () => {
    for (const text of ['x = = 1', 'int x', 'for (', 'v.push_back(3)', 'if x', 'a << b']) {
      expect(looksLikeStatement(text), text).toBe(true);
    }
    for (const text of ['print', 'sqrt', 'list of', 'hello world', 'if']) {
      expect(looksLikeStatement(text), text).toBe(false);
    }
  });
});
