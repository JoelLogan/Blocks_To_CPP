/**
 * The round trip of docs/plans/m3-contracts/expr-slots.md §2.3, as a property over random
 * expressible block trees in a project the real core analyses: *Collapse to text* then *Expand
 * into blocks* gives the same block tree (types, fields, counts and slot tokens, new IDs), and the
 * generated C++ and the diagnostics' codes are the same before, between and after.
 *
 * The trees are those *Expand* builds: blocks for operators and calls, literals and variables as
 * the one-token slots of their inputs (a whole slot that is one becomes its block), and now and
 * then a slot with no block (a shift).
 */
import type {
  BdmBlock,
  BdmDocument,
  CoreWasm,
  InputValue,
  SymbolInfo,
  TokenJson,
} from '@blocks2cpp/b2c-core-wasm';
import { resetEditorServices } from '@blocks2cpp/blockly-ext';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { loadModule } from '../sync/bdmToWorkspace';
import { disposeWorkspaces, headlessWorkspace, seededRandom } from '../sync/testing';
import { readBlockTrees, readModule } from '../sync/workspaceToBdm';
import { realCoreOrSkip, setUpToolboxBlocks } from '../toolbox/testing';
import { collapseBlock, collapsePlan } from './collapse';
import { expandSlot } from './expand';
import { structureOf } from './mapping';
import {
  PRINT_ID,
  T,
  installSlotServices,
  loadSlotDocument,
  printOn,
  slot,
  slotCanvas,
  slotDocument,
  slotSymbols,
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

/** How many trees the property tries. */
const TREES = 160;

const { num, str, chr, kw, op, ref } = T;

type Kind = 'int' | 'double' | 'bool' | 'text';

/** Random trees of the mapping's blocks. */
class Trees {
  private readonly random: () => number;
  private ids = 0;

  constructor(seed: number) {
    this.random = seededRandom(seed);
  }

  private pick<T>(items: readonly T[]): T {
    const item = items[Math.floor(this.random() * items.length)];
    if (item === undefined) {
      throw new Error('nothing to pick');
    }
    return item;
  }

  private block(
    type: string,
    fields: Readonly<Record<string, unknown>>,
    inputs: Readonly<Record<string, InputValue>>,
    extra?: Readonly<Record<string, number>>,
  ): BdmBlock {
    this.ids += 1;
    return {
      id: `b_tree_${String(this.ids)}`,
      type,
      v: 1,
      ...(extra === undefined ? {} : { extra: { ...extra } }),
      ...(Object.keys(fields).length === 0
        ? {}
        : { fields: fields as NonNullable<BdmBlock['fields']> }),
      ...(Object.keys(inputs).length === 0 ? {} : { inputs: { ...inputs } }),
    };
  }

  /** A slot that stays a slot: a literal, a signed number, a variable, or a shift. */
  private leaf(kind: Kind): InputValue {
    const tokens: Record<Kind, TokenJson[][]> = {
      int: [
        [ref('s_a')],
        [ref('s_b')],
        [num(String(1 + Math.floor(this.random() * 9)))],
        [op('-'), num('3')],
        [num('-4')],
        [ref('s_a'), op('<<'), num('1')],
      ],
      double: [[ref('s_d')], [num('2.5')], [num('1e3')]],
      bool: [[ref('s_ok')], [ref('s_on')], [kw('true')]],
      text: [[ref('s_s')], [ref('s_t')], [str('hi')]],
    };
    return { expr: this.pick(tokens[kind]) };
  }

  /** An input's value: a block while `depth` lasts, else (and sometimes before) a leaf. */
  value(kind: Kind, depth: number): InputValue {
    return depth <= 0 || this.random() < 0.35
      ? this.leaf(kind)
      : { block: this.tree(kind, depth - 1) };
  }

  /** A block giving a value of `kind`. */
  tree(kind: Kind, depth: number): BdmBlock {
    const value = (of: Kind): InputValue => this.value(of, depth);
    const items = (of: Kind): Record<string, InputValue> => {
      const count = 2 + Math.floor(this.random() * 2);
      const inputs: Record<string, InputValue> = {};
      for (let index = 0; index < count; index += 1) {
        inputs[`ITEM${String(index)}`] = value(of);
      }
      return inputs;
    };
    const makers: Record<Kind, (() => BdmBlock)[]> = {
      int: [
        () =>
          this.block(
            'math.arithmetic',
            { OP: this.pick(['add', 'sub', 'mul', 'div', 'mod']) },
            { A: value('int'), B: value('int') },
          ),
        () =>
          this.block(
            'func.call',
            { FUNC: { ref: 's_f' } },
            { ARG0: value('int') },
            { argCount: 1 },
          ),
        () => this.block('coll.length', { LIST: { ref: 's_v' } }, {}),
        () => this.block('text.length', {}, { TEXT: value('text') }),
        () =>
          this.block(
            'coll.item',
            this.random() < 0.5
              ? { LIST: { ref: 's_v' } }
              : { LIST: { ref: 's_v' }, CHECKED: false },
            { INDEX: value('int') },
          ),
        () =>
          this.block('type.field', { MEMBER: { ref: 's_P_x' } }, { OBJ: { expr: [ref('s_p')] } }),
        () =>
          this.block(
            'math.minmax',
            { FN: this.pick(['min', 'max']) },
            { A: value('int'), B: value('int') },
          ),
        () =>
          this.block(
            'math.clamp',
            {},
            { VALUE: value('int'), LOW: value('int'), HIGH: value('int') },
          ),
        () => this.block('math.convert', { TO: 'int' }, { VALUE: value('double') }),
        () => this.block('text.to_number', { TO: 'int' }, { TEXT: value('text') }),
        () => this.block('math.abs', {}, { VALUE: value('int') }),
        () =>
          this.block(
            'logic.ternary',
            {},
            {
              COND: value('bool'),
              THEN: value('int'),
              ELSE: value('int'),
            },
          ),
      ],
      double: [
        () =>
          this.block(
            'math.arithmetic',
            { OP: this.pick(['add', 'sub', 'mul', 'div']) },
            { A: value('double'), B: value('double') },
          ),
        () =>
          this.block(
            'math.fn',
            { FN: this.pick(['sqrt', 'floor', 'sin', 'log']) },
            { VALUE: value('double') },
          ),
        () =>
          this.block(
            'math.fn_two',
            { FN: this.pick(['pow', 'atan2', 'hypot']) },
            { A: value('double'), B: value('double') },
          ),
        () => this.block('math.convert', { TO: 'double' }, { VALUE: value('int') }),
        () => this.block('text.to_number', { TO: 'double' }, { TEXT: value('text') }),
      ],
      bool: [
        () =>
          this.block(
            'math.compare',
            { OP: this.pick(['lt', 'le', 'gt', 'ge', 'eq', 'ne']) },
            { A: value('int'), B: value('int') },
          ),
        () =>
          this.block(
            'math.compare',
            { OP: this.pick(['eq', 'ne']) },
            { A: value('text'), B: value('text') },
          ),
        () =>
          this.block(
            'math.compare',
            { OP: 'eq' },
            {
              A: {
                block: this.block('text.letter', {}, { INDEX: value('int'), TEXT: value('text') }),
              },
              B: { expr: [chr('x')] },
            },
          ),
        () => {
          const inputs = items('bool');
          return this.block('logic.operation', { OP: this.pick(['and', 'or']) }, inputs, {
            itemCount: Object.keys(inputs).length,
          });
        },
        () => this.block('logic.not', {}, { A: value('bool') }),
        () => this.block('coll.is_empty', { LIST: { ref: 's_v' } }, {}),
      ],
      text: [
        () => {
          const inputs = items('text');
          return this.block('text.join', {}, inputs, { itemCount: Object.keys(inputs).length });
        },
        () => this.block('text.as_text', {}, { VALUE: value('int') }),
        () =>
          this.block(
            'type.field',
            { MEMBER: { ref: 's_P_name' } },
            { OBJ: { expr: [ref('s_p')] } },
          ),
        () => this.block('func.call', { FUNC: { ref: 's_g' } }, {}, { argCount: 0 }),
        () => this.block('coll.item', { LIST: { ref: 's_names' } }, { INDEX: value('int') }),
      ],
    };
    return this.pick(makers[kind])();
  }

  /** A whole slot's block: now and then a one-token block of its own. */
  root(): BdmBlock {
    const kind = this.pick<Kind>(['int', 'double', 'bool', 'text']);
    if (this.random() < 0.1) {
      return this.pick([
        () => this.block('math.number', { VALUE: '42' }, {}),
        () => this.block('var.get', { VAR: { ref: 's_t' } }, {}),
        () => this.block('text.literal', { VALUE: 'hey' }, {}),
        () => this.block('logic.boolean', { VALUE: 'false' }, {}),
      ])();
    }
    return this.tree(kind, 1 + Math.floor(this.random() * 3));
  }
}

/** The generated C++ of a document and the codes of its diagnostics. */
function output(wasm: CoreWasm, document: BdmDocument): { code: string; codes: string[] } {
  const preview = wasm.update(JSON.stringify(document), { indentWidth: 4 });
  return {
    code: preview.files.map((file) => `// ${file.path}\n${file.contents}`).join('\n'),
    codes: preview.diagnostics.map((diagnostic) => diagnostic.code).sort(),
  };
}

/**
 * Whether a part of a *join* is a `std::string` object for the code generator
 * (`b2c-codegen`'s `is_std_string`): a variable, a call, a join, an item of a list.
 */
function isStringObject(value: InputValue | undefined): boolean {
  if (value === undefined) {
    return false;
  }
  if ('expr' in value) {
    return value.expr.length === 1 && value.expr[0] !== undefined && 'ref' in value.expr[0];
  }
  return ['func.call', 'text.join', 'coll.item'].includes(value.block.type);
}

/**
 * Whether a tree has a *join* whose first part is not a `std::string` object and whose second is:
 * the block writes `std::string("Hi ") + name`, the slot `"Hi " + name` (the C++ `+` needs no
 * conversion when one side is an object), the one known difference (expr-slots.md §12, R13c).
 */
function hasConvertedJoin(node: BdmBlock): boolean {
  if (
    node.type === 'text.join' &&
    !isStringObject(node.inputs?.['ITEM0']) &&
    isStringObject(node.inputs?.['ITEM1'])
  ) {
    return true;
  }
  return Object.values(node.inputs ?? {}).some(
    (value) => 'block' in value && hasConvertedJoin(value.block),
  );
}

/** The library blocks: their slot form is checked by the core's own rules for `std::` calls. */
const LIBRARY_BLOCKS: ReadonlySet<string> = new Set([
  'math.fn',
  'math.abs',
  'math.fn_two',
  'math.minmax',
  'math.clamp',
]);

/** Whether a value divides, in a block or in a slot. */
function divides(value: InputValue): boolean {
  if ('expr' in value) {
    return value.expr.some((token) => 'op' in token && token.op === '/');
  }
  const block = value.block;
  return (
    (block.type === 'math.arithmetic' && block.fields?.['OP'] === 'div') ||
    Object.values(block.inputs ?? {}).some(divides)
  );
}

/**
 * Whether a tree has a division of whole numbers in an argument of a library call: the core warns
 * about it (`B2C-W0510`) in the call's slot form and not in the block's, the other known
 * difference (expr-slots.md §12, R13c).
 */
function hasLibraryDivision(node: BdmBlock): boolean {
  const inputs = Object.values(node.inputs ?? {});
  if (LIBRARY_BLOCKS.has(node.type) && inputs.some(divides)) {
    return true;
  }
  return inputs.some((value) => 'block' in value && hasLibraryDivision(value.block));
}

/** The codes of a document's diagnostics, without the integer division warning when `loose`. */
function codesOf(codes: readonly string[], loose: boolean): string[] {
  return loose ? codes.filter((code) => code !== 'B2C-W0510') : [...codes];
}

/** The block the print's item holds now, as the project stores it. */
function printed(workspace: ReturnType<typeof headlessWorkspace>): BdmBlock | null {
  const print = workspace.getBlockById(PRINT_ID);
  const item = print === null ? undefined : readBlockTrees([print], false)[0]?.inputs?.['ITEM0'];
  return item !== undefined && 'block' in item ? item.block : null;
}

describe.skipIf(core === null)('Collapse then Expand', () => {
  it(
    `gives the same tree and the same C++ for ${String(TREES)} random trees`,
    { timeout: 120_000 },
    () => {
      if (core === null) {
        return;
      }
      installSlotServices(core, symbols);
      const trees = new Trees(0x5107);
      let known = 0;
      for (let round = 0; round < TREES; round += 1) {
        const tree = trees.root();
        const what = `tree ${String(round)}: ${JSON.stringify(tree)}`;
        const document = loadSlotDocument(core, slotDocument({ block: tree }));
        const before = output(core, document);
        const workspace = headlessWorkspace();
        loadModule(workspace, document, 'mod_main');

        const root = workspace.getBlockById(tree.id);
        expect(root, what).not.toBeNull();
        const shadow = root === null ? null : collapseBlock(root);
        expect(shadow, `${what} collapses`).not.toBeNull();
        const collapsed = output(core, readModule(workspace, document, 'mod_main'));
        const loose = hasLibraryDivision(tree);
        known += hasConvertedJoin(tree) || loose ? 1 : 0;
        if (!hasConvertedJoin(tree)) {
          expect(collapsed.code, `${what} as text`).toEqual(before.code);
        }
        expect(codesOf(collapsed.codes, loose), `${what} as text`).toEqual(
          codesOf(before.codes, loose),
        );

        const expanded = shadow === null ? null : expandSlot(shadow);
        expect(expanded, `${what} expands`).not.toBeNull();
        expect(expanded?.id).not.toBe(tree.id);
        const again = printed(workspace);
        expect(again === null ? null : structureOf(again), what).toEqual(structureOf(tree));
        expect(output(core, readModule(workspace, document, 'mod_main')), what).toEqual(before);
        workspace.dispose();
      }
      // Most trees have no such join.
      expect(known).toBeLessThan(TREES / 3);
    },
  );
});

describe.skipIf(core === null)('Expand then Collapse', () => {
  it.each([
    [
      'and, or and not as &&, || and !',
      [ref('s_ok'), op('and'), op('not'), ref('s_on'), op('or'), kw('false')],
      [ref('s_ok'), op('&&'), op('!'), ref('s_on'), op('||'), kw('false')],
    ],
    [
      'without parentheses nothing needs',
      [
        op('('),
        op('('),
        ref('s_a'),
        op('*'),
        ref('s_b'),
        op(')'),
        op(')'),
        op('+'),
        op('('),
        num('1'),
        op(')'),
      ],
      [ref('s_a'), op('*'), ref('s_b'), op('+'), num('1')],
    ],
    [
      'with the parentheses precedence needs',
      [ref('s_a'), op('*'), op('('), ref('s_b'), op('+'), num('1'), op(')')],
      [ref('s_a'), op('*'), op('('), ref('s_b'), op('+'), num('1'), op(')')],
    ],
    [
      '.at for an index on text',
      [ref('s_s'), op('['), num('0'), op(']'), op('=='), chr('x')],
      [ref('s_s'), op('.'), kw('at'), op('('), num('0'), op(')'), op('=='), chr('x')],
    ],
  ])('gives the tokens back %s', (_what, typed, tokens) => {
    if (core === null) {
      return;
    }
    installSlotServices(core, symbols);
    const print = printOn(slotCanvas(), slot(...typed));
    const shadow = print.getInputTargetBlock('ITEM0');
    const root = shadow === null ? null : expandSlot(shadow);
    expect(root === null ? null : collapsePlan(root)).toEqual(tokens);
  });
});
