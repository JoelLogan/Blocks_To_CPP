/** The editor services: names, scope, static types, dialogs and their installation. */
import type {
  BdmDocument,
  CoreWasm,
  PreviewResult,
  ScopeIndex,
  SymbolInfo,
} from '@blocks2cpp/b2c-core-wasm';
import {
  B2cSymbolDeclField,
  B2cSymbolRefField,
  BLOCK_DEFS,
  configureMutators,
  DEFAULT_EDITOR_SERVICES,
  EXPR_SHADOW_TYPE,
  getEditorServices,
  isExprShadowType,
  prim,
  refreshMutatorLabels,
  resetEditorServices,
} from '@blocks2cpp/blockly-ext';
import * as Blockly from 'blockly/core';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { DialogService } from '../../app/dialogs/service';
import { NO_SCOPE, useAppStore } from '../../app/store';
import { documentFixture, previewFixture } from '../../app/testing/fixtures';
import {
  disposeWorkspaces,
  EXAMPLE_PROJECTS,
  headlessWorkspace,
  loadText,
  present,
  startSession,
  testCore,
  type TestSession,
} from '../sync/testing';
import {
  analysisScope,
  createSymbolServices,
  defaultInputShadow,
  fieldDialogs,
  installEditorServices,
  MAX_LAST_KNOWN_NAMES,
  registerEditorBlocks,
  SymbolNames,
} from './index';
import { isDeclaringBlock } from './symbols';

const realCore = await testCore();

let running: TestSession | null = null;

afterEach(() => {
  running?.dispose();
  running = null;
  disposeWorkspaces();
  resetEditorServices();
});

function docDeclaring(decls: [string, string][], params: [string, string][] = []): BdmDocument {
  const doc = documentFixture();
  doc.modules = [
    {
      id: 'mod_main',
      name: 'main',
      workspace: {
        blocks: [
          {
            id: 'f',
            type: 'func.define',
            v: 1,
            x: 0,
            y: 0,
            extra: {
              params: params.map(([sym, name]) => ({ sym, name, type: 'int', mode: 'copy' })),
            },
            fields: { NAME: { sym: 's_f', name: 'helper' }, RETURNS: 'void' },
            statements: {
              BODY: decls.map(([sym, name], index) => ({
                id: `d${String(index)}`,
                type: 'var.declare',
                v: 1,
                fields: { CONST: false, NAME: { sym, name }, TYPE: 'int' },
              })),
            },
          },
        ],
      },
    },
  ];
  return doc;
}

function symbol(id: string, name: string, extra: Partial<SymbolInfo> = {}): SymbolInfo {
  return {
    id,
    name,
    kind: 'variable',
    isConst: false,
    type: 'int',
    module: 'mod_main',
    declBlock: 'd0',
    ...extra,
  } as SymbolInfo;
}

describe('symbol names', () => {
  it('come from every declaration and parameter of the document, and outlive deletion', () => {
    const names = new SymbolNames();
    expect(names.update(docDeclaring([['s_a', 'apple']], [['s_p', 'count']]))).toBe(true);
    // The same names again: nothing to redraw.
    expect(names.update(docDeclaring([['s_a', 'apple']], [['s_p', 'count']]))).toBe(false);
    expect(names.nameOf('s_a')).toBe('apple');
    expect(names.nameOf('s_p')).toBe('count');
    expect(names.nameOf('s_f')).toBe('helper');

    expect(names.update(docDeclaring([['s_a', 'avocado']]))).toBe(true);
    expect(names.nameOf('s_a')).toBe('avocado');
    // Deleted: the last-known name stays for the session.
    expect(names.nameOf('s_p')).toBe('count');

    names.alias(new Map([['s_a', 's_copy']]));
    expect(names.nameOf('s_copy')).toBe('avocado');

    names.reset();
    expect(names.nameOf('s_a')).toBeNull();
    expect(MAX_LAST_KNOWN_NAMES).toBeGreaterThan(1_000);
  });
});

