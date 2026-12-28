import { describe, expect, it } from 'vitest';

import type { SymbolInfo } from '../services';
import { tokensDisplay } from '../shadows/tokens';
import { lexSlot, type LexScope } from './lex';
import { slotText, tokenRangeSpan } from './spans';

const symbol = (
  name: string,
  kind: SymbolInfo['kind'],
  extra: Partial<SymbolInfo> = {},
): SymbolInfo => ({
  id: `sym_${name}`,
  name,
  kind,
  type: 'int',
  module: 'mod_main',
  declBlock: 'b1',
  ...extra,
});

const SCOPE: LexScope = {
  symbols: [
    symbol('score', 'variable'),
    symbol('Color', 'enum', { type: { ref: 'sym_Color' } }),
    symbol('red', 'enumerator', { owner: 'sym_Color', type: { ref: 'sym_Color' } }),
  ],
  stdVisible: false,
};

describe('slotText', () => {
  it('spaces tokens as a slot shows them and gives each token’s range', () => {
    const tokens = [
      { ref: 'sym_score' },
      { op: '*' },
      { op: '(' },
      { num: '2' },
      { op: '+' },
      { ref: 'sym_red' },
      { op: ')' },
    ];
    const { text, spans } = slotText(tokens, SCOPE);
    expect(text).toBe('score * (2 + Color::red)');
    expect(spans).toEqual([
      [0, 5],
      [6, 7],
      [8, 9],
      [9, 10],
      [11, 12],
      [13, 23],
      [23, 24],
    ]);
    expect(lexSlot(text, SCOPE)).toEqual({ tokens, spans, draft: false });
  });

  it('writes literals with their escapes, where a slot shows them as they are', () => {
    const tokens = [
      { str: 'say "hi"\n' },
      { op: '+' },
      { chr: "'" },
      { op: '+' },
      { str: 'a\\b\t' },
    ];
    expect(slotText(tokens, SCOPE).text).toBe(String.raw`"say \"hi\"\n" + '\'' + "a\\b\t"`);
    expect(lexSlot(slotText(tokens, SCOPE).text, SCOPE).tokens).toEqual(tokens);
    expect(tokensDisplay([{ str: 'plain' }])).toBe(slotText([{ str: 'plain' }], SCOPE).text);
  });

  it('names references outside the scope by nameOf, or as missing', () => {
    expect(slotText([{ ref: 'sym_gone' }], SCOPE).text).toBe('missing (sym_gone)');
    expect(slotText([{ ref: 'sym_gone' }], SCOPE, () => 'old').text).toBe('old');
    expect(slotText([], SCOPE)).toEqual({ text: '', spans: [] });
  });
});

describe('tokenRangeSpan', () => {
  it('covers a diagnostic’s token range', () => {
    const { spans } = slotText([{ ref: 'sym_score' }, { op: '+' }, { num: '1' }], SCOPE);
    expect(tokenRangeSpan(spans, 0, 3)).toEqual([0, 9]);
    expect(tokenRangeSpan(spans, 1, 2)).toEqual([6, 7]);
    expect(tokenRangeSpan(spans, 2, 2)).toBeNull();
    expect(tokenRangeSpan(spans, 2, 4)).toBeNull();
    expect(tokenRangeSpan([], 0, 0)).toBeNull();
  });
});
