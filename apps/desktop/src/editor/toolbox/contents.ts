/**
 * What each toolbox category shows (docs/spec/04-user-interface.md §4.2, 03 §3.7), built from the
 * generated toolbox metadata (`TOOLBOX`, from catalog/toolbox.toml) and, for the categories that
 * depend on the project, from the latest analysis. None of them depends on the selection (decision
 * D2 of the M2 polish plan), so two builds for the same project give equal items:
 *
 * - **Program**: *when program starts* while the project has none, otherwise a note saying where
 *   the program starts; then the category's other entries;
 * - **Variables**: *Make a variable*, the `create` and `global` blocks, one *set*, and, while a
 *   variable of a whole-number, decimal or character type exists, one *change* (whose menu also
 *   gives the other update operators), and while a true/false variable that may change exists, one
 *   *flip*, each preset to the first variable of `main` it fits (by name), or else to
 *   the first one of the module it fits; then a getter for each variable of the module, grouped
 *   by where it is seen (the module's globals under *Everywhere*, w2.md §2.7, then by the function
 *   that declares it, `main` first, then the functions by name) and sorted by name
 *   ({@link variableGroups}), at most {@link MAX_LISTED_GETTERS}, then a note of how many more
 *   there are (03 §3.6, decision D3);
 * - **Functions**: the catalog entries, then, under *Your functions*, a call block for every
 *   function of the module shown (each of several functions with one name under a label of its
 *   parameters' types, w2.md §2.8), or a hint when it has none, then under each other module's
 *   heading the functions it shares that the scope query lists in the module shown (no definition
 *   of it has their name in their namespaces, docs/plans/m3-contracts/w3-modules.md §1.2, §2.1;
 *   06 §6.14.7); a module heading names the module of each group when the project has more than
 *   one;
 * - **Types**: the catalog entries (*new … with* among them, with no struct and no parts), then a
 *   *new Student with …* for every struct of the module shown, by name, its struct chosen and a
 *   part for each field, labelled by the field's name and holding its type's start value
 *   (docs/plans/m3-contracts/w2.md §1.5), then under each other module's heading the structs it
 *   shares that the scope query lists in the module shown, as *Your functions* lists functions
 *   (w3-modules.md §1.3, §2.1).
 *
 * The other categories are static. A block that declares something (`create`, the counted loop's
 * counter, `define`) shows the first default name of its kind; it gets a free name where it lands
 * on the canvas (./landing.ts). Every text shown comes from the catalog or the project and is
 * rendered by Blockly as SVG text (never HTML); project names show hidden characters as visible
 * placeholders (M2 decision "Hidden characters in block text fields"). No heading reads like a
 * category's name: the continuous toolbox finds a category's place in the flyout by that text.
 * Notes and the headings of the groups of getters carry a CSS class that tells the keyboard what
 * they are (../keyboard/flyoutItems.ts).
 */
import type { SymbolInfo } from '@blocks2cpp/b2c-core-wasm';
import {
  MAX_VARIADIC_PARTS,
  SHARED_SHOWN_ON,
  TOOLBOX,
  catalogBlock,
  catalogFieldOptions,
  overloadLabel as overloadLabelOf,
  symbolMatchesKinds,
  termKey,
  toolboxCategoryStyle,
  truncateForDisplay,
  visibleInvisibles,
  type CategoryId,
  type TokenJson,
  type ToolboxCategoryJson,
  type ToolboxEntryJson,
  type TypeFactsTs,
} from '@blocks2cpp/blockly-ext';
import type * as Blockly from 'blockly/core';

import {
  FLYOUT_GROUP_CLASS,
  FLYOUT_NOTE_CLASS,
  FLYOUT_NOTE_LINE_CLASS,
} from '../keyboard/flyoutItems';
import { blockGate, categoryGate, modeKey, type EditorMode } from '../gating';
import { candidateName, DEFAULT_NAME_KINDS } from './names';
import {
  B2C_BLOCK_KIND,
  catalogPresetExtra,
  catalogPresetFields,
  presetBlock,
  type B2cBlockInfo,
  type BlockPreset,
  type PresetFieldValue,
} from './presets';
import { FUNCTION_TYPE, MAIN_TYPE, bySymbolOrder, declaredName, type SymbolSource } from './scope';
import { startTokensForDeclaredType, startTokensForStaticType } from './values';

/** The dynamic category of Program (*when program starts* only while the project has none). */
export const PROGRAM_CATEGORY = 'B2C_PROGRAM';
/** The dynamic category of Variables (`registerToolboxCategoryCallback`). */
export const VARIABLES_CATEGORY = 'B2C_VARIABLES';
/** The dynamic category of Functions, which holds the call blocks under *Your functions*. */
export const MY_BLOCKS_CATEGORY = 'B2C_MY_BLOCKS';
/** The dynamic category of Types, which holds a *new … with* for each struct (w2.md §1.5). */
export const TYPES_CATEGORY = 'B2C_TYPES';
/** The flyout button that starts *Make a variable*. */
export const MAKE_VARIABLE_BUTTON = 'B2C_MAKE_VARIABLE';

/** The text of the *Make a variable* button. */
export const MAKE_VARIABLE_TEXT = 'Make a variable';
/** The heading above the call blocks (D11 of the M2 polish plan). */
export const YOUR_FUNCTIONS_HEADING = 'Your functions';
/**
 * What the Functions category says under its heading while the module has no function: two short
 * lines, so that each stays readable in the flyout at its narrowest (it cuts off longer text).
 */
export const NO_FUNCTIONS_HINT: readonly string[] = Object.freeze([
  'No functions yet.',
  'Define one above.',
]);

/** The gap between the lines of a two-line note, which read as one note. */
const HINT_LINE_GAP = 4;

/** The toolbox item kind of the toolbox's categories (`B2cToolboxCategory`). */
export const B2C_CATEGORY_KIND = 'b2c_category';

/** The most getters the Variables category lists (decision D2 of the M2 polish plan). */
export const MAX_LISTED_GETTERS = 50;
/** The most functions *Your functions* lists. */
export const MAX_LISTED_FUNCTIONS = 200;
/** The longest project name a label shows, in characters (longer ones end with `…`). */
export const MAX_LABEL_NAME_CHARS = 40;

