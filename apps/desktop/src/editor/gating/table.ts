/**
 * What each gated block, dropdown option, checkbox value, type and toolbox category needs
 * (./gate.ts). Anything not listed is always offered.
 *
 * Blocks and their fields' values carry their requirements in the catalog (`advanced` and
 * `requires`, docs/plans/m3-contracts/w4-editor-tools.md §6.1), which the generated `BLOCK_DEFS`
 * hold: this table reads them, and keeps by hand only what the catalog does not describe, the
 * toolbox categories, the types and the standard namespaces a namespace field offers (its closed
 * list, blockly-ext's `STANDARD_NAMESPACES`). A hand row may name a block or a category that does not exist
 * yet; it is listed in {@link AWAITED} with the work that brings it, so that a row left behind by a
 * renamed block shows up in the tests.
 */
import { BLOCK_DEFS, type RequiresJson } from '@blocks2cpp/blockly-ext';

import type { Requirement } from './gate';

/** What a requirement is about. */
export type RequirementKind = 'block' | 'option' | 'category' | 'type';

/**
 * The table's key: `block:<id>`, `option:<id>.<FIELD>=<value>`, `category:<id>` or
 * `type:<key>`.
 */
export function requirementKey(kind: RequirementKind, ...parts: string[]): string {
  if (kind === 'option') {
    const [block = '', field = '', value = ''] = parts;
    return `option:${block}.${field}=${value}`;
  }
  return `${kind}:${parts.join('')}`;
}

const ADVANCED: Requirement = Object.freeze({ advanced: true });
const CPP20: Requirement = Object.freeze({ standard: 'c++20' });

/** The rows the catalog does not describe, as [kind, key parts, requirement]. */
const HAND_ROWS: readonly (readonly [RequirementKind, readonly string[], Requirement])[] = [
  // The advanced categories of 03 §3.7.
  ['category', ['memory'], ADVANCED],
  ['category', ['concurrency'], ADVANCED],
  ['category', ['generics'], ADVANCED],
  ['category', ['raw'], ADVANCED],
  // The standard sub-namespaces of C++20 in both *use namespace* menus (w3-modules.md §1.4, 03
  // §3.7.13): with no fallback, a block that holds one in a C++17 project is `B2C-E0703`.
  ...['program.use_namespace', 'program.use_namespace_here'].flatMap((block) =>
    ['::std::numbers', '::std::ranges', '::std::views'].map(
      (value) => ['option', [block, 'NS', value], CPP20] as const,
    ),
  ),
];

/** The catalog's `advanced` flag and `requires` table, merged into one requirement. */
function merged(
  advanced: true | undefined,
  requires: RequiresJson | undefined,
): Requirement | null {
  if (advanced !== true && requires === undefined) {
    return null;
  }
  return { ...(advanced === true ? { advanced } : {}), ...requires };
}

/**
 * The rows of the catalog, each from its `advanced` and `requires` (W4E-1's advanced blocks and
 * *change*'s bitwise forms, the C++20 members with a C++17 form, w4-editor-tools.md §2.1; *format …
 * with*, which needs C++20 and `std::format`, §7): a block's, a dropdown option's (the third
 * element of its pair), and a checkbox's, which are those of its value other than its default
 * (the unchecked `[]` index's `CHECKED` unticked, `static`).
 */
function catalogRows(): (readonly [string, Requirement])[] {
  const rows: (readonly [string, Requirement])[] = [];
  for (const def of BLOCK_DEFS) {
    const block = merged(def.advanced, def.requires);
    if (block !== null) {
      rows.push([requirementKey('block', def.id), block]);
    }
    for (const field of def.fields) {
      for (const [, value, gating] of field.options) {
        const option = merged(gating?.advanced, gating?.requires);
        if (option !== null) {
          rows.push([requirementKey('option', def.id, field.name, value), option]);
        }
      }
      const checkbox = field.kind === 'checkbox' ? merged(field.advanced, field.requires) : null;
      if (checkbox !== null) {
        const value = String(field.default !== true);
        rows.push([requirementKey('option', def.id, field.name, value), checkbox]);
      }
    }
  }
  return rows;
}

/** The keys of the rows read from the catalog. */
export const CATALOG_ROW_KEYS: ReadonlySet<string> = new Set(catalogRows().map(([key]) => key));

/** Every requirement, by {@link requirementKey}. */
export const REQUIREMENTS: ReadonlyMap<string, Requirement> = new Map([
  ...catalogRows(),
  ...HAND_ROWS.map(
    ([kind, parts, requirement]) => [requirementKey(kind, ...parts), requirement] as const,
  ),
]);

/**
 * Rows whose block, option or category is not in the catalog yet, with the work that brings it.
 * Once it lands the row simply applies; the test only checks that every other row names something
 * that exists.
 */
export const AWAITED: ReadonlyMap<string, string> = new Map([
  ['category:memory', 'M4: the Memory category'],
  ['category:concurrency', 'M4: the Concurrency category'],
  ['category:generics', 'M4: the Generics category'],
  ['category:raw', 'M4: Raw C++'],
]);

/**
 * The audit of the catalog (w4-editor-tools.md §2.1): every block, dropdown option, checkbox
 * ({@link BASIC_FIELDS}) and type field type that has no row was checked and is offered always. A
 * test fails for a catalog block, option, checkbox or type that is neither here nor in a row (the
 * catalog's `advanced` and `requires`, §6.1), so a block added later needs a decision.
 */
