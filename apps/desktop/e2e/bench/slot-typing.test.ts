import { describe, expect, it } from 'vitest';

import { countBlocks, MAIN_ID } from './document';
import { checkMetric } from './results';
import {
  generateSlotTypingDocument,
  SLOT_BLOCK_ID,
  SLOT_TYPING_BLOCKS,
  SLOT_TYPING_METRIC,
  slotTypingMetric,
  TYPED_EXPRESSION,
  typingRounds,
} from './slot-typing-metrics';

describe('the slot-typing benchmark', () => {
  it('types 40 characters into a print at the end of main in a 1,000-block module', () => {
    expect(TYPED_EXPRESSION).toHaveLength(40);
    const json = generateSlotTypingDocument();
    expect(countBlocks(json)).toBe(SLOT_TYPING_BLOCKS);
    const document = json as unknown as {
      modules: {
        workspace: { blocks: { id: string; statements: { BODY: { id: string }[] } }[] };
      }[];
    };
    const main = document.modules[0]?.workspace.blocks[0];
    expect(main?.id).toBe(MAIN_ID);
    expect(main?.statements.BODY.at(-1)?.id).toBe(SLOT_BLOCK_ID);
  });

  it('keeps one sample per keystroke after the warm-up round', () => {
    const round = (ms: number): number[] => Array.from(TYPED_EXPRESSION, () => ms);
    const metric = slotTypingMetric([round(90), round(12), round(14)]);
    expect(metric.name).toBe(SLOT_TYPING_METRIC);
    expect(metric.name).toBe('webview.slot-typing-1000.max-task');
    expect(metric.gate).toBe(false);
    expect(metric.samples).toHaveLength(80);
    expect(Math.max(...metric.samples)).toBe(14);
    expect(() => {
      checkMetric(metric);
    }).not.toThrow();
    expect(() => slotTypingMetric([round(1)])).toThrow(/warms up/u);
    expect(() => slotTypingMetric([round(1), [1, 2]])).toThrow(/not 40/u);
    expect(typingRounds(10)).toBe(1);
    expect(typingRounds(41)).toBe(2);
  });
});