/**
 * The program block's name (`when program starts`): its friendly label up to its first field, from
 * the catalog (the label goes on with the arguments' tick, w2.md §1.9).
 */
export const PROGRAM_LABEL =
  catalogBlock(MAIN_TYPE)?.label.friendly.split('%')[0]?.trim() ?? 'when program starts';

/** The block that changes a number variable: by, down by, times, divided by or mod an amount. */
const CHANGE_TYPE = 'var.change';
/** The block that turns a true/false variable to its other value (w2.md §1.9). */
const FLIP_TYPE = 'var.flip';
/** The block that gives a variable a value. */
const SET_TYPE = 'var.set';
/** The block that reads a variable. */
const GET_TYPE = 'var.get';
/** The reference field of the variable blocks. */
const VAR_FIELD = 'VAR';
/** The value input of *set*. */
const VALUE_INPUT = 'VALUE';
/** The value types *change* is offered for (decision D3). */
const NUMBER_TYPES: ReadonlySet<string> = new Set(['int', 'double', 'char']);

/** The categories whose contents the toolbox builds when they are shown. */
const DYNAMIC_CATEGORY: Readonly<Partial<Record<CategoryId, string>>> = Object.freeze({
  program: PROGRAM_CATEGORY,
  variables: VARIABLES_CATEGORY,
  functions: MY_BLOCKS_CATEGORY,
  types: TYPES_CATEGORY,
});

/** A module of the open project: its ID and name, in document order. */
export interface ModuleInfo {
  readonly id: string;
  readonly name: string;
}

/** What the dynamic categories read when they are built. */
export interface ContentsContext {
  /** The canvas of the module shown. */
  readonly workspace: Blockly.Workspace;
  /** The symbols of the latest analysis. */
  readonly symbols: SymbolSource;
  /** The project's modules in document order (for the module headings). */
  modules(): readonly ModuleInfo[];
  /** The ID of the module the canvas shows, whose variables and functions are listed. */
  activeModuleId(): string;
  /**
   * The ID of the module that has *when program starts* (the module shown when its canvas has
   * one), or `null` while the project has none.
   */
  programModuleId(): string | null;
  /**
   * The editor's mode (../gating): the entries it refuses are left out, and blocks carry its label
   * mode. Without it every entry is offered, in Friendly labels.
   */
  mode?(): EditorMode;
}

/** What the toolbox offers and how its blocks read; `null` offers everything, Friendly. */
export type ToolboxMode = EditorMode | null;

/** The mode of a contents context ({@link ContentsContext.mode}). */
function contextMode(context: ContentsContext): ToolboxMode {
  return context.mode?.() ?? null;
}

/**
 * Marks the blocks of `items` with the label mode, so that the flyout builds a block again when the
 * mode changes instead of keeping one built in the other mode (the inflater keeps a block for an
 * equal item). Blocks read the mode itself when they are built (blockly-ext's `blockLabelMode`).
 */
export function withLabelMode(
  items: Blockly.utils.toolbox.FlyoutItemInfo[],
  mode: ToolboxMode,
): Blockly.utils.toolbox.FlyoutItemInfo[] {
  if (mode?.labels !== 'cpp') {
    return items;
  }
  return items.map((item) =>
    (item as { kind?: unknown }).kind === B2C_BLOCK_KIND ? { ...item, labels: 'cpp' } : item,
  );
}

/**
 * Marks the blocks of `items` that show *share with other modules* only in a project with several
 * modules (blockly-ext's `SHARED_SHOWN_ON`: *define*, *struct*, *enum* and *global*), so that the
 * flyout builds such a block again when the project gains its second module or loses it, instead
 * of keeping one built for the other count (the inflater keeps a block for an equal item). Blocks
 * read the count themselves when they are built (blockly-ext's `multiModule`;
 * docs/plans/m3-contracts/w3-modules.md §1.2, §1.3).
 */
export function withModuleCount(
  items: Blockly.utils.toolbox.FlyoutItemInfo[],
  multiModule: boolean,
): Blockly.utils.toolbox.FlyoutItemInfo[] {
  if (!multiModule) {
    return items;
  }
  return items.map((item) => {
    const block = item as { kind?: unknown; type?: unknown };
    return block.kind === B2C_BLOCK_KIND &&
      typeof block.type === 'string' &&
      SHARED_SHOWN_ON.has(block.type)
      ? { ...item, modules: 'several' }
      : item;
  });
}

/** Whether the project of `context` has several modules (W3: definitions can be shared). */
export function isMultiModule(context: ContentsContext): boolean {
  return context.modules().length > 1;
}

/** Whether the mode offers the toolbox entry for `block`. */
export function offersBlock(block: string, mode: ToolboxMode): boolean {
  return mode === null || blockGate(block, mode).allowed;
}

/** A flyout label, with the CSS class Blockly gives its SVG group (Blockly types it loosely). */
type ClassedLabelInfo = Blockly.utils.toolbox.LabelInfo & { readonly 'web-class'?: string };

/** A flyout label (Blockly draws it as SVG text), with a CSS class saying what it is if given. */
function label(text: string, cssClass?: string): ClassedLabelInfo {
  return cssClass === undefined
    ? { kind: 'label', text, id: undefined }
    : { kind: 'label', text, id: undefined, 'web-class': cssClass };
}

/** A gap between groups of blocks in a flyout. */
function separator(gap: number): Blockly.utils.toolbox.SeparatorInfo {
  return { kind: 'sep', gap, id: undefined, cssconfig: undefined };
}

/** A note of several short lines that read as one (and are read as one by the keyboard). */
function note(lines: readonly string[]): Blockly.utils.toolbox.FlyoutItemInfo[] {
  return lines.flatMap((line, index) =>
    index === 0
      ? [label(line, FLYOUT_NOTE_CLASS)]
      : [separator(HINT_LINE_GAP), label(line, FLYOUT_NOTE_LINE_CLASS)],
  );
}

/** The note a category shows instead of its blocks when it could not be built. */
export function failedCategoryNote(): Blockly.utils.toolbox.FlyoutItemInfo[] {
  return note(['These blocks could not be shown.']);
}

/** A project name as a label shows it: hidden characters visible, long names cut. */
export function displayName(name: string): string {
  return truncateForDisplay(visibleInvisibles(name), MAX_LABEL_NAME_CHARS);
}

