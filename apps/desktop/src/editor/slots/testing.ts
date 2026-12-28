/**
 * Test support for *Expand into blocks* and *Collapse to text* (not used by the app): a project
 * with a variable, a struct, an enum and a function of each kind the mapping reads, its symbols
 * from the real core's analysis, the editor services the mapping asks, and canvases with a slot
 * or a block tree in a *print*.
 */
import type {
  BdmBlock,
  BdmDocument,
  CoreWasm,
  InputValue,
  SymbolInfo,
  TokenJson,
} from '@blocks2cpp/b2c-core-wasm';
import { DEFAULT_EDITOR_SERVICES, setEditorServices } from '@blocks2cpp/blockly-ext';
import * as Blockly from 'blockly/core';

import { buildBlockTree } from '../sync/bdmToWorkspace';
import { renderedWorkspace, setViewSize } from '../sync/testing';
import { readBlockTrees } from '../sync/workspaceToBdm';

/** The program's options, as a new project has them. */
const OPTIONS = {
  showAdvanced: false,
  manualMemory: false,
  preferPlainStd: false,
  formattingStyle: 'stream',
  checkedIndexing: true,
};

/** `create name: type = value` in `main`. */
function declare(sym: string, name: string, type: unknown, value: readonly TokenJson[]) {
  return {
    id: `b_decl_${name}`,
    type: 'var.declare',
    v: 1,
    fields: { CONST: false, NAME: { sym, name }, TYPE: type },
    ...(value.length === 0 ? {} : { inputs: { VALUE: { expr: [...value] } } }),
  };
}

/** The ID of the *print* whose `ITEM0` holds the expression of {@link slotDocument}. */
export const PRINT_ID = 'b_print';

/** The *print* block, holding `item`. */
export function printNode(item: InputValue): BdmBlock {
  return {
    id: PRINT_ID,
    type: 'io.print',
    v: 1,
    extra: { itemCount: 1 },
    fields: { NEWLINE: true, SEP: 'none', STREAM: 'out' },
    inputs: { ITEM0: item },
  };
}

/**
 * A project whose `main` creates the variables `a`, `b` (int), `d` (double), `s`, `t` (string),
 * `ok`, `on` (bool), `c` (char), `v` (list of int), `names` (list of string), `m` (map from string
 * to int), `st` (set of int) and `p` (a struct `P` with fields `x` and `name`), next to an enum `C`
 * (`red`, `green`) and the functions `f(n: int) -> int` and `g() -> string`, then prints `item`.
 */
export function slotDocument(item: InputValue = { expr: [{ num: '0' }] }): BdmDocument {
  const body = [
    declare('s_a', 'a', 'int', [{ num: '1' }]),
    declare('s_b', 'b', 'int', [{ num: '2' }]),
    declare('s_d', 'd', 'double', [{ num: '1.5' }]),
    declare('s_s', 's', 'std::string', [{ str: 'x' }]),
    declare('s_t', 't', 'std::string', [{ str: 'y' }]),
    declare('s_ok', 'ok', 'bool', [{ kw: 'true' }]),
    declare('s_on', 'on', 'bool', [{ kw: 'false' }]),
    declare('s_c', 'c', 'char', [{ chr: 'a' }]),
    declare('s_v', 'v', { 'std::vector': 'int' }, [{ op: '{' }, { num: '1' }, { op: '}' }]),
    declare('s_names', 'names', { 'std::vector': 'std::string' }, []),
    declare('s_m', 'm', { 'std::map': ['std::string', 'int'] }, []),
    declare('s_st', 'st', { 'std::set': 'int' }, []),
    declare('s_p', 'p', { ref: 's_P' }, []),
    printNode(item),
  ];
  const document = {
    format: 'blocks2cpp/project',
    formatVersion: 2,
    generator: { app: '0.1.0', catalog: '1.3.0' },
    project: {
      id: 'prj_slots',
      name: 'Slots',
      language: { standard: 'c++20' },
      options: OPTIONS,
      build: {
        configurations: {
          debug: {
            optimization: 'none',
            debugInfo: true,
            sanitizers: [],
            warnings: 'helpful',
            hardening: true,
          },
          release: {
            optimization: 'speed',
            debugInfo: false,
            sanitizers: [],
            warnings: 'helpful',
            hardening: true,
          },
        },
      },
      run: { workingDirectory: 'project' },
    },
    modules: [
      {
        id: 'mod_main',
        name: 'main',
        workspace: {
          blocks: [
            {
              id: 'b_struct',
              type: 'type.struct',
              v: 1,
              x: 0,
              y: 0,
              extra: {
                fields: [
                  { name: 'x', sym: 's_P_x', type: 'int' },
                  { name: 'name', sym: 's_P_name', type: 'std::string' },
                ],
              },
              fields: {
                COMPARABLE: false,
                NAME: { sym: 's_P', name: 'P' },
                PRINTABLE: false,
                SHARED: false,
              },
            },
            {
              id: 'b_enum',
              type: 'type.enum',
              v: 1,
              x: 0,
              y: 120,
              extra: {
                values: [
                  { name: 'red', sym: 's_C_red' },
                  { name: 'green', sym: 's_C_green' },
                ],
              },
              fields: { NAME: { sym: 's_C', name: 'C' }, SHARED: false },
            },
            {
              id: 'b_f',
              type: 'func.define',
              v: 1,
              x: 0,
              y: 240,
              extra: { params: [{ mode: 'copy', name: 'n', sym: 's_f_n', type: 'int' }] },
              fields: { NAME: { sym: 's_f', name: 'f' }, RETURNS: 'int' },
              statements: {
                BODY: [
                  {
                    id: 'b_f_return',
                    type: 'func.return',
                    v: 1,
                    inputs: { VALUE: { expr: [{ ref: 's_f_n' }] } },
                  },
                ],
              },
            },
            {
              id: 'b_g',
              type: 'func.define',
              v: 1,
              x: 0,
              y: 400,
              extra: { params: [] },
              fields: { NAME: { sym: 's_g', name: 'g' }, RETURNS: 'std::string' },
              statements: {
                BODY: [
                  {
                    id: 'b_g_return',
                    type: 'func.return',
                    v: 1,
                    inputs: { VALUE: { expr: [{ str: 'g' }] } },
                  },
                ],
              },
            },
            { id: 'b_main', type: 'program.main', v: 1, x: 0, y: 560, statements: { BODY: body } },
          ],
        },
      },
    ],
  };
  return document as unknown as BdmDocument;
}