describe('the symbol provider and the type oracle', () => {
  const preview: PreviewResult = {
    ...previewFixture(),
    blockTypes: JSON.parse(
      '{"b_get": "double", "__proto__": "bool", "b_bad": "nonsense", "b_m2": "string"}',
    ) as never,
    symbols: [
      symbol('s_x', 'x', { type: 'char' }),
      symbol('s_fn', 'area', {
        kind: 'function',
        params: [],
        returns: 'double',
        type: 'double',
      }),
    ],
  };

  it('answers scope queries from the core after the first preview, and names from the document first', () => {
    const symbolsInScope = vi.fn(() => [symbol('s_x', 'x')]);
    let core: CoreWasm | null = null;
    let current: PreviewResult | null = null;
    const services = createSymbolServices({
      core: () => core,
      preview: () => current,
      workspace: headlessWorkspace(),
      activeModule: () => 'mod_main',
    });
    expect(services.symbols.symbolsAt('b1', null)).toEqual([]);
    core = { symbolsInScope } as unknown as CoreWasm;
    // The core's kept analysis may be another project's until the first preview.
    expect(services.symbols.symbolsAt('b1', 'BODY')).toEqual([]);
    expect(symbolsInScope).not.toHaveBeenCalled();

    expect(services.symbols.nameOf('s_x')).toBeNull();
    current = preview;
    expect(services.symbols.symbolsAt('b1', 'BODY')).toEqual([symbol('s_x', 'x')]);
    expect(symbolsInScope).toHaveBeenCalledWith('b1', 'BODY');
    expect(services.symbols.nameOf('s_x')).toBe('x');
    services.names.update(docDeclaring([['s_x', 'renamed']]));
    expect(services.symbols.nameOf('s_x')).toBe('renamed');
  });

  it('answers from the store’s scope index first, nothing with NO_SCOPE (w5-performance.md §10.3)', () => {
    const symbolsInScope = vi.fn(() => [symbol('s_core', 'core')]);
    const core = { symbolsInScope } as unknown as CoreWasm;
    const fromIndex = [symbol('s_x', 'x')];
    const symbolsAt = vi.fn(() => fromIndex);
    let index: ScopeIndex | typeof NO_SCOPE | null = { symbolsAt } as unknown as ScopeIndex;
    const services = createSymbolServices({
      core: () => core,
      preview: () => preview,
      scope: () => index,
      workspace: headlessWorkspace(),
      activeModule: () => 'mod_main',
    });
    expect(services.symbols.symbolsAt('b1', 'BODY')).toEqual(fromIndex);
    expect(symbolsAt).toHaveBeenCalledWith('b1', 'BODY');
    expect(symbolsInScope).not.toHaveBeenCalled();
    // The worker previews, but no index fits: no answer (a canvas block falls back to its place).
    index = NO_SCOPE;
    expect(
      analysisScope({ core: () => core, preview: () => preview, scope: () => index }).symbolsAt(
        'b1',
        null,
      ),
    ).toBeNull();
    expect(symbolsInScope).not.toHaveBeenCalled();
    // A preview made on the main thread: the core answers.
    index = null;
    expect(services.symbols.symbolsAt('b1', null)).toEqual([symbol('s_core', 'core')]);
    // The type oracle's remembered answers follow the index.
    index = { symbolsAt } as unknown as ScopeIndex;
    const workspace = headlessWorkspace();
    const block = workspace.newBlock('var.get', 'b1');
    const oracle = createSymbolServices({
      core: () => core,
      preview: () => preview,
      scope: () => index,
      workspace,
      activeModule: () => 'mod_main',
    }).types;
    expect(oracle.visibleAt?.('s_x', block, null)).toBe(true);
    index = null;
    expect(oracle.visibleAt?.('s_x', block, null)).toBe(false);
  });

  it('answers nothing from a core that fails (a trap)', () => {
    const trapped = {
      symbolsInScope: () => {
        throw new Error('trapped');
      },
    } as unknown as CoreWasm;
    const scope = analysisScope({ core: () => trapped, preview: () => preview });
    expect(scope.symbolsAt('b1', null)).toEqual([]);
    expect(scope.allSymbols()).toEqual(preview.symbols);
    const services = createSymbolServices({
      core: () => trapped,
      preview: () => preview,
      workspace: headlessWorkspace(),
      activeModule: () => 'mod_main',
    });
    expect(services.symbols.symbolsAt('b1', null)).toEqual([]);
  });

  it('gives the analysed type of a block, or the type of the symbol a reference names', () => {
    let current: PreviewResult | null = null;
    const workspace = headlessWorkspace();
    const { types } = createSymbolServices({
      core: () => null,
      preview: () => current,
      workspace,
      activeModule: () => 'mod_main',
    });
    const block = (type: string, id: string): Blockly.Block => {
      const created = workspace.newBlock(type, id);
      created.initModel();
      return created;
    };
    const getter = block('var.get', 'b_get');
    expect(types.outputTypeOf(getter)).toBeNull();
    current = preview;
    expect(types.outputTypeOf(getter)).toEqual(prim('double'));
    // IDs are looked up as own keys only; values that are not static types are ignored.
    expect(types.outputTypeOf(block('math.number', '__proto__'))).toEqual(prim('bool'));
    expect(types.outputTypeOf(block('math.number', 'b_bad'))).toBeNull();
    // M2's `string` is not a type term: the wire says `std::string` (types.md §3.1).
    expect(types.outputTypeOf(block('math.number', 'b_m2'))).toBeNull();

    const fresh = block('var.get', 'b_new');
    (fresh.getField('VAR') as B2cSymbolRefField).setRef({ ref: 's_x' });
    expect(types.outputTypeOf(fresh)).toEqual(prim('char'));
    const call = block('func.call', 'b_call');
    (call.getField('FUNC') as B2cSymbolRefField).setRef({ ref: 's_fn' });
    expect(types.outputTypeOf(call)).toEqual(prim('double'));
    expect(types.outputTypeOf(block('math.number', 'b_other'))).toBeNull();
  });
});

