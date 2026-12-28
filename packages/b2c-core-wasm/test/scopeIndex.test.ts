// The scope index with the real compiler core, built by
// `pnpm --filter @blocks2cpp/b2c-core-wasm build` (docs/plans/m3-contracts/worker.md §8): for every
// example, every security project that loads, and those documents changed by seeded edits (a
// block disabled, a statement parked on the canvas, a stack deleted), `ScopeIndex.symbolsAt`
// answers exactly as the core's own `symbolsInScope` for every block, with no input, each of its
// inputs and a name it lacks; `visibleAt` binds a paste as the core does. Malformed indexes are
// refused. Without a build these tests are skipped, unless B2C_REQUIRE_WASM is set (as in CI).

import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { beforeAll, describe, expect, it } from 'vitest';

import type { PreviewResult } from '../src/api';
import { type CoreHandle } from '../src/core';
import { CoreError } from '../src/errors';
import { instantiate } from '../src/instance';
import { ScopeIndex } from '../src/scopeIndex';

const repo = (path: string) => fileURLToPath(new URL(`../../../${path}`, import.meta.url));
const builtModule = fileURLToPath(new URL('../pkg/b2c_core_wasm_bg.wasm', import.meta.url));
const built = existsSync(builtModule);
const required = (process.env['B2C_REQUIRE_WASM'] ?? '') !== '';
const FOUR = { indentWidth: 4 } as const;

if (!built && !required) {
  console.warn(
    'test/scopeIndex.test.ts skipped: build the module first (pnpm --filter @blocks2cpp/b2c-core-wasm build)',
  );
}

type Json = Record<string, unknown>;

function files(dir: string): { name: string; text: string }[] {
  return readdirSync(repo(dir))
    .filter((name) => name.endsWith('.b2c'))
    .sort()
    .map((name) => ({
      name: `${dir}/${name}`,
      text: readFileSync(repo(`${dir}/${name}`), 'utf8'),
    }));
}

/** Every block of a document with the names of its inputs and statement lists. */
function blocksOf(document: Json): { id: string; inputs: string[] }[] {
  const found: { id: string; inputs: string[] }[] = [];
  const pending: unknown[] = [];
  for (const module of (document['modules'] as Json[] | undefined) ?? []) {
    pending.push(
      ...(((module['workspace'] as Json | undefined)?.['blocks'] as unknown[] | undefined) ?? []),
    );
  }
  while (pending.length > 0) {
    const block = pending.pop() as Json | null;
    if (block === null || typeof block !== 'object' || typeof block['id'] !== 'string') {
      continue;
    }
    const inputs: string[] = [];
    for (const key of ['inputs', 'statements']) {
      const map = block[key];
      if (typeof map === 'object' && map !== null) {
        for (const [name, value] of Object.entries(map as Json)) {
          inputs.push(name);
          if (Array.isArray(value)) {
            pending.push(...(value as unknown[]));
          } else if (typeof value === 'object' && value !== null) {
            pending.push((value as Json)['block'] ?? null);
          }
        }
      }
    }
    pending.push(...((block['stack'] as unknown[] | undefined) ?? []));
    found.push({ id: block['id'], inputs });
  }
  return found;
}

/** A small seeded generator, so a failure names an edit that can be made again. */
function seeded(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state * 1_103_515_245 + 12_345) % 2 ** 31;
    return state / 2 ** 31;
  };
}

/** The statement lists of a document, each with the list that holds it. */
function statementLists(document: Json): unknown[][] {
  const lists: unknown[][] = [];
  const pending: unknown[] = [];
  for (const module of (document['modules'] as Json[] | undefined) ?? []) {
    pending.push(
      ...(((module['workspace'] as Json | undefined)?.['blocks'] as unknown[] | undefined) ?? []),
    );
  }
  while (pending.length > 0) {
    const block = pending.pop() as Json | null;
    if (block === null || typeof block !== 'object') {
      continue;
    }
    const statements = block['statements'];
    if (typeof statements === 'object' && statements !== null) {
      for (const list of Object.values(statements as Json)) {
        if (Array.isArray(list) && list.length > 0) {
          lists.push(list as unknown[]);
          pending.push(...(list as unknown[]));
        }
      }
    }
  }
  return lists;
}

