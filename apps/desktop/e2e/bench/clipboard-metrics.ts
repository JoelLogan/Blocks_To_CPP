/**
 * The metrics of the clipboard benchmarks (clipboard.bench.e2e.ts, docs/plans/m3-contracts/
 * worker.md §9), and the checks that each timed paste or duplicate did what it should: the
 * longest main-thread task of one copy, paste or duplicate of a 20-block stack at 1,000 blocks
 * with the preview worker on, one action per sample, reported against N12's 100 ms and not gated,
 * with and without a matching applied preview:
 *
 * - `webview.copy-1000.max-task`, `webview.paste-1000.max-task`, `webview.duplicate-1000.max-task`:
 *   with the preview of the document applied, so a copy cuts its C++ from it and a paste binds
 *   against the scope index's answer, and the core analyses nothing (worker.md §5);
 * - `webview.copy-1000.unmatched.max-task`, `webview.paste-1000.unmatched.max-task`,
 *   `webview.duplicate-1000.unmatched.max-task`: right after an edit (a rename) whose preview has
 *   not been applied, so the core analyses the document once, on the main thread in the key
 *   press's task, and keeps that analysis (a duplicate's paste uses it).
 */
import { countBlocks, type Json, MAIN_ID } from './document';
import type { SpanTimes } from './interaction';
import type { BenchMetric } from './results';
import { CLIPBOARD_BLOCKS, STACK_BLOCKS, STACK_ID, STACK_TYPE } from './clipboard-document';

/** N12: an interaction at 1,000 blocks responds within 100 ms (01 §1.4); reported, not gated. */
export const CLIPBOARD_BUDGET_MS = 100;

/** The first action of each kind warms up (the core's and Blockly's code paths): not kept. */
export const WARM_UP_ACTIONS = 1;

/** A clipboard action the benchmarks time, with its keyboard shortcut (`Ctrl+<key>`). */
export const CLIPBOARD_ACTIONS = [
  { action: 'copy', key: 'c' },
  { action: 'paste', key: 'v' },
  { action: 'duplicate', key: 'd' },
] as const;

/** A clipboard action. */
export type ClipboardAction = (typeof CLIPBOARD_ACTIONS)[number]['action'];

/**
 * Whether the store's applied preview matched the document when the action ran (`matched`), or
 * was that of the document before an edit whose preview had not been applied (`unmatched`).
 */
export type ClipboardCase = 'matched' | 'unmatched';

/** The cases, in the order the benchmark takes them. */
export const CLIPBOARD_CASES: readonly ClipboardCase[] = ['matched', 'unmatched'];

/** The metric's name of `action` in `kase`. */
export function clipboardMetricName(
  action: ClipboardAction,
  kase: ClipboardCase = 'matched',
): string {
  const middle = kase === 'matched' ? '' : `.${kase}`;
  return `webview.${action}-${String(CLIPBOARD_BLOCKS)}${middle}.max-task`;
}

/** What each case is, for the metrics' descriptions and the summary. */
export const CASE_WHAT: Readonly<Record<ClipboardCase, string>> = {
  matched: 'with the preview of the document applied (the core analyses nothing)',
  unmatched:
    'right after a rename whose preview was not applied yet (the core analyses the document once)',
};

/** What each action is, for the metrics' descriptions. */
const WHAT: Readonly<Record<ClipboardAction, string>> = {
  copy: 'copying (Ctrl+C)',
  paste: 'pasting (Ctrl+V) after it',
  duplicate: 'duplicating (Ctrl+D)',
};

/** Each case in a metric's one-line description. */
const CASE_NOTE: Readonly<Record<ClipboardCase, string>> = {
  matched: 'its preview applied',
  unmatched: 'its preview stale (a rename)',
};

/**
 * The metric of `action` in `kase` from the longest task of each of its actions, the warm-up
 * first.
 */
export function clipboardMetric(
  action: ClipboardAction,
  longest: readonly number[],
  kase: ClipboardCase = 'matched',
): BenchMetric {
  if (longest.length <= WARM_UP_ACTIONS) {
    throw new Error(
      `The clipboard benchmark made ${String(longest.length)} ${action} actions (${kase}); the first ${String(WARM_UP_ACTIONS)} only warms up`,
    );
  }
  return {
    name: clipboardMetricName(action, kase),
    unit: 'ms',
    better: 'lower',
    gate: false,
    description: `Longest main-thread task ${WHAT[action]} a ${String(STACK_BLOCKS)}-block stack at ${String(CLIPBOARD_BLOCKS)} blocks, preview worker on, ${CASE_NOTE[kase]}, until settled; one action per sample; N12: within ${String(CLIPBOARD_BUDGET_MS)} ms, not gated`,
    samples: longest.slice(WARM_UP_ACTIONS),
  };
}