/** The toolbox metadata of a category. */
function categoryJson(id: CategoryId): ToolboxCategoryJson | undefined {
  return TOOLBOX.find((category) => category.id === id);
}

/**
 * The names declarations show in the toolbox, by block and declaration field: the first default
 * name of each field's kind (./names.ts, `DEFAULT_NAME_KINDS`). A block gets a free name where it
 * lands on the canvas (./landing.ts), so the flyout does not depend on where the block will go.
 * A repeated declaration field (*try*'s `NAME0`, …) is named by the mutator that creates its parts
 * (the `declName` hook, ../services/install.ts), so it is not listed here.
 */
function firstNames(blockType: string): Readonly<Record<string, string>> {
  const def = catalogBlock(blockType);
  const kinds = Object.hasOwn(DEFAULT_NAME_KINDS, blockType)
    ? DEFAULT_NAME_KINDS[blockType]
    : undefined;
  if (def === undefined || kinds === undefined) {
    return {};
  }
  const names: Record<string, string> = {};
  for (const field of def.fields) {
    const kind = Object.hasOwn(kinds, field.name) ? kinds[field.name] : undefined;
    if (field.kind === 'symbol_decl' && field.repeat === null && kind !== undefined) {
      names[field.name] = candidateName(kind, 0);
    }
  }
  return names;
}

/** The block of one catalog entry, its declarations (if any) named with the first default names. */
function entryBlock(entry: ToolboxEntryJson): B2cBlockInfo {
  const fields: Record<string, PresetFieldValue> = catalogPresetFields(entry.preset?.fields);
  const named = Object.entries(firstNames(entry.block)).filter(
    ([field]) => !Object.hasOwn(fields, field),
  );
  const declare = named.length === 0 ? undefined : Object.fromEntries(named);
  const preset: BlockPreset = {
    fields,
    extra: catalogPresetExtra(entry.preset?.extra),
    ...(entry.preset?.inputs === undefined ? {} : { inputs: entry.preset.inputs }),
    ...(declare === undefined ? {} : { declare }),
  };
  return presetBlock(entry.block, preset);
}

/**
 * The flyout items of a category's catalog entries that the mode offers. A label goes with its
 * entry: an entry left out leaves its label out too.
 */
function entryItems(
  category: ToolboxCategoryJson,
  mode: ToolboxMode,
): Blockly.utils.toolbox.FlyoutItemInfo[] {
  const items: Blockly.utils.toolbox.FlyoutItemInfo[] = [];
  for (const entry of category.entries) {
    if (!offersBlock(entry.block, mode)) {
      continue;
    }
    if (entry.label !== null) {
      items.push(label(entry.label));
    }
    items.push(entryBlock(entry));
  }
  return items;
}

/** The catalog entry of the `create` block (Variables), or a bare one. */
function createEntry(): ToolboxEntryJson {
  return (
    categoryJson('variables')?.entries.find((item) => item.block === 'var.declare') ?? {
      block: 'var.declare',
      label: null,
      preset: null,
    }
  );
}

/**
 * The `create` block *Make a variable* inserts: the Variables category's, of type `type` (a
 * `var.declare` TYPE value, `int` by default) with that type's start value, declaring `name` (with
 * a new symbol ID, from `blockState`).
 */
export function newVariableBlock(name: string, type = 'int'): B2cBlockInfo {
  const entry = createEntry();
  const start = startTokensForDeclaredType(type);
  const fields: Record<string, PresetFieldValue> = {
    ...catalogPresetFields(entry.preset?.fields),
    TYPE: type,
  };
  return presetBlock(entry.block, {
    fields,
    extra: catalogPresetExtra(entry.preset?.extra),
    ...(start === null ? {} : { inputs: { VALUE: start } }),
    declare: { NAME: name },
  });
}

/**
 * The contents of a category without the project: its catalog entries, with the first default name
 * for each declaration. The dynamic categories use it before the toolbox plugin is attached.
 */
export function staticCategoryContents(
  id: CategoryId,
  mode: ToolboxMode = null,
  multiModule = false,
): Blockly.utils.toolbox.FlyoutItemInfo[] {
  const category = categoryJson(id);
  return category === undefined
    ? []
    : withModuleCount(withLabelMode(entryItems(category, mode), mode), multiModule);
}

/** The function that declares a variable, as the Variables category groups it. */
export type VariableOwner =
  /** The module itself: its globals, seen everywhere in it (w2.md §2.7). */
  | { readonly kind: 'everywhere' }
  /** *when program starts*. */
  | { readonly kind: 'main' }
  /** A function definition (its block ID and name). */
  | { readonly kind: 'function'; readonly blockId: string; readonly name: string }
  /** Neither: a declaration that is not (or no longer) inside `main` or a function. */
  | { readonly kind: 'other' };

/** The variables one function declares, sorted by name, then ID. */
export interface VariableGroup {
  readonly owner: VariableOwner;
  readonly symbols: readonly SymbolInfo[];
}

const EVERYWHERE_OWNER: VariableOwner = Object.freeze({ kind: 'everywhere' });
const MAIN_OWNER: VariableOwner = Object.freeze({ kind: 'main' });
const OTHER_OWNER: VariableOwner = Object.freeze({ kind: 'other' });

/**
 * Finds the top block of the blocks it is given, for one listing. It remembers the top block of
 * every block it passes on the way up, so that it follows each parent link at most once however
 * many variables a stack declares. A statement's parent is the statement before it, so the k-th
 * declaration of `main` is k links below it: asking each declaration for its root block
 * (`getRootBlock`) followed about n²/2 links for n variables each time the contents key was
 * computed ({@link dynamicContentsKey}, three times per edit): 46,000 links and 0.5 ms at the
 * 1,000-block benchmark, 1.2 million links and about 9 ms at 5,000 blocks.
 */
function rootFinder(): (block: Blockly.Block) => Blockly.Block {
  const roots = new Map<Blockly.Block, Blockly.Block>();
  return (block) => {
    const passed: Blockly.Block[] = [];
    let current = block;
    let root = roots.get(current);
    while (root === undefined) {
      passed.push(current);
      const parent = current.getParent();
      if (parent === null) {
        root = current;
      } else {
        current = parent;
        root = roots.get(current);
      }
    }
    for (const below of passed) {
      roots.set(below, root);
    }
    return root;
  };
}