describe('the blocks that declare names into lists', () => {
  /** A block of a type, with every checkbox ticked. */
  function stub(type: string): Blockly.Block {
    return { type, getField: () => ({ getValue: () => true }) } as unknown as Blockly.Block;
  }

  it('are every catalog block with a declaration field but the definitions without a body (w2.md §2.13, §5.3)', () => {
    for (const def of BLOCK_DEFS) {
      const declares = def.fields.some((field) => field.kind === 'symbol_decl');
      // A definition without a body (a struct, an enum, a global) declares its names into the
      // module only; a function declares its parameters into its body. A namespace's mouth holds
      // definitions, not a body (w3-modules.md §2.12).
      const body = def.statements.some((statement) => statement.definitions !== true);
      const expected = declares && (def.shape !== 'definition' || body);
      expect(isDeclaringBlock(stub(def.id)), def.id).toBe(expected);
    }
  });
});

describe('the scope of a block’s menus', () => {
  const guess = symbol('s_guess', 'guess', { declBlock: 'decl' });
  const secret = symbol('s_secret', 'secret', { declBlock: 'decl2' });

  /**
   * `main` (ID `main`) with `create guess` (`decl`) and `create secret` (`decl2`), a loose getter
   * (`loose`), and a core that answers for main's blocks only, as before its analysis has seen the
   * getter (plus `extra` answers).
   */
  function canvas(extra: Record<string, SymbolInfo[]> = {}) {
    const workspace = headlessWorkspace();
    Blockly.serialization.blocks.append(
      {
        type: 'program.main',
        id: 'main',
        inputs: {
          BODY: {
            block: {
              type: 'var.declare',
              id: 'decl',
              fields: { TYPE: 'int', NAME: { sym: 's_guess', name: 'guess' }, CONST: false },
              next: {
                block: {
                  type: 'var.declare',
                  id: 'decl2',
                  fields: { TYPE: 'int', NAME: { sym: 's_secret', name: 'secret' }, CONST: false },
                },
              },
            },
          },
        },
      },
      workspace,
    );
    const loose = Blockly.serialization.blocks.append(
      { type: 'var.get', id: 'loose', fields: { VAR: { ref: 's_guess' } } },
      workspace,
    );
    const scopes: Record<string, SymbolInfo[]> = {
      decl: [],
      decl2: [guess],
      'main/BODY': [],
      ...extra,
    };
    const symbolsInScope = vi.fn(
      (blockId: string, input: string | null) =>
        scopes[input === null ? blockId : `${blockId}/${input}`] ?? null,
    );
    const core = { symbolsInScope } as unknown as CoreWasm;
    const analysed: PreviewResult = { ...previewFixture(), symbols: [guess, secret] };
    const services = createSymbolServices({
      core: () => core,
      preview: () => analysed,
      workspace,
      activeModule: () => 'mod_main',
    });
    return { workspace, loose, services, symbolsInScope };
  }

  it('lists the core’s answer for a parked block: the end of main', () => {
    const { loose, services, symbolsInScope } = canvas({ loose: [guess, secret] });
    installEditorServices({
      symbols: services.symbols,
      types: services.types,
      dialogs: DEFAULT_EDITOR_SERVICES.dialogs,
    });
    const field = loose.getField('VAR') as B2cSymbolRefField;
    expect(field.menuOptions().map(([label]) => label)).toEqual(['guess', 'secret']);
    // The core's own answer: no walk to main.
    expect(symbolsInScope.mock.calls).toEqual([['loose', null]]);
  });

  it('lists what is visible at the end of main for a loose block not analysed yet', () => {
    const { loose, services } = canvas();
    installEditorServices({
      symbols: services.symbols,
      types: services.types,
      dialogs: DEFAULT_EDITOR_SERVICES.dialogs,
    });
    expect(services.symbols.symbolsAt('loose', null)).toEqual([guess, secret]);
    const field = loose.getField('VAR') as B2cSymbolRefField;
    expect(field.menuOptions().map(([label]) => label)).toEqual(['guess', 'secret']);
  });

  it('keeps an empty answer of the core: nothing is visible there', () => {
    const { services, symbolsInScope } = canvas({ loose: [] });
    expect(services.symbols.symbolsAt('loose', null)).toEqual([]);
    expect(symbolsInScope.mock.calls).toEqual([['loose', null]]);
  });

  it('asks the core as it is for a block that is not on the canvas', () => {
    const { services, symbolsInScope } = canvas();
    expect(services.symbols.symbolsAt('flyout_block', null)).toEqual([]);
    expect(symbolsInScope).toHaveBeenCalledWith('flyout_block', null);
  });
});

