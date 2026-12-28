/**
 * *Expand into blocks* (docs/plans/m3-contracts/expr-slots.md §2.3) with the real core's
 * `slot_parse`: each row of the mapping table, leaves kept as slots, nodes with no block kept as
 * tokens, when it is not offered, one undo step, the default shadow under the new block, the
 * keyboard focus and the announcement.
 */
import type { CoreWasm, InputValue, SymbolInfo, TokenJson } from '@blocks2cpp/b2c-core-wasm';
import { readExprShadow, resetEditorServices } from '@blocks2cpp/blockly-ext';
import * as Blockly from 'blockly/core';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import * as keyboard from '../keyboard/plugin';
import { eventsDelivered } from '../keyboard/testing';
import { disposeWorkspaces } from '../sync/testing';
import { realCoreOrSkip, setUpToolboxBlocks } from '../toolbox/testing';
import { canExpand, expandPlan, expandSlot, expandedText } from './expand';
import {
  T,
  blk,
  installSlotServices,
  itemOf,
  nested,
  printOn,
  slot,
  slotCanvas,
  slotSymbols,
  withoutIds,
} from './testing';

const core: CoreWasm | null = await realCoreOrSkip();
let symbols: readonly SymbolInfo[] = [];

beforeAll(() => {
  setUpToolboxBlocks();
  if (core !== null) {
    symbols = slotSymbols(core);
  }
});

afterEach(() => {
  resetEditorServices();
  disposeWorkspaces();
});

const { num, str, chr, kw, op, ref } = T;

/** A canvas with a *print* whose slot holds `item`. */
function canvas(item: InputValue) {
  if (core === null) {
    throw new Error('no core');
  }
  installSlotServices(core, symbols);
  const workspace = slotCanvas();
  const print = printOn(workspace, item);
  const shadow = print.getInputTargetBlock('ITEM0');
  if (shadow === null) {
    throw new Error('the slot has no shadow');
  }
  return { workspace, print, shadow };
}

/** What the slot holding `tokens` expands into, as the project stores the print's item. */
function expanded(...tokens: TokenJson[]): unknown {
  const { print, shadow } = canvas(slot(...tokens));
  expect(expandSlot(shadow)).not.toBeNull();
  return withoutIds(itemOf(print));
}

const a = ref('s_a');
const b = ref('s_b');
const d = ref('s_d');
const s = ref('s_s');
const t = ref('s_t');
const ok = ref('s_ok');
const on = ref('s_on');
const v = ref('s_v');
const m = ref('s_m');
const p = ref('s_p');