/**
 * The function that declares `symbol`, from where its declaring block is on the canvas; `rootOf`
 * finds a block's top block ({@link rootFinder}).
 */
function ownerOf(
  workspace: Blockly.Workspace,
  symbol: SymbolInfo,
  functionNames: ReadonlyMap<string, string>,
  rootOf: (block: Blockly.Block) => Blockly.Block,
): VariableOwner {
  if (symbol.kind === 'global') {
    return EVERYWHERE_OWNER;
  }
  const declaration = workspace.getBlockById(symbol.declBlock);
  const root = declaration === null ? null : rootOf(declaration);
  if (root?.type === MAIN_TYPE) {
    return MAIN_OWNER;
  }
  if (root?.type === FUNCTION_TYPE) {
    return {
      kind: 'function',
      blockId: root.id,
      name: functionNames.get(root.id) ?? declaredName(root) ?? '',
    };
  }
  return OTHER_OWNER;
}

/**
 * The order of groups: the globals, `main`, then the functions by name (then block ID), then the
 * others.
 */
function byOwnerOrder(a: VariableGroup, b: VariableGroup): number {
  const ranks: Readonly<Record<VariableOwner['kind'], number>> = {
    everywhere: 0,
    main: 1,
    function: 2,
    other: 3,
  };
  const rank = (owner: VariableOwner): number => ranks[owner.kind];
  const difference = rank(a.owner) - rank(b.owner);
  if (difference !== 0 || a.owner.kind !== 'function' || b.owner.kind !== 'function') {
    return difference;
  }
  const [x, y] = [a.owner, b.owner];
  if (x.name !== y.name) {
    return x.name < y.name ? -1 : 1;
  }
  return x.blockId < y.blockId ? -1 : x.blockId > y.blockId ? 1 : 0;
}

/**
 * Every variable of module `moduleId` the latest analysis knows (globals, variables, parameters
 * and loop counters), grouped by where it is seen: the globals first (*Everywhere*), then by the
 * function that declares it, `main` first, then the functions by name, then anything else; each
 * group sorted by name, then ID. Empty groups are left out. It follows
 * each parent link of the canvas at most once ({@link rootFinder}), so it takes time linear in the
 * program's length: the toolbox's contents key computes it after every edit.
 */
export function variableGroups(
  workspace: Blockly.Workspace,
  source: SymbolSource,
  moduleId: string,
): VariableGroup[] {
  const all = source.allSymbols();
  const functionNames = new Map(
    all.filter((symbol) => symbol.kind === 'function').map((fn) => [fn.declBlock, fn.name]),
  );
  const groups = new Map<string, { owner: VariableOwner; symbols: SymbolInfo[] }>();
  const rootOf = rootFinder();
  for (const symbol of all) {
    if (symbol.module !== moduleId || !symbolMatchesKinds(symbol, 'variables')) {
      continue;
    }
    const owner = ownerOf(workspace, symbol, functionNames, rootOf);
    const key = owner.kind === 'function' ? `function:${owner.blockId}` : owner.kind;
    const group = groups.get(key) ?? { owner, symbols: [] };
    group.symbols.push(symbol);
    groups.set(key, group);
  }
  return [...groups.values()]
    .map((group) => ({ owner: group.owner, symbols: group.symbols.sort(bySymbolOrder) }))
    .sort(byOwnerOrder);
}

/** The heading of a group of getters: *Everywhere*, *In when program starts*, *In greet*. */
export function groupHeading(owner: VariableOwner): string | null {
  switch (owner.kind) {
    case 'everywhere':
      return EVERYWHERE_HEADING;
    case 'main':
      return `In ${PROGRAM_LABEL}`;
    case 'function':
      return `In ${displayName(owner.name)}`;
    case 'other':
      return null;
  }
}

/** The heading of the module's globals in the Variables category (w2.md §2.7). */
export const EVERYWHERE_HEADING = 'Everywhere';

/** The note after the getters when there are more variables than the category lists. */
export function moreVariablesNote(count: number): string {
  return `…and ${String(count)} more`;
}

/**
 * Whether block `type`'s variable menu lists `symbol` (03 §3.6) and, for *change*, whether it
 * holds a whole number, a decimal number or a character (decision D3), for *flip* whether it holds
 * true or false: the variables a generic block of the toolbox may be preset to, and re-targeted to
 * where it is dropped (./landing.ts).
 */
export function fitsGenericBlock(type: string, symbol: SymbolInfo): boolean {
  const kinds = catalogFieldOptions(type, VAR_FIELD).kinds ?? 'variables';
  if (!symbolMatchesKinds(symbol, kinds)) {
    return false;
  }
  if (type === FLIP_TYPE) {
    return symbol.type === 'bool';
  }
  return type === SET_TYPE || (typeof symbol.type === 'string' && NUMBER_TYPES.has(symbol.type));
}

/** The variable a generic block is preset to: the first of `main` it fits, else of the module. */
function presetVariable(type: string, groups: readonly VariableGroup[]): SymbolInfo | null {
  const main = groups.find((group) => group.owner.kind === 'main');
  return (
    main?.symbols.find((symbol) => fitsGenericBlock(type, symbol)) ??
    groups.flatMap((group) => group.symbols).find((symbol) => fitsGenericBlock(type, symbol)) ??
    null
  );
}

/**
 * A generic block of the Variables category (*set*, *change*), preset to `symbol`, or to no
 * variable: the toolbox chose it, so a drop may re-target it.
 */
function genericItem(type: string, symbol: SymbolInfo | null): B2cBlockInfo {
  const start = type === SET_TYPE && symbol !== null ? startTokensForStaticType(symbol.type) : null;
  return presetBlock(type, {
    ...(symbol === null ? {} : { fields: { [VAR_FIELD]: { ref: symbol.id } } }),
    ...(start === null ? {} : { inputs: { [VALUE_INPUT]: start } }),
    retarget: VAR_FIELD,
  });
}

