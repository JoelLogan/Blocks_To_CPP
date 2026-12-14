/**
 * Webview benchmarks: copy, paste and duplicate at 1,000 blocks (docs/plans/m3-contracts/
 * worker.md §9, w5-performance.md §10.2; docs/spec/01-overview.md §1.4 N12). While the preview
 * runs in its Web Worker (ADR-0016), the main instance of the compiler core keeps no analysis, so
 * the clipboard's `clipboardMake` and `pastePrepare` (src/editor/clipboard/controller.ts) analyse
 * the document they are given on the main thread, in the key press's own task. These benchmarks
 * measure that: the generated document of bench/clipboard-document.ts (1,000 blocks, whose last
 * statement in `main` is a 20-block stack) is opened with the C++ panel folded, as in the other
 * 1,000-block interaction benchmarks, and the stack is copied, pasted after itself and duplicated
 * with the editor's real keyboard shortcuts:
 *
 * - `webview.copy-1000.max-task`: the stack is clicked with real pointer input (outside the
 *   timing; the click selects and focuses it), then Ctrl+C is pressed;
 * - `webview.paste-1000.max-task`: the stack is clicked, then Ctrl+V pastes the copy after it
 *   (the webview's `paste` event, or the in-app copy when the webview fires none);
 * - `webview.duplicate-1000.max-task`: the stack is clicked, then Ctrl+D puts its copy after it.
 *
 * The page times its tasks from the key's press until it has run no long task for 300 ms
 * (bench/interaction.ts `timedShortcut`), which takes in what a paste or a duplicate starts after
 * it (Blockly's rendering, the preview's main-thread phases, the toolbox); the longest task is one
 * sample. Inserting the copy makes Blockly re-render `main`'s whole statement list of about 1,000
 * blocks (docs/plans/m3-contracts/w5-performance.md §13.1), so that rendering is part of a paste's
 * and a duplicate's longest task, as it is of an edit's. A paste's or duplicate's preview must have
 * been applied within that time, by the worker, and its copy must be right after the stack in the
 * project; the copy is then deleted with the keyboard, outside the timing, so every action starts
 * from the same 1,000 blocks. The copies come first, so the first paste also checks that they
 * filled the clipboard. The first action of each kind warms up and is not counted. The three
 * metrics are reported against N12's 100 ms, not gated (bench/clipboard-metrics.ts).
 */
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { Button, Key, Origin } from 'selenium-webdriver';
import { afterAll, describe, expect, it } from 'vitest';

import { type App, launchApp } from '../support/app';
import { foldCodePanel } from '../support/editor';
import { pressKey } from '../support/ui';
import { waitFor } from '../support/wait';
import { requireHookMethods } from './capabilities';
import {
  CLIPBOARD_BLOCKS,
  STACK_BLOCKS,
  STACK_ID,
  STACK_MARKER,
  writeClipboardProject,
} from './clipboard-document';
import {
  budgetNote,
  CLIPBOARD_ACTIONS,
  type ClipboardAction,
  clipboardMetric,
  occurrences,
  pastedCopyId,
  requireWorkerPreview,
  WARM_UP_ACTIONS,
} from './clipboard-metrics';
import {
  INTERACTION_TIMEOUT_MS,
  isSelected,
  revealBlock,
  type SpanTimes,
  spanSummary,
  timedShortcut,
  waitUntilQuiet,
} from './interaction';
import { openProjectFile } from './project';
import { benchSamples, writeMetric } from './results';
import { median, rounded } from './stats';

/** How long opening the document, rendering it and the first preview may take. */
const OPEN_TIMEOUT_MS = 120_000;

/** How long the whole benchmark may take: three rounds of actions on a slow runner. */
const TEST_TIMEOUT_MS = 1_800_000;

const folders: string[] = [];

afterAll(() => {
  for (const folder of folders) {
    rmSync(folder, { recursive: true, force: true });
  }
});

/** Notes progress on stderr, with the seconds since `since`. */
function progress(since: number, text: string): void {
  process.stderr.write(
    `clipboard benchmark, ${String(Math.round((Date.now() - since) / 1000))} s: ${text}\n`,
  );
}

/**
 * Clicks the stack with real pointer input, the button held 50 ms, unless it is selected already
 * (a copy leaves it selected), and waits until the page has finished what the click started. The
 * click selects the stack and gives it the keyboard focus, as a person's click does before a
 * shortcut.
 */