/** How a median compares with N12's budget, for the summary line. */
export function budgetNote(medianMs: number): string {
  return medianMs <= CLIPBOARD_BUDGET_MS
    ? `within N12's ${String(CLIPBOARD_BUDGET_MS)} ms`
    : `over N12's ${String(CLIPBOARD_BUDGET_MS)} ms`;
}

/** How many times `text` is in `code`. */
export function occurrences(code: string, text: string): number {
  if (text === '') {
    throw new Error('Counting an empty text');
  }
  let count = 0;
  for (let at = code.indexOf(text); at !== -1; at = code.indexOf(text, at + text.length)) {
    count += 1;
  }
  return count;
}

/**
 * Checks that the timed paste or duplicate's preview was applied before the page settled, by the
 * preview worker: the run's span `b2c:preview` and the worker's `b2c:preview:receive` (reading
 * its scope index on the page, which the main-thread fallback does not do) are among its spans.
 */
export function requireWorkerPreview(spans: SpanTimes, what: string): void {
  if (spans['b2c:preview'] === undefined) {
    throw new Error(`The page settled before the preview of ${what} was applied`);
  }
  if (spans['b2c:preview:receive'] === undefined) {
    throw new Error(
      `The preview of ${what} ran on the main thread, not in the preview worker (ADR-0016), so it is not the measurement asked for`,
    );
  }
}

/**
 * Checks that no preview was applied while the timed action of the unmatched case (`what`) ran:
 * the store's preview stayed that of the document before the rename, as the case needs. The
 * page's `b2c:preview` span ends where an answer is applied.
 */
export function requireHeldPreview(spans: SpanTimes, what: string): void {
  if (spans['b2c:preview'] !== undefined) {
    throw new Error(
      `A preview was applied while ${what} ran, so its applied preview may have matched the document`,
    );
  }
}

/** The project's name for round `round` of `action` in the unmatched case: new each time. */
export function roundName(action: ClipboardAction, round: number): string {
  return `Clipboard ${action} ${String(round)}`;
}

/** A JSON object, or `null`. */
function objectOf(value: unknown): Readonly<Record<string, unknown>> | null {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
    ? (value as Readonly<Record<string, unknown>>)
    : null;
}

/**
 * The ID of the stack's copy that a paste or a duplicate put directly after it in `main`, from the
 * project's text (the hook's `document()`), checked: the copy is an `if` with a new ID and the
 * document has the stack's blocks once more. Throws, naming `what`, otherwise.
 */
export function pastedCopyId(documentText: string, what: string): string {
  const doc = JSON.parse(documentText) as unknown;
  const modules = objectOf(doc)?.['modules'];
  const module = Array.isArray(modules) ? objectOf(modules[0]) : null;
  const blocks = objectOf(module?.['workspace'])?.['blocks'];
  const main = Array.isArray(blocks)
    ? blocks.map(objectOf).find((block) => block?.['id'] === MAIN_ID)
    : undefined;
  const body = objectOf(main?.['statements'])?.['BODY'];
  if (!Array.isArray(body)) {
    throw new Error(`After ${what} the project has no main body`);
  }
  const at = body.findIndex((block) => objectOf(block)?.['id'] === STACK_ID);
  if (at === -1) {
    throw new Error(`After ${what} block ${STACK_ID} is no longer in main`);
  }
  const copy = objectOf(body[at + 1]);
  const id = copy?.['id'];
  if (copy === null || typeof id !== 'string' || id === STACK_ID || copy['type'] !== STACK_TYPE) {
    throw new Error(`After ${what} no copy of block ${STACK_ID} is right after it`);
  }
  const count = countBlocks(doc as Json);
  if (count !== CLIPBOARD_BLOCKS + STACK_BLOCKS) {
    throw new Error(
      `After ${what} the project has ${String(count)} blocks, not ${String(CLIPBOARD_BLOCKS + STACK_BLOCKS)}`,
    );
  }
  return id;
}