export const BASIC_BLOCKS: ReadonlySet<string> = new Set([
  // Collections.
  'coll.add',
  'coll.clear',
  'coll.for_each',
  'coll.for_each_pair',
  'coll.is_empty',
  'coll.item',
  'coll.length',
  'coll.list_of',
  'coll.next',
  'coll.remove_at',
  'coll.remove_next',
  'coll.remove_value',
  'coll.set_item',
  'coll.sort',
  // Control and loops.
  'control.break',
  'control.continue',
  'control.do_while',
  'control.for_range',
  'control.forever',
  'control.if',
  'control.repeat',
  'control.switch',
  'control.wait',
  'control.while',
  // Errors and files.
  'error.message',
  'error.rethrow',
  'error.throw',
  'error.try',
  'file.exists',
  'file.for_each_line',
  'file.open',
  'file.read_line',
  'file.write',
  // Functions, input and output, logic.
  'func.call',
  'func.call_stmt',
  'func.define',
  'func.return',
  'io.ask',
  'io.decimals',
  'io.print',
  'logic.boolean',
  'logic.not',
  'logic.operation',
  'logic.ternary',
  // Maths.
  'math.abs',
  'math.arithmetic',
  'math.clamp',
  'math.compare',
  'math.convert',
  'math.fn',
  'math.fn_two',
  'math.minmax',
  'math.number',
  'math.random_int',
  'math.random_real',
  // Program. W3's namespaces are basic (w4-editor-tools.md §11 row 8, w3-modules.md §7.1, 03
  // §3.7.13 for both *use namespace* blocks): the textbook's `using namespace std;` is a
  // beginner's line.
  'program.exit',
  'program.main',
  'program.namespace',
  'program.use_namespace',
  'program.use_namespace_here',
  // Text.
  'text.as_text',
  'text.case',
  'text.char',
  'text.find',
  'text.join',
  'text.length',
  'text.letter',
  'text.literal',
  'text.part',
  'text.replace',
  'text.split',
  'text.to_number',
  'text.trim',
  // Types and variables.
  'type.enum',
  'type.enum_value',
  'type.field',
  'type.new',
  'type.set_field',
  'type.struct',
  'var.change',
  'var.declare',
  'var.flip',
  'var.get',
  'var.global',
  'var.set',
]);

/** The dropdown options checked and offered always, by `<block>.<FIELD>`. */
export const BASIC_OPTIONS: Readonly<Record<string, readonly string[]>> = {
  'coll.for_each.MODE': ['read_only', 'copy', 'editable'],
  'coll.sort.ORDER': ['ascending', 'descending'],
  'control.do_while.MODE': ['while', 'until'],
  'control.for_range.DIRECTION': ['to', 'through', 'down_to'],
  'control.while.MODE': ['while', 'until'],
  'file.open.MODE': ['read', 'write', 'append'],
  'io.ask.MODE': ['keep_asking', 'simple'],
  'io.print.SEP': ['none', 'space', 'comma'],
  'io.print.STREAM': ['out', 'err'],
  'logic.boolean.VALUE': ['true', 'false'],
  'logic.operation.OP': ['and', 'or'],
  'math.arithmetic.OP': ['add', 'sub', 'mul', 'div', 'mod'],
  'math.compare.OP': ['lt', 'le', 'gt', 'ge', 'eq', 'ne'],
  'math.fn.FN': [
    'floor',
    'ceil',
    'round',
    'sqrt',
    'cbrt',
    'exp',
    'log',
    'log10',
    'sin',
    'cos',
    'tan',
    'asin',
    'acos',
    'atan',
  ],
  'math.fn_two.FN': ['pow', 'atan2', 'hypot'],
  'math.minmax.FN': ['max', 'min'],
  'text.case.CASE': ['lower', 'upper'],
  'text.find.OP': ['contains'],
  'var.change.OP': ['add', 'sub', 'mul', 'div', 'mod', 'append'],
  'var.global.KIND': ['variable', 'constant'],
};

/**
 * The checkbox fields checked and offered always, by `<block>.<FIELD>`. A tick changes the code
 * a block writes and no standard or toolchain decides it. `SHARED` (ADR-0019; on *define* since
 * docs/plans/m3-contracts/w3-modules.md §1.2, on *struct*, *enum* and *global* since §1.3) is shown
 * only in a project of several modules, by the module work, not by the mode.
 */
export const BASIC_FIELDS: ReadonlySet<string> = new Set([
  'file.write.NEWLINE',
  'func.define.SHARED',
  'io.print.NEWLINE',
  'program.main.ARGS',
  'type.enum.SHARED',
  'type.struct.COMPARABLE',
  'type.struct.PRINTABLE',
  'type.struct.SHARED',
  'var.declare.CONST',
  // The ⚙ popover's `constexpr` (w4-editor-tools.md §7); its `static` is advanced, in the catalog.
  'var.declare.CONSTEXPR',
  'var.global.SHARED',
]);

/**
 * The types the catalog's type fields and rows list that were checked and are offered always, as
 * the fields store them (a name, or a term's key). The type picker's other types (the collections
 * of 03 §3.5.1, the module's structs and enums) are C++17 and basic too.
 */
export const BASIC_TYPES: ReadonlySet<string> = new Set([
  'void',
  'int',
  'double',
  'bool',
  'char',
  'std::string',
  'auto',
  '{"std::vector":"int"}',
  '{"std::vector":"double"}',
  '{"std::vector":"std::string"}',
  'std::exception',
  'std::runtime_error',
  'std::invalid_argument',
  'std::out_of_range',
]);