describe.skipIf(realCore === null)('the scope of a block’s menus with the compiler core', () => {
  it('lists main’s variables in the menu of a getter left loose on the canvas', async () => {
    const core = present(realCore, 'the compiler core');
    const text = EXAMPLE_PROJECTS['guessing_game.b2c'] ?? '';
    running = startSession(core, loadText(core, text));
    const session = running;
    await session.session.flush();
    expect(useAppStore.getState().analysis.preview).not.toBeNull();
    const getter = session.workspace.newBlock('var.get');
    getter.initModel();
    (getter.getField('VAR') as B2cSymbolRefField).setRef({ ref: 's_guess' });
    await session.session.flush();
    // The core answers the parked getter itself with the end of main (06 §6.5).
    expect(core.symbolsInScope(getter.id, null)?.map((symbol) => symbol.name)).toEqual([
      'guess',
      'secret',
    ]);
    const field = getter.getField('VAR') as B2cSymbolRefField;
    expect(field.menuOptions().map(([label]) => label)).toEqual(['guess', 'secret']);
  });
});

/** `greet(who)` (`f`, a void function of one parameter) and `main` calling it `count` times. */
function callsDocument(count: number): BdmDocument {
  const doc = documentFixture();
  const call = (index: number) => ({
    id: `call${String(index)}`,
    type: 'func.call_stmt',
    v: 1,
    extra: { argCount: 1 },
    fields: { FUNC: { ref: 's_greet' } },
    inputs: { ARG0: { expr: [{ num: String(index) }] } },
  });
  doc.modules = [
    {
      id: 'mod_main',
      name: 'main',
      workspace: {
        blocks: [
          {
            id: 'f',
            type: 'func.define',
            v: 1,
            x: 400,
            y: 0,
            extra: { params: [{ sym: 's_who', name: 'who', type: 'int', mode: 'copy' }] },
            fields: { NAME: { sym: 's_greet', name: 'greet' }, RETURNS: 'void' },
          },
          {
            id: 'main',
            type: 'program.main',
            v: 1,
            x: 0,
            y: 0,
            statements: { BODY: Array.from({ length: count }, (_, index) => call(index)) },
          },
        ],
      },
    },
  ];
  return doc;
}

