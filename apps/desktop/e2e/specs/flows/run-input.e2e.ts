/**
 * A program's input and where it runs (docs/plans/m3-contracts/w3-export-run.md §1, §3.2, §3.3,
 * §5). Ending its input and reading it from a file use a program that reads two words with a
 * simple *ask*, prints each (`read: …`, `read: nothing` when a read got nothing), waits a few
 * seconds and prints `done`:
 *
 * - **End input.** While it runs, the console's header has *End input*. A word typed into the
 *   console reaches the program; *End input* then ends its input, so its next read gets nothing at
 *   once (end-of-file): the button says *Input ended* and stays there unusable, the state says
 *   *Running, input ended*, and the program goes on to `done` and finishes with exit code 0.
 * - **An input file.** A file chosen with *Choose an input file…* on the project settings page
 *   (the native dialog answered by the dialog script; the page shows only its name) is the
 *   program's input: it reads the file's one word, then the file's end, and finishes, with no
 *   *End input* in the header, since its input is closed from the start; the header says
 *   *Input from “answers.txt”*. With *Run programs in a separate terminal window* ticked too, the
 *   input file wins, as the page says: the program runs in the console again, reading the file.
 *   *Type input in the console* (with the window unticked) gives the console back its input:
 *   *End input* shows again.
 *
 * The separate terminal window uses a program that prints a marker, waits three seconds and stops
 * with exit code 5. It runs once in the console first, and the app's answer decides which of the
 * two window tests applies here (./lib/terminal.ts): a run with no *Process group only* notice
 * and, on Linux, one of the app's terminals in `/usr/bin` or `/bin` means a window can be had;
 * the other test is skipped, saying why.
 *
 * - **A window.** With *Run programs in a separate terminal window* ticked, F5 runs the program in
 *   a window of its own: the header says *In a separate window* and has no *End input*. On Linux
 *   the program runs in the terminal (xterm in CI), which waits for Enter once the program has
 *   ended and keeps the run going until its window is closed (as a window manager's close button
 *   asks, ./lib/close-window.py); on Windows its console window waits for a key, which is written
 *   into that console. The console then reports the program's own exit code 5, and the marker
 *   never reached it.
 * - **No window** (Linux with process-group containment only, or no terminal): F5 gets
 *   `noExternalTerminal` and no dialog, but the console's offer, which says why and has the focus;
 *   *Run in the console* runs the program in the console (its marker, exit code 5) and from then
 *   on programs run there: the project settings page shows the separate window unticked.
 *
 * The program comes from the test hook; every click and key is real input. The console is read
 * from the hook's transcript, which drops the control sequences Windows' pseudoconsole repaints
 * lines with, so the lines are matched without their spaces.
 */
import { writeFileSync } from 'node:fs';
import path from 'node:path';

import { By, Key, type WebDriver } from 'selenium-webdriver';
import { describe, expect, it } from 'vitest';

import { type BlockNode, type ExprInput, NodeIds } from '../../support/bdm';
import {
  consoleState,
  showConsole,
  typeIntoConsole,
  waitForConsoleState,
} from '../../support/console';
import { clickTestId, pressKey, testId, testIdText, textContent } from '../../support/ui';
import { waitFor } from '../../support/wait';
import { waitForTranscript } from './lib/console';
import { type FlowApp, startFlow } from './lib/launch';
import { listOsProcesses, PROCESS_CHECK_TIMEOUT_MS, processesRunningFrom } from './lib/processes';
import { declare, newEmptyProject, repeat } from './lib/project';
import { pressKeyInConsole, terminalOf, type WindowHost, windowHost } from './lib/terminal';
import {
  BUILD_TIMEOUT_MS,
  chooseMenuItem,
  UI_TIMEOUT_MS,
  waitForTestId,
  waitForToolchain,
} from './lib/ui';
import { requestWindowClose } from './lib/window';

/** The symbol of the word the program reads. */
const WORD = 'sym_e2e_word';

/** What the word holds before each read: what the program prints when a read got nothing. */
const NOTHING = 'nothing';

/** How long the program waits after its reads, in seconds: time to see its input ended. */
const WAIT_SECONDS = 4;

/** The console's state while the program runs and its input is open (after the state's icon). */
const RUNNING = / Running$/;

/** What the separate-window program prints, how long it then waits (s), and its exit code. */
const WINDOW_MARKER = 'B2C-WHERE-AM-I';
const WINDOW_WAIT_SECONDS = 3;
const WINDOW_EXIT_CODE = 5;

