/**
 * The slots' quick fixes: *Use “score”* (docs/plans/m3-contracts/expr-slots.md §2.2, decision
 * EXP-13), which names get one, that it puts the symbol in, as one undo step, and that the fix
 * table offers it for `B2C-E0441`; and *Use “::max”*, *Use “std::max”* for a name that several
 * entities share (`B2C-E0216`, 06 §6.14.11), one per candidate.
 */
import type { SymbolInfo } from '@blocks2cpp/b2c-core-wasm';
import {
  DEFAULT_EDITOR_SERVICES,
  exprShadowState,
  readExprShadow,
  resetEditorServices,
  setEditorServices,
  type TokenJson,
} from '@blocks2cpp/blockly-ext';
import type { Diagnostic } from '@blocks2cpp/ipc-types';
import * as Blockly from 'blockly/core';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { diagnosticFixture } from '../../app/testing/fixtures';
import { fixesFor } from '../quick-fixes/fixes';
import {
  disposeTestWorkspaces,
  fakeSymbols,
  injectedWorkspace,
  setUpToolboxBlocks,
  symbolFixture,
} from '../toolbox/testing';
import { ambiguousNameFixes, editDistance, nearestName, useNameFix } from './quickFix';

beforeAll(() => {
  setUpToolboxBlocks();
});

afterEach(() => {
  resetEditorServices();
  disposeTestWorkspaces();
});

const SCORE = symbolFixture('s_score', 'score');
const STORE = symbolFixture('s_store', 'store');
const TOTAL = symbolFixture('s_total', 'total', { kind: 'function' });

/** A canvas with `repeat` whose TIMES slot holds `tokens`, with `symbols` in scope there. */
function canvas(tokens: readonly TokenJson[], symbols: readonly SymbolInfo[]) {
  const workspace = injectedWorkspace('category');
  let block: Blockly.Block;
  Blockly.Events.disable();
  try {
    block = Blockly.serialization.blocks.append(
      {
        type: 'control.repeat',
        id: 'b_repeat',
        inputs: { TIMES: { shadow: exprShadowState(tokens, true, 'integer', false) } },
      },
      workspace,
    );
  } finally {
    Blockly.Events.enable();
  }
  setEditorServices({
    ...DEFAULT_EDITOR_SERVICES,
    symbols: {
      symbolsAt: () => symbols,
      nameOf: (id) => symbols.find((s) => s.id === id)?.name ?? null,
    },
  });
  return {
    workspace,
    block,
    context: { workspace, moduleId: 'mod_main', symbolsAt: () => symbols },
  };
}

function draftAt(start: number, code = 'B2C-E0441'): Diagnostic {
  return diagnosticFixture({
    code,
    primary: {
      module: 'mod_main',
      block: 'b_repeat',
      part: { kind: 'tokens', input: 'TIMES', start, end: start + 1 },
    },
  });
}

function delivered(): Promise<void> {
  return new Promise((resolve) => {
    requestAnimationFrame(() => {
      setTimeout(resolve, 0);
    });
  });
}

describe('the edit distance', () => {
  it('counts insertions, deletions, changes and swaps, up to the limit', () => {
    expect(editDistance('score', 'score')).toBe(0);
    expect(editDistance('scroe', 'score')).toBe(1);
    expect(editDistance('scor', 'score')).toBe(1);
    expect(editDistance('sxore', 'score')).toBe(1);
    expect(editDistance('scr', 'score')).toBe(2);
    expect(editDistance('total', 'score')).toBe(3);
    expect(editDistance('a', 'abcdef')).toBe(3);
  });

  it('finds the one nearest name, and none when two are as near', () => {
    expect(nearestName('scroe', [SCORE, TOTAL])?.id).toBe('s_score');
    expect(nearestName('sxore', [SCORE, STORE])).toBeNull();
    expect(nearestName('xyz', [SCORE])).toBeNull();
    expect(nearestName('score', [SCORE])).toBeNull();
  });
});

