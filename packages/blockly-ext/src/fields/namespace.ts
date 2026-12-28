/**
 * `b2c_namespace`: the namespace a *use namespace* block nominates, for the whole file or, on
 * *use namespace … here*, from its place to the end of its statement list (docs/plans/m3-contracts/
 * w3-modules.md §1.4, §2.9, §2.12). It stores text: a standard namespace as `::` and its name
 * (`::std`, `::std::chrono`), which no symbol ID can be, or a user namespace's symbol ID. Codegen
 * prints only the name the analyser resolved, never the stored text.
 *
 * The menu offers `std` and its sub-namespaces ({@link STANDARD_NAMESPACES}) that the editor's mode
 * offers (the option filter: `std::numbers`, `std::ranges` and `std::views` need C++20), then the
 * top-level namespaces of the module's canvas, each by name once (one namespace may be several
 * *namespace* blocks; the one with the lowest block ID stands for it, as the analyser picks the
 * first, unless the field's value names another of them, which the analyser takes as the same
 * namespace). When the block a value names is deleted while another top-level block of its name
 * stays on the canvas, the value follows the namespace to that block, in the deletion's undo step
 * ({@link followNamespaces}). A value the menu does not list, such as a namespace another module
 * declares, one that is gone or a sub-namespace the project's standard lacks, is kept and shown by
 * the namespace's current name, or as it is; the analyser reports a namespace that is gone or not
 * top-level (`B2C-E0201`, `B2C-E0207`) and a sub-namespace newer than the standard (`B2C-E0703`).
 * Package N2 widens the menu to the other modules' namespaces through the scope query.
 */
import * as Blockly from 'blockly/core';

import { nameOf } from '../services';
import { optionOffered } from './option-filter';
import { B2cOptionsFieldBase, type OptionPair } from './options-base';
import { B2cSymbolDeclField } from './symbol-decl';

/** The stored value of the standard namespace `std`. */
export const STD_NAMESPACE_VALUE = '::std';

/**
 * `std` and the closed list of its sub-namespaces a directive may nominate, in the list's order
 * (06 §6.14.3 rule 6; `b2c-ir`'s `StdNamespace`), as `[label, stored value]` pairs.
 */
export const STANDARD_NAMESPACES: readonly OptionPair[] = Object.freeze(
  [
    'std',
    'std::chrono',
    'std::this_thread',
    'std::filesystem',
    'std::numbers',
    'std::ranges',
    'std::views',
  ].map((name): OptionPair => [name, `::${name}`]),
);

/** The block type of a namespace, whose `NAME` field declares it. */
const NAMESPACE_BLOCK = 'program.namespace';

/** The label of a stored standard name (`::std::chrono` → `std::chrono`), or `null`. */
function standardLabel(value: string): string | null {
  return value.startsWith('::') ? value.slice(2) : null;
}

/** The block types of *use namespace*, whose `NS` field is a {@link B2cNamespaceField}. */
const USE_NAMESPACE_BLOCKS: ReadonlySet<string> = new Set([
  'program.use_namespace',
  'program.use_namespace_here',
]);

/**
 * The top-level namespaces on a workspace as `[name, symbol ID]` pairs, sorted by name, each name
 * once: the block with the lowest ID stands for a name several blocks share, unless one of them
 * declares `kept`, which then stands for it.
 */
export function topLevelNamespaces(workspace: Blockly.Workspace, kept?: string): OptionPair[] {
  const byName = new Map<string, { readonly id: string; readonly sym: string }>();
  for (const block of workspace.getTopBlocks(false)) {
    if (block.type !== NAMESPACE_BLOCK || block.isInsertionMarker()) {
      continue;
    }
    const field = block.getField('NAME');
    const decl = field instanceof B2cSymbolDeclField ? field.getDecl() : null;
    if (decl === null || decl.name === '') {
      continue;
    }
    const known = byName.get(decl.name);
    if (known === undefined || decl.sym === kept || (known.sym !== kept && block.id < known.id)) {
      byName.set(decl.name, { id: block.id, sym: decl.sym });
    }
  }
  return [...byName]
    .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([name, { sym }]) => [name, sym]);
}

/** The workspaces whose *use namespace* blocks follow their namespaces. */
const following = new WeakSet<Blockly.Workspace>();

