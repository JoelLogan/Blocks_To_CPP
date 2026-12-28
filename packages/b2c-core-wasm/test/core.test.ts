// The wrapper around one instance's glue, with a fake glue: JSON parsing, error envelopes, traps
// and input bounds. Runs without a build.

import { describe, expect, it, vi } from 'vitest';

import { coreMemoryBytes, createCore, type GlueFunctions, MAX_DOCUMENT_BYTES } from '../src/core';
import { CoreError, CoreTrap } from '../src/errors';

const VERSION = '{"app":"0.1.0","catalog":"1.0.0","formatVersion":1,"sourceMapVersion":2}';

function fakeGlue(overrides: Partial<GlueFunctions> = {}): GlueFunctions {
  return {
    version: vi.fn(() => VERSION),
    load: vi.fn(() => '{"ok":false,"diagnostics":[]}'),
    canonical: vi.fn(() => '{"ok":false,"diagnostics":[]}'),
    update: vi.fn(() => '{"stage":"load","diagnostics":[],"files":[]}'),
    symbols_in_scope: vi.fn(() => '[]'),
    scope_index: vi.fn(() => 'null'),
    conversion_table: vi.fn(() => '[{"from":"int","to":"double","conversion":"widening"}]'),
    clipboard_make: vi.fn(() => '{"ok":true,"payload":"{}","diagnostics":[]}'),
    paste_prepare: vi.fn(() => '{"ok":false,"unresolved":[],"diagnostics":[]}'),
    slot_parse: vi.fn(() => '{"ok":true,"tree":{"k":"num","start":0,"end":1}}'),
    quick_line: vi.fn(() => '{"ok":true,"stmt":{"block":"control.break"}}'),
    ...overrides,
  };
}