describe('the parameters of the function a call names', () => {
  const greet = symbol('s_greet', 'greet', {
    kind: 'function',
    params: ['s_who'],
    returns: 'void',
    type: 'void',
    declBlock: 'f',
  });
  const elsewhere = symbol('s_other', 'other', {
    kind: 'function',
    params: [],
    returns: 'void',
    type: 'void',
    module: 'mod_other',
    declBlock: 'f_other',
  });

  it('come from the latest preview for a call on the canvas, without asking the core', () => {
    const workspace = headlessWorkspace();
    Blockly.serialization.blocks.append({ type: 'func.define', id: 'f' }, workspace);
    Blockly.serialization.blocks.append({ type: 'func.call_stmt', id: 'call' }, workspace);
    const symbolsInScope = vi.fn(() => []);
    let current: PreviewResult | null = null;
    const { symbols } = createSymbolServices({
      core: () => ({ symbolsInScope }) as unknown as CoreWasm,
      preview: () => current,
      workspace,
      activeModule: () => 'mod_main',
    });
    expect(symbols.functionParams?.('call', 's_greet')).toBeNull();
    current = { ...previewFixture(), symbols: [greet, elsewhere, symbol('s_x', 'x')] };
    expect(symbols.functionParams?.('call', 's_greet')).toEqual(['s_who']);
    // Not a function, unknown, or another module's function (its definition is not shown here).
    expect(symbols.functionParams?.('call', 's_x')).toBeNull();
    expect(symbols.functionParams?.('call', 's_missing')).toBeNull();
    expect(symbols.functionParams?.('call', 's_other')).toBeNull();
    // A call in the toolbox's flyout is labelled by the toolbox.
    expect(symbols.functionParams?.('flyout_call', 's_greet')).toBeNull();
    expect(symbolsInScope).not.toHaveBeenCalled();
  });
});