/** The symbol ID and name a deleted *namespace* block declared, or `null`. */
function deletedNamespace(state: unknown): { readonly sym: string; readonly name: string } | null {
  if (typeof state !== 'object' || state === null) {
    return null;
  }
  const { type, fields } = state as { readonly type?: unknown; readonly fields?: unknown };
  if (type !== NAMESPACE_BLOCK || typeof fields !== 'object' || fields === null) {
    return null;
  }
  const decl: unknown = (fields as Record<string, unknown>)['NAME'];
  if (typeof decl !== 'object' || decl === null) {
    return null;
  }
  const { sym, name } = decl as { readonly sym?: unknown; readonly name?: unknown };
  return typeof sym === 'string' && typeof name === 'string' ? { sym, name } : null;
}

/**
 * Keeps the *use namespace* blocks of `workspace` on their namespaces: when a *namespace* block is
 * deleted (not by Undo or Redo, which replay what was recorded) while another top-level block of
 * its name stays, each *use namespace* block that names the deleted block names that one instead,
 * in the deletion's event group, so one Undo takes back both. Without such a block the value stays
 * as it is, and the analyser reports a namespace that is gone (`B2C-E0201`). Installed once per
 * workspace by the first {@link B2cNamespaceField} on it; a flyout's blocks are never deleted so.
 */
export function followNamespaces(workspace: Blockly.Workspace): void {
  if (workspace.isFlyout || following.has(workspace)) {
    return;
  }
  following.add(workspace);
  workspace.addChangeListener((event) => {
    if (!(event instanceof Blockly.Events.BlockDelete) || !event.recordUndo) {
      return;
    }
    const gone = deletedNamespace(event.oldJson);
    if (gone === null) {
      return;
    }
    const stays = topLevelNamespaces(workspace).find(([name]) => name === gone.name)?.[1];
    if (stays === undefined) {
      return;
    }
    const group = Blockly.Events.getGroup();
    Blockly.Events.setGroup(event.group === '' ? group : event.group);
    try {
      for (const block of workspace.getAllBlocks(false)) {
        const field = USE_NAMESPACE_BLOCKS.has(block.type) ? block.getField('NS') : null;
        if (field instanceof B2cNamespaceField && field.getValue() === gone.sym) {
          field.setValue(stays);
        }
      }
    } finally {
      Blockly.Events.setGroup(group);
    }
  });
}

/** The namespace a *use namespace* block names. */
export class B2cNamespaceField extends B2cOptionsFieldBase {
  constructor(value: string | null = STD_NAMESPACE_VALUE, menuLabel = 'Namespaces') {
    super([...STANDARD_NAMESPACES], value, menuLabel);
  }

  /** Attaches the field to its block, whose workspace then follows its namespaces. */
  override setSourceBlock(block: Blockly.Block): void {
    super.setSourceBlock(block);
    followNamespaces(block.workspace);
  }

  /**
   * The standard namespaces the editor's mode offers, the canvas's top-level namespaces, and the
   * current value when it is none of them.
   */
  override getOptions(useCache?: boolean): Blockly.MenuOption[] {
    const block = this.getSourceBlock();
    const workspace = block?.workspace;
    const current = this.getValue();
    const name = this.name;
    const options: Blockly.MenuOption[] = super
      .getOptions(useCache)
      .filter(
        (option) =>
          block === null ||
          name === undefined ||
          typeof option[1] !== 'string' ||
          option[1] === current ||
          optionOffered(block, name, option[1]),
      );
    if (workspace !== undefined) {
      options.push(
        ...topLevelNamespaces(workspace, current ?? undefined).map(
          ([name, sym]): Blockly.MenuOption => [name, sym],
        ),
      );
    }
    if (current !== null && !options.some((option) => option[1] === current)) {
      options.push([this.getText_() ?? current, current]);
    }
    return options;
  }

  /** A standard name without its leading `::`; a symbol ID as its namespace's current name. */
  protected override getText_(): string | null {
    const value = this.getValue();
    if (value === null) {
      return null;
    }
    const standard = standardLabel(value);
    if (standard !== null) {
      return standard;
    }
    const workspace = this.getSourceBlock()?.workspace;
    const listed =
      workspace === undefined
        ? undefined
        : topLevelNamespaces(workspace, value).find(([, sym]) => sym === value);
    return listed?.[0] ?? nameOf(value) ?? super.getText_();
  }

  /** Builds the field from a block definition: `{type: 'b2c_namespace', value?}`. */
  static override fromJson(
    options: Blockly.FieldConfig & { readonly value?: unknown },
  ): B2cNamespaceField {
    return new this(typeof options.value === 'string' ? options.value : STD_NAMESPACE_VALUE);
  }
}