/** Loads `document` with the core's loader; throws when it does not load. */
export function loadSlotDocument(core: CoreWasm, document: BdmDocument): BdmDocument {
  const loaded = core.load(new TextEncoder().encode(JSON.stringify(document)));
  if (!loaded.ok) {
    throw new Error(
      `The test project does not load: ${loaded.diagnostics.map((d) => `${d.code} ${d.message}`).join('; ')}`,
    );
  }
  return loaded.document;
}

/** The symbols of {@link slotDocument}, from the core's analysis. */
export function slotSymbols(core: CoreWasm): readonly SymbolInfo[] {
  const document = loadSlotDocument(core, slotDocument());
  return core.update(JSON.stringify(document), { indentWidth: 4 }).symbols;
}

/**
 * Installs the editor services the mapping asks: every symbol of {@link slotDocument} in scope
 * everywhere, and the core's `slot_parse`.
 */
export function installSlotServices(core: CoreWasm, symbols: readonly SymbolInfo[]): void {
  const byId = new Map(symbols.map((symbol) => [symbol.id, symbol]));
  setEditorServices({
    ...DEFAULT_EDITOR_SERVICES,
    symbols: {
      symbolsAt: () => symbols,
      nameOf: (id) => byId.get(id)?.name ?? null,
    },
    types: { outputTypeOf: () => null, symbol: (id) => byId.get(id) ?? null },
    slots: { parse: (request) => core.slotParse(request) },
  });
}

/**
 * A rendered canvas with scrollbars and a size, as the editor's: Blockly then keeps blocks where
 * they are (on a canvas without a size it moves them into view, a change of its own that would
 * clear the redo history). Disposed by `disposeWorkspaces`.
 */
export function slotCanvas(): Blockly.WorkspaceSvg {
  const workspace = renderedWorkspace({ move: { scrollbars: true, drag: true } });
  setViewSize(workspace, 1000, 700);
  Blockly.svgResize(workspace);
  return workspace;
}

/** Builds `node` on `workspace` as a *print* (Blockly's events off) and returns the print. */
export function printOn(workspace: Blockly.Workspace, item: InputValue): Blockly.Block {
  return buildBlockTree(workspace, printNode(item), { kind: 'top', x: 40, y: 40 });
}

/** The print's `ITEM0`, read as the project stores it. */
export function itemOf(print: Blockly.Block): InputValue | undefined {
  return readBlockTrees([print], false)[0]?.inputs?.['ITEM0'];
}

/** A block tree without its IDs, for comparing. */
export function withoutIds(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.map(withoutIds);
  }
  if (typeof value !== 'object' || value === null) {
    return value;
  }
  const out: Record<string, unknown> = {};
  for (const [key, inner] of Object.entries(value)) {
    if (key !== 'id') {
      out[key] = withoutIds(inner);
    }
  }
  return out;
}

/** A block of the plan for comparing: type, fields, counts and inputs (`v` 1, no ID). */
export function blk(
  type: string,
  fields: Readonly<Record<string, unknown>> = {},
  inputs: Readonly<Record<string, unknown>> = {},
  extra?: Readonly<Record<string, number>>,
): Record<string, unknown> {
  return {
    type,
    v: 1,
    ...(extra === undefined ? {} : { extra }),
    ...(Object.keys(fields).length === 0 ? {} : { fields }),
    ...(Object.keys(inputs).length === 0 ? {} : { inputs }),
  };
}

/** An input holding `tokens`. */
export function slot(...tokens: TokenJson[]): { expr: TokenJson[] } {
  return { expr: tokens };
}

/** An input holding a block. */
export function nested(block: unknown): { block: unknown } {
  return { block };
}

/** Token makers. */
export const T = {
  num: (num: string): TokenJson => ({ num }),
  str: (str: string): TokenJson => ({ str }),
  chr: (chr: string): TokenJson => ({ chr }),
  kw: (kw: string): TokenJson => ({ kw }),
  op: (op: string): TokenJson => ({ op }),
  ref: (ref: string): TokenJson => ({ ref }),
};