async function selectStack(app: App): Promise<void> {
  if (!(await isSelected(app, STACK_ID))) {
    const point = await revealBlock(app, STACK_ID);
    await waitUntilQuiet(app, `scrolling block ${STACK_ID} into view`);
    await app.driver
      .actions({ async: true })
      .move({ x: Math.round(point.x), y: Math.round(point.y), origin: Origin.VIEWPORT })
      .press(Button.LEFT)
      .pause(50)
      .release(Button.LEFT)
      .perform();
    await waitFor(() => isSelected(app, STACK_ID), {
      timeout: INTERACTION_TIMEOUT_MS,
      interval: 50,
      message: `block ${STACK_ID} selected by a click at (${String(point.x)}, ${String(point.y)})`,
    });
  }
  await waitUntilQuiet(app, `selecting block ${STACK_ID}`);
}

/** How many copies of the stack the C++ has. */
async function stacksInCode(app: App): Promise<number> {
  return occurrences(await app.hook.code(), STACK_MARKER);
}

/**
 * Checks the timed paste or duplicate (`what`): its preview was applied by the worker before the
 * page settled, the C++ has the stack twice, and its copy is right after the stack. Then deletes
 * the copy with the keyboard (selected, then Delete) and waits until the C++ has the stack once
 * again and the page has finished what the deletion started.
 */
async function checkAndUndo(app: App, spans: SpanTimes, what: string): Promise<void> {
  requireWorkerPreview(spans, what);
  const shown = await stacksInCode(app);
  if (shown !== 2) {
    throw new Error(`After ${what} the C++ has ${String(shown)} copies of the stack, not 2`);
  }
  const copyId = pastedCopyId(await app.hook.documentText(), what);
  await app.hook.selectBlock(copyId);
  await pressKey(app.driver, Key.DELETE);
  await waitFor(async () => (await stacksInCode(app)) === 1, {
    timeout: INTERACTION_TIMEOUT_MS,
    interval: 100,
    message: `the copy ${copyId} of ${what} deleted from the C++`,
  });
  await waitUntilQuiet(app, `deleting the copy ${copyId} of ${what}`);
}

describe('webview benchmarks: copy, paste and duplicate at 1,000 blocks', () => {
  it(
    'times the longest task of each with the keyboard',
    async (context) => {
      const samples = benchSamples();
      const since = Date.now();
      const folder = mkdtempSync(path.join(tmpdir(), 'b2c-bench-clipboard-'));
      folders.push(folder);
      const file = writeClipboardProject(folder);
      const app = await launchApp(context, { dialogs: { open: [file] }, recordLongTasks: false });
      await requireHookMethods(context, app, 'clipboard');
      await openProjectFile(app, {
        blockId: STACK_ID,
        code: STACK_MARKER,
        timeout: OPEN_TIMEOUT_MS,
      });
      await foldCodePanel(app);
      await waitUntilQuiet(app, 'opening the document');
      progress(since, 'document open');

      const longest = new Map<ClipboardAction, number[]>();
      const spans = new Map<ClipboardAction, SpanTimes[]>();
      for (const { action, key } of CLIPBOARD_ACTIONS) {
        const times: number[] = [];
        const kept: SpanTimes[] = [];
        for (let round = 0; round < WARM_UP_ACTIONS + samples; round += 1) {
          await selectStack(app);
          const what = `Ctrl+${key.toUpperCase()} on block ${STACK_ID} (${action} ${String(round)})`;
          const timed = await timedShortcut(app, key, what);
          if (action !== 'copy') {
            await checkAndUndo(app, timed.spans, what);
          }
          times.push(timed.longestMs);
          if (round >= WARM_UP_ACTIONS) {
            kept.push(timed.spans);
          }
        }
        longest.set(action, times);
        spans.set(action, kept);
        progress(since, `${String(times.length)} ${action} actions done`);
      }

      const lines: string[] = [];
      for (const { action } of CLIPBOARD_ACTIONS) {
        const metric = clipboardMetric(action, longest.get(action) ?? []);
        writeMetric(metric);
        const middle = median(metric.samples);
        const kept = spans.get(action) ?? [];
        const spanLine = kept.some((times) => Object.keys(times).length > 0)
          ? spanSummary(kept)
          : 'none ran';
        lines.push(
          `  ${action}: longest task median ${String(rounded(middle, 1))} ms (${budgetNote(middle)})\n` +
            `    spans per ${action} (median): ${spanLine}`,
        );
        expect(metric.samples).toHaveLength(samples);
      }
      process.stdout.write(
        `Copy, paste and duplicate of a ${String(STACK_BLOCKS)}-block stack at ` +
          `${String(CLIPBOARD_BLOCKS)} blocks, preview worker on (${String(samples)} each):\n` +
          `${lines.join('\n')}\n`,
      );
    },
    TEST_TIMEOUT_MS,
  );
});
