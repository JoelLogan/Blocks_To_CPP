/**
 * Webview benchmarks: copy, paste and duplicate at 1,000 blocks (docs/plans/m3-contracts/
 * worker.md §5, §9, w5-performance.md §10.2; docs/spec/01-overview.md §1.4 N12). While the preview
 * runs in its Web Worker (ADR-0016), the clipboard's `clipboardMake` and `pastePrepare`
 * (src/editor/clipboard/controller.ts) run on the main thread, in the key press's own task, and
 * take what the store holds about the document: the applied preview (a copy cuts its C++ from it)
 * and the scope index's answer at the paste target (a paste binds against it). When these match
 * the document, the core analyses nothing; otherwise it analyses the document once and keeps that
 * analysis, so a duplicate's paste uses it. These benchmarks measure both cases: the generated
 * document of bench/clipboard-document.ts (1,000 blocks, whose last statement in `main` is a
 * 20-block stack) is opened with the C++ panel folded, as in the other 1,000-block interaction
 * benchmarks, and the stack is copied, pasted after itself and duplicated with the editor's real
 * keyboard shortcuts:
 *
 * - `webview.copy-1000.max-task`: the stack is clicked with real pointer input (outside the
 *   timing; the click selects and focuses it), then Ctrl+C is pressed;
 * - `webview.paste-1000.max-task`: the stack is clicked, then Ctrl+V pastes the copy after it
 *   (the webview's `paste` event, or the in-app copy when the webview fires none);
 * - `webview.duplicate-1000.max-task`: the stack is clicked, then Ctrl+D puts its copy after it;
 * - `webview.copy-1000.unmatched.max-task`, `webview.paste-1000.unmatched.max-task` and
 *   `webview.duplicate-1000.unmatched.max-task`: the same, without a matching applied preview.
 *   Before each action the preview's answers are held (the hook's `holdPreviewAnswers`) and the
 *   project is renamed in the top bar, to a name of its own each time: the store's preview is then
 *   that of the document before the rename, and the core has not analysed the renamed document
 *   either, as for a copy or a paste made right after an edit whose preview has not come back.
 *   No preview may be applied while the action is timed; the answers are let go after it.
 *
 * The page times its tasks from the key's press until it has run no long task for 300 ms
 * (bench/interaction.ts `timedShortcut`), which takes in what a paste or a duplicate starts after
 * it (Blockly's rendering, the preview's main-thread phases, the toolbox); the longest task is one
 * sample. Inserting the copy makes Blockly re-render `main`'s whole statement list of about 1,000
 * blocks (docs/plans/m3-contracts/w5-performance.md §13.1), so that rendering is part of a paste's
 * and a duplicate's longest task, as it is of an edit's. With a matching preview, a paste's or
 * duplicate's preview must have been applied within that time, by the worker; in both cases its
 * copy must be right after the stack in the project; the copy is then deleted with the keyboard,
 * outside the timing, so every action starts from the same 1,000 blocks. The copies come first,
 * so the first paste also checks that they filled the clipboard. The first action of each kind in
 * each case warms up and is not counted. The six metrics are reported against N12's 100 ms, not
 * gated (bench/clipboard-metrics.ts).
 */
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { Button, Key, Origin } from 'selenium-webdriver';
import { afterAll, describe, expect, it } from 'vitest';

import { type App, launchApp } from '../support/app';
import { foldCodePanel } from '../support/editor';
import { clickTestId, pressKey, testId, testIdText } from '../support/ui';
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
  CASE_WHAT,
  CLIPBOARD_ACTIONS,
  CLIPBOARD_CASES,
  type ClipboardAction,
  type ClipboardCase,
  clipboardMetric,
  occurrences,
  pastedCopyId,
  requireHeldPreview,
  requireWorkerPreview,
  roundName,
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

/** How long the whole benchmark may take: six rounds of actions on a slow runner. */
const TEST_TIMEOUT_MS = 3_600_000;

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
 * (a copy leaves it selected) and `always` is not set, and waits until the page has finished what
 * the click started. The click selects the stack and gives it the keyboard focus, as a person's
 * click does before a shortcut; after a rename the focus is in the top bar, so the stack is
 * clicked `always`.
 */