/** The Variables category (see the module comment). */
export function variablesContents(
  context: ContentsContext,
): Blockly.utils.toolbox.FlyoutItemInfo[] {
  const items: Blockly.utils.toolbox.FlyoutItemInfo[] = [
    { kind: 'button', text: MAKE_VARIABLE_TEXT, callbackkey: MAKE_VARIABLE_BUTTON },
  ];
  const mode = contextMode(context);
  const category = categoryJson('variables');
  if (category !== undefined) {
    items.push(...entryItems(category, mode));
  }
  const groups = variableGroups(context.workspace, context.symbols, context.activeModuleId());
  items.push(genericItem(SET_TYPE, presetVariable(SET_TYPE, groups)));
  const changed = presetVariable(CHANGE_TYPE, groups);
  if (changed !== null) {
    items.push(genericItem(CHANGE_TYPE, changed));
  }
  const flipped = presetVariable(FLIP_TYPE, groups);
  if (flipped !== null) {
    items.push(genericItem(FLIP_TYPE, flipped));
  }
  let listed = 0;
  let total = 0;
  for (const group of groups) {
    total += group.symbols.length;
    const shown = group.symbols.slice(0, Math.max(0, MAX_LISTED_GETTERS - listed));
    if (shown.length === 0) {
      continue;
    }
    const heading = groupHeading(group.owner);
    if (heading !== null) {
      items.push(label(heading, FLYOUT_GROUP_CLASS));
    }
    for (const symbol of shown) {
      items.push(presetBlock(GET_TYPE, { fields: { [VAR_FIELD]: { ref: symbol.id } } }));
    }
    listed += shown.length;
  }
  if (total > listed) {
    items.push(...note([moreVariablesNote(total - listed)]));
  }
  return items;
}

/**
 * The groups of symbols a block still in the toolbox's flyout lists in its menus: the module's
 * variables grouped like the Variables category, then its functions (the menus keep what fits
 * them).
 */
export function toolboxSymbolGroups(context: ContentsContext): SymbolInfo[][] {
  const active = context.activeModuleId();
  const functions = context.symbols
    .allSymbols()
    .filter((symbol) => symbol.kind === 'function' && symbol.module === active)
    .sort(bySymbolOrder);
  const groups = variableGroups(context.workspace, context.symbols, active).map((group) => [
    ...group.symbols,
  ]);
  return functions.length === 0 ? groups : [...groups, functions];
}

/** What *Program* says instead of offering *when program starts* (see {@link programNote}). */
export const PROGRAM_HERE_NOTE: readonly string[] = Object.freeze([
  'Your program starts at',
  `“${PROGRAM_LABEL}”.`,
]);

/**
 * The note *Program* shows while the project has *when program starts*: where it is (this
 * module's canvas, or another module, named).
 */
export function programNote(programModuleId: string, context: ContentsContext): readonly string[] {
  if (programModuleId === context.activeModuleId()) {
    return PROGRAM_HERE_NOTE;
  }
  const name =
    context.modules().find((module) => module.id === programModuleId)?.name ?? programModuleId;
  return ['Your program starts in', `the module “${displayName(name)}”.`];
}

/** *use header of module* (modules.md §7.3), whose module field the toolbox fills in. */
export const USE_MODULE_TYPE = 'program.use_module';

/**
 * The module a new *use header of module* block names: the first module of the project other than
 * the one shown, or in a project of one module that module (which has no header, so the block adds
 * nothing until the project has another). The field stores the module's ID.
 */
export function usedModuleChoice(modules: readonly ModuleInfo[], active: string): string {
  return modules.find((module) => module.id !== active)?.id ?? active;
}

/**
 * The Program category: its catalog entries, with *when program starts* only while the project has
 * none (a second one is `B2C-E0406`); otherwise a note saying where the program starts. *use header
 * of module* names {@link usedModuleChoice}.
 */
export function programContents(context: ContentsContext): Blockly.utils.toolbox.FlyoutItemInfo[] {
  const category = categoryJson('program');
  if (category === undefined) {
    return [];
  }
  const where = context.programModuleId();
  const mode = contextMode(context);
  const items: Blockly.utils.toolbox.FlyoutItemInfo[] = [];
  for (const entry of category.entries) {
    if (entry.block === MAIN_TYPE && where !== null) {
      items.push(...note(programNote(where, context)));
      continue;
    }
    if (!offersBlock(entry.block, mode)) {
      continue;
    }
    if (entry.label !== null) {
      items.push(label(entry.label));
    }
    if (entry.block === USE_MODULE_TYPE) {
      const module = usedModuleChoice(context.modules(), context.activeModuleId());
      items.push(presetBlock(entry.block, { fields: { MODULE: module } }));
      continue;
    }
    items.push(entryBlock(entry));
  }
  return items;
}

/** The parameters of a function, in order, from the analysis. */
function parametersOf(
  fn: Extract<SymbolInfo, { kind: 'function' }>,
  byId: ReadonlyMap<string, SymbolInfo>,
): (SymbolInfo | undefined)[] {
  return fn.params.slice(0, MAX_VARIADIC_PARTS).map((id) => byId.get(id));
}

/** The call block of a function: a statement for `void`, a reporter otherwise. */
function callItem(
  fn: Extract<SymbolInfo, { kind: 'function' }>,
  byId: ReadonlyMap<string, SymbolInfo>,
): B2cBlockInfo {
  const params = parametersOf(fn, byId);
  const inputs: Record<string, readonly TokenJson[]> = {};
  params.forEach((param, index) => {
    const start = param === undefined ? null : startTokensForStaticType(param.type);
    if (start !== null) {
      inputs[`ARG${String(index)}`] = start;
    }
  });
  const labels = params.map((param) => (param === undefined ? '' : `${displayName(param.name)}:`));
  return presetBlock(
    fn.returns === 'void' ? 'func.call_stmt' : 'func.call',
    { fields: { FUNC: { ref: fn.id } }, extra: { argCount: params.length }, inputs },
    labels.some((text) => text !== '') ? labels : undefined,
  );
}

/**
 * The label above a call to one of several functions with one name (overloads, w2.md §2.8): the
 * name and its parameters' types, `area (int, int)`, so that the calls tell them apart.
 */