/** The header once the separate-window program has ended (exit code 5 on both systems). */
const EXITED_5 = /Finished with exit code 5$/;

/** The input file's name and its one word. */
const INPUT_FILE = 'answers.txt';
const FILE_WORD = 'beta';

/** *print* of `read: ` and the word, then a new line. */
function printWord(ids: NodeIds): BlockNode {
  return {
    id: ids.next(),
    type: 'io.print',
    v: 1,
    extra: { itemCount: 2 },
    fields: { NEWLINE: true, SEP: 'none', STREAM: 'out' },
    inputs: { ITEM0: { expr: [{ str: 'read: ' }] }, ITEM1: { expr: [{ ref: WORD }] } },
  };
}

/** *print* of a text, then a new line. */
function printText(ids: NodeIds, text: string): BlockNode {
  return {
    id: ids.next(),
    type: 'io.print',
    v: 1,
    extra: { itemCount: 1 },
    fields: { NEWLINE: true, SEP: 'none', STREAM: 'out' },
    inputs: { ITEM0: { expr: [{ str: text }] } },
  };
}

/**
 * `word = "nothing"; repeat 2 times { ask (simple) word; print "read: " word; set word to
 * "nothing" }; wait; print "done"`. A simple *ask* is `std::cin >> word;`, which at the end of
 * the input leaves the word as it was.
 */
function program(ids: NodeIds): BlockNode[] {
  const nothing: ExprInput = { expr: [{ str: NOTHING }] };
  return [
    declare(ids, { sym: WORD, name: 'word', type: 'std::string', value: nothing }),
    repeat(ids, { expr: [{ num: '2' }] }, [
      {
        id: ids.next(),
        type: 'io.ask',
        v: 1,
        fields: { MODE: 'simple', VAR: { ref: WORD } },
      },
      printWord(ids),
      {
        id: ids.next(),
        type: 'var.set',
        v: 1,
        fields: { VAR: { ref: WORD } },
        inputs: { VALUE: nothing },
      },
    ]),
    {
      id: ids.next(),
      type: 'control.wait',
      v: 1,
      inputs: { SECONDS: { expr: [{ num: String(WAIT_SECONDS) }] } },
    },
    printText(ids, 'done'),
  ];
}

/** `print "B2C-WHERE-AM-I"; wait 3 seconds; stop program with exit code 5`. */
function windowProgram(ids: NodeIds): BlockNode[] {
  return [
    printText(ids, WINDOW_MARKER),
    {
      id: ids.next(),
      type: 'control.wait',
      v: 1,
      inputs: { SECONDS: { expr: [{ num: String(WINDOW_WAIT_SECONDS) }] } },
    },
    {
      id: ids.next(),
      type: 'program.exit',
      v: 1,
      inputs: { CODE: { expr: [{ num: String(WINDOW_EXIT_CODE) }] } },
    },
  ];
}

/** Waits for the compiler, and makes a new project with the program. */
async function withProgram(app: FlowApp): Promise<void> {
  await waitForToolchain(app);
  const mainId = await newEmptyProject(app);
  await app.hook.insertBlocks(mainId, 'BODY', program(new NodeIds('input')));
}

/**
 * The words the program said it read (`read: …`), in order. The console echoes what is typed,
 * and on Windows *End input* too (`^Z`), so the program's lines are picked out of the transcript;
 * a space may go missing where Windows' pseudoconsole repaints a line.
 */
function wordsRead(transcript: string): string[] {
  return Array.from(transcript.matchAll(/read:\s*([A-Za-z]+)/g), (match) => match[1] ?? '');
}

/** The header's *End input* button, or `null` when the header has none. */
async function endInputButton(driver: WebDriver) {
  const found = await driver.findElements(By.css('[data-testid="console-end-input"]'));
  return found[0] ?? null;
}

/** Waits until *End input* says `label`, usable (`aria-disabled` false) or not. */
async function waitForEndInput(driver: WebDriver, label: string, usable: boolean): Promise<void> {
  await waitFor(
    async () => {
      const button = await endInputButton(driver);
      if (button === null) {
        return null;
      }
      const text = (await textContent(driver, button)).trim();
      const disabled = (await button.getAttribute('aria-disabled')) === 'true';
      return text === label && disabled !== usable ? true : null;
    },
    {
      timeout: UI_TIMEOUT_MS,
      message: `End input saying “${label}”, ${usable ? 'usable' : 'not usable'}`,
    },
  );
}

/** The header's notices (*In a separate window*, …). */
async function notices(driver: WebDriver): Promise<string[]> {
  const found = await driver.findElements(By.css('[data-testid="console-notice"] summary'));
  return Promise.all(found.map(async (notice) => (await textContent(driver, notice)).trim()));
}