async function selectStack(app: App, always = false): Promise<void> {
  if (always || !(await isSelected(app, STACK_ID))) {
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
 * Renames the project in the top bar to `name`, as a person does (a click on the name, the new
 * name typed, Enter), and waits until the top bar shows it.
 */
async function rename(app: App, name: string): Promise<void> {
  await clickTestId(app.driver, 'project-name-button');
  await testId(app.driver, 'project-name-input');
  await app.driver
    .actions({ async: true })
    .keyDown(Key.CONTROL)
    .sendKeys('a')
    .keyUp(Key.CONTROL)
    .sendKeys(name, Key.ENTER)
    .perform();
  await waitFor(async () => (await testIdText(app.driver, 'project-name-text')) === name, {
    timeout: INTERACTION_TIMEOUT_MS,
    interval: 50,
    message: `the top bar to name the project "${name}"`,
  });
}

/** Whether the C++ (its header comment) names the project `name`: its preview was applied. */
async function codeNames(app: App, name: string): Promise<boolean> {
  return (await app.hook.code()).includes(`from project "${name}"`);
}

/**
 * Checks the timed paste or duplicate (`what`): in the matched case its preview was applied by
 * the worker before the page settled; the C++ has the stack twice, and its copy is right after
 * the stack. Then deletes the copy with the keyboard (selected, then Delete) and waits until the
 * C++ has the stack once again and the page has finished what the deletion started.
 */
async function checkAndUndo(
  app: App,
  spans: SpanTimes,
  what: string,
  kase: ClipboardCase,
): Promise<void> {
  if (kase === 'matched') {
    requireWorkerPreview(spans, what);
  }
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

/**
 * Times one action of `action` in `kase` (round `round`), checks what it did and, for a paste or
 * a duplicate, deletes its copy. In the unmatched case the preview's answers are held and the
 * project renamed first, and let go after the timing; the action must have run with no preview
 * applied, and the renamed document's preview (with the copy) must then come from the worker.
 */
async function timeAction(
  app: App,
  action: ClipboardAction,
  key: string,
  kase: ClipboardCase,
  round: number,
): Promise<{ readonly longestMs: number; readonly spans: SpanTimes }> {
  const what = `Ctrl+${key.toUpperCase()} on block ${STACK_ID} (${action} ${String(round)}, ${kase})`;
  if (kase === 'matched') {
    await selectStack(app);
    const timed = await timedShortcut(app, key, what);
    if (action !== 'copy') {
      await checkAndUndo(app, timed.spans, what, kase);
    }
    return timed;
  }
  const name = roundName(action, round);
  await app.hook.call('holdPreviewAnswers', true);
  let held = true;
  try {
    await rename(app, name);
    await waitUntilQuiet(app, `renaming the project to "${name}"`);
    await selectStack(app, true);
    const timed = await timedShortcut(app, key, what);
    requireHeldPreview(timed.spans, what);
    await app.hook.call('holdPreviewAnswers', false);
    held = false;
    await waitFor(() => codeNames(app, name), {
      timeout: INTERACTION_TIMEOUT_MS,
      interval: 50,
      message: `the preview of "${name}" applied once its answers were let go`,
    });
    const thread = await app.hook.call('previewThread');
    if (thread !== 'worker') {
      throw new Error(`After ${what} the preview runs on ${String(thread)}, not in the worker`);
    }
    await waitUntilQuiet(app, `applying the preview after ${what}`);
    if (action !== 'copy') {
      await checkAndUndo(app, timed.spans, what, kase);
    }
    return timed;
  } finally {
    if (held) {
      await app.hook.call('holdPreviewAnswers', false);
    }
  }
}

describe('webview benchmarks: copy, paste and duplicate at 1,000 blocks', () => {
  it(
    'times the longest task of each with the keyboard, with and without a matching preview',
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

      const lines: string[] = [];
      for (const kase of CLIPBOARD_CASES) {
        lines.push(`  ${kase}, ${CASE_WHAT[kase]}:`);
        for (const { action, key } of CLIPBOARD_ACTIONS) {
          const times: number[] = [];
          const kept: SpanTimes[] = [];
          for (let round = 0; round < WARM_UP_ACTIONS + samples; round += 1) {
            const timed = await timeAction(app, action, key, kase, round);
            times.push(timed.longestMs);
            if (round >= WARM_UP_ACTIONS) {
              kept.push(timed.spans);
            }
          }
          progress(since, `${String(times.length)} ${action} actions (${kase}) done`);
          const metric = clipboardMetric(action, times, kase);
          writeMetric(metric);
          expect(metric.samples).toHaveLength(samples);
          const middle = median(metric.samples);
          const spanLine = kept.some((spans) => Object.keys(spans).length > 0)
            ? spanSummary(kept)
            : 'none ran';
          lines.push(
            `    ${action}: longest task median ${String(rounded(middle, 1))} ms (${budgetNote(middle)})\n` +
              `      spans per ${action} (median): ${spanLine}`,
          );
        }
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
