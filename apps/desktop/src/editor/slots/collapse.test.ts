/**
 * *Collapse to text* (docs/plans/m3-contracts/expr-slots.md §2.3, decision EXP-11) with the real
 * core's `slot_parse`: each row of the mapping table written as tokens, the parentheses precedence
 * needs and no others, each case where it is not offered, one undo step, the keyboard focus and
 * the announcement.
 */
import type {
  BdmBlock,
  CoreWasm,
  InputValue,
  SymbolInfo,
  TokenJson,
} from '@blocks2cpp/b2c-core-wasm';
import { catalogBlock, readExprShadow, resetEditorServices } from '@blocks2cpp/blockly-ext';
import * as Blockly from 'blockly/core';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import * as keyboard from '../keyboard/plugin';
import { eventsDelivered } from '../keyboard/testing';
import { buildBlockTree } from '../sync/bdmToWorkspace';
import { disposeWorkspaces } from '../sync/testing';
import { realCoreOrSkip, setUpToolboxBlocks } from '../toolbox/testing';
import { COLLAPSED_TEXT, canCollapse, collapseBlock, collapsePlan } from './collapse';
import { keepsSomething } from './mapping';
import {
  T,
  installSlotServices,
  itemOf,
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
const a = ref('s_a');
const b = ref('s_b');
const d = ref('s_d');
const s = ref('s_s');
const t = ref('s_t');
const ok = ref('s_ok');
const on = ref('s_on');
const v = ref('s_v');
const p = ref('s_p');

let ids = 0;

/** A block for the test's trees, with an ID of its own. */
function node(
  type: string,
  fields: Readonly<Record<string, unknown>> = {},
  inputs: Readonly<Record<string, InputValue>> = {},
  extra?: Readonly<Record<string, number>>,
): BdmBlock {
  ids += 1;
  return {
    id: `b_${String(ids)}`,
    type,
    v: 1,
    ...(extra === undefined ? {} : { extra: { ...extra } }),
    ...(Object.keys(fields).length === 0
      ? {}
      : { fields: fields as NonNullable<BdmBlock['fields']> }),
    ...(Object.keys(inputs).length === 0 ? {} : { inputs: { ...inputs } }),
  };
}

const into = (block: BdmBlock): InputValue => ({ block });

/** A canvas with a *print* holding `block`; returns the print and the block on the canvas. */
function canvas(block: BdmBlock) {
  if (core === null) {
    throw new Error('no core');
  }
  installSlotServices(core, symbols);
  const workspace = slotCanvas();
  const print = printOn(workspace, into(block));
  const root = print.getInputTargetBlock('ITEM0');
  if (root === null) {
    throw new Error('the block is not in the print');
  }
  return { workspace, print, root };
}

/** The tokens *Collapse* writes for `block`. */
function collapsed(block: BdmBlock): TokenJson[] | null {
  return collapsePlan(canvas(block).root);
}

describe.skipIf(core === null)('Collapse to text', () => {
  it.each([
    ['a number', node('math.number', { VALUE: '-2.5' }), [num('-2.5')]],
    ['text', node('text.literal', { VALUE: 'a "b"' }), [str('a "b"')]],
    ['a character', node('text.char', { VALUE: 'z' }), [chr('z')]],
    ['true or false', node('logic.boolean', { VALUE: 'false' }), [kw('false')]],
    ['a variable', node('var.get', { VAR: { ref: 's_a' } }), [a]],
    [
      'a call',
      node('func.call', { FUNC: { ref: 's_f' } }, { ARG0: slot(num('3')) }, { argCount: 1 }),
      [ref('s_f'), op('('), num('3'), op(')')],
    ],
    [
      'arithmetic',
      node('math.arithmetic', { OP: 'mod' }, { A: slot(a), B: slot(num('2')) }),
      [a, op('%'), num('2')],
    ],
    [
      'a join of text',
      node(
        'text.join',
        {},
        { ITEM0: slot(s), ITEM1: slot(str('-')), ITEM2: slot(t) },
        {
          itemCount: 3,
        },
      ),
      [s, op('+'), str('-'), op('+'), t],
    ],
    [
      'a comparison',
      node('math.compare', { OP: 'ge' }, { A: slot(a), B: slot(b) }),
      [a, op('>='), b],
    ],
    [
      'and',
      node(
        'logic.operation',
        { OP: 'and' },
        { ITEM0: slot(ok), ITEM1: slot(on) },
        {
          itemCount: 2,
        },
      ),
      [ok, op('&&'), on],
    ],
    [
      'or',
      node(
        'logic.operation',
        { OP: 'or' },
        { ITEM0: slot(ok), ITEM1: slot(on) },
        {
          itemCount: 2,
        },
      ),
      [ok, op('||'), on],
    ],
    ['not', node('logic.not', {}, { A: slot(ok) }), [op('!'), ok]],
    [
      'a ternary',
      node('logic.ternary', {}, { COND: slot(ok), THEN: slot(num('1')), ELSE: slot(num('2')) }),
      [ok, op('?'), num('1'), op(':'), num('2')],
    ],
    [
      'item of with .at',
      node('coll.item', { LIST: { ref: 's_v' } }, { INDEX: slot(num('0')) }),
      [v, op('.'), kw('at'), op('('), num('0'), op(')')],
    ],
    [
      'item of with unchecked [ ]',
      node('coll.item', { LIST: { ref: 's_v' }, CHECKED: false }, { INDEX: slot(num('0')) }),
      [v, op('['), num('0'), op(']')],
    ],
    [
      'letter of',
      node('text.letter', {}, { INDEX: slot(num('0')), TEXT: slot(s) }),
      [s, op('.'), kw('at'), op('('), num('0'), op(')')],
    ],
    [
      'length of a list',
      node('coll.length', { LIST: { ref: 's_v' } }),
      [v, op('.'), kw('size'), op('('), op(')')],
    ],
    [
      'length of a text',
      node('text.length', {}, { TEXT: slot(s) }),
      [s, op('.'), kw('length'), op('('), op(')')],
    ],
    [
      'is empty',
      node('coll.is_empty', { LIST: { ref: 's_v' } }),
      [v, op('.'), kw('empty'), op('('), op(')')],
    ],
    [
      'a field of',
      node('type.field', { MEMBER: { ref: 's_P_x' } }, { OBJ: slot(p) }),
      [p, op('.'), ref('s_P_x')],
    ],
    [
      'convert',
      node('math.convert', { TO: 'double' }, { VALUE: slot(a) }),
      [kw('static_cast'), op('<'), kw('double'), op('>'), op('('), a, op(')')],
    ],
    [
      'list of',
      node('coll.list_of', {}, { ITEM0: slot(num('1')), ITEM1: slot(b) }, { itemCount: 2 }),
      [op('{'), num('1'), op(','), b, op('}')],
    ],
    [
      'a math function',
      node('math.fn', { FN: 'cbrt' }, { VALUE: slot(d) }),
      [kw('std::cbrt'), op('('), d, op(')')],
    ],
    [
      'absolute value',
      node('math.abs', {}, { VALUE: slot(a) }),
      [kw('std::abs'), op('('), a, op(')')],
    ],
    [
      'power',
      node('math.fn_two', { FN: 'atan2' }, { A: slot(d), B: slot(num('1')) }),
      [kw('std::atan2'), op('('), d, op(','), num('1'), op(')')],
    ],
    [
      'smaller of',
      node('math.minmax', { FN: 'min' }, { A: slot(a), B: slot(b) }),
      [kw('std::min'), op('('), a, op(','), b, op(')')],
    ],
    [
      'kept between',
      node('math.clamp', {}, { VALUE: slot(a), LOW: slot(num('0')), HIGH: slot(num('9')) }),
      [kw('std::clamp'), op('('), a, op(','), num('0'), op(','), num('9'), op(')')],
    ],
    [
      'as text',
      node('text.as_text', {}, { VALUE: slot(a) }),
      [kw('std::to_string'), op('('), a, op(')')],
    ],
    [
      'text as a whole number',
      node('text.to_number', { TO: 'int' }, { TEXT: slot(s) }),
      [kw('std::stoi'), op('('), s, op(')')],
    ],
    [
      'text as a decimal',
      node('text.to_number', { TO: 'double' }, { TEXT: slot(s) }),
      [kw('std::stod'), op('('), s, op(')')],
    ],
  ])('writes %s as its C++', (_what, block, tokens) => {
    expect(collapsed(block)).toEqual(tokens);
  });

  it('takes the catalog default of an input the block leaves out', () => {
    // *absolute value of* shows -3 until its input is changed.
    expect(collapsed(node('math.abs'))).toEqual([kw('std::abs'), op('('), num('-3'), op(')')]);
  });

  it('writes the parentheses precedence needs and no others', () => {
    const sum = node('math.arithmetic', { OP: 'add' }, { A: slot(a), B: slot(num('1')) });
    expect(collapsed(node('math.arithmetic', { OP: 'mul' }, { A: into(sum), B: slot(b) }))).toEqual(
      [op('('), a, op('+'), num('1'), op(')'), op('*'), b],
    );
    const product = node('math.arithmetic', { OP: 'mul' }, { A: slot(a), B: slot(b) });
    expect(
      collapsed(node('math.arithmetic', { OP: 'add' }, { A: into(product), B: slot(num('1')) })),
    ).toEqual([a, op('*'), b, op('+'), num('1')]);
    const difference = node('math.arithmetic', { OP: 'sub' }, { A: slot(b), B: slot(num('1')) });
    expect(
      collapsed(node('math.arithmetic', { OP: 'sub' }, { A: slot(a), B: into(difference) })),
    ).toEqual([a, op('-'), op('('), b, op('-'), num('1'), op(')')]);
    const left = node('math.arithmetic', { OP: 'sub' }, { A: slot(a), B: slot(b) });
    expect(
      collapsed(node('math.arithmetic', { OP: 'sub' }, { A: into(left), B: slot(num('1')) })),
    ).toEqual([a, op('-'), b, op('-'), num('1')]);
    // A slot's own parentheses are left out where they are not needed, kept where they are.
    expect(
      collapsed(
        node(
          'math.arithmetic',
          { OP: 'add' },
          {
            A: slot(op('('), a, op('*'), b, op(')')),
            B: slot(op('('), b, op('-'), num('1'), op(')')),
          },
        ),
      ),
    ).toEqual([a, op('*'), b, op('+'), op('('), b, op('-'), num('1'), op(')')]);
    const compare = node('math.compare', { OP: 'lt' }, { A: slot(a), B: slot(b) });
    expect(collapsed(node('logic.not', {}, { A: into(compare) }))).toEqual([
      op('!'),
      op('('),
      a,
      op('<'),
      b,
      op(')'),
    ]);
    const choice = node(
      'logic.ternary',
      {},
      {
        COND: slot(ok),
        THEN: slot(num('1')),
        ELSE: slot(num('2')),
      },
    );
    expect(
      collapsed(node('math.arithmetic', { OP: 'add' }, { A: into(choice), B: slot(a) })),
    ).toEqual([op('('), ok, op('?'), num('1'), op(':'), num('2'), op(')'), op('+'), a]);
    const joined = node('text.join', {}, { ITEM0: slot(s), ITEM1: slot(t) }, { itemCount: 2 });
    expect(collapsed(node('text.length', {}, { TEXT: into(joined) }))).toEqual([
      op('('),
      s,
      op('+'),
      t,
      op(')'),
      op('.'),
      kw('length'),
      op('('),
      op(')'),
    ]);
  });

  it('writes a join or an and first in another one in parentheses, so Expand keeps both', () => {
    const inner = node('text.join', {}, { ITEM0: slot(s), ITEM1: slot(t) }, { itemCount: 2 });
    expect(
      collapsed(node('text.join', {}, { ITEM0: into(inner), ITEM1: slot(s) }, { itemCount: 2 })),
    ).toEqual([op('('), s, op('+'), t, op(')'), op('+'), s]);
    const both = node(
      'logic.operation',
      { OP: 'and' },
      { ITEM0: slot(ok), ITEM1: slot(on) },
      {
        itemCount: 2,
      },
    );
    expect(
      collapsed(
        node(
          'logic.operation',
          { OP: 'and' },
          { ITEM0: into(both), ITEM1: slot(ok) },
          {
            itemCount: 2,
          },
        ),
      ),
    ).toEqual([op('('), ok, op('&&'), on, op(')'), op('&&'), ok]);
    // An *and* first in an *or* needs none: && binds tighter.
    expect(
      collapsed(
        node(
          'logic.operation',
          { OP: 'or' },
          { ITEM0: into(both), ITEM1: slot(ok) },
          {
            itemCount: 2,
          },
        ),
      ),
    ).toEqual([ok, op('&&'), on, op('||'), ok]);
  });

  it.each([
    [
      'a block with a comment',
      () => ({
        ...node('math.arithmetic', { OP: 'add' }, { A: slot(a) }),
        comment: { text: 'why' },
      }),
    ],
    [
      'a disabled block inside',
      () =>
        node(
          'math.arithmetic',
          { OP: 'add' },
          {
            A: into({ ...node('math.abs', {}, { VALUE: slot(a) }), disabled: true }),
          },
        ),
    ],
    ['a collapsed block', () => ({ ...node('math.abs', {}, { VALUE: slot(a) }), collapsed: true })],
    [
      'a block the table has not (contains)',
      () => node('coll.contains', { LIST: { ref: 's_v' } }, { VALUE: slot(a) }),
    ],
    [
      'a block inside that the table has not',
      () =>
        node(
          'math.arithmetic',
          { OP: 'add' },
          {
            A: into(
              node(
                'text.part',
                {},
                { TEXT: slot(s), START: slot(num('0')), LENGTH: slot(num('1')) },
              ),
            ),
          },
        ),
    ],
    [
      'a draft slot inside',
      () =>
        node('math.arithmetic', { OP: 'add' }, { A: { expr: [{ text: 'scroe' }], draft: true } }),
    ],
    [
      'a slot inside that does not parse',
      () => node('math.arithmetic', { OP: 'add' }, { A: slot(a, op('+')) }),
    ],
    ['an empty input', () => node('func.call', { FUNC: { ref: 's_f' } }, {}, { argCount: 1 })],
    [
      'a join with a number in it',
      () => node('text.join', {}, { ITEM0: slot(s), ITEM1: slot(a) }, { itemCount: 2 }),
    ],
    [
      'a join with a character in it',
      () => node('text.join', {}, { ITEM0: slot(s), ITEM1: slot(ref('s_c')) }, { itemCount: 2 }),
    ],
    [
      'arithmetic on text',
      () => node('math.arithmetic', { OP: 'add' }, { A: slot(s), B: slot(t) }),
    ],
    [
      'item of on a text',
      () => node('coll.item', { LIST: { ref: 's_s' } }, { INDEX: slot(num('0')) }),
    ],
    [
      'item of on a set',
      () => node('coll.item', { LIST: { ref: 's_st' } }, { INDEX: slot(num('0')) }),
    ],
    ['convert to char', () => node('math.convert', { TO: 'char' }, { VALUE: slot(a) })],
    [
      'an enum value (a slot does not take one: B2C-E0207)',
      () => node('type.enum_value', { ENUM: { ref: 's_C' }, VALUE: { ref: 's_C_red' } }),
    ],
  ])('is not offered for %s', (_what, make) => {
    const { root } = canvas(make());
    expect(canCollapse(root)).toBe(false);
    expect(collapseBlock(root)).toBeNull();
  });

  it('is not offered for a block that is not in an input, nor on a read-only canvas', () => {
    if (core === null) {
      return;
    }
    installSlotServices(core, symbols);
    const workspace = slotCanvas();
    const loose = buildBlockTree(
      workspace,
      node('math.arithmetic', { OP: 'add' }, { A: slot(a), B: slot(b) }),
      { kind: 'top', x: 400, y: 40 },
    );
    expect(canCollapse(loose)).toBe(false);
    const { workspace: other, root } = canvas(node('math.abs', {}, { VALUE: slot(a) }));
    expect(canCollapse(root)).toBe(true);
    other.setIsReadOnly(true);
    expect(canCollapse(root)).toBe(false);
  });

  it('counts a ⚙ setting other than its default as something a block keeps', () => {
    const def = catalogBlock('var.declare');
    if (def === undefined) {
      throw new Error('no var.declare');
    }
    const declare = node('var.declare', { NAME: { sym: 's_x', name: 'x' }, TYPE: 'int' });
    expect(keepsSomething(declare, def)).toBe(false);
    expect(
      keepsSomething({ ...declare, fields: { ...declare.fields, CONSTEXPR: true } }, def),
    ).toBe(true);
    // No block of the table has a ⚙ setting.
    for (const type of ['math.arithmetic', 'coll.item', 'text.join', 'math.convert']) {
      expect(catalogBlock(type)?.fields.some((field) => field.popover !== undefined)).toBe(false);
    }
  });

  it('puts the tokens in the slot and deletes the blocks, as one undo step', async () => {
    const sum = node('math.arithmetic', { OP: 'add' }, { A: slot(b), B: slot(num('1')) });
    const { workspace, print, root } = canvas(
      node('math.arithmetic', { OP: 'mul' }, { A: slot(a), B: into(sum) }),
    );
    workspace.clearUndo();
    const before = withoutIds(itemOf(print));
    const shadow = collapseBlock(root);
    const text = [a, op('*'), op('('), b, op('+'), num('1'), op(')')];
    expect(shadow === null ? null : readExprShadow(shadow)).toEqual({
      tokens: text,
      draft: false,
      absent: false,
    });
    expect(workspace.getAllBlocks(false).filter((block) => !block.isShadow())).toHaveLength(1);
    await eventsDelivered();
    workspace.undo(false);
    expect(withoutIds(itemOf(print))).toEqual(before);
    expect(workspace.getUndoStack()).toHaveLength(0);
    workspace.undo(true);
    expect(itemOf(print)).toEqual(slot(...text));
    workspace.undo(false);
    expect(withoutIds(itemOf(print))).toEqual(before);
    // The block's input shows its default again once the blocks are dragged out.
    print.getInputTargetBlock('ITEM0')?.unplug();
    const left = print.getInputTargetBlock('ITEM0');
    expect(left === null ? null : readExprShadow(left)?.tokens).toEqual([str('Hello, world!')]);
  });

  it('keeps a one-token value the editable shadow would change in the several-token one', () => {
    // A number field takes the text as typed, so nothing changes here; text with a line break
    // cannot be typed into a text field, but a slot keeps it.
    const { print, root } = canvas(node('text.literal', { VALUE: 'two\nlines' }));
    const shadow = collapseBlock(root);
    expect(shadow === null ? null : readExprShadow(shadow)?.tokens).toEqual([str('two\nlines')]);
    expect(itemOf(print)).toEqual(slot(str('two\nlines')));
  });

  it('gives the slot the keyboard focus and announces it', () => {
    const announce = vi.spyOn(keyboard, 'announceOn');
    const { workspace, root } = canvas(
      node('math.arithmetic', { OP: 'add' }, { A: slot(a), B: slot(num('1')) }),
    );
    const shadow = collapseBlock(root);
    const focused = Blockly.getFocusManager().getFocusedNode();
    expect(focused instanceof Blockly.Field ? focused.getSourceBlock() : focused).toBe(shadow);
    expect(announce).toHaveBeenCalledWith(workspace, COLLAPSED_TEXT);
  });
});