/** Waits until the header has the notice `text`. */
async function waitForNotice(driver: WebDriver, text: string): Promise<void> {
  await waitFor(async () => ((await notices(driver)).includes(text) ? true : null), {
    timeout: UI_TIMEOUT_MS,
    message: async () =>
      `the notice “${text}” (the header has ${JSON.stringify(await notices(driver))})`,
  });
}

/** Opens the project settings page (≡ → *Project settings…*). */
async function openProjectSettings(driver: WebDriver): Promise<void> {
  await chooseMenuItem(driver, 'Project settings…');
  await waitForTestId(driver, 'project-settings', true);
}

/** Leaves the project settings page with *Cancel* (the machine's options apply at once). */
async function closeProjectSettings(driver: WebDriver): Promise<void> {
  await clickTestId(driver, 'project-settings-cancel');
  await waitForTestId(driver, 'project-settings', false);
}

/** Waits until the page's input line says `text`. */
async function waitForInputLine(driver: WebDriver, text: string): Promise<void> {
  await waitFor(
    async () =>
      (await testIdText(driver, 'project-settings-input-file')).trim() === text ? true : null,
    {
      timeout: UI_TIMEOUT_MS,
      message: async () =>
        `the input line “${text}” (it says “${await testIdText(driver, 'project-settings-input-file')}”)`,
    },
  );
}

/** Ticks or unticks *Run programs in a separate terminal window* on the project settings page. */
async function setSeparateWindow(driver: WebDriver, on: boolean): Promise<void> {
  const box = await testId(driver, 'project-settings-external', UI_TIMEOUT_MS);
  if ((await box.isSelected()) !== on) {
    await clickTestId(driver, 'project-settings-external');
  }
  await waitFor(
    async () => (await (await testId(driver, 'project-settings-external')).isSelected()) === on,
    { timeout: UI_TIMEOUT_MS, message: `the separate window ${on ? 'ticked' : 'unticked'}` },
  );
}

/** Waits until the run started by F5 has read its input file and finished (run number `run`). */
async function waitForFileRun(app: FlowApp, run: number): Promise<void> {
  await waitForTranscript(
    app,
    (text) =>
      text.replace(/\s+/g, '').split(`read:${FILE_WORD}read:${NOTHING}done`).length - 1 >= run,
    BUILD_TIMEOUT_MS,
    `run ${String(run)}: the file's word, then nothing, then done`,
  );
  await waitForConsoleState(app.driver, /Finished \(exit code 0\)$/, UI_TIMEOUT_MS);
}

/** How often the separate-window program's marker is in the console's transcript. */
function markers(transcript: string): number {
  return transcript.split(WINDOW_MARKER).length - 1;
}

/**
 * Makes a project with the separate-window program and runs it once in the console, where it
 * prints its marker and ends with exit code 5; then asks the app, by that run's notices, whether
 * a terminal window can be had here (no _Process group only_; on Linux one of its terminals).
 */
async function withWindowProgram(app: FlowApp): Promise<WindowHost> {
  await waitForToolchain(app);
  const mainId = await newEmptyProject(app);
  await app.hook.insertBlocks(mainId, 'BODY', windowProgram(new NodeIds('window')));
  await pressKey(app.driver, Key.F5);
  await waitForConsoleState(app.driver, EXITED_5, BUILD_TIMEOUT_MS);
  expect(markers(await app.hook.consoleText())).toBe(1);
  const processGroupOnly = (await notices(app.driver)).includes('Process group only');
  return windowHost(process.platform, processGroupOnly);
}

/** Ticks *Run programs in a separate terminal window* on the project settings page. */
async function chooseSeparateWindow(driver: WebDriver): Promise<void> {
  await openProjectSettings(driver);
  await setSeparateWindow(driver, true);
  await closeProjectSettings(driver);
}

/** What F5 led to: a running program, or the console's offer to run in the console. */
async function waitForRunOrOffer(driver: WebDriver): Promise<'running' | 'offer'> {
  return waitFor(
    async () => {
      if ((await driver.findElements(By.css('[data-testid="console-offer"]'))).length > 0) {
        return 'offer';
      }
      return (await consoleState(driver)).endsWith(' Running') ? 'running' : null;
    },
    {
      timeout: BUILD_TIMEOUT_MS,
      message: async () =>
        `a running program or the console's offer (the console shows “${await consoleState(driver)}”)`,
    },
  );
}