describe('the structs and enums the type fields list', () => {
  it('are those of the module shown, not every module of the program', () => {
    let shown: string | null = 'mod_a';
    const point = symbol('s_point', 'Point', {
      kind: 'struct',
      module: 'mod_a',
      declBlock: 'st_a',
    });
    const level = symbol('s_level', 'Level', { kind: 'enum', module: 'mod_a', declBlock: 'en_a' });
    const student = symbol('s_student', 'Student', {
      kind: 'struct',
      module: 'mod_b',
      declBlock: 'st_b',
    });
    const { symbols } = createSymbolServices({
      core: () => null,
      preview: () => ({
        ...previewFixture(),
        symbols: [point, student, level, symbol('s_x', 'x', { module: 'mod_a' })],
      }),
      workspace: headlessWorkspace(),
      activeModule: () => shown,
    });
    expect(symbols.userTypes?.()).toEqual([point, level]);
    shown = 'mod_b';
    expect(symbols.userTypes?.()).toEqual([student]);
    shown = null;
    expect(symbols.userTypes?.()).toEqual([]);
  });

  it('add the other modules’ shared ones the scope query lists (w3-modules.md §2.1)', () => {
    const own = symbol('s_point_a', 'Point', {
      kind: 'struct',
      module: 'mod_a',
      declBlock: 'st_a',
    });
    const sharedPoint = symbol('s_point_b', 'Point', {
      kind: 'struct',
      module: 'mod_b',
      declBlock: 'st_b',
      shared: true,
    });
    const grade = symbol('s_grade', 'Grade', {
      kind: 'enum',
      module: 'mod_b',
      declBlock: 'en_b',
      shared: true,
    });
    const hidden = symbol('s_hidden', 'Hidden', {
      kind: 'struct',
      module: 'mod_b',
      declBlock: 'st_h',
    });
    const names: Record<string, string> = { mod_a: 'main', mod_b: 'records' };
    // The core's answer at own's definition: both at global scope, so own hides the shared Point.
    const symbolsInScope = vi.fn((blockId: string) => (blockId === 'st_a' ? [grade, own] : null));
    const { symbols } = createSymbolServices({
      core: () => ({ symbolsInScope }) as unknown as CoreWasm,
      preview: () => ({ ...previewFixture(), symbols: [sharedPoint, grade, hidden, own] }),
      workspace: headlessWorkspace(),
      activeModule: () => 'mod_a',
      moduleName: (id) => names[id] ?? null,
    });
    expect(symbols.userTypes?.()).toEqual([own, grade]);
    expect(symbolsInScope).toHaveBeenCalledWith('st_a', null);
    // The type picker heads another module's types with its name, not the module shown's.
    expect(symbols.otherModuleName?.('mod_b')).toBe('records');
    expect(symbols.otherModuleName?.('mod_a')).toBeNull();
  });

  describe('beside an own type with the name of a shared one (06 §6.14.7)', () => {
    const ownBox = symbol('m_Box', 'Box', { kind: 'struct', module: 'mod_a', declBlock: 'm_box' });
    const sharedBox = symbol('u_Box', 'Box', {
      kind: 'struct',
      module: 'mod_b',
      declBlock: 'u_box',
      shared: true,
    });
    const sharedLevel = symbol('u_Level', 'Level', {
      kind: 'enum',
      module: 'mod_b',
      declBlock: 'u_level',
      shared: true,
    });
    const namespace = symbol('m_ns', 'geo', {
      kind: 'namespace',
      module: 'mod_a',
      declBlock: 'm_ns',
    });

    /** Symbol services over a fake core that answers `answer()` at module mod_a's definitions. */
    function services(
      preview: () => PreviewResult | null,
      answer: () => readonly SymbolInfo[] | null,
      shown: () => string | null = () => 'mod_a',
    ) {
      const symbolsInScope = vi.fn((blockId: string, input: string | null) =>
        input === null && (blockId === 'm_box' || blockId === 'm_ns') ? answer() : null,
      );
      const { symbols } = createSymbolServices({
        core: () => ({ symbolsInScope }) as unknown as CoreWasm,
        preview,
        workspace: headlessWorkspace(),
        activeModule: shown,
      });
      return { symbols, symbolsInScope };
    }

    it('lists a shared geo::Box beside an own ::Box, as the scope query does', () => {
      const preview = { ...previewFixture(), symbols: [ownBox, sharedBox, sharedLevel] };
      const { symbols } = services(
        () => preview,
        () => [ownBox, sharedBox, sharedLevel],
      );
      expect(symbols.userTypes?.()).toEqual([ownBox, sharedBox, sharedLevel]);
    });

    it('lists only the own geo::Box beside a shared geo::Box', () => {
      const preview = {
        ...previewFixture(),
        symbols: [namespace, ownBox, sharedBox, sharedLevel],
      };
      const { symbols } = services(
        () => preview,
        () => [ownBox, sharedLevel, namespace],
      );
      expect(symbols.userTypes?.()).toEqual([ownBox, sharedLevel]);
    });

    it('follow a definition moved into or out of a namespace (no symbol record changes)', () => {
      // Own Box first at global scope, then moved into geo (where the shared Box is), then back.
      let current: PreviewResult = { ...previewFixture(), symbols: [ownBox, sharedBox] };
      let seen: readonly SymbolInfo[] = [ownBox, sharedBox];
      const { symbols } = services(
        () => current,
        () => seen,
      );
      expect(symbols.userTypes?.()).toEqual([ownBox, sharedBox]);
      current = { ...previewFixture(), symbols: [namespace, ownBox, sharedBox] };
      seen = [ownBox, namespace];
      expect(symbols.userTypes?.()).toEqual([ownBox]);
      current = { ...previewFixture(), symbols: [ownBox, sharedBox] };
      seen = [ownBox, sharedBox];
      expect(symbols.userTypes?.()).toEqual([ownBox, sharedBox]);
    });

    it('list nothing without a preview, every shared one in a module with no definition', () => {
      let current: PreviewResult | null = null;
      let shown: string | null = 'mod_a';
      const { symbols, symbolsInScope } = services(
        () => current,
        () => [ownBox],
        () => shown,
      );
      expect(symbols.userTypes?.()).toEqual([]);
      // Module mod_c has no definition: nothing of its own hides a shared one.
      current = { ...previewFixture(), symbols: [ownBox, sharedBox, sharedLevel] };
      shown = 'mod_c';
      expect(symbols.userTypes?.()).toEqual([sharedBox, sharedLevel]);
      // No module shown: the same.
      shown = null;
      expect(symbols.userTypes?.()).toEqual([sharedBox, sharedLevel]);
      // Neither asks the scope query.
      expect(symbolsInScope).not.toHaveBeenCalled();
    });

    it('list no shared one while no definition of the module shown has an answer', () => {
      const preview = { ...previewFixture(), symbols: [ownBox, sharedBox, sharedLevel] };
      const { symbols, symbolsInScope } = services(
        () => preview,
        () => null,
      );
      expect(symbols.userTypes?.()).toEqual([ownBox]);
      expect(symbolsInScope).toHaveBeenCalledWith('m_box', null);
    });

    it('ask nothing of the scope query when no other module shares a type', () => {
      const preview = { ...previewFixture(), symbols: [ownBox] };
      const { symbols, symbolsInScope } = services(
        () => preview,
        () => [ownBox],
      );
      expect(symbols.userTypes?.()).toEqual([ownBox]);
      expect(symbolsInScope).not.toHaveBeenCalled();
    });
  });
});