describe.skipIf(core === null)('Expand into blocks', () => {
  it.each([
    ['a number', [num('5')], blk('math.number', { VALUE: '5' })],
    ['a number with its sign', [op('-'), num('5')], blk('math.number', { VALUE: '-5' })],
    ['a signed number token', [num('-2.5')], blk('math.number', { VALUE: '-2.5' })],
    ['text', [str('hi')], blk('text.literal', { VALUE: 'hi' })],
    ['a character', [chr('z')], blk('text.char', { VALUE: 'z' })],
    ['true or false', [kw('false')], blk('logic.boolean', { VALUE: 'false' })],
    ['a variable', [a], blk('var.get', { VAR: a })],
    [
      'an enumerator',
      [ref('s_C_red')],
      blk('type.enum_value', { ENUM: { ref: 's_C' }, VALUE: { ref: 's_C_red' } }),
    ],
    [
      'a call of a function',
      [ref('s_f'), op('('), num('3'), op(')')],
      blk('func.call', { FUNC: { ref: 's_f' } }, { ARG0: slot(num('3')) }, { argCount: 1 }),
    ],
    [
      'a call without arguments',
      [ref('s_g'), op('('), op(')')],
      blk('func.call', { FUNC: { ref: 's_g' } }, {}, { argCount: 0 }),
    ],
  ])('makes %s its block', (_what, tokens, block) => {
    expect(expanded(...tokens)).toEqual(nested(block));
  });

  it.each([
    ['+', 'add'],
    ['-', 'sub'],
    ['*', 'mul'],
    ['/', 'div'],
    ['%', 'mod'],
  ])('makes %s on numbers arithmetic (%s)', (symbol, option) => {
    expect(expanded(a, op(symbol), num('2'))).toEqual(
      nested(blk('math.arithmetic', { OP: option }, { A: slot(a), B: slot(num('2')) })),
    );
  });

  it('makes + on text a join, a chain of them one join', () => {
    expect(expanded(s, op('+'), t)).toEqual(
      nested(blk('text.join', {}, { ITEM0: slot(s), ITEM1: slot(t) }, { itemCount: 2 })),
    );
    expect(expanded(s, op('+'), str(' and '), op('+'), ref('s_g'), op('('), op(')'))).toEqual(
      nested(
        blk(
          'text.join',
          {},
          {
            ITEM0: slot(s),
            ITEM1: slot(str(' and ')),
            ITEM2: nested(blk('func.call', { FUNC: { ref: 's_g' } }, {}, { argCount: 0 })),
          },
          { itemCount: 3 },
        ),
      ),
    );
  });

  it('keeps a join in parentheses a join of its own', () => {
    expect(expanded(op('('), s, op('+'), t, op(')'), op('+'), s)).toEqual(
      nested(
        blk(
          'text.join',
          {},
          {
            ITEM0: nested(
              blk('text.join', {}, { ITEM0: slot(s), ITEM1: slot(t) }, { itemCount: 2 }),
            ),
            ITEM1: slot(s),
          },
          { itemCount: 2 },
        ),
      ),
    );
  });

  it.each([
    ['<', 'lt'],
    ['<=', 'le'],
    ['>', 'gt'],
    ['>=', 'ge'],
    ['==', 'eq'],
    ['!=', 'ne'],
  ])('makes %s a comparison (%s)', (symbol, option) => {
    expect(expanded(a, op(symbol), b)).toEqual(
      nested(blk('math.compare', { OP: option }, { A: slot(a), B: slot(b) })),
    );
  });

  it('makes && and || and/or, a chain of one operator one block', () => {
    expect(expanded(ok, op('&&'), on)).toEqual(
      nested(
        blk(
          'logic.operation',
          { OP: 'and' },
          { ITEM0: slot(ok), ITEM1: slot(on) },
          { itemCount: 2 },
        ),
      ),
    );
    expect(expanded(ok, op('||'), on, op('||'), kw('true'))).toEqual(
      nested(
        blk(
          'logic.operation',
          { OP: 'or' },
          { ITEM0: slot(ok), ITEM1: slot(on), ITEM2: slot(kw('true')) },
          { itemCount: 3 },
        ),
      ),
    );
    // `a || b && c`: the && binds tighter, so it is a block inside the or.
    expect(expanded(ok, op('||'), on, op('&&'), ok)).toEqual(
      nested(
        blk(
          'logic.operation',
          { OP: 'or' },
          {
            ITEM0: slot(ok),
            ITEM1: nested(
              blk(
                'logic.operation',
                { OP: 'and' },
                { ITEM0: slot(on), ITEM1: slot(ok) },
                { itemCount: 2 },
              ),
            ),
          },
          { itemCount: 2 },
        ),
      ),
    );
  });

  it('makes ! a not, and ?: a ternary', () => {
    expect(expanded(op('!'), ok)).toEqual(nested(blk('logic.not', {}, { A: slot(ok) })));
    expect(expanded(ok, op('?'), num('1'), op(':'), num('2'))).toEqual(
      nested(
        blk('logic.ternary', {}, { COND: slot(ok), THEN: slot(num('1')), ELSE: slot(num('2')) }),
      ),
    );
  });

  it('makes [ ] and .at item of a list or map, letter of a text', () => {
    expect(expanded(v, op('['), num('0'), op(']'))).toEqual(
      nested(blk('coll.item', { LIST: v, CHECKED: false }, { INDEX: slot(num('0')) })),
    );
    expect(expanded(v, op('.'), kw('at'), op('('), b, op(')'))).toEqual(
      nested(blk('coll.item', { LIST: v }, { INDEX: slot(b) })),
    );
    expect(expanded(m, op('['), s, op(']'))).toEqual(
      nested(blk('coll.item', { LIST: m, CHECKED: false }, { INDEX: slot(s) })),
    );
    for (const tokens of [
      [s, op('['), num('0'), op(']')],
      [s, op('.'), kw('at'), op('('), num('0'), op(')')],
    ]) {
      expect(expanded(...tokens)).toEqual(
        nested(blk('text.letter', {}, { INDEX: slot(num('0')), TEXT: slot(s) })),
      );
    }
  });

  it('makes .size(), .length() and .empty() length of and is empty', () => {
    expect(expanded(v, op('.'), kw('size'), op('('), op(')'))).toEqual(
      nested(blk('coll.length', { LIST: v })),
    );
    for (const member of ['size', 'length']) {
      expect(expanded(s, op('.'), kw(member), op('('), op(')'))).toEqual(
        nested(blk('text.length', {}, { TEXT: slot(s) })),
      );
    }
    expect(expanded(v, op('.'), kw('empty'), op('('), op(')'))).toEqual(
      nested(blk('coll.is_empty', { LIST: v })),
    );
  });

  it('makes a field of a struct of, a cast convert and braces list of', () => {
    expect(expanded(p, op('.'), ref('s_P_x'))).toEqual(
      nested(blk('type.field', { MEMBER: { ref: 's_P_x' } }, { OBJ: slot(p) })),
    );
    expect(
      expanded(kw('static_cast'), op('<'), kw('double'), op('>'), op('('), a, op(')')),
    ).toEqual(nested(blk('math.convert', { TO: 'double' }, { VALUE: slot(a) })));
    expect(expanded(op('{'), num('1'), op(','), b, op('}'))).toEqual(
      nested(blk('coll.list_of', {}, { ITEM0: slot(num('1')), ITEM1: slot(b) }, { itemCount: 2 })),
    );
  });

  it.each([
    ['std::sqrt', [d], blk('math.fn', { FN: 'sqrt' }, { VALUE: slot(d) })],
    ['std::floor', [d], blk('math.fn', { FN: 'floor' }, { VALUE: slot(d) })],
    ['std::abs', [a], blk('math.abs', {}, { VALUE: slot(a) })],
    [
      'std::pow',
      [d, num('2')],
      blk('math.fn_two', { FN: 'pow' }, { A: slot(d), B: slot(num('2')) }),
    ],
    ['std::hypot', [a, b], blk('math.fn_two', { FN: 'hypot' }, { A: slot(a), B: slot(b) })],
    ['std::min', [a, b], blk('math.minmax', { FN: 'min' }, { A: slot(a), B: slot(b) })],
    ['std::max', [a, b], blk('math.minmax', { FN: 'max' }, { A: slot(a), B: slot(b) })],
    [
      'std::clamp',
      [a, num('0'), num('9')],
      blk('math.clamp', {}, { VALUE: slot(a), LOW: slot(num('0')), HIGH: slot(num('9')) }),
    ],
    ['std::to_string', [a], blk('text.as_text', {}, { VALUE: slot(a) })],
    ['std::stoi', [s], blk('text.to_number', { TO: 'int' }, { TEXT: slot(s) })],
    ['std::stod', [s], blk('text.to_number', { TO: 'double' }, { TEXT: slot(s) })],
  ])('makes %s its block', (name, args, block) => {
    const tokens: TokenJson[] = [kw(name), op('(')];
    args.forEach((arg, index) => {
      if (index > 0) {
        tokens.push(op(','));
      }
      tokens.push(arg);
    });
    tokens.push(op(')'));
    expect(expanded(...tokens)).toEqual(nested(block));
  });

  it('builds nested blocks and keeps literals and variables as slots', () => {
    // a * (b + 1): two blocks (03 §3.4's example, the E2E flow's).
    expect(expanded(a, op('*'), op('('), b, op('+'), num('1'), op(')'))).toEqual(
      nested(
        blk(
          'math.arithmetic',
          { OP: 'mul' },
          {
            A: slot(a),
            B: nested(blk('math.arithmetic', { OP: 'add' }, { A: slot(b), B: slot(num('1')) })),
          },
        ),
      ),
    );
  });

  it('keeps a node with no block as tokens in its parent’s input, without its parentheses', () => {
    expect(expanded(a, op('+'), op('('), b, op('<<'), num('2'), op(')'))).toEqual(
      nested(blk('math.arithmetic', { OP: 'add' }, { A: slot(a), B: slot(b, op('<<'), num('2')) })),
    );
    expect(expanded(op('-'), a, op('*'), num('2'))).toEqual(
      nested(blk('math.arithmetic', { OP: 'mul' }, { A: slot(op('-'), a), B: slot(num('2')) })),
    );
    expect(expanded(op('~'), a, op('=='), num('0'))).toEqual(
      nested(blk('math.compare', { OP: 'eq' }, { A: slot(op('~'), a), B: slot(num('0')) })),
    );
    // Text and a character: no block adds them as C++ does.
    expect(expanded(s, op('+'), ref('s_c'), op('=='), t)).toEqual(
      nested(blk('math.compare', { OP: 'eq' }, { A: slot(s, op('+'), ref('s_c')), B: slot(t) })),
    );
    // A member call on something that is not a variable.
    expect(
      expanded(
        op('('),
        ref('s_names'),
        op(')'),
        op('.'),
        kw('size'),
        op('('),
        op(')'),
        op('>'),
        num('0'),
      ),
    ).toEqual(
      nested(
        blk(
          'math.compare',
          { OP: 'gt' },
          {
            A: slot(op('('), ref('s_names'), op(')'), op('.'), kw('size'), op('('), op(')')),
            B: slot(num('0')),
          },
        ),
      ),
    );
  });

  it.each([
    ['a shift', [a, op('<<'), num('1')]],
    ['a unary minus on a variable', [op('-'), a]],
    ['text plus a character', [s, op('+'), ref('s_c')]],
    [
      'a cast to char (convert offers int and double)',
      [kw('static_cast'), op('<'), kw('char'), op('>'), op('('), a, op(')')],
    ],
    ['a function named without a call', [ref('s_f')]],
    ['a member function no block writes', [v, op('.'), kw('front'), op('('), op(')')]],
    ['a set indexed', [ref('s_st'), op('['), num('0'), op(']')]],
  ])('is not offered for %s, whose root has no block', (_what, tokens) => {
    const { shadow } = canvas(slot(...tokens));
    expect(canExpand(shadow)).toBe(false);
    expect(expandSlot(shadow)).toBeNull();
  });

  it('is not offered for a draft or a slot that does not parse', () => {
    expect(canExpand(canvas({ expr: [a, op('+'), num('1')], draft: true }).shadow)).toBe(false);
    expect(canExpand(canvas(slot(a, op('+'))).shadow)).toBe(false);
    expect(canExpand(canvas(slot({ text: 'scroe' })).shadow)).toBe(false);
  });

  it('is not offered on a canvas that cannot be edited', () => {
    const { workspace, shadow } = canvas(slot(a, op('+'), num('1')));
    expect(canExpand(shadow)).toBe(true);
    workspace.setIsReadOnly(true);
    expect(canExpand(shadow)).toBe(false);
  });

  it('gives each block a new ID', () => {
    const { shadow } = canvas(slot(a, op('*'), op('('), b, op('+'), num('1'), op(')')));
    const plan = expandPlan(shadow);
    const inner = plan?.inputs?.['B'];
    expect(plan?.id).toMatch(/^blk_[0-9A-Za-z]{17}$/);
    expect(inner !== undefined && 'block' in inner ? inner.block.id : '').toMatch(/^blk_/);
    expect(expandPlan(shadow)?.id).not.toBe(plan?.id);
  });

  it('is one undo step, and redo makes it again', async () => {
    const { workspace, print, shadow } = canvas(
      slot(a, op('*'), op('('), b, op('+'), num('1'), op(')')),
    );
    const before = withoutIds(itemOf(print));
    workspace.clearUndo();
    expandSlot(shadow);
    const after = withoutIds(itemOf(print));
    await eventsDelivered();
    workspace.undo(false);
    expect(withoutIds(itemOf(print))).toEqual(before);
    expect(workspace.getAllBlocks(false).filter((block) => !block.isShadow())).toHaveLength(1);
    expect(workspace.getUndoStack()).toHaveLength(0);
    workspace.undo(true);
    expect(withoutIds(itemOf(print))).toEqual(after);
    workspace.undo(false);
    expect(withoutIds(itemOf(print))).toEqual(before);
  });

  it('leaves the input’s catalog default under the new block', () => {
    const { print, shadow } = canvas(slot(a, op('+'), num('1')));
    const root = expandSlot(shadow);
    root?.unplug();
    const left = print.getInputTargetBlock('ITEM0');
    // io.print's ITEM default.
    expect(left === null ? null : readExprShadow(left)).toEqual({
      tokens: [{ str: 'Hello, world!' }],
      draft: false,
      absent: true,
    });
  });

  it('gives the new block the keyboard focus and announces how many blocks it made', () => {
    const announce = vi.spyOn(keyboard, 'announceOn');
    const { workspace, shadow } = canvas(slot(a, op('*'), op('('), b, op('+'), num('1'), op(')')));
    const root = expandSlot(shadow);
    expect(Blockly.getFocusManager().getFocusedNode()).toBe(root);
    expect(announce).toHaveBeenCalledWith(workspace, 'Expanded into 2 blocks');
    expect(expandedText(1)).toBe('Expanded into 1 block');
  });
});