/** Skips the rest of a test, saying why on standard error too. */
function skipBecause(context: { skip: (note?: string) => never }, note: string): never {
  process.stderr.write(`run-input: skipped: ${note}\n`);
  return context.skip(note);
}

describe('Program input', () => {
  it('ends the program’s input with End input', async (context) => {
    const app = await startFlow(context).launch();
    await withProgram(app);
    const { driver } = app;

    // (1) Running, End input usable; a typed word reaches the program.
    await pressKey(driver, Key.F5);
    await waitForConsoleState(driver, RUNNING, BUILD_TIMEOUT_MS);
    await waitForEndInput(driver, 'End input', true);
    await showConsole(driver);
    await typeIntoConsole(driver, `alpha${Key.ENTER}`);
    await waitForTranscript(
      app,
      (text) => wordsRead(text).includes('alpha'),
      UI_TIMEOUT_MS,
      'read: alpha',
    );
    expect(await consoleState(driver)).toMatch(RUNNING);

    // (2) End input: the next read gets nothing at once, and the program goes on.
    await clickTestId(driver, 'console-end-input');
    await waitForEndInput(driver, 'Input ended', false);
    await waitForConsoleState(driver, / Running, input ended$/, UI_TIMEOUT_MS);
    await waitForTranscript(
      app,
      (text) => wordsRead(text).length === 2,
      UI_TIMEOUT_MS,
      `read: ${NOTHING} after End input`,
    );
    const ended = await app.hook.consoleText();
    expect(wordsRead(ended)).toEqual(['alpha', NOTHING]);
    expect(ended).not.toContain('done');

    // (3) It finishes by itself.
    await waitForConsoleState(
      driver,
      /Finished \(exit code 0\)$/,
      WAIT_SECONDS * 1000 + UI_TIMEOUT_MS,
    );
    const finished = await app.hook.consoleText();
    expect(wordsRead(finished)).toEqual(['alpha', NOTHING]);
    expect(finished.slice(finished.lastIndexOf('read:'))).toContain('done');
    expect(await endInputButton(driver)).toBeNull();
  }, 180_000);

  it('reads the input file chosen on the project settings page, also with the separate window ticked', async (context) => {
    const flow = startFlow(context);
    const file = path.join(flow.folders.projects, INPUT_FILE);
    writeFileSync(file, `${FILE_WORD}\n`);
    const app = await flow.launch({ dialogs: { inputFile: [file] } });
    await withProgram(app);
    const { driver } = app;

    // (1) The file chosen on the project settings page: only its name is shown.
    await openProjectSettings(driver);
    await waitForInputLine(driver, 'Input: typed in the console');
    await clickTestId(driver, 'project-settings-choose-input');
    await waitForInputLine(driver, `Input: read from the file “${INPUT_FILE}”`);
    await closeProjectSettings(driver);

    // (2) The program reads the file, then its end, and finishes; no End input while it runs,
    // and the header names the file.
    await pressKey(driver, Key.F5);
    await waitForConsoleState(driver, RUNNING, BUILD_TIMEOUT_MS);
    expect(await endInputButton(driver)).toBeNull();
    await waitForFileRun(app, 1);
    await waitForNotice(driver, `Input from “${INPUT_FILE}”`);

    // (3) With the separate window ticked too, the input file wins, as the page says: the
    // program runs in the console again.
    await openProjectSettings(driver);
    const machine = await testId(driver, 'project-settings-machine', UI_TIMEOUT_MS);
    expect((await textContent(driver, machine)).replace(/\s+/g, ' ')).toContain(
      'A program that reads an input file still runs in the console.',
    );
    await setSeparateWindow(driver, true);
    await closeProjectSettings(driver);
    await pressKey(driver, Key.F5);
    await waitForFileRun(app, 2);
    expect(await notices(driver)).not.toContain('In a separate window');

    // (4) Back to typing in the console (the window unticked): End input shows again.
    await openProjectSettings(driver);
    await setSeparateWindow(driver, false);
    await clickTestId(driver, 'project-settings-clear-input');
    await waitForInputLine(driver, 'Input: typed in the console');
    await closeProjectSettings(driver);
    await pressKey(driver, Key.F5);
    await waitForConsoleState(driver, RUNNING, BUILD_TIMEOUT_MS);
    await waitForEndInput(driver, 'End input', true);
    await clickTestId(driver, 'console-stop');
    await waitForConsoleState(driver, /Stopped$/, UI_TIMEOUT_MS);
  }, 240_000);
  it('runs the program in a separate terminal window, and the console reports how it ended', async (context) => {
    const flow = startFlow(context);
    const cache = path.join(flow.folders.profile, 'cache');
    const app = await flow.launch();
    const host = await withWindowProgram(app);
    if (!host.canHost) {
      skipBecause(
        context,
        `this machine cannot host a program's terminal window: ${host.reason}; the console's offer is checked instead`,
      );
    }
    const { driver } = app;

    // (1) With the separate window chosen, F5 runs the program in a window of its own: the
    // header says so and has no End input.
    await chooseSeparateWindow(driver);
    await pressKey(driver, Key.F5);
    expect(await waitForRunOrOffer(driver), `a terminal window (${host.reason})`).toBe('running');
    await waitForNotice(driver, 'In a separate window');
    expect(await endInputButton(driver)).toBeNull();
    const programs = await waitFor(
      async () => {
        const found = await processesRunningFrom(cache);
        return found.length > 0 ? found : null;
      },
      { timeout: PROCESS_CHECK_TIMEOUT_MS, message: `the program running from ${cache}` },
    );
    const program = programs[0];
    if (program === undefined) {
      throw new Error('no program process');
    }

    if (process.platform === 'win32') {
      // (2) Windows: the program has a console window of its own, which waits for a key once
      // the program has ended; the key is pressed in that window.
      expect(await pressKeyInConsole(program.pid)).toBeGreaterThan(0);
    } else {
      // (2) Linux: the program runs in the terminal, which waits for Enter once the program has
      // ended (and has written its exit status); the run lasts until the window closes, which
      // is asked as a window manager's close button asks.
      const terminal = terminalOf(await listOsProcesses(), program.pid);
      if (terminal === null) {
        throw new Error(`the program ${String(program.pid)} runs in no terminal process`);
      }
      await waitFor(async () => ((await processesRunningFrom(cache)).length === 0 ? true : null), {
        timeout: WINDOW_WAIT_SECONDS * 1000 + PROCESS_CHECK_TIMEOUT_MS,
        message: 'the program to end in its window',
      });
      expect(await consoleState(driver)).toMatch(RUNNING);
      await requestWindowClose(terminal.pid);
    }

    // (3) The console reports the program's own exit code, not the terminal's; its output was in
    // its window, never in the console.
    await waitForConsoleState(driver, EXITED_5, PROCESS_CHECK_TIMEOUT_MS);
    expect(await notices(driver)).toContain('In a separate window');
    expect(markers(await app.hook.consoleText())).toBe(1);
  }, 300_000);

  it('offers to run in the console where no terminal window can be had; taking it runs the program there', async (context) => {
    const flow = startFlow(context);
    const app = await flow.launch();
    const host = await withWindowProgram(app);
    if (host.canHost) {
      skipBecause(
        context,
        `this machine can host a program's terminal window (${host.reason}), so run_start gives no noExternalTerminal; the window run is checked instead`,
      );
    }
    const { driver } = app;

    // (1) With the separate window chosen, F5 gets noExternalTerminal: no dialog, but the
    // console's offer, which says why and has the focus; nothing runs.
    await chooseSeparateWindow(driver);
    await pressKey(driver, Key.F5);
    expect(await waitForRunOrOffer(driver), host.reason).toBe('offer');
    expect((await driver.findElements(By.css('[data-testid="app-dialog"]'))).length).toBe(0);
    const offer = (await testIdText(driver, 'console-offer')).replace(/\s+/g, ' ');
    expect(offer).toContain('could not run in a separate window');
    expect(offer).toContain('Stop could not end it');
    const focused = await driver.switchTo().activeElement();
    expect(await focused.getAttribute('data-testid')).toBe('console-run-in-console');
    expect(await consoleState(driver)).toMatch(EXITED_5);
    expect(markers(await app.hook.consoleText())).toBe(1);

    // (2) Taking it runs the program in the console: its marker is there and it ends with exit
    // code 5, without the separate window's notice.
    await clickTestId(driver, 'console-run-in-console');
    await waitForTestId(driver, 'console-offer', false);
    await waitForTranscript(
      app,
      (text) => markers(text) === 2,
      BUILD_TIMEOUT_MS,
      'the marker of the run in the console',
    );
    await waitForConsoleState(driver, EXITED_5, WINDOW_WAIT_SECONDS * 1000 + UI_TIMEOUT_MS);
    expect(await notices(driver)).not.toContain('In a separate window');

    // (3) Programs now run in the console: the setting says so.
    await openProjectSettings(driver);
    expect(await (await testId(driver, 'project-settings-external')).isSelected()).toBe(false);
    await closeProjectSettings(driver);
  }, 300_000);
});
