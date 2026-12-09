/**
 * *use header of module*'s field (docs/plans/m3-contracts/modules.md §7.3, R9b): the menu lists the
 * project's modules by name and stores the ID; a rename shows the new name on the same value; a
 * module that is gone keeps its value and shows as missing; nothing chosen is left out of the
 * project.
 */
import * as Blockly from 'blockly/core';
import { describe, expect, it } from 'vitest';

import {
  B2cModuleField,
  DEFAULT_EDITOR_SERVICES,
  FIELD_TYPE,
  NO_MODULE_LABEL,
  type ProjectModule,
  createCatalogField,
  catalogBlock,
  missingModuleLabel,
  readB2cField,
  refreshModuleNames,
  setEditorServices,
  writeB2cField,
} from '../src';
import { headlessWorkspace, setUpBlocks } from './helpers';

/** Services whose project has `modules`, which the test may change. */
function withModules(modules: ProjectModule[]): ProjectModule[] {
  setEditorServices({
    ...DEFAULT_EDITOR_SERVICES,
    symbols: { ...DEFAULT_EDITOR_SERVICES.symbols, projectModules: () => modules },
  });
  return modules;
}

/** The [label, value] pairs of a field's menu (its labels are text). */
function menu(field: B2cModuleField): [unknown, unknown][] {
  return field.getOptions().map((option): [unknown, unknown] => [option[0], option[1]]);
}

/** A block's field, which the test needs. */
function fieldOf(block: Blockly.Block, name: string): Blockly.Field {
  const field = block.getField(name);
  if (field === null) {
    throw new Error(`${block.type} has no field ${name}`);
  }
  return field;
}

describe('the module field', () => {
  it('is the catalog field of use header of module, with no default', () => {
    setUpBlocks();
    const def = catalogBlock('program.use_module');
    expect(def?.fields).toMatchObject([
      { name: 'MODULE', kind: 'module', options: [], types: [], default: null },
    ]);
    const first = def?.fields[0];
    const field = first === undefined ? null : createCatalogField(first);
    expect(field).toBeInstanceOf(B2cModuleField);
    // Nothing chosen: shown so, and left out of the project.
    expect(field?.getText()).toBe(NO_MODULE_LABEL);
    expect(field === null ? 'no field' : readB2cField(field)).toBeNull();
    expect(Blockly.registry.hasItem(Blockly.registry.Type.FIELD, FIELD_TYPE.module)).toBe(true);
  });

  it('lists the modules by name and stores the ID', () => {
    withModules([
      { id: 'mod_main', name: 'main' },
      { id: 'mod_utils', name: 'utils' },
    ]);
    const field = new B2cModuleField('mod_utils');
    expect(menu(field)).toEqual([
      ['main', 'mod_main'],
      ['utils', 'mod_utils'],
    ]);
    expect(field.getText()).toBe('utils');
    expect(readB2cField(field)).toBe('mod_utils');
    expect(writeB2cField(field, 'mod_main')).toBe(true);
    expect(field.getText()).toBe('main');
    expect(writeB2cField(field, true)).toBe(false);
  });

  it('follows a rename, since the ID stays', () => {
    const modules = withModules([
      { id: 'mod_main', name: 'main' },
      { id: 'mod_utils', name: 'utils' },
    ]);
    setUpBlocks();
    const workspace = headlessWorkspace();
    const block = workspace.newBlock('program.use_module');
    const field = fieldOf(block, 'MODULE');
    expect(field).toBeInstanceOf(B2cModuleField);
    expect(writeB2cField(field, 'mod_utils')).toBe(true);
    modules[1] = { id: 'mod_utils', name: 'tools' };
    refreshModuleNames(workspace);
    expect(field.getText()).toBe('tools');
    expect(readB2cField(field)).toBe('mod_utils');
  });

  it('keeps the value of a module that is gone, shown as missing', () => {
    const modules = withModules([
      { id: 'mod_main', name: 'main' },
      { id: 'mod_utils', name: 'utils' },
    ]);
    const field = new B2cModuleField('mod_utils');
    modules.pop();
    expect(field.getText()).toBe(missingModuleLabel('mod_utils'));
    expect(field.getText()).toBe('missing (mod_utils)');
    expect(menu(field)).toEqual([
      ['main', 'mod_main'],
      ['missing (mod_utils)', 'mod_utils'],
    ]);
    expect(readB2cField(field)).toBe('mod_utils');
  });

  it('lists nothing but its value without the project modules service', () => {
    const field = new B2cModuleField('mod_x');
    expect(menu(field)).toEqual([['missing (mod_x)', 'mod_x']]);
    expect(menu(new B2cModuleField())).toEqual([[NO_MODULE_LABEL, '']]);
  });
});