/** The document with seeded edits: statements disabled, parked on the canvas or deleted. */
function edited(text: string, seed: number): string {
  const document = JSON.parse(text) as Json;
  const random = seeded(seed);
  const canvas =
    (((document['modules'] as Json[] | undefined)?.[0]?.['workspace'] as Json | undefined)?.[
      'blocks'
    ] as unknown[] | undefined) ?? [];
  for (let edit = 0; edit < 3; edit += 1) {
    const lists = statementLists(document);
    const list = lists[Math.floor(random() * lists.length)];
    if (list === undefined || list.length === 0) {
      break;
    }
    const at = Math.floor(random() * list.length);
    const choice = random();
    if (choice < 0.4) {
      (list[at] as Json)['disabled'] = true;
    } else if (choice < 0.8) {
      const [moved] = list.splice(at, 1) as Json[];
      if (moved !== undefined) {
        canvas.push({ ...moved, x: 900, y: 900 + 50 * edit });
      }
    } else {
      list.splice(at, 1);
    }
  }
  return JSON.stringify(document);
}

/**
 * Module main with its own global `::count` and function `::area`, and module utils sharing
 * `geo::count` and `geo::area` (with `swap`, main's own two in `geo` and utils' shared two at
 * global scope). Main's `when program starts` prints all four; utils' `use_geo` prints its own.
 */
function twoNamespaces(swap: boolean): string {
  const global = (id: string, sym: string, shared: boolean) => ({
    id,
    type: 'var.global',
    v: 1,
    fields: { KIND: 'variable', TYPE: 'int', NAME: { sym, name: 'count' }, SHARED: shared },
    inputs: { VALUE: { expr: [{ num: '0' }] } },
  });
  const define = (id: string, sym: string, shared: boolean) => ({
    id,
    type: 'func.define',
    v: 1,
    fields: { NAME: { sym, name: 'area' }, RETURNS: 'int', SHARED: shared },
    extra: { params: [] },
    statements: {
      BODY: [
        { id: `${id}_r`, type: 'func.return', v: 1, inputs: { VALUE: { expr: [{ num: '1' }] } } },
      ],
    },
  });
  const print = (id: string, count: string, area: string) => ({
    id,
    type: 'io.print',
    v: 1,
    extra: { itemCount: 2 },
    fields: { NEWLINE: true, SEP: 'none', STREAM: 'out' },
    inputs: {
      ITEM0: { block: { id: `${id}_c`, type: 'var.get', v: 1, fields: { VAR: { ref: count } } } },
      ITEM1: {
        block: {
          id: `${id}_a`,
          type: 'func.call',
          v: 1,
          fields: { FUNC: { ref: area } },
          extra: { argCount: 0 },
        },
      },
    },
  });
  const geo = (id: string, sym: string, members: Json[]) => ({
    id,
    type: 'program.namespace',
    v: 1,
    fields: { NAME: { sym, name: 'geo' } },
    statements: { DEFINITIONS: members },
  });
  const own = [global('b_m_count', 'm_count', false), define('b_m_area', 'm_area', false)];
  const shared = [global('b_u_count', 'u_count', true), define('b_u_area', 'u_area', true)];
  const main = {
    id: 'b_main',
    type: 'program.main',
    v: 1,
    statements: {
      BODY: [
        print('b_print_own', 'm_count', 'm_area'),
        print('b_print_shared', 'u_count', 'u_area'),
      ],
    },
  };
  const use = {
    id: 'b_use',
    type: 'func.define',
    v: 1,
    fields: { NAME: { sym: 'u_use', name: 'use_geo' }, RETURNS: 'void' },
    extra: { params: [] },
    statements: { BODY: [print('b_use_print', 'u_count', 'u_area')] },
  };
  return JSON.stringify({
    format: 'blocks2cpp/project',
    formatVersion: 1,
    generator: { app: '0.1.0', catalog: '1.3.0' },
    project: { id: 'prj_two_namespaces', name: 'Two namespaces', language: { standard: 'c++20' } },
    modules: [
      {
        id: 'mod_main',
        name: 'main',
        workspace: { blocks: [main, ...(swap ? [geo('b_geo_main', 'ns_geo_main', own)] : own)] },
      },
      {
        id: 'mod_utils',
        name: 'utils',
        workspace: { blocks: [...(swap ? shared : [geo('b_geo', 'ns_geo', shared)]), use] },
      },
    ],
  });
}