describe('Use “score”', () => {
  it('replaces the misspelt name by the symbol, as one undo step', async () => {
    const { workspace, block, context } = canvas(
      [{ text: 'scroe' }, { op: '*' }, { num: '2' }],
      [SCORE, TOTAL],
    );
    workspace.clearUndo();
    const fix = useNameFix(draftAt(0), context);
    expect(fix?.title).toBe('Use “score”');
    expect(fix?.apply()).toBe(true);
    const shadow = () => block.getInputTargetBlock('TIMES');
    const now = shadow();
    expect(now === null ? null : readExprShadow(now)).toEqual({
      tokens: [{ ref: 's_score' }, { op: '*' }, { num: '2' }],
      draft: false,
      absent: false,
    });
    await delivered();
    workspace.undo(false);
    const back = shadow();
    expect(back === null ? null : readExprShadow(back)?.tokens).toEqual([
      { text: 'scroe' },
      { op: '*' },
      { num: '2' },
    ]);
    // It no longer applies once the name is gone.
    workspace.undo(true);
    expect(fix?.apply()).toBe(false);
  });

  it('is not offered for a name with no near symbol, nor for a token that is not a name', () => {
    expect(useNameFix(draftAt(0), canvas([{ text: 'zzz' }], [SCORE]).context)).toBeNull();
    expect(useNameFix(draftAt(0), canvas([{ text: '@' }], [SCORE]).context)).toBeNull();
  });

  it('is in the fix table for B2C-E0441', () => {
    const { workspace } = canvas([{ text: 'scroe' }], [SCORE]);
    const fixes = fixesFor(draftAt(0), {
      workspace,
      symbols: fakeSymbols({}, [SCORE]),
      moduleId: 'mod_main',
    });
    expect(fixes.map((fix) => fix.title)).toEqual(['Use “score”']);
  });
});

describe('Use “::max”, Use “std::max”', () => {
  const MAX = symbolFixture('s_max', 'max', { kind: 'function', params: [], returns: 'int' });
  const GEO = symbolFixture('s_geo', 'geo', { kind: 'namespace', type: 'void' });
  const GEO_MAX = symbolFixture('s_geo_max', 'max', {
    kind: 'function',
    params: [],
    returns: 'int',
  });
  const symbols = [MAX, GEO, GEO_MAX];
  const scopeAt = () => ({
    symbols,
    stdVisible: true,
    nominated: ['s_geo'],
    namespaceOf: (id: string) => (id === 's_geo_max' ? 's_geo' : null),
  });
  const tokens: TokenJson[] = [{ text: 'max' }, { op: '(' }, { op: ')' }];

  it('offers one fix per candidate, each putting it in as one undo step', async () => {
    const { workspace, block, context } = canvas(tokens, symbols);
    workspace.clearUndo();
    const fixes = ambiguousNameFixes(draftAt(0, 'B2C-E0216'), { ...context, scopeAt });
    expect(fixes.map((fix) => fix.title)).toEqual([
      'Use “::max”',
      'Use “geo::max”',
      'Use “std::max”',
    ]);
    expect(new Set(fixes.map((fix) => fix.id)).size).toBe(3);
    const shadow = () => block.getInputTargetBlock('TIMES');
    expect(fixes[2]?.apply()).toBe(true);
    const now = shadow();
    expect(now === null ? null : readExprShadow(now)).toEqual({
      tokens: [{ kw: 'std::max' }, { op: '(' }, { op: ')' }],
      draft: false,
      absent: false,
    });
    await delivered();
    workspace.undo(false);
    const back = shadow();
    expect(back === null ? null : readExprShadow(back)?.tokens).toEqual(tokens);
    expect(fixes[1]?.apply()).toBe(true);
    const geo = shadow();
    expect(geo === null ? null : readExprShadow(geo)?.tokens[0]).toEqual({ ref: 's_geo_max' });
    // Once the name is gone, none applies.
    expect(fixes[0]?.apply()).toBe(false);
  });

  it('is not offered when the name is no longer ambiguous, nor for another code', () => {
    const { context } = canvas(tokens, symbols);
    expect(
      ambiguousNameFixes(draftAt(0, 'B2C-E0216'), {
        ...context,
        scopeAt: () => ({ ...scopeAt(), stdVisible: false, nominated: [] }),
      }),
    ).toEqual([]);
    expect(ambiguousNameFixes(draftAt(0), { ...context, scopeAt })).toEqual([]);
  });

  it('is in the fix table for B2C-E0216, with the slot services’ scope', () => {
    const { workspace } = canvas(tokens, symbols);
    setEditorServices({
      ...DEFAULT_EDITOR_SERVICES,
      symbols: { symbolsAt: () => symbols, nameOf: () => null },
      slots: {
        stdVisible: () => true,
        namespaceOf: (id) => (id === 's_geo_max' ? 's_geo' : null),
        nominatedAt: () => [],
      },
    });
    const fixes = fixesFor(draftAt(0, 'B2C-E0216'), {
      workspace,
      symbols: fakeSymbols({}, symbols),
      moduleId: 'mod_main',
    });
    expect(fixes.map((fix) => fix.title)).toEqual(['Use “::max”', 'Use “std::max”']);
  });
});
