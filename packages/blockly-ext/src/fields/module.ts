/**
 * `b2c_module`: the module whose header a *use header of module* block includes
 * (docs/plans/m3-contracts/modules.md §7.3). It stores the module's ID as plain text, so a rename
 * keeps the value and the block follows the module; the block shows the module's current name.
 *
 * The menu lists the open project's modules by name, in the document's order
 * ({@link projectModules}), the block's own module among them. A value the menu does not list, a
 * module that was deleted or one of another project (a paste), is kept as it is and shown as
 * {@link missingModuleLabel}; the catalog reports it (`B2C-E0607`). The field has no catalog
 * default: the toolbox gives each block it offers a module of the project, and a field with nothing
 * chosen is left out of the project.
 */
import * as Blockly from 'blockly/core';

import { projectModules } from '../services';
import { B2cOptionsFieldBase } from './options-base';

/** The value of a module field with nothing chosen: no module ID is empty. */
export const NO_MODULE_VALUE = '';

/** What a module field with nothing chosen shows. */
export const NO_MODULE_LABEL = 'choose a module';

/** What a module field shows for a module the project does not have: `missing (mod_x)`. */
export function missingModuleLabel(moduleId: string): string {
  return `missing (${moduleId})`;
}

/** The module a *use header of module* block names. */
export class B2cModuleField extends B2cOptionsFieldBase {
  constructor(value: string | null = null) {
    super([[NO_MODULE_LABEL, NO_MODULE_VALUE]], value ?? NO_MODULE_VALUE, 'Modules');
  }

  /** The module ID the field holds, or `null` with nothing chosen. */
  getModuleId(): string | null {
    const value = this.getValue();
    return value === null || value === NO_MODULE_VALUE ? null : value;
  }

  /** The project's modules by name, then the current value when it is none of them. */
  override getOptions(): Blockly.MenuOption[] {
    const options: Blockly.MenuOption[] = projectModules().map(
      ({ id, name }): Blockly.MenuOption => [name, id],
    );
    const current = this.getValue();
    if (
      current !== null &&
      current !== NO_MODULE_VALUE &&
      !options.some((option) => option[1] === current)
    ) {
      options.push([missingModuleLabel(current), current]);
    }
    if (options.length === 0) {
      options.push([NO_MODULE_LABEL, NO_MODULE_VALUE]);
    }
    return options;
  }

  /** The module's current name, {@link missingModuleLabel} for one that is gone. */
  protected override getText_(): string | null {
    const value = this.getValue();
    if (value === null) {
      return null;
    }
    if (value === NO_MODULE_VALUE) {
      return NO_MODULE_LABEL;
    }
    return projectModules().find(({ id }) => id === value)?.name ?? missingModuleLabel(value);
  }

  /** Builds the field from a block definition: `{type: 'b2c_module', value?}`. */
  static override fromJson(
    options: Blockly.FieldConfig & { readonly value?: unknown },
  ): B2cModuleField {
    return new this(typeof options.value === 'string' ? options.value : null);
  }
}

/** Every module field of a workspace's blocks. */
function moduleFields(workspace: Blockly.Workspace): B2cModuleField[] {
  return workspace
    .getAllBlocks(false)
    .flatMap((block) => block.inputList.flatMap((input) => input.fieldRow))
    .filter((field): field is B2cModuleField => field instanceof B2cModuleField);
}

/**
 * Shows the current module names on every module field of a workspace and of its toolbox's flyout:
 * call it after the project's modules changed (a rename, a deletion, an Undo delete), which no
 * analysis reports.
 */
export function refreshModuleNames(workspace: Blockly.Workspace): void {
  const flyout =
    workspace instanceof Blockly.WorkspaceSvg && !workspace.isFlyout ? workspace.getFlyout() : null;
  const workspaces =
    flyout?.isVisible() === true ? [workspace, flyout.getWorkspace()] : [workspace];
  for (const field of workspaces.flatMap(moduleFields)) {
    field.forceRerender();
  }
}
