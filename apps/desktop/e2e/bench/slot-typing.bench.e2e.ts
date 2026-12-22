/**
 * Webview benchmark: typing into an expression slot at 1,000 blocks (docs/plans/m3-contracts/
 * expr-slots.md §6; docs/spec/01-overview.md §1.4 N12), reported, not gated
 * (bench/slot-typing-metrics.ts):
 *
 * - `webview.slot-typing-1000.max-task`: the generated document at 999 blocks, then a print at the
 *   end of `main` whose slot holds `value_0 + 1` (bench/slot-typing-metrics.ts), is opened with
 *   the C++ panel folded, as in the other 1,000-block interaction benchmarks. The slot's field is
 *   clicked with real pointer input, which opens the expression editor (blockly-ext's
 *   `B2cExprField`), its text is selected with Ctrl+A, and a 40-character expression is typed with
 *   real key input, one key at a time. Each keystroke lexes the text, parses it with the core's
 *   `slot_parse`, recolours the slot and sets its tokens, so the preview runs on its debounced
 *   pipeline, as it does while a person types. The page times its tasks from each key's press
 *   until it has run no long task for 300 ms (bench/interaction.ts `timedKey`), which takes in the
 *   debounced preview's main-thread phases; the longest task is one sample. The editor's text must
 *   then be the expression; Escape closes the editor and restores the slot's tokens (no undo
 *   step), outside the timing, so every round starts from the same document. The first round warms
 *   up and is not counted.
 */
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { By, Key } from 'selenium-webdriver';
import { afterAll, describe, expect, it } from 'vitest';

import { type App, launchApp } from '../support/app';
import { fieldOf, foldCodePanel } from '../support/editor';
import { clickMiddle } from '../support/ui';
import { waitFor } from '../support/wait';
import { requireHookMethods } from './capabilities';
import {
  INTERACTION_TIMEOUT_MS,
  type SpanTimes,
  spanSummary,
  timedKey,
  waitUntilQuiet,
} from './interaction';
import { openProjectFile } from './project';
import { benchSamples, writeMetric } from './results';
import {
  SLOT_BLOCK_ID,
  SLOT_FIELD,
  SLOT_INPUT,
  SLOT_TYPING_BLOCKS,
  SLOT_TYPING_BUDGET_MS,
  slotTypingMetric,
  TYPED_EXPRESSION,
  typingRounds,
  WARM_UP_ROUNDS,
  writeSlotTypingProject,
} from './slot-typing-metrics';
import { median, rounded } from './stats';

/** How long opening the document, rendering it and the first preview may take. */
const OPEN_TIMEOUT_MS = 120_000;

/** How long the whole benchmark may take. */
const TEST_TIMEOUT_MS = 1_800_000;

/** The expression editor's input while it is open. */
const EDITOR_INPUT = '.blocklyWidgetDiv input.b2c-expr-input';

const folders: string[] = [];

afterAll(() => {
  for (const folder of folders) {
    rmSync(folder, { recursive: true, force: true });
  }
});

/** The expression editor's text, or `null` while it is closed. */
async function editorText(app: App): Promise<string | null> {
  const inputs = await app.driver.findElements(By.css(EDITOR_INPUT));
  const [input] = inputs;
  return input === undefined ? null : input.getAttribute('value');
}

/**
 * One round: opens the slot's editor with a click on its field, selects its text, types the
 * expression one timed key at a time, checks the editor's text, and closes the editor with Escape.
 * The longest task of each keystroke, and the app's spans of each.
 */
async function typeRound(
  app: App,
  round: number,
): Promise<{ readonly longest: number[]; readonly spans: SpanTimes[] }> {
  await clickMiddle(app.driver, await fieldOf(app, SLOT_BLOCK_ID, SLOT_FIELD, SLOT_INPUT));
  await waitFor(async () => (await editorText(app)) !== null, {
    timeout: INTERACTION_TIMEOUT_MS,
    interval: 50,
    message: `the expression editor of block ${SLOT_BLOCK_ID}`,
  });
  await app.driver
    .actions({ async: true })
    .keyDown(Key.CONTROL)
    .sendKeys('a')
    .keyUp(Key.CONTROL)
    .perform();
  await waitUntilQuiet(app, 'opening the expression editor');
  const longest: number[] = [];
  const spans: SpanTimes[] = [];
  for (const [index, key] of TYPED_EXPRESSION.split('').entries()) {
    const timed = await timedKey(app, key, `key ${String(index + 1)} of round ${String(round)}`);
    longest.push(timed.longestMs);
    spans.push(timed.spans);
  }
  const typed = await editorText(app);
  if (typed !== TYPED_EXPRESSION) {
    throw new Error(`After round ${String(round)} the editor holds ${JSON.stringify(typed)}`);
  }
  await app.driver.actions({ async: true }).sendKeys(Key.ESCAPE).perform();
  await waitFor(async () => (await editorText(app)) === null, {
    timeout: INTERACTION_TIMEOUT_MS,
    interval: 50,
    message: 'the expression editor to close on Escape',
  });
  await waitUntilQuiet(app, `closing the expression editor after round ${String(round)}`);
  return { longest, spans };
}

describe('webview benchmark: typing into a slot at 1,000 blocks', () => {
  it(
    'times the longest task of each keystroke',
    async (context) => {
      const rounds = WARM_UP_ROUNDS + typingRounds(benchSamples());
      const folder = mkdtempSync(path.join(tmpdir(), 'b2c-bench-slot-typing-'));
      folders.push(folder);
      const file = writeSlotTypingProject(folder);
      const app = await launchApp(context, { dialogs: { open: [file] }, recordLongTasks: false });
      await requireHookMethods(context, app, 'slot-typing');
      await openProjectFile(app, {
        blockId: SLOT_BLOCK_ID,
        code: 'std::cout << value_0 + 1',
        timeout: OPEN_TIMEOUT_MS,
      });
      await foldCodePanel(app);
      await waitUntilQuiet(app, 'opening the document');

      const typed: number[][] = [];
      const kept: SpanTimes[] = [];
      for (let round = 0; round < rounds; round += 1) {
        const { longest, spans } = await typeRound(app, round);
        typed.push(longest);
        if (round >= WARM_UP_ROUNDS) {
          kept.push(...spans);
        }
      }
      // Escape restored the slot: the C++ still prints `value_0 + 1`.
      expect(await app.hook.code()).toContain('std::cout << value_0 + 1');
      const metric = slotTypingMetric(typed);
      writeMetric(metric);
      const middle = median(metric.samples);
      const worst = Math.max(...metric.samples);
      const note =
        middle <= SLOT_TYPING_BUDGET_MS
          ? `within N12's ${String(SLOT_TYPING_BUDGET_MS)} ms`
          : `over N12's ${String(SLOT_TYPING_BUDGET_MS)} ms`;
      process.stdout.write(
        `Typing ${String(TYPED_EXPRESSION.length)} characters into a slot at ${String(SLOT_TYPING_BLOCKS)} ` +
          `blocks (${String(metric.samples.length)} keystrokes): longest task median ` +
          `${String(rounded(middle, 1))} ms (${note}), worst ${String(rounded(worst, 1))} ms\n` +
          `  spans per keystroke (median): ${spanSummary(kept)}\n`,
      );
    },
    TEST_TIMEOUT_MS,
  );
});