export function overloadLabel(
  fn: Extract<SymbolInfo, { kind: 'function' }>,
  byId: ReadonlyMap<string, SymbolInfo>,
): string {
  const facts: TypeFactsTs = {
    userType(id: string) {
      const symbol = byId.get(id);
      return symbol?.kind === 'struct' || symbol?.kind === 'enum'
        ? { name: symbol.name, kind: symbol.kind, comparable: false, printable: false }
        : null;
    },
  };
  return overloadLabelOf(fn, displayName(fn.name), (id) => byId.get(id), facts);
}

/** The heading that names the module whose functions *Your functions* lists. */
export function moduleHeading(name: string): string {
  return `Module: ${displayName(name)}`;
}

/** A function symbol. */
type FunctionSymbol = Extract<SymbolInfo, { kind: 'function' }>;

/** The kinds of the definitions a module sees everywhere in it, which the scope query keys. */
const DEFINITION_KINDS: ReadonlySet<SymbolInfo['kind']> = new Set([
  'function',
  'struct',
  'enum',
  'global',
  'namespace',
]);

/**
 * The other modules' shared definitions that the module shown sees, as the scope query answers at
 * one of its definitions (06 §6.5): there no local name is visible, so the answer is the module's
 * definitions, then each definition another module shares that no definition of the module hides.
 * One hides it only with its name in the same namespaces (w3-modules.md §2.1, 06 §6.14.7): an own
 * `::count` hides a shared `::count`, not a shared `geo::count`, whatever their kinds (an own global
 * `count` hides a shared function `count`). The answer is the same at every definition of the
 * module, so the first that has one gives it. `null` while the module has no definition (nothing
 * of its own hides a shared one, and the query lists every one); empty while none of its
 * definitions has an answer (nothing says what the module sees).
 */
function sharedDefinitionsSeen(
  context: ContentsContext,
  all: readonly SymbolInfo[] = context.symbols.allSymbols(),
): ReadonlySet<string> | null {
  const active = context.activeModuleId();
  let defined = false;
  for (const symbol of all) {
    if (symbol.module !== active || !DEFINITION_KINDS.has(symbol.kind)) {
      continue;
    }
    defined = true;
    const answer = context.symbols.symbolsAt(symbol.declBlock, null);
    if (answer !== null) {
      return new Set(
        answer.flatMap((seen) => (seen.module !== active && seen.shared === true ? [seen.id] : [])),
      );
    }
  }
  return defined ? new Set() : null;
}

/** Whether `symbol` is another module's shared definition that the module shown sees. */
function seenShared(symbol: SymbolInfo, seen: ReadonlySet<string> | null): boolean {
  return symbol.shared === true && (seen === null || seen.has(symbol.id));
}

/**
 * The functions *Your functions* lists for the module shown, in groups: the module's own, then for
 * each other module in document order the functions it shares (ADR-0019, w3-modules.md §1.2) that
 * the scope query lists in the module shown ({@link sharedDefinitionsSeen}): a definition of the
 * module hides another module's shared one only with its name in the same namespaces (§2.1, 06
 * §6.14.7); at most {@link MAX_LISTED_FUNCTIONS} in all.
 */
export function listedFunctionGroups(
  context: ContentsContext,
  all: readonly SymbolInfo[] = context.symbols.allSymbols(),
): { readonly module: ModuleInfo; readonly functions: readonly FunctionSymbol[] }[] {
  const active = context.activeModuleId();
  const modules = context.modules();
  const functions = all.filter((symbol): symbol is FunctionSymbol => symbol.kind === 'function');
  const own = functions.filter((fn) => fn.module === active);
  const seen = sharedDefinitionsSeen(context, all);
  const first = own.slice(0, MAX_LISTED_FUNCTIONS);
  const groups: { module: ModuleInfo; functions: FunctionSymbol[] }[] = [
    {
      module: modules.find((module) => module.id === active) ?? { id: active, name: active },
      functions: first,
    },
  ];
  let room = MAX_LISTED_FUNCTIONS - first.length;
  for (const module of modules) {
    if (module.id === active || room <= 0) {
      continue;
    }
    const shared = functions
      .filter((fn) => fn.module === module.id && seenShared(fn, seen))
      .slice(0, room);
    if (shared.length > 0) {
      groups.push({ module, functions: shared });
      room -= shared.length;
    }
  }
  return groups;
}

/**
 * The Functions category: its catalog entries, then *Your functions*: a call block for each
 * function of the module shown, or a hint while it has none, then each other module's shared
 * functions that the module can call ({@link listedFunctionGroups}). With more than one module, a
 * heading names the module each group of calls belongs to.
 */
export function functionsContents(
  context: ContentsContext,
): Blockly.utils.toolbox.FlyoutItemInfo[] {
  const items: Blockly.utils.toolbox.FlyoutItemInfo[] = [];
  const category = categoryJson('functions');
  if (category !== undefined) {
    items.push(...entryItems(category, contextMode(context)));
  }
  items.push(label(YOUR_FUNCTIONS_HEADING));
  const several = context.modules().length > 1;
  const all = context.symbols.allSymbols();
  const byId = new Map(all.map((symbol) => [symbol.id, symbol]));
  listedFunctionGroups(context, all).forEach((group, index) => {
    if (several) {
      items.push(label(moduleHeading(group.module.name)));
    }
    if (index === 0 && group.functions.length === 0) {
      items.push(...note(NO_FUNCTIONS_HINT));
      return;
    }
    const counts = new Map<string, number>();
    for (const fn of group.functions) {
      counts.set(fn.name, (counts.get(fn.name) ?? 0) + 1);
    }
    for (const fn of group.functions) {
      // Overloads look alike: each gets its parameters' types above it.
      if ((counts.get(fn.name) ?? 0) > 1) {
        items.push(label(overloadLabel(fn, byId)));
      }
      items.push(callItem(fn, byId));
    }
  });
  return items;
}

/** The block that makes a value of a struct, `new … with` (w2.md §1.5). */
const NEW_TYPE = 'type.new';
/** The struct field of *new … with*. */
const NEW_STRUCT_FIELD = 'TYPE';
/** The repeated value input of *new … with*: part i is `FIELD{i}`, the value of field i. */
const NEW_PART_INPUT = 'FIELD';

/** A struct symbol. */
type StructSymbol = Extract<SymbolInfo, { kind: 'struct' }>;