describe('createCore', () => {
  it('reports the size of its memory when it knows it', () => {
    const memory = new WebAssembly.Memory({ initial: 2 });
    const handle = createCore(fakeGlue(), memory);
    expect(handle.memoryBytes()).toBe(131_072);
    expect(coreMemoryBytes(handle.core)).toBe(131_072);
    memory.grow(1);
    expect(coreMemoryBytes(handle.core)).toBe(196_608);
    const unknown = createCore(fakeGlue());
    expect(unknown.memoryBytes()).toBeNull();
    expect(coreMemoryBytes(unknown.core)).toBeNull();
  });

  it('parses results', () => {
    const handle = createCore(fakeGlue());
    const { core } = handle;
    expect(core.version()).toEqual({
      app: '0.1.0',
      catalog: '1.0.0',
      formatVersion: 1,
      sourceMapVersion: 2,
    });
    expect(core.load(new Uint8Array([1, 2]))).toEqual({ ok: false, diagnostics: [] });
    expect(handle.trapped).toBe(false);
  });

  it('sends only the known preview option', () => {
    const glue = fakeGlue();
    const { core } = createCore(glue);
    const options = { indentWidth: 2, tabs: true, __proto__: { polluted: true } } as const;
    core.update('{}', options);
    expect(glue.update).toHaveBeenCalledWith('{}', '{"indentWidth":2}');
  });

  it('turns error envelopes into CoreError', () => {
    const handle = createCore(
      fakeGlue({
        update: () => '{"error":{"kind":"invalidOptions","message":"expected 2 or 4"}}',
        canonical: () => '{"error":{"kind":"encode","message":"boom"}}',
        load: () => '{"error":{"kind":"somethingNew","message":7}}',
      }),
    );
    const { core } = handle;
    const refused = (run: () => unknown) => {
      try {
        run();
      } catch (error) {
        return error;
      }
      throw new Error('expected a CoreError');
    };
    const invalid = refused(() => core.update('{}', { indentWidth: 4 }));
    expect(invalid).toBeInstanceOf(CoreError);
    expect(invalid).toMatchObject({ kind: 'invalidOptions', message: 'update: expected 2 or 4' });
    expect(refused(() => core.canonical('{}'))).toMatchObject({ kind: 'encode' });
    expect(refused(() => core.load(new Uint8Array()))).toMatchObject({
      kind: 'protocol',
      message: 'load: unknown error',
    });
    // A refused call does not stop the instance.
    expect(handle.trapped).toBe(false);
    expect(core.version().app).toBe('0.1.0');
  });

  it.each([
    ['text that is not JSON', 'not json'],
    ['an array', '[]'],
    ['null', 'null'],
    ['a number', '42'],
    ['an error that is not an object', '{"error":"x"}'],
  ])('reports %s as a protocol error', (_, response) => {
    const { core } = createCore(fakeGlue({ version: () => response }));
    expect(() => core.version()).toThrow(CoreError);
    try {
      core.version();
    } catch (error) {
      expect((error as CoreError).kind).toBe('protocol');
      expect((error as CoreError).name).toBe('CoreError');
    }
  });

  it('stops for good after a trap', () => {
    const trap = new WebAssembly.RuntimeError('unreachable');
    const load = vi.fn(() => {
      throw trap;
    });
    const glue = fakeGlue({ load });
    const handle = createCore(glue);
    let thrown: unknown;
    try {
      handle.core.load(new Uint8Array([0]));
    } catch (error) {
      thrown = error;
    }
    expect(thrown).toBeInstanceOf(CoreTrap);
    expect((thrown as CoreTrap).name).toBe('CoreTrap');
    expect((thrown as CoreTrap).cause).toBe(trap);
    expect((thrown as CoreTrap).message).toContain('unreachable');
    expect(handle.trapped).toBe(true);
    // No later call reaches the instance again.
    expect(() => handle.core.version()).toThrow(CoreTrap);
    expect(() => handle.core.update('{}', { indentWidth: 4 })).toThrow(/initCore/);
    expect(glue.version).not.toHaveBeenCalled();
    expect(glue.update).not.toHaveBeenCalled();
    expect(load).toHaveBeenCalledTimes(1);
  });

  it('treats any exception from inside a call as a trap', () => {
    const handle = createCore(
      fakeGlue({
        canonical: () => {
          throw new RangeError('Maximum call stack size exceeded');
        },
      }),
    );
    expect(() => handle.core.canonical('{}')).toThrow(CoreTrap);
    expect(handle.trapped).toBe(true);
  });

  it('passes scope and clipboard arguments as the core expects them', () => {
    const glue = fakeGlue();
    const { core } = createCore(glue);
    expect(core.symbolsInScope('b005', null)).toEqual([]);
    expect(core.symbolsInScope('b010', 'BODY')).toEqual([]);
    expect(glue.symbols_in_scope).toHaveBeenNthCalledWith(1, 'b005', null);
    expect(glue.symbols_in_scope).toHaveBeenNthCalledWith(2, 'b010', 'BODY');
    expect(core.conversionTable()).toEqual([{ from: 'int', to: 'double', conversion: 'widening' }]);
    expect(core.clipboardMake('{"doc":1}', ['b1', 'b2'], { indentWidth: 2 })).toEqual({
      ok: true,
      payload: '{}',
      diagnostics: [],
    });
    expect(glue.clipboard_make).toHaveBeenLastCalledWith(
      '{"doc":1}',
      '["b1","b2"]',
      '{"indentWidth":2}',
      null,
    );
    // The applied preview crosses with its known keys only (worker.md §5).
    const sourceMap = { version: 2, modules: [], blocks: [], parts: [], files: [] } as const;
    const reuse = {
      contentHash: 'ab'.repeat(32),
      indentWidth: 4,
      files: [
        { path: 'main.cpp', kind: 'source', module: 'mod_main', contents: 'int x;\n', size: 7 },
        { path: 'b2c_support.hpp', kind: 'header', contents: '' },
      ],
      sourceMap,
      buildable: true,
    } as const;
    core.clipboardMake('{"doc":1}', ['b1'], { indentWidth: 4 }, reuse);
    expect(vi.mocked(glue.clipboard_make).mock.lastCall?.[3]).toBe(
      JSON.stringify({
        contentHash: 'ab'.repeat(32),
        indentWidth: 4,
        files: [
          { path: 'main.cpp', kind: 'source', module: 'mod_main', contents: 'int x;\n' },
          { path: 'b2c_support.hpp', kind: 'header', contents: '' },
        ],
        sourceMap,
      }),
    );
    // Only the known keys of the target cross, whatever else the object carries.
    const target = {
      module: 'mod_main',
      block: null,
      input: null,
      extra: '<script>',
      __proto__: { polluted: true },
    } as const;
    expect(core.pastePrepare('payload', 'doc', target, 'ab'.repeat(32))).toEqual({
      ok: false,
      unresolved: [],
      diagnostics: [],
    });
    expect(glue.paste_prepare).toHaveBeenCalledWith(
      'payload',
      'doc',
      '{"module":"mod_main","block":null,"input":null}',
      'ab'.repeat(32),
      null,
    );
    // So does the scope index's answer.
    const symbol = {
      id: 's_x',
      name: 'x',
      kind: 'variable',
      isConst: false,
      type: 'int',
      module: 'mod_main',
      declBlock: 'b1',
    } as const;
    const visible = { contentHash: 'cd'.repeat(32), symbols: [symbol], extra: 1 };
    core.pastePrepare('payload', 'doc', target, 'ab'.repeat(32), visible);
    expect(vi.mocked(glue.paste_prepare).mock.lastCall?.[4]).toBe(
      JSON.stringify({ contentHash: 'cd'.repeat(32), symbols: [symbol] }),
    );
  });

  it('passes only the known keys of a slot to parse', () => {
    const glue = fakeGlue();
    const { core } = createCore(glue);
    const request = { tokens: [{ ref: 'sym_a' }, { op: '+' }], names: ['a'], extra: 1 };
    expect(core.slotParse(request)).toEqual({ ok: true, tree: { k: 'num', start: 0, end: 1 } });
    expect(glue.slot_parse).toHaveBeenLastCalledWith(
      '{"tokens":[{"ref":"sym_a"},{"op":"+"}],"names":["a"],"draft":false}',
    );
    core.slotParse({ tokens: [], names: [], draft: true });
    expect(glue.slot_parse).toHaveBeenLastCalledWith('{"tokens":[],"names":[],"draft":true}');
    const refusing = createCore(
      fakeGlue({
        slot_parse: () => '{"error":{"kind":"invalidArguments","message":"the slot should be"}}',
      }),
    ).core;
    expect(() => refusing.slotParse({ tokens: [], names: [] })).toThrow(
      expect.objectContaining({
        kind: 'invalidArguments',
        message: 'slotParse: the slot should be',
      }) as Error,
    );
  });

  it('passes only the known keys of a line to read', () => {
    const glue = fakeGlue();
    const { core } = createCore(glue);
    const request = { tokens: [{ kw: 'break' }], names: [], extra: 1 };
    expect(core.quickLine(request)).toEqual({ ok: true, stmt: { block: 'control.break' } });
    expect(glue.quick_line).toHaveBeenLastCalledWith(
      '{"tokens":[{"kw":"break"}],"names":[],"std":false}',
    );
    core.quickLine({ tokens: [], names: [], std: true });
    expect(glue.quick_line).toHaveBeenLastCalledWith('{"tokens":[],"names":[],"std":true}');
    const refusing = createCore(
      fakeGlue({
        quick_line: () => '{"error":{"kind":"invalidArguments","message":"the line should be"}}',
      }),
    ).core;
    expect(() => refusing.quickLine({ tokens: [], names: [] })).toThrow(
      expect.objectContaining({
        kind: 'invalidArguments',
        message: 'quickLine: the line should be',
      }) as Error,
    );
  });

  it('turns error envelopes of list results into CoreError', () => {
    const { core } = createCore(
      fakeGlue({
        symbols_in_scope: () => '{"error":{"kind":"internal","message":"busy"}}',
        conversion_table: () => '{"ok":true}',
        clipboard_make: () => '{"error":{"kind":"invalidArguments","message":"bad ids"}}',
        paste_prepare: () => '[]',
      }),
    );
    expect(() => core.symbolsInScope('b', null)).toThrow(
      expect.objectContaining({ kind: 'internal', message: 'symbolsInScope: busy' }) as Error,
    );
    expect(() => core.conversionTable()).toThrow(
      expect.objectContaining({
        kind: 'protocol',
        message: 'conversionTable: the core returned something other than a list',
      }) as Error,
    );
    expect(() => core.clipboardMake('{}', [], { indentWidth: 4 })).toThrow(
      expect.objectContaining({ kind: 'invalidArguments' }) as Error,
    );
    expect(() => core.pastePrepare('', '', { module: 'm', block: null, input: null }, '')).toThrow(
      expect.objectContaining({ kind: 'protocol' }) as Error,
    );
    for (const response of ['not json', '"text"', '7', '{}']) {
      const { core: other } = createCore(fakeGlue({ symbols_in_scope: () => response }));
      expect(() => other.symbolsInScope('b', null)).toThrow(CoreError);
    }
  });

  it('gives null when the scope query has no answer for a block', () => {
    const { core } = createCore(fakeGlue({ symbols_in_scope: () => 'null' }));
    expect(core.symbolsInScope('new_block', null)).toBeNull();
    // Nothing visible is an answer: the empty list.
    const { core: empty } = createCore(fakeGlue());
    expect(empty.symbolsInScope('b002', null)).toEqual([]);
  });

  it('keeps oversized input bounded', () => {
    const glue = fakeGlue();
    const { core } = createCore(glue);
    const bytes = new Uint8Array(MAX_DOCUMENT_BYTES + 100);
    core.load(bytes);
    const sentBytes = vi.mocked(glue.load).mock.calls[0]?.[0];
    expect(sentBytes?.length).toBe(MAX_DOCUMENT_BYTES + 1);

    const text = 'x'.repeat(MAX_DOCUMENT_BYTES + 100);
    core.canonical(text);
    core.update(text, { indentWidth: 4 });
    expect(vi.mocked(glue.canonical).mock.calls[0]?.[0].length).toBe(MAX_DOCUMENT_BYTES + 1);
    expect(vi.mocked(glue.update).mock.calls[0]?.[0].length).toBe(MAX_DOCUMENT_BYTES + 1);

    core.pastePrepare(text, text, { module: 'm', block: null, input: null }, text);
    const [payload, document, , seed] = vi.mocked(glue.paste_prepare).mock.calls[0] ?? [];
    expect([payload?.length, document?.length, seed?.length]).toEqual([
      MAX_DOCUMENT_BYTES + 1,
      MAX_DOCUMENT_BYTES + 1,
      MAX_DOCUMENT_BYTES + 1,
    ]);
    core.clipboardMake(text, [], { indentWidth: 4 });
    expect(vi.mocked(glue.clipboard_make).mock.calls[0]?.[0].length).toBe(MAX_DOCUMENT_BYTES + 1);
    // What the editor holds about a document is not passed when it is too long: the core
    // analyses the document instead.
    const huge = { path: 'main.cpp', kind: 'source', contents: text } as const;
    const sourceMap = { version: 2, modules: [], blocks: [], parts: [], files: [] } as const;
    const hash = 'ab'.repeat(32);
    core.clipboardMake(
      '{}',
      [],
      { indentWidth: 4 },
      {
        contentHash: hash,
        indentWidth: 4,
        files: [huge],
        sourceMap,
      },
    );
    expect(vi.mocked(glue.clipboard_make).mock.lastCall?.[3]).toBeNull();
    const target = { module: 'm', block: null, input: null };
    const named = {
      id: 's_x',
      name: text,
      kind: 'loopVariable',
      type: 'int',
      module: 'm',
      declBlock: 'b',
    } as const;
    core.pastePrepare('', '{}', target, hash, { contentHash: hash, symbols: [named] });
    expect(vi.mocked(glue.paste_prepare).mock.lastCall?.[4]).toBeNull();
    core.symbolsInScope(text, text);
    const [block, input] = vi.mocked(glue.symbols_in_scope).mock.calls[0] ?? [];
    expect([block?.length, input?.length]).toEqual([
      MAX_DOCUMENT_BYTES + 1,
      MAX_DOCUMENT_BYTES + 1,
    ]);

    // Input within the limit is passed unchanged.
    const small = new Uint8Array([1, 2, 3]);
    core.load(small);
    expect(vi.mocked(glue.load).mock.calls[1]?.[0]).toBe(small);
  });
});
