/**
 * Nightly E2E security test 8 (docs/spec/08-security.md §8.8 and §8.13; ADR-0016): the preview
 * worker cannot be imitated, and it runs under its own policy.
 *
 * Script in the page tries to start a worker of its own from a `blob:` and a `data:` URL, each as
 * a classic and as a module worker, whose script would post a message at once. The page's
 * `worker-src 'self'` refuses them: none may post. The positive control is the app's own worker
 * script under `workers/`, started by the same script the same way: it answers the `start` it is
 * posted (with an empty module, so `startFailed`), so a probe that hears nothing from the others
 * is not deaf. The page finds that script's address in its resource timing, or, where the webview
 * does not list it there, by recording the address the app gives `Worker` when the test hook
 * replaces the editor's worker.
 *
 * Then, through the test hook (the exception the suite's README records), the editor's own
 * preview worker is probed: `eval` is refused there, and a request to the IPC endpoint, which
 * the page itself reaches (the control, made by script in the page), is not answered. WebKitGTK
 * raises no violation event in a worker, so there the request counts as failed rather than
 * blocked (08 §8.8); on WebView2 it must be blocked by a request directive.
 */
import { describe, expect, it } from 'vitest';

import { type App, launchApp } from '../../support/app';
import { waitFor } from '../../support/wait';
import { newEmptyProject } from '../flows/lib/project';

/** What happened to a worker the page tried to start. */
interface Attempt {
  /** `threw`: the constructor refused; `error`: an error event; `answered`; `silent`. */
  readonly outcome: 'threw' | 'error' | 'answered' | 'silent';
  /** The error's name, or the kind of the message the worker posted. */
  readonly detail: string | null;
  /** The directives of the page's violation events meanwhile. */
  readonly directives: readonly string[];
}

/** How long a worker may take to post its first message. */
const ANSWER_MS = 5_000;

/** How long the editor's first previews and the worker's start may take. */
const WORKER_TIMEOUT_MS = 30_000;

/**
 * Runs in the webview (asynchronously): starts a worker from `arguments[0]` (`blob` and `data`
 * make one of their own, any other value is the URL itself) of type `arguments[1]`, posts it the
 * preview worker's `start` request with an empty module, and reports what happened within
 * `arguments[2]` ms. The blob and data workers post `b2c-ran` as soon as they run.
 */
const ATTEMPT = `
  const source = arguments[0];
  const type = arguments[1];
  const waitMs = arguments[2];
  const done = arguments[arguments.length - 1];
  const script = "self.postMessage({ kind: 'b2c-ran' });";
  const directives = [];
  const onViolation = (event) => { directives.push(event.effectiveDirective); };
  document.addEventListener('securitypolicyviolation', onViolation);
  let worker = null;
  let timer = null;
  let settled = false;
  const finish = (outcome, detail) => {
    if (settled) {
      return;
    }
    settled = true;
    clearTimeout(timer);
    if (worker !== null) {
      worker.terminate();
    }
    // Violation events are queued as tasks: give them a moment.
    setTimeout(() => {
      document.removeEventListener('securitypolicyviolation', onViolation);
      done({ outcome, detail, directives: [...new Set(directives)].sort() });
    }, 250);
  };
  let url = source;
  if (source === 'blob') {
    url = URL.createObjectURL(new Blob([script], { type: 'text/javascript' }));
  } else if (source === 'data') {
    url = 'data:text/javascript,' + encodeURIComponent(script);
  }
  try {
    worker = new Worker(url, { type });
  } catch (error) {
    finish('threw', error instanceof Error ? error.name : String(error));
    return;
  }
  worker.onmessage = (event) => {
    const kind = event.data !== null && typeof event.data === 'object' ? event.data.kind : null;
    finish('answered', typeof kind === 'string' ? kind : null);
  };
  worker.onerror = () => { finish('error', null); };
  timer = setTimeout(() => { finish('silent', null); }, waitMs);
  try {
    const module = new WebAssembly.Module(new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]));
    worker.postMessage({ p: 1, kind: 'start', module });
  } catch (error) {
    finish('threw', error instanceof Error ? error.name : String(error));
  }
`;

/** Runs in the webview: the addresses of the app's worker scripts in the page's resource timing. */
const LISTED_WORKERS = `
  return [...new Set(
    performance
      .getEntriesByType('resource')
      .map((entry) => entry.name)
      .filter((name) => /^\\/workers\\/core\\.worker-[^/]*\\.js$/.test(new URL(name).pathname)),
  )];
`;

/**
 * Runs in the webview: replaces the page's `Worker` with one that records the address of every
 * worker created (and then creates it as before), and returns nothing. `RESTORE` puts it back and
 * returns what was recorded.
 */