describe('whether a function has overloads', () => {
  it('is whether another function of its module has its name', () => {
    const fn = (id: string, name: string, module: string): SymbolInfo =>
      symbol(id, name, { kind: 'function', params: [], returns: 'int', module, declBlock: id });
    let current: PreviewResult | null = null;
    const { symbols } = createSymbolServices({
      core: () => null,
      preview: () => current,
      workspace: headlessWorkspace(),
      activeModule: () => 'mod_main',
    });
    expect(symbols.sharesName?.('s_a1')).toBe(false);
    current = {
      ...previewFixture(),
      symbols: [
        fn('s_a1', 'area', 'mod_main'),
        fn('s_a2', 'area', 'mod_main'),
        fn('s_a3', 'area', 'mod_other'),
        fn('s_sq', 'square', 'mod_main'),
        fn('s_sq2', 'square', 'mod_other'),
        symbol('s_x', 'area'),
      ],
    };
    expect(symbols.sharesName?.('s_a1')).toBe(true);
    expect(symbols.sharesName?.('s_a3')).toBe(false);
    expect(symbols.sharesName?.('s_sq')).toBe(false);
    expect(symbols.sharesName?.('s_x')).toBe(false);
    expect(symbols.sharesName?.('s_missing')).toBe(false);
  });
});