/**
 * The structs the Types category offers a *new … with* for, in groups: the module shown's own, by
 * name, then for each other module in document order the structs it shares (w3-modules.md §1.3)
 * that the scope query lists in the module shown ({@link sharedDefinitionsSeen}, as *Your
 * functions* lists functions: a definition of the module hides another module's shared one only
 * with its name in the same namespaces, §2.1, 06 §6.14.7), by name. A struct another module does
 * not share is `B2C-E0206` where it is named, so it is not offered. Groups without a struct are
 * left out.
 */
export function listedStructGroups(
  context: ContentsContext,
  all: readonly SymbolInfo[] = context.symbols.allSymbols(),
): { readonly module: ModuleInfo; readonly structs: readonly StructSymbol[] }[] {
  const active = context.activeModuleId();
  const modules = context.modules();
  const seen = sharedDefinitionsSeen(context, all);
  const structs = all.filter((symbol): symbol is StructSymbol => symbol.kind === 'struct');
  const groups: { module: ModuleInfo; structs: StructSymbol[] }[] = [];
  const own = structs.filter((struct) => struct.module === active).sort(bySymbolOrder);
  if (own.length > 0) {
    groups.push({
      module: modules.find((module) => module.id === active) ?? { id: active, name: active },
      structs: own,
    });
  }
  for (const module of modules) {
    if (module.id === active) {
      continue;
    }
    const shared = structs
      .filter((struct) => struct.module === module.id && seenShared(struct, seen))
      .sort(bySymbolOrder);
    if (shared.length > 0) {
      groups.push({ module, structs: shared });
    }
  }
  return groups;
}

/**
 * The *new … with* of a struct: the struct chosen, a part for each field (as many as the struct
 * has, w2.md §1.5) labelled by the field's name (`name:`, shown by the toolbox's inflater, since
 * the analysis does not know blocks in the flyout) and holding the start value of the field's type
 * when it has one (slots.md §6).
 */
function newStructItem(struct: StructSymbol, byId: ReadonlyMap<string, SymbolInfo>): B2cBlockInfo {
  const fields = struct.fields.slice(0, MAX_VARIADIC_PARTS).map((id) => byId.get(id));
  const inputs: Record<string, readonly TokenJson[]> = {};
  fields.forEach((field, index) => {
    const start = field === undefined ? null : startTokensForStaticType(field.type);
    if (start !== null) {
      inputs[`${NEW_PART_INPUT}${String(index)}`] = start;
    }
  });
  const labels = fields.map((field) => (field === undefined ? '' : `${displayName(field.name)}:`));
  return presetBlock(
    NEW_TYPE,
    {
      fields: { [NEW_STRUCT_FIELD]: termKey({ kind: 'ref', id: struct.id }) },
      extra: { fieldCount: fields.length },
      ...(Object.keys(inputs).length === 0 ? {} : { inputs }),
    },
    labels.some((text) => text !== '') ? labels : undefined,
  );
}

/**
 * The Types category: its catalog entries, then a *new … with* for each struct the module shown
 * may build ({@link listedStructGroups}), while the mode offers *new … with*. With more than one
 * module, a heading names the module each group belongs to.
 */
export function typesContents(context: ContentsContext): Blockly.utils.toolbox.FlyoutItemInfo[] {
  const category = categoryJson('types');
  if (category === undefined) {
    return [];
  }
  const mode = contextMode(context);
  const items = entryItems(category, mode);
  if (!offersBlock(NEW_TYPE, mode)) {
    return items;
  }
  const several = context.modules().length > 1;
  const all = context.symbols.allSymbols();
  const byId = new Map(all.map((symbol) => [symbol.id, symbol]));
  for (const group of listedStructGroups(context, all)) {
    if (several) {
      items.push(label(moduleHeading(group.module.name)));
    }
    for (const struct of group.structs) {
      items.push(newStructItem(struct, byId));
    }
  }
  return items;
}

/** What the dynamic categories read of a symbol: its ID, name, kind, type and kind's details. */
function symbolKey(symbol: SymbolInfo): unknown[] {
  const common = [symbol.id, symbol.name, symbol.kind, symbol.type];
  switch (symbol.kind) {
    case 'variable':
    case 'global':
      return [...common, symbol.isConst];
    case 'parameter':
      return [...common, symbol.mode];
    case 'function':
      return [...common, symbol.params, symbol.returns];
    case 'struct':
      return [...common, symbol.fields, symbol.comparable, symbol.printable];
    case 'enum':
      return [...common, symbol.values];
    case 'field':
    case 'enumerator':
      return [...common, symbol.owner];
    case 'namespace':
      return [...common, symbol.parent];
    case 'loopVariable':
      return common;
  }
}

/**
 * What the dynamic categories show depends on, as one string: the module shown and the project's
 * modules, where the program starts, the module's variables (with their kinds, types and the
 * functions declaring them), its functions (with their parameters and results) and the project's
 * structs and enums with their fields (names, types, modules, whether shared), which the labels
 * above overloaded calls show for a parameter typed by its symbol ({@link overloadLabel}) and the
 * *new … with* of each struct shows ({@link typesContents}), and which of the other modules' shared
 * definitions the module sees ({@link sharedDefinitionsSeen}). Equal keys give equal contents, so
 * the toolbox rebuilds its flyout only when the key changes (04 §4.2).
 *
 * The toolbox computes it whenever a block is added, deleted or changed, and twice in the
 * preview's task (when the edit is stored and when its analysis is), so it must stay linear in the
 * program's length: the owners of the variables are found with one walk up the canvas
 * ({@link variableGroups}), and the shared definitions seen are read from the scope query's first
 * answer at a definition of the module.
 */
