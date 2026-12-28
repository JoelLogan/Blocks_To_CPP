/**
 * The document and the metric of the slot-typing benchmark (slot-typing.bench.e2e.ts,
 * docs/plans/m3-contracts/expr-slots.md §6): `webview.slot-typing-1000.max-task`, the longest
 * main-thread task of one keystroke typed into an expression slot at the end of `main` in a
 * 1,000-block module, preview worker on, the preview debounced as it is; one keystroke per sample,
 * reported against N12's 100 ms and not gated (the owner's decision of 2026-12-20 for the
 * 1,000-block interaction metrics).
 */
import { writeFileSync } from 'node:fs';
import path from 'node:path';

import { generateDocument, type Json, MAIN_ID } from './document';
import type { BenchMetric } from './results';

/** The blocks of the benchmark's module. */
export const SLOT_TYPING_BLOCKS = 1_000;

/** The ID of the print at the end of `main` whose slot is typed into. */
export const SLOT_BLOCK_ID = 't0';

/** The slot's input, and the field of its several-token shadow (the expression editor's). */
export const SLOT_INPUT = 'ITEM0';
export const SLOT_FIELD = 'EXPR';

/** What the slot holds before each round: `value_0 + 1`, several tokens. */
export const SLOT_TOKENS: readonly Json[] = [{ ref: 's_value_0' }, { op: '+' }, { num: '1' }];

/**
 * The expression typed, 40 characters: names of the document's variables in scope at the end of
 * `main`, numbers, operators and spaces, so each keystroke lexes, parses and types a slot that
 * grows from one token to eleven.
 */
export const TYPED_EXPRESSION = 'value_0 * 2 + value_1 * 3 - value_2 % 70';

/** The first round of typing warms up (Blockly's, the lexer's and the core's code paths). */
export const WARM_UP_ROUNDS = 1;

/** N12: an interaction at 1,000 blocks responds within 100 ms (01 §1.4); reported, not gated. */
export const SLOT_TYPING_BUDGET_MS = 100;

/** The metric's name. */
export const SLOT_TYPING_METRIC = `webview.slot-typing-${String(SLOT_TYPING_BLOCKS)}.max-task`;

/** How many timed rounds of typing give at least `samples` keystrokes. */
export function typingRounds(samples: number): number {
  return Math.max(1, Math.ceil(samples / TYPED_EXPRESSION.length));
}

/** The print whose slot is typed into. */
function slotPrint(): Json {
  return {
    id: SLOT_BLOCK_ID,
    type: 'io.print',
    v: 1,
    extra: { itemCount: 1 },
    fields: { NEWLINE: true, SEP: 'none', STREAM: 'out' },
    inputs: { [SLOT_INPUT]: { expr: SLOT_TOKENS } },
  };
}

/** The benchmark's document: the generated document at 999 blocks, then the print. */
export function generateSlotTypingDocument(): Json {
  const base = generateDocument({ blocks: SLOT_TYPING_BLOCKS - 1, dragHandle: false }) as {
    modules: { workspace: { blocks: { id: string; statements: { BODY: Json[] } }[] } }[];
  };
  const main = base.modules[0]?.workspace.blocks[0];
  if (main?.id !== MAIN_ID) {
    throw new Error(`The generated document's first block is not main (${MAIN_ID})`);
  }
  main.statements.BODY.push(slotPrint());
  return base;
}

/** Writes the document as a project file in `folder` and returns its path. */
export function writeSlotTypingProject(folder: string): string {
  const file = path.join(folder, `bench-slot-typing-${String(SLOT_TYPING_BLOCKS)}.b2c`);
  writeFileSync(file, `${JSON.stringify(generateSlotTypingDocument(), null, 2)}\n`);
  return file;
}

/**
 * The metric from the longest task of each keystroke, round by round (each `TYPED_EXPRESSION`
 * long), the warm-up round first.
 */
export function slotTypingMetric(rounds: readonly (readonly number[])[]): BenchMetric {
  if (rounds.length <= WARM_UP_ROUNDS) {
    throw new Error(
      `The slot-typing benchmark typed ${String(rounds.length)} rounds; the first ${String(WARM_UP_ROUNDS)} only warms up`,
    );
  }
  for (const round of rounds) {
    if (round.length !== TYPED_EXPRESSION.length) {
      throw new Error(
        `A round of typing timed ${String(round.length)} keystrokes, not ${String(TYPED_EXPRESSION.length)}`,
      );
    }
  }
  return {
    name: SLOT_TYPING_METRIC,
    unit: 'ms',
    better: 'lower',
    gate: false,
    description: `Longest main-thread task of one keystroke typed into a slot at the end of main at ${String(SLOT_TYPING_BLOCKS)} blocks, preview worker on, until settled; N12: within ${String(SLOT_TYPING_BUDGET_MS)} ms, not gated`,
    samples: rounds.slice(WARM_UP_ROUNDS).flat(),
  };
}
