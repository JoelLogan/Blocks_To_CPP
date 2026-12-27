/**
 * The slot services (./slots.ts): whether standard names are visible at a slot, the namespace a
 * definition is in (from the canvas, decided for R13b), the editor's label and the core's parse.
 */
import type { BdmDocument, CoreWasm, PreviewResult, SymbolInfo } from '@blocks2cpp/b2c-core-wasm';
import * as Blockly from 'blockly/core';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { disposeTestWorkspaces, injectedWorkspace, setUpToolboxBlocks } from '../toolbox/testing';
import { createSlotServices } from './slots';

beforeAll(() => {
  setUpToolboxBlocks();
});

afterEach(() => {
  disposeTestWorkspaces();
});

/** A canvas holding `blocks` (Blockly JSON), loaded without events. */
function canvas(blocks: readonly Blockly.serialization.blocks.State[]): Blockly.WorkspaceSvg {
  const workspace = injectedWorkspace('category');
  Blockly.Events.disable();
  try {
    for (const state of blocks) {
      Blockly.serialization.blocks.append(state, workspace);
    }
  } finally {
    Blockly.Events.enable();
  }
  return workspace;
}

const PRINT = (id: string) => ({ type: 'io.print', id });

function services(
  workspace: Blockly.Workspace,
  options: {
    textbook?: boolean;
    symbols?: readonly SymbolInfo[];
    core?: Partial<CoreWasm> | null;
  } = {},
) {
  const document = {
    project: { options: options.textbook === true ? { usingNamespaceStd: true } : {} },
    modules: [],
  } as unknown as BdmDocument;
  const preview = { symbols: options.symbols ?? [] } as unknown as PreviewResult;
  return createSlotServices({
    core: () => (options.core ?? null) as CoreWasm | null,
    preview: () => preview,
    document: () => document,
    workspace,
  });
}

describe('standard names in a slot', () => {
  it('are visible with Textbook style, after use namespace std here, or in the whole file', () => {
    const workspace = canvas([
      {
        type: 'program.main',
        id: 'main',
        inputs: {
          BODY: {
            block: {
              ...PRINT('before'),
              next: {
                block: {
                  type: 'program.use_namespace_here',
                  id: 'here',
                  next: { block: PRINT('after') },
                },
              },
            },
          },
        },
      },
    ]);
    const slots = services(workspace);
    expect(slots.stdVisible?.('after', 'VALUE')).toBe(true);
    expect(slots.stdVisible?.('before', 'VALUE')).toBe(false);
    workspace.getBlockById('here')?.setDisabledReason(true, 'manually_disabled');
    expect(slots.stdVisible?.('after', 'VALUE')).toBe(false);
    expect(services(workspace, { textbook: true }).stdVisible?.('before', 'VALUE')).toBe(true);
    workspace.newBlock('program.use_namespace', 'file');
    expect(slots.stdVisible?.('before', 'VALUE')).toBe(true);
  });
});

describe('the namespace of a definition', () => {
  it('is the namespace block around its declaring block on the canvas', () => {
    const workspace = canvas([
      {
        type: 'program.namespace',
        id: 'ns',
        fields: { NAME: { sym: 's_geo', name: 'geo' } },
        inputs: {
          DEFINITIONS: {
            block: {
              type: 'func.define',
              id: 'area',
              fields: { NAME: { sym: 's_area', name: 'area' } },
            },
          },
        },
      },
      { type: 'func.define', id: 'top', fields: { NAME: { sym: 's_top', name: 'top' } } },
    ]);
    const symbols = [
      { id: 's_area', name: 'area', kind: 'function', declBlock: 'area' },
      { id: 's_top', name: 'top', kind: 'function', declBlock: 'top' },
    ] as unknown as SymbolInfo[];
    const slots = services(workspace, { symbols });
    expect(slots.namespaceOf?.('s_area')).toBe('s_geo');
    expect(slots.namespaceOf?.('s_top')).toBeNull();
    expect(slots.namespaceOf?.('s_unknown')).toBeNull();
  });
});

describe('the namespaces at a slot', () => {
  it('are the namespace block around it, and the user namespaces that use namespace nominates', () => {
    const workspace = canvas([
      {
        type: 'program.namespace',
        id: 'ns',
        fields: { NAME: { sym: 's_geo', name: 'geo' } },
        inputs: {
          DEFINITIONS: {
            block: {
              type: 'func.define',
              id: 'area',
              fields: { NAME: { sym: 's_area', name: 'area' } },
              inputs: { BODY: { block: PRINT('inside') } },
            },
          },
        },
      },
      {
        type: 'program.main',
        id: 'main',
        inputs: {
          BODY: {
            block: {
              ...PRINT('before'),
              next: {
                block: {
                  type: 'program.use_namespace_here',
                  id: 'here',
                  fields: { NS: 's_shapes' },
                  next: { block: PRINT('after') },
                },
              },
            },
          },
        },
      },
      { type: 'program.use_namespace', id: 'file', fields: { NS: 's_geo' } },
      { type: 'program.use_namespace', id: 'std', fields: { NS: '::std' } },
    ]);
    const slots = services(workspace);
    expect(slots.namespaceAt?.('inside')).toBe('s_geo');
    expect(slots.namespaceAt?.('after')).toBeNull();
    expect(slots.nominatedAt?.('before')).toEqual(['s_geo']);
    expect(slots.nominatedAt?.('after')).toEqual(['s_geo', 's_shapes']);
    workspace.getBlockById('file')?.setDisabledReason(true, 'manually_disabled');
    expect(slots.nominatedAt?.('after')).toEqual(['s_shapes']);
    expect(slots.namespaceNames?.('s_geo')).toEqual(['geo']);
    expect(slots.namespaceNames?.('s_unknown')).toBeNull();
  });
});

describe('the label and the parse', () => {
  it('label the editor by its input and block, and parse with the running core', () => {
    const workspace = canvas([PRINT('p')]);
    const block = workspace.getBlockById('p');
    if (block === null) {
      throw new Error('no block');
    }
    const slots = services(workspace, {
      core: { slotParse: () => ({ ok: true, tree: { k: 'num', start: 0, end: 1 } }) },
    });
    expect(slots.label?.(block, 'VALUE')).toMatch(/^Expression for VALUE in “.+”$/u);
    expect(slots.parse?.({ tokens: [{ num: '1' }], names: [] })).toEqual({
      ok: true,
      tree: { k: 'num', start: 0, end: 1 },
    });
    expect(services(workspace).parse?.({ tokens: [], names: [] })).toBeNull();
  });
});