describe.skipIf(!built && !required)('the scope index with the real core', () => {
  let handle: CoreHandle;
  beforeAll(async () => {
    handle = await instantiate(new WebAssembly.Module(readFileSync(builtModule)));
  });

  /** Updates, reads the index, and compares every answer; returns the questions asked. */
  function check(name: string, text: string): number {
    const result = handle.core.update(text, { indentWidth: 4 });
    if (result.contentHash === null) {
      return 0;
    }
    const index = ScopeIndex.parse(handle.raw.scopeIndex(), result);
    let asked = 0;
    const document = JSON.parse(text) as Json;
    for (const { id, inputs } of blocksOf(document)) {
      for (const input of [null, ...inputs, 'NOPE']) {
        expect(index.symbolsAt(id, input), `${name}: ${id} ${String(input)}`).toEqual(
          handle.core.symbolsInScope(id, input),
        );
        asked += 1;
      }
    }
    expect(index.symbolsAt('no-such-block', null)).toBeNull();
    expect(index.parkedScope('no-such-module')).toEqual([]);
    return asked;
  }

  it('answers as the core for every example', () => {
    let asked = 0;
    for (const { name, text } of files('examples')) {
      asked += check(name, text);
    }
    expect(asked).toBeGreaterThan(500);
  });

  it('answers as the core for every security project that loads', () => {
    for (const { name, text } of files('tests/security/projects')) {
      check(name, text);
    }
  });

  it('answers as the core after seeded edits', () => {
    let asked = 0;
    for (const { name, text } of files('examples')) {
      for (const seed of [1, 2, 3]) {
        asked += check(`${name} (edits ${String(seed)})`, edited(text, seed));
      }
    }
    expect(asked).toBeGreaterThan(1_000);
  });

  it("lists another namespace's shared definitions beside the module's own, as the core does", () => {
    // Names in different namespaces never clash (06 §6.14.7): main's own `::count` and `::area`
    // hide neither of utils' shared `geo::count` and `geo::area`, nor the other way round.
    for (const swap of [false, true]) {
      const text = twoNamespaces(swap);
      expect(check(`two namespaces (${String(swap)})`, text)).toBeGreaterThan(10);
      const result = handle.core.update(text, { indentWidth: 4 });
      const index = ScopeIndex.parse(handle.raw.scopeIndex(), result);
      for (const visible of [
        index.symbolsAt('b_print_shared', null),
        index.parkedScope('mod_main'),
      ]) {
        const ids = (visible ?? []).map((info) => info.id);
        expect(ids, String(swap)).toEqual(
          expect.arrayContaining(['m_area', 'm_count', 'u_area', 'u_count']),
        );
      }
    }
  });

  it('binds a paste against what the core binds against', () => {
    // A copied reference to `secret`, pasted after each block of the guessing game: it binds
    // when `visibleAt` there lists a `secret`, as the core's own binding does.
    const text = readFileSync(repo('examples/guessing_game.b2c'), 'utf8');
    const result = handle.core.update(text, { indentWidth: 4 });
    const index = ScopeIndex.parse(handle.raw.scopeIndex(), result);
    const document = JSON.parse(text) as Json;
    const module = ((document['modules'] as Json[])[0]?.['id'] as string | undefined) ?? '';
    const copied = handle.core.clipboardMake(text, ['b005'], FOUR);
    expect(copied.ok).toBe(true);
    if (!copied.ok) {
      return;
    }
    for (const { id } of blocksOf(document)) {
      const target = { module, block: id, input: null };
      const pasted = handle.core.pastePrepare(copied.payload, text, target, '00'.repeat(32));
      // With the index's answer (worker.md §5), the same result, the core analysing nothing.
      const visible = {
        contentHash: result.contentHash ?? '',
        symbols: index.visibleAt(module, id, null),
      };
      expect(
        handle.core.pastePrepare(copied.payload, text, target, '00'.repeat(32), visible),
        id,
      ).toEqual(pasted);
      if (!pasted.ok) {
        continue;
      }
      const names = index.visibleAt(module, id, null).map((info) => info.name);
      const bound = pasted.unresolved.length === 0;
      expect(bound, id).toBe(names.includes('guess'));
    }
    expect(index.visibleAt(module, null, null)).toEqual(index.parkedScope(module));
  });
});