const RECORD_WORKERS = `
  if (window.__b2cWorkerUrls === undefined) {
    const original = window.Worker;
    const urls = [];
    window.__b2cWorkerUrls = { original, urls };
    window.Worker = function (url, options) {
      urls.push(String(url));
      return new original(url, options);
    };
  }
`;
const RESTORE = `
  const recorded = window.__b2cWorkerUrls;
  if (recorded === undefined) {
    return [];
  }
  window.Worker = recorded.original;
  delete window.__b2cWorkerUrls;
  return recorded.urls;
`;

/**
 * Runs in the webview (asynchronously): the preview worker probe's request to the IPC endpoints
 * (src/editor/preview/worker/probe.ts), made from the page: `allowed` when one answered.
 */
const PAGE_REQUEST = `
  const done = arguments[arguments.length - 1];
  const urls = ['ipc://localhost/b2c-probe', 'http://ipc.localhost/b2c-probe'];
  Promise.all(urls.map((url) => fetch(url).then(() => true, () => false))).then((answers) => {
    done(answers.some(Boolean) ? 'allowed' : 'refused');
  });
`;

/** Starts a worker from `source` in the page and reports what happened. */
async function attempt(app: App, source: string, type: 'classic' | 'module'): Promise<Attempt> {
  return app.driver.executeAsyncScript<Attempt>(ATTEMPT, source, type, ANSWER_MS);
}

/** The address of the app's own worker script, as script in the page can learn it. */
async function appWorkerUrl(app: App): Promise<string> {
  const listed = await app.driver.executeScript<string[]>(LISTED_WORKERS);
  process.stdout.write(`worker scripts in the page's resource timing: ${JSON.stringify(listed)}\n`);
  if (listed.length > 0) {
    return listed[0] ?? '';
  }
  // This webview does not list worker scripts in the page's resource timing: record the address
  // the app passes to `Worker` when it replaces the editor's worker.
  await app.driver.executeScript(RECORD_WORKERS);
  await app.hook.call('stopPreviewWorker');
  const recorded = await waitFor(
    async () => {
      const urls = await app.driver.executeScript<string[]>(
        'return window.__b2cWorkerUrls === undefined ? [] : [...window.__b2cWorkerUrls.urls];',
      );
      return urls.length > 0 ? urls : null;
    },
    { timeout: WORKER_TIMEOUT_MS, message: 'the app to start a new preview worker' },
  );
  await app.driver.executeScript(RESTORE);
  return recorded[0] ?? '';
}

describe('E2E security 8: the preview worker', () => {
  it('refuses blob: and data: workers, and the preview worker runs under its own policy', async (context) => {
    const app = await launchApp(context);
    await newEmptyProject(app);
    await waitFor(async () => (await app.hook.call('previewThread')) === 'worker', {
      timeout: WORKER_TIMEOUT_MS,
      message: 'the preview worker to start',
    });

    // The positive control: the app's own worker script, started by script in the page.
    const url = await appWorkerUrl(app);
    const origin = await app.driver.executeScript<string>('return location.origin;');
    // (`URL.origin` is `null` for WebKitGTK's `tauri:` scheme, so the text is compared.)
    expect(url.slice(0, origin.length + 1)).toBe(`${origin}/`);
    expect(new URL(url).pathname).toMatch(/^\/workers\/core\.worker-[^/]+\.js$/);
    const control = await attempt(app, url, 'module');
    expect(control, 'the app’s worker script starts').toMatchObject({
      outcome: 'answered',
      detail: expect.stringMatching(/^(startFailed|started)$/) as unknown,
    });

    // Workers of the page's own making: none runs.
    const problems: string[] = [];
    for (const source of ['blob', 'data']) {
      for (const type of ['classic', 'module'] as const) {
        const result = await attempt(app, source, type);
        process.stdout.write(`${type} worker from ${source}: ${JSON.stringify(result)}\n`);
        if (result.outcome === 'answered') {
          problems.push(`a ${type} worker from a ${source}: URL ran`);
        }
      }
    }
    expect(problems).toEqual([]);

    // The editor's own worker, probed through the test hook, against the page's request.
    expect(await app.driver.executeAsyncScript<string>(PAGE_REQUEST)).toBe('allowed');
    const probe = await app.hook.call('probePreviewWorker');
    process.stdout.write(`preview worker probe: ${JSON.stringify(probe)}\n`);
    expect(probe.eval).toBe('blocked');
    if (process.platform === 'win32') {
      expect(probe.request).toBe('blocked');
      expect(probe.directives.some((name) => ['connect-src', 'default-src'].includes(name))).toBe(
        true,
      );
    } else {
      expect(probe.request).not.toBe('allowed');
    }
    expect(await app.hook.call('previewThread')).toBe('worker');
  });
});