export function dynamicContentsKey(context: ContentsContext): string {
  const active = context.activeModuleId();
  const groups = variableGroups(context.workspace, context.symbols, active).map((group) => [
    group.owner.kind === 'function' ? [group.owner.blockId, group.owner.name] : group.owner.kind,
    group.symbols.map(symbolKey),
  ]);
  const functions: unknown[] = [];
  // Any module's: a parameter may name a struct shared from another module, and Types offers a
  // *new … with* for another module's shared struct that the module sees.
  const userTypes: unknown[] = [];
  for (const symbol of context.symbols.allSymbols()) {
    if (symbol.kind === 'function' && (symbol.module === active || symbol.shared === true)) {
      // Another module's shared function is listed under its module, unless an own definition of
      // its name in its namespaces hides it (sharedDefinitionsSeen, below).
      functions.push([symbol.module, symbol.shared === true, ...symbolKey(symbol)]);
    } else if (symbol.kind === 'struct' || symbol.kind === 'enum' || symbol.kind === 'field') {
      // A struct's fields label and fill its *new … with*.
      userTypes.push([symbol.module, symbol.shared === true, ...symbolKey(symbol)]);
    }
  }
  // Which shared definitions the module sees changes also when a definition moves into or out of
  // a namespace, which changes no symbol's record.
  const seen = sharedDefinitionsSeen(context);
  const mode = contextMode(context);
  return JSON.stringify([
    mode === null ? null : modeKey(mode),
    // Definitions show *share with other modules* only in a project with several modules.
    isMultiModule(context),
    active,
    context.modules(),
    context.programModuleId(),
    groups,
    functions,
    userTypes,
    seen === null ? null : [...seen].sort(),
  ]);
}

/**
 * The items a category shows in the flyout for the context's project and mode: built for Program,
 * Variables, Functions and Types, the catalog entries for the others (the search over the toolbox's blocks,
 * ../search/index.ts).
 */
export function categoryContents(
  category: ToolboxCategoryJson,
  context: ContentsContext,
): Blockly.utils.toolbox.FlyoutItemInfo[] {
  const mode = contextMode(context);
  const multiModule = isMultiModule(context);
  switch (category.id) {
    case 'program':
      return withModuleCount(withLabelMode(programContents(context), mode), multiModule);
    case 'variables':
      return withModuleCount(withLabelMode(variablesContents(context), mode), multiModule);
    case 'functions':
      return withModuleCount(withLabelMode(functionsContents(context), mode), multiModule);
    case 'types':
      return withModuleCount(withLabelMode(typesContents(context), mode), multiModule);
    default:
      return staticCategoryContents(category.id, mode, multiModule);
  }
}

/** The categories the toolbox shows for the context's mode, in catalog order. */
export function shownToolboxCategories(context: ContentsContext): ToolboxCategoryJson[] {
  return shownCategories(contextMode(context));
}

/** The key a category definition carries so its toolbox item can find its icon. */
export const CATEGORY_KEY = 'b2cCategory';

/** A category definition of ours: Blockly's, plus the catalog category it shows. */
export type B2cCategoryInfo = Blockly.utils.toolbox.CategoryInfo & {
  readonly [CATEGORY_KEY]: CategoryId;
};

/**
 * The category definition of one toolbox category, dynamic or static; a static one's blocks are
 * marked with the module count ({@link withModuleCount}).
 */
function categoryDefinition(
  category: ToolboxCategoryJson,
  dynamic: boolean,
  mode: ToolboxMode,
  multiModule: boolean,
): B2cCategoryInfo {
  const custom = dynamic ? DYNAMIC_CATEGORY[category.id] : undefined;
  const common = {
    kind: B2C_CATEGORY_KIND,
    name: category.name,
    // Blockly makes a unique ID; a fixed one could repeat in the document (two canvases).
    id: undefined,
    categorystyle: toolboxCategoryStyle(category.id),
    colour: undefined,
    cssconfig: undefined,
    hidden: undefined,
    [CATEGORY_KEY]: category.id,
  };
  if (custom === undefined) {
    return { ...common, contents: staticCategoryContents(category.id, mode, multiModule) };
  }
  // Blockly's type for a dynamic category has no `name`, but its toolbox item reads one.
  return { ...common, custom };
}

/** The catalog category a toolbox category definition shows, or `null` for one not of ours. */
export function categoryOfDefinition(definition: unknown): CategoryId | null {
  if (typeof definition !== 'object' || definition === null || !(CATEGORY_KEY in definition)) {
    return null;
  }
  const id: unknown = (definition as Record<string, unknown>)[CATEGORY_KEY];
  return TOOLBOX.find((category) => category.id === id)?.id ?? null;
}

/**
 * Whether the toolbox shows a category: one the mode offers ({@link categoryGate}) with catalog
 * entries the mode offers, or one whose contents the editor builds. A category with no entries yet
 * (one of W2's, until its package adds blocks, docs/plans/m3-contracts/w2.md §2.1) or with none the
 * mode offers is not shown.
 */
export function isShownCategory(category: ToolboxCategoryJson, mode: ToolboxMode = null): boolean {
  if (mode !== null && !categoryGate(category.id, mode).allowed) {
    return false;
  }
  return (
    category.entries.some((entry) => offersBlock(entry.block, mode)) ||
    category.dynamic !== null ||
    DYNAMIC_CATEGORY[category.id] !== undefined
  );
}

/** The categories the toolbox shows, in catalog order. */
function shownCategories(mode: ToolboxMode): ToolboxCategoryJson[] {
  return TOOLBOX.filter((category) => isShownCategory(category, mode));
}

/**
 * The full toolbox: every category in catalog order (03 §3.7) that has blocks
 * ({@link isShownCategory}), with Program, Variables, Functions and Types built when they are
 * shown. The
 * dynamic categories need their callbacks registered on the workspace (the toolbox plugin does
 * that) before the toolbox shows them. `multiModule` marks the static categories' blocks that show
 * *share with other modules* (*struct*, *enum*), so a kept flyout block follows the module count.
 */
export function toolboxDefinition(
  mode: ToolboxMode = null,
  multiModule = false,
): Blockly.utils.toolbox.ToolboxInfo {
  return {
    kind: 'categoryToolbox',
    contents: shownCategories(mode).map((category) =>
      categoryDefinition(category, true, mode, multiModule),
    ),
  };
}

/**
 * The toolbox to inject a workspace with, before the toolbox plugin is attached: the same
 * categories, all static (dynamic ones show their catalog entries only), so injecting needs no
 * callbacks. The plugin replaces it with {@link toolboxDefinition}.
 */
export function initialToolboxDefinition(
  mode: ToolboxMode = null,
): Blockly.utils.toolbox.ToolboxInfo {
  return {
    kind: 'categoryToolbox',
    contents: shownCategories(mode).map((category) =>
      categoryDefinition(category, false, mode, false),
    ),
  };
}
