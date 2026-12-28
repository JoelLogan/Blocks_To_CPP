// `slotParse()` with the real compiler core, built by `pnpm --filter @blocks2cpp/b2c-core-wasm
// build`: one expression slot parsed on its own, with the analysis's messages
// (docs/plans/m3-contracts/expr-slots.md §2.2). The Rust cases are in
// crates/b2c-core-wasm/tests/slot.rs. Skipped without a build unless B2C_REQUIRE_WASM is set (as
// in CI).

import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { beforeAll, describe, expect, it } from 'vitest';

import type { CoreWasm, SlotNode, TokenJson } from '../src/index';
import { CoreError, initCoreFromBytes } from '../src/index';

const builtModule = fileURLToPath(new URL('../pkg/b2c_core_wasm_bg.wasm', import.meta.url));
const built = existsSync(builtModule);
const required = (process.env['B2C_REQUIRE_WASM'] ?? '') !== '';

/** The deepest node of a tree, counting the root as 1. */
function depth(node: SlotNode): number {
  return 1 + Math.max(0, ...(node.kids ?? []).map(depth));
}

describe.skipIf(!built && !required)('slotParse in the built core', () => {
  let core: CoreWasm;

  beforeAll(async () => {
    core = await initCoreFromBytes(new Uint8Array(readFileSync(builtModule)));
  });

  it('gives the tree of a slot that parses', () => {
    const tokens: TokenJson[] = [
      { ref: 'sym_score' },
      { op: '*' },
      { op: '(' },
      { num: '2' },
      { op: 'or' },
      { kw: 'true' },
      { op: ')' },
    ];
    expect(core.slotParse({ tokens, names: ['score'] })).toEqual({
      ok: true,
      tree: {
        k: 'binary',
        op: '*',
        start: 0,
        end: 7,
        kids: [
          { k: 'ref', start: 0, end: 1 },
          {
            k: 'binary',
            op: '||',
            start: 2,
            end: 7,
            kids: [
              { k: 'num', start: 3, end: 4 },
              { k: 'bool', start: 5, end: 6 },
            ],
          },
        ],
      },
    });
  });

  it("says what the analysis says, naming references by the editor's names", () => {
    expect(
      core.slotParse({ tokens: [{ ref: 'sym_a' }, { ref: 'sym_b' }], names: ['total', null] }),
    ).toEqual({
      ok: false,
      code: 'B2C-E0440',
      start: 1,
      end: 2,
      message:
        "an unknown name can't follow the value before it. Is an operator such as + or == missing?",
    });
    const unknown = core.slotParse({
      tokens: [{ text: 'scroe' }, { op: '*' }, { num: '2' }],
      names: [],
    });
    expect(unknown).toMatchObject({ ok: false, code: 'B2C-E0441', start: 0, end: 1 });
    expect(core.slotParse({ tokens: [{ num: '1' }], names: [], draft: true })).toMatchObject({
      ok: false,
      code: 'B2C-E0441',
      message: "This expression isn't finished yet. Complete it, or remove it.",
    });
    expect(core.slotParse({ tokens: [], names: [] })).toMatchObject({
      ok: false,
      code: 'B2C-E0440',
      start: 0,
      end: 0,
    });
  });

  it('answers deep trees and refuses what nests too deeply', () => {
    const signs = (n: number): TokenJson[] => [
      ...Array.from({ length: n }, (): TokenJson => ({ op: '-' })),
      { num: '1' },
    ];
    const deepest = core.slotParse({ tokens: signs(64), names: [] });
    expect(deepest.ok).toBe(true);
    if (deepest.ok) {
      expect(depth(deepest.tree)).toBe(65);
    }
    expect(core.slotParse({ tokens: signs(65), names: [] })).toMatchObject({
      ok: false,
      code: 'B2C-E0443',
    });
  });

  it('refuses a request a file could not hold, without repeating it', () => {
    const call = () => core.slotParse({ tokens: [{ ref: 'not an id ‮' }], names: ['a'] });
    expect(call).toThrow(CoreError);
    expect(call).toThrow(expect.objectContaining({ kind: 'invalidArguments' }) as Error);
    expect(call).not.toThrow(/not an id/u);
    expect(() => core.slotParse({ tokens: [{ ref: 'sym_a' }], names: [] })).toThrow(
      /names has 0 entries for 1 references/u,
    );
  });
});

describe.skipIf(!built && !required)('quickLine in the built core', () => {
  let core: CoreWasm;

  beforeAll(async () => {
    core = await initCoreFromBytes(new Uint8Array(readFileSync(builtModule)));
  });

  it('gives the block a line stands for, its slots as token ranges', () => {
    expect(
      core.quickLine({
        tokens: [{ kw: 'int' }, { text: 'total' }, { op: '=' }, { num: '5' }],
        names: [],
      }),
    ).toEqual({
      ok: true,
      stmt: {
        block: 'var.declare',
        fields: { TYPE: 'int', CONST: false },
        declare: { NAME: 'total' },
        slots: { VALUE: [3, 4] },
      },
    });
    expect(
      core.quickLine({
        tokens: [
          { ref: 'sym_v' },
          { op: '.' },
          { text: 'push_back' },
          { op: '(' },
          { num: '3' },
          { op: ')' },
        ],
        names: ['v'],
      }),
    ).toEqual({
      ok: true,
      stmt: { block: 'coll.add', refs: { LIST: 0 }, slots: { VALUE: [4, 5] } },
    });
    const typed = core.quickLine({
      tokens: [{ text: 'vector' }, { op: '<' }, { kw: 'int' }, { op: '>' }, { text: 'v' }],
      names: [],
      std: true,
    });
    expect(typed).toMatchObject({ ok: true, stmt: { fields: { TYPE: '{"std::vector":"int"}' } } });
  });

  it("explains a line that gives no block, with the slot parser's words", () => {
    const line = core.quickLine({
      tokens: [{ ref: 'sym_x' }, { op: '=' }, { op: '=' }, { num: '1' }],
      names: ['x'],
    });
    const slot = core.slotParse({ tokens: [{ op: '=' }, { num: '1' }], names: [] });
    expect(line).toMatchObject({ ok: false, code: 'B2C-E0440', start: 2, end: 3 });
    expect(slot.ok).toBe(false);
    if (!line.ok && !slot.ok) {
      expect(line.message).toBe(slot.message);
    }
  });

  it('refuses a request a file could not hold, without repeating it', () => {
    const call = () => core.quickLine({ tokens: [{ ref: 'not an id ‮' }], names: ['a'] });
    expect(call).toThrow(CoreError);
    expect(call).not.toThrow(/not an id/u);
  });

  it('reads a line of 512 tokens in a few milliseconds (reported)', () => {
    const tokens: TokenJson[] = [{ text: 'print' }];
    for (let index = 0; index < 255; index += 1) {
      tokens.push({ num: String(index) }, { op: ',' });
    }
    tokens.push({ num: '1' });
    const start = performance.now();
    const answer = core.quickLine({ tokens, names: [] });
    const elapsed = performance.now() - start;
    expect(answer.ok).toBe(true);
    console.info(`quickLine of ${String(tokens.length)} tokens: ${elapsed.toFixed(2)} ms`);
  });
});