describe('ScopeIndex.parse', () => {
  const preview = {
    contentHash: 'aa',
    symbols: [{ id: 's1', name: 'x', kind: 'variable', isConst: false, type: 'int', module: 'm' }],
  } as unknown as PreviewResult;
  const good = {
    v: 1,
    contentHash: 'aa',
    modules: ['m'],
    names: ['x'],
    trail: [-1, 0, 0],
    functions: [[]],
    shared: [],
    parked: [0],
    blocks: [['b1', 0, 0, 'BODY', -1, 0]],
    members: [],
    created: [['b0', 0]],
  };
  const parse = (value: unknown) => ScopeIndex.parse(JSON.stringify(value), preview);

  it('reads a good index and answers from it', () => {
    const index = parse(good);
    expect(index.symbolsAt('b1', null)?.map((info) => info.id)).toEqual(['s1']);
    expect(index.symbolsAt('b1', 'BODY')).toEqual([]);
    expect(index.symbolsAt('b1', 'ELSE')?.length).toBe(1);
    expect(index.parkedScope('m').map((info) => info.id)).toEqual(['s1']);
    expect(index.symbolsAfter('b0')).toBeNull();
    // Without the list of shared functions, nothing is shared.
    const older = Object.fromEntries(Object.entries(good).filter(([key]) => key !== 'shared'));
    expect(
      parse(older)
        .parkedScope('m')
        .map((info) => info.id),
    ).toEqual(['s1']);
  });

  it.each([
    ['not JSON', '{'],
    ['not an object', '[]'],
    ['another version', { ...good, v: 2 }],
    ['another document', { ...good, contentHash: 'bb' }],
    ['a parent not smaller than its node', { ...good, trail: [0, 0, 0] }],
    ['a name out of range', { ...good, trail: [-1, 1, 0] }],
    ['a name that is not a text', { ...good, names: [1] }],
    ['a list of names that is not one', { ...good, names: 'x' }],
    ['a symbol out of range', { ...good, trail: [-1, 0, 1] }],
    ['a trail cut short', { ...good, trail: [-1, 0] }],
    ['a parked point out of range', { ...good, parked: [1] }],
    ['parked points for another module count', { ...good, parked: [0, 0] }],
    ['a block in a module out of range', { ...good, blocks: [['b1', 0, 1]] }],
    ['a block without positions', { ...good, blocks: [['b1']] }],
    ['an input out of range', { ...good, blocks: [['b1', 0, 0, 'BODY', 1, 0]] }],
    ['a function list out of range', { ...good, functions: [[0, 3]] }],
    ['a shared function of a module out of range', { ...good, shared: [1, 0, 0] }],
    ['a shared function cut short', { ...good, shared: [0, 0] }],
    ['a shared function list that is not one', { ...good, shared: 'x' }],
    ['a member list out of range', { ...good, members: [[0, 9]] }],
    ['a created pair out of range', { ...good, created: [['b0', 9]] }],
    ['a list that is not one', { ...good, members: 'x' }],
  ])('refuses %s', (_what, value) => {
    expect(() =>
      typeof value === 'string' ? ScopeIndex.parse(value, preview) : parse(value),
    ).toThrow(CoreError);
  });

  it("lists other modules' shared functions after the module's own, unless a name hides them", () => {
    const shared = {
      contentHash: 'aa',
      symbols: [
        { id: 'area_main', name: 'area', kind: 'function', module: 'main' },
        { id: 'area_geo', name: 'area', kind: 'function', module: 'geo', shared: true },
        { id: 'round_geo', name: 'round', kind: 'function', module: 'geo', shared: true },
        { id: 'total_local', name: 'total', kind: 'variable', isConst: false, module: 'main' },
        { id: 'total_stats', name: 'total', kind: 'function', module: 'stats', shared: true },
      ],
    } as unknown as PreviewResult;
    const index = ScopeIndex.parse(
      JSON.stringify({
        ...good,
        modules: ['main', 'geo', 'stats'],
        names: ['area', 'round', 'total'],
        trail: [-1, 2, 3],
        functions: [
          [0, 0],
          [0, 1, 1, 2],
          [2, 4],
        ],
        shared: [1, 0, 1, 1, 1, 2, 2, 2, 4],
        parked: [0, -1, -1],
        blocks: [
          ['b1', 0, 0],
          ['b2', -1, 0],
          ['b3', -1, 2],
        ],
        created: [],
      }),
      shared,
    );
    const ids = (infos: { id: string }[] | null) => infos?.map((info) => info.id);
    // `main`'s own `area` hides `geo`'s; the local `total` hides `stats`' shared one.
    expect(ids(index.symbolsAt('b1', null))).toEqual(['area_main', 'round_geo', 'total_local']);
    expect(ids(index.symbolsAt('b2', null))).toEqual(['area_main', 'round_geo', 'total_stats']);
    // A module does not list its own shared functions twice, and sees the others'.
    expect(ids(index.symbolsAt('b3', null))).toEqual(['area_geo', 'round_geo', 'total_stats']);
    expect(ids(index.parkedScope('geo'))).toEqual(['area_geo', 'round_geo', 'total_stats']);
  });

  it('hides a shared definition only behind an own one of the same namespaces and name', () => {
    // Entries are named with their namespaces (`geo::count`); a local hides them by their own name.
    const preview = {
      contentHash: 'aa',
      symbols: [
        { id: 'area_geo', name: 'area', kind: 'function', module: 'utils', shared: true },
        { id: 'area_main', name: 'area', kind: 'function', module: 'main' },
        { id: 'count_geo', name: 'count', kind: 'global', module: 'utils', shared: true },
        { id: 'count_local', name: 'count', kind: 'variable', isConst: false, module: 'main' },
        { id: 'count_main', name: 'count', kind: 'global', module: 'main' },
        { id: 'count_utils', name: 'count', kind: 'global', module: 'utils', shared: true },
      ],
    } as unknown as PreviewResult;
    const index = ScopeIndex.parse(
      JSON.stringify({
        ...good,
        modules: ['main', 'utils'],
        names: ['count', 'geo::count', 'area', 'geo::area'],
        trail: [-1, 0, 3],
        functions: [
          [0, 4, 2, 1],
          [1, 2, 3, 0, 0, 5],
        ],
        shared: [1, 1, 2, 1, 3, 0, 1, 0, 5],
        parked: [-1, -1],
        blocks: [
          ['b1', 0, 0],
          ['b2', -1, 0],
        ],
        created: [],
      }),
      preview,
    );
    const ids = (infos: { id: string }[] | null) => infos?.map((info) => info.id);
    // Main's own `::count` hides utils' shared `::count`, not its shared `geo::count`.
    expect(ids(index.symbolsAt('b2', null))).toEqual([
      'area_geo',
      'area_main',
      'count_geo',
      'count_main',
    ]);
    // A local `count` hides every `count`, whatever its namespaces.
    expect(ids(index.symbolsAt('b1', null))).toEqual(['area_geo', 'area_main', 'count_local']);
    expect(ids(index.parkedScope('utils'))).toEqual(['area_geo', 'count_geo', 'count_utils']);
  });

  it('refuses an index for a preview that did not load', () => {
    expect(() =>
      ScopeIndex.parse(JSON.stringify(good), {
        ...preview,
        contentHash: null,
      }),
    ).toThrow(CoreError);
  });
});