describe.skipIf(realCore === null)('call argument labels with the compiler core', () => {
  it('cost no scope query after an analysis, with 50 calls on the canvas', async () => {
    const core = present(realCore, 'the compiler core');
    const symbolsInScope = vi.fn((blockId: string, input: string | null) =>
      core.symbolsInScope(blockId, input),
    );
    running = startSession({ ...core, symbolsInScope }, callsDocument(50));
    const { workspace, session } = running;
    await session.flush();
    expect(useAppStore.getState().analysis.preview).not.toBeNull();
    const calls = workspace.getBlocksByType('func.call_stmt', false);
    expect(calls).toHaveLength(50);
    // The call mutator's label before ARG0 (blockly-ext's `B2C_LABEL_` and the input's name).
    const labels = () => calls.map((call) => call.getField('B2C_LABEL_ARG0')?.getText() ?? null);
    expect(new Set(labels())).toEqual(new Set(['who:']));

    // Another analysis (a block added loose) relabels every call from the preview's symbols.
    symbolsInScope.mockClear();
    workspace.newBlock('io.print').initModel();
    await session.flush();
    refreshMutatorLabels(workspace);
    expect(symbolsInScope).not.toHaveBeenCalled();
    expect(new Set(labels())).toEqual(new Set(['who:']));
  });
});

describe('installing the services', () => {
  it('reaches the fields, and is withdrawn again', () => {
    const services = createSymbolServices({
      core: () => null,
      preview: () => null,
      workspace: headlessWorkspace(),
      activeModule: () => 'mod_main',
    });
    const alert = vi.fn(() => Promise.resolve());
    const confirm = vi.fn(() => Promise.resolve(true));
    const prompt = vi.fn(() => Promise.resolve('typed'));
    const dialogs = { alert, confirm, prompt, choose: vi.fn() } as unknown as DialogService;
    const uninstall = installEditorServices({
      symbols: services.symbols,
      types: services.types,
      dialogs: fieldDialogs(dialogs),
    });
    expect(getEditorServices().symbols).toBe(services.symbols);
    void getEditorServices().dialogs?.prompt('Name?', 'value');
    expect(prompt).toHaveBeenCalledWith({ message: 'Name?', defaultValue: 'value' });
    void getEditorServices().dialogs?.confirm('Sure?');
    expect(confirm).toHaveBeenCalledWith({ message: 'Sure?' });
    void getEditorServices().dialogs?.alert('Done');
    expect(alert).toHaveBeenCalledWith({ message: 'Done' });

    uninstall();
    expect(getEditorServices().symbols).not.toBe(services.symbols);
  });

  it('gives new variadic parts the catalog default as an absent shadow', () => {
    const block = {} as Blockly.Block;
    const withDefault = defaultInputShadow(
      block,
      {
        name: 'ITEM',
        check: 'any',
        optional: false,
        repeat: { count: 'itemCount', plus: 0 },
        default: [{ str: 'Hello, world!' }],
        type: null,
        assign: false,
      },
      'ITEM1',
    );
    expect(withDefault?.type).toBe(EXPR_SHADOW_TYPE.str);
    expect(isExprShadowType(withDefault?.type ?? '')).toBe(true);
    expect(withDefault?.extraState).toMatchObject({ absent: true });
    expect(
      defaultInputShadow(
        block,
        {
          name: 'ARG',
          check: 'any',
          optional: false,
          repeat: null,
          default: [],
          type: null,
          assign: false,
        },
        'ARG0',
      ),
    ).toBeNull();
  });

  // The toolbox's flyout builds its blocks while Blockly.inject runs, before the services are
  // installed, and keeps them (../toolbox/inflater.ts): *try*'s catch row was kept as `name`.
  it('names a block’s new parts the editor’s way from registration on, before any services', () => {
    // As after an editor closed: the mutators' hooks back to blockly-ext's defaults.
    configureMutators({ symbols: null, inputShadow: null, newSymbolId: null, declName: null });
    registerEditorBlocks();
    const workspace = headlessWorkspace();
    const block = Blockly.serialization.blocks.append(
      { type: 'error.try', extraState: { catchCount: 2 } },
      workspace,
    );
    const names = ['NAME0', 'NAME1'].map((name) => {
      const field = block.getField(name);
      return field instanceof B2cSymbolDeclField ? field.getDecl()?.name : null;
    });
    expect(names).toEqual(['e', 'e']);
  });
});
