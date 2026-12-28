/**
 * ► Run and ⟲ Run again (docs/spec/04-user-interface.md §4.5, 02 §2.4.2, 07 §7.6.1):
 *
 * 1. A program that is still running is stopped first, and its *Stopped* shows before anything
 *    else happens.
 * 2. Unless the last successful build built exactly the project as it is now (same content hash,
 *    configuration and compiler), the project is built, and Run waits for that build. A build
 *    replaced by a newer one is followed to the newer one.
 * 3. `run_start` with the build and the console's size. If the backend says the build no longer
 *    matches (`staleBuild`), the project is built again once and the run tried again. A run that
 *    could not start (refused, or answered without a valid run ID) leaves the console's header as
 *    it was before Run. When it could not open a terminal window of its own
 *    (`noExternalTerminal`), the console offers to run it in the app instead
 *    ({@link RunController.runInConsole}).
 *
 * ■ Stop ends whichever step is under way: it cancels the build, or stops the program.
 */
import type {
  BuildId,
  Containment,
  Handle,
  IpcClient,
  Platform,
  RunEvent,
  RunId,
  RunStartResponse,
} from '@blocks2cpp/ipc-types';

import type { DialogService } from '../../app/dialogs';
import type { BottomTab, RunState, useAppStore } from '../../app/store';
import type { TerminalSize } from '../../panels';
import type { BuildController, BuildFinish } from './buildController';
import type { Clock } from './clock';
import type { ConsoleBridge } from './consoleBridge';
import { failureCode, type FailureCode, failureMessage } from './messages';
import { RunSession } from './runSession';

/** How long Run waits for a stopped program's exit before it starts the new one anyway. */
export const STOP_WAIT_MS = 5000;

/** How often Run follows a build that a newer build replaced. */
const MAX_BUILD_ATTEMPTS = 3;

/** The terminal sizes `run_start` accepts (02 §2.5.6). */
const COLS = { min: 2, max: 1000 } as const;
const ROWS = { min: 1, max: 1000 } as const;

/** What the terminal sends for Ctrl+D. */
const CTRL_D = '\u0004';

/** A run ID as the backend makes them (02 §2.5.4). */
const RUN_ID = /^rn_[0-9a-f]{32}$/;

/**
 * What the console gets at the start of every run (04 §4.5): the terminal's modes are reset, so
 * nothing the last program left behind carries over, even after *Clear* (the alternate screen,
 * a hidden cursor, colours, a scroll region, origin mode), and the cursor stays where it is, so
 * the new run writes below the earlier output instead of over it.
 *
 * 1. `ESC 7` (DECSC) saves the cursor where it is.
 * 2. `ESC [ ? 1049 l` leaves the alternate screen. It also restores a saved cursor, even on the
 *    normal screen: without step 1 that is the one the last run's step 3 put at the screen's top
 *    row, so the new run would overwrite the old one. After a program that left the alternate
 *    screen on (`ESC [ ? 1049 h`), the cursor goes back to where that program entered it.
 * 3. `ESC [ ! p` (DECSTR, a soft reset) resets the modes, colours and character sets.
 */
export const RUN_MODE_RESET = '\u001b7\u001b[?1049l\u001b[!p';

/**
 * What the console shows between two runs when the last one wrote output: the mode reset, then a
 * dim separator line.
 */
export const RUN_SEPARATOR = `${RUN_MODE_RESET}\r\n\u001b[2m── New run ──\u001b[22m\r\n`;

/**
 * What the console gets before a run when earlier output is in it: {@link RUN_SEPARATOR}, and on
 * Windows one more line break for each of the terminal's `rows` but one.
 *
 * Windows' pseudoconsole (ConPTY, created without cursor inheritance) starts each program by
 * clearing the screen and painting from its top-left corner. xterm.js erases the visible rows
 * without keeping them, so the line breaks first scroll everything shown, the separator
 * included, into the scrollback: the new program then paints on empty rows (04 §4.5). On Linux
 * the program writes where the cursor is, and nothing is added.
 */
export function runSeparator(platform: Platform | null | undefined, rows: number): string {
  if (platform !== 'windows') {
    return RUN_SEPARATOR;
  }
  return RUN_SEPARATOR + '\r\n'.repeat(Math.max(0, Math.floor(rows) - 1));
}

/** The backend errors after which Run builds again and tries once more. */
const REBUILD_CODES: ReadonlySet<FailureCode> = new Set<FailureCode>([
  'staleBuild',
  'unknownBuild',
  'buildNotSuccessful',
]);

/** What the run controller needs. */
export interface RunControllerDeps {
  readonly ipc: IpcClient;
  readonly store: typeof useAppStore;
  readonly bridge: ConsoleBridge;
  readonly clock: Clock;
  readonly builds: BuildController;
  readonly dialogs: DialogService;
  /** Shows the first error (the `problems.focusFirstError` command). */
  readonly showFirstError: () => void;
  /**
   * After a build that found no usable compiler: shows the toolchain setup page when the
   * compiler search has ended without one (04 §4.6). Returns whether it did.
   */
  readonly showToolchainSetup: () => boolean;
}

/** `size` within the bounds `run_start` accepts. */
export function clampSize(size: TerminalSize): TerminalSize {
  const clamp = (value: number, range: { min: number; max: number }) =>
    Number.isFinite(value)
      ? Math.min(Math.max(Math.floor(value), range.min), range.max)
      : range.min;
  return { cols: clamp(size.cols, COLS), rows: clamp(size.rows, ROWS) };
}

/** See the module documentation. */
export class RunController {
  readonly #deps: RunControllerDeps;
  #session: RunSession | null = null;
  #sessionHandle: Handle | null = null;
  /** Bumped by every Run, Stop and project change: a step whose number is old stops quietly. */
  #generation = 0;

  constructor(deps: RunControllerDeps) {
    this.#deps = deps;
  }

  /** The current (or last) run. */
  get session(): RunSession | null {
    return this.#session;
  }

  /** Runs the program, building first when needed (see the module documentation). */
  async run(): Promise<void> {
    const generation = ++this.#generation;
    const handle = this.#deps.store.getState().project?.handle;
    if (handle === undefined) {
      return;
    }
    if (this.#deps.store.getState().run.consoleOffer) {
      this.#deps.store.getState().actions.setRun({ consoleOffer: false });
    }
    const previous = this.#session;
    if (previous !== null && !previous.hasEnded) {
      await this.#stopAndWait(previous);
      if (generation !== this.#generation) {
        return;
      }
    }
    const buildId = await this.#ensureBuilt(generation);
    if (buildId === null || generation !== this.#generation) {
      return;
    }
    await this.#start(buildId, handle, generation, true);
  }

  /**
   * The console's offer taken (_Run in the console_, after `noExternalTerminal`): where programs
   * run is set to the console (`settings.json` `run.externalTerminal`, the Settings page's _In the
   * console_), since `run_start` takes that place from the setting alone, and the program is run
   * again, in the console. When the setting cannot be changed nothing runs, and the offer stays.
   */
  async runInConsole(): Promise<void> {
    const { store, ipc } = this.#deps;
    const handle = store.getState().project?.handle;
    if (handle === undefined || !store.getState().run.consoleOffer) {
      return;
    }
    store.getState().actions.setRun({ consoleOffer: false });
    try {
      const { settings } = await ipc.settingsUpdate({ run: { externalTerminal: false } });
      store.getState().actions.setSettings({ value: settings });
    } catch (error: unknown) {
      console.warn('settings_update failed', failureCode(error));
      if (store.getState().project?.handle === handle) {
        store.getState().actions.setRun({ consoleOffer: true });
      }
      await this.#deps.dialogs.alert({
        title: 'The program could not start',
        message:
          'Where programs run could not be changed, so the program was not run. The details are in the log file.',
      });
      return;
    }
    if (store.getState().project?.handle === handle) {
      await this.run();
    }
  }

  /** ■ Stop: cancels the running build and stops the running program. */
  stop(): void {
    this.#generation += 1;
    this.#deps.builds.cancel();
    this.#session?.stop();
  }

  /**
   * What the person typed into the console goes to the running program. With pipes, where no
   * terminal turns Ctrl+D into the end of the input, Ctrl+D alone ends it ({@link endInput}).
   */
  input(data: string): void {
    if (data === CTRL_D && this.#deps.bridge.mode() === 'pipes') {
      this.endInput();
      return;
    }
    // A program whose input has ended (or that reads a file, or runs in its own window) takes no
    // typing; before it has started, typing waits for it.
    const run = this.#deps.store.getState().run;
    if (run.status === 'running' && !run.inputOpen) {
      return;
    }
    this.#session?.typed(data);
  }

  /**
   * *End input*: once what was typed before has gone, the running program's input ends, so its
   * next read gives end-of-file (`run_close_input`). Typing then goes nowhere.
   */
  endInput(): void {
    const session = this.#session;
    const { store } = this.#deps;
    if (session === null || session.hasEnded || !store.getState().run.inputOpen) {
      return;
    }
    session.endInput();
    store.getState().actions.setRun({ inputOpen: false });
  }

  /** The console's new size goes to the running program. */
  resize(size: TerminalSize): void {
    this.#session?.resized(clampSize(size));
  }

  /**
   * The open project changed: the run (which the backend stops when the project closes) is no
   * longer followed, and the console starts afresh for the new project: the old program's output
   * that is still queued is dropped and the terminal is reset.
   */
  reset(): void {
    this.#generation += 1;
    this.#session?.detach();
    this.#session = null;
    this.#sessionHandle = null;
    this.#deps.bridge.reset();
    this.#deps.bridge.setMode('pty');
  }

  /** Stops following everything (the feature is uninstalled). */
  dispose(): void {
    this.#generation += 1;
    this.#session?.detach();
    this.#session = null;
  }

  #showTab(tab: BottomTab): void {
    this.#deps.store
      .getState()
      .actions.setUi({ screen: 'editor', bottomTab: tab, bottomCollapsed: false });
  }

  async #stopAndWait(session: RunSession): Promise<void> {
    session.stop();
    let timer: unknown = null;
    const timeout = new Promise<void>((resolve) => {
      timer = this.#deps.clock.setTimeout(resolve, STOP_WAIT_MS);
    });
    await Promise.race([session.ended, timeout]);
    this.#deps.clock.clearTimeout(timer);
    if (!session.hasEnded) {
      console.warn('The running program did not report its end in time; starting the new run');
      session.detach();
    }
  }

  /** The ID of a successful build of the project as it is now, building it when needed. */
  async #ensureBuilt(generation: number): Promise<BuildId | null> {
    const { builds } = this.#deps;
    for (let attempt = 0; attempt < MAX_BUILD_ATTEMPTS; attempt++) {
      const prepared = builds.prepare();
      if (prepared === null) {
        return null;
      }
      const ready = builds.successFor(prepared.key);
      if (ready !== null) {
        return ready;
      }
      this.#showTab('buildOutput');
      const active = builds.start(prepared);
      if (active === null) {
        return null;
      }
      const finish = await active.finished;
      if (generation !== this.#generation) {
        return null;
      }
      const result = await this.#buildResult(finish);
      if (result !== 'retry') {
        return result;
      }
    }
    return null;
  }

  /** What a finished build means for Run: its ID, `retry` (it was replaced), or `null`. */
  async #buildResult(finish: BuildFinish): Promise<BuildId | 'retry' | null> {
    if (finish.kind === 'notStarted') {
      await this.#report(finish.code, 'build');
      return null;
    }
    switch (finish.outcome) {
      case 'built':
      case 'upToDate':
        return finish.buildId;
      case 'cancelled':
        return finish.superseded ? 'retry' : null;
      case 'toolchainProblem':
        // Once the compiler search has found no usable g++, the setup page helps more.
        if (!this.#deps.showToolchainSetup()) {
          this.#buildFailed();
        }
        return null;
      default:
        this.#buildFailed();
        return null;
    }
  }

  /** After a failed build: the first error when there is one, else the Build output. */
  #buildFailed(): void {
    const state = this.#deps.store.getState();
    const hasError =
      state.build.diagnostics.some((diagnostic) => diagnostic.severity === 'error') ||
      (state.analysis.preview?.diagnostics ?? []).some(
        (diagnostic) => diagnostic.severity === 'error',
      );
    if (hasError) {
      this.#deps.showFirstError();
    } else {
      this.#showTab('buildOutput');
    }
  }

  /** Says why a build (in the run flow) or the program could not start. */
  async #report(code: FailureCode, action: 'build' | 'run'): Promise<void> {
    if (code === 'projectErrors') {
      this.#deps.showFirstError();
      return;
    }
    if (code === 'unknownHandle') {
      // The project was closed meanwhile: nothing to say.
      return;
    }
    if (code === 'noExternalTerminal' && action === 'run') {
      // No terminal window here: the console says why and offers to run in the app instead
      // (w3-export-run.md §3.3).
      this.#deps.store.getState().actions.setRun({ consoleOffer: true });
      this.#showTab('console');
      return;
    }
    await this.#deps.dialogs.alert(failureMessage(code, action));
  }

  /** Whether `session` may still change the store: the newest run of the open project. */
  #isCurrent(session: RunSession, handle: Handle): boolean {
    return (
      this.#session === session &&
      this.#sessionHandle === handle &&
      this.#deps.store.getState().project?.handle === handle
    );
  }

  async #start(
    buildId: BuildId,
    handle: Handle,
    generation: number,
    mayRebuild: boolean,
  ): Promise<void> {
    const { bridge, store, ipc } = this.#deps;
    const session: RunSession = new RunSession({
      ipc,
      bridge,
      clock: this.#deps.clock,
      prelude: bridge.used
        ? runSeparator(store.getState().appInfo?.platform, bridge.console().size().rows)
        : RUN_MODE_RESET,
      hooks: {
        onStarted: (started) => {
          if (this.#isCurrent(session, handle)) {
            this.#started(started);
            if (started.inputFile) {
              void this.#nameInputFile(session, handle);
            }
          }
        },
        onExit: (exit) => {
          if (this.#isCurrent(session, handle)) {
            this.#exited(exit);
          }
        },
      },
    });
    this.#session?.detach();
    this.#session = session;
    this.#sessionHandle = handle;

    const before = store.getState().run;
    store.getState().actions.setRun({ status: 'starting', runId: null });
    this.#showTab('console');

    let response: RunStartResponse;
    try {
      response = await ipc.runStart(
        { buildId, runOptions: clampSize(bridge.console().size()) },
        session.onOutput,
        session.onEvent,
      );
    } catch (error: unknown) {
      this.#abandon(session, handle, before);
      const code = failureCode(error);
      console.warn('run_start failed', code);
      if (generation !== this.#generation) {
        return;
      }
      if (mayRebuild && REBUILD_CODES.has(code)) {
        this.#deps.builds.forgetSuccess();
        const rebuilt = await this.#ensureBuilt(generation);
        if (rebuilt !== null && generation === this.#generation) {
          await this.#start(rebuilt, handle, generation, false);
        }
        return;
      }
      await this.#report(code, 'run');
      return;
    }

    const runId: unknown = response.runId;
    if (typeof runId !== 'string' || !RUN_ID.test(runId)) {
      // Without its ID the program can be neither followed nor stopped: the run did not start,
      // as far as the console is concerned, and Run is ready again.
      console.error('run_start answered without a valid run ID');
      this.#abandon(session, handle, before);
      if (generation === this.#generation) {
        await this.#report('transport', 'run');
      }
      return;
    }
    session.started(runId as RunId);
    if (this.#isCurrent(session, handle)) {
      store.getState().actions.setRun({ runId: runId as RunId });
    }
  }

  /**
   * Gives up on `session`, a run that did not start: it stops following its channels and, while it
   * is still the newest run of the open project, the console's header goes back to what it showed
   * before Run (`before`), so it is never left at *starting*.
   */
  #abandon(session: RunSession, handle: Handle, before: RunState): void {
    session.detach();
    if (this.#session !== session) {
      return;
    }
    this.#session = null;
    this.#sessionHandle = null;
    const { store } = this.#deps;
    if (store.getState().project?.handle === handle) {
      store.getState().actions.setRun({
        status: before.exit === null ? 'idle' : 'exited',
        runId: before.runId,
      });
    }
  }

  #started(started: {
    containment: Containment;
    ideHelpers: boolean;
    inputFile: boolean;
    externalTerminal: boolean;
    at: number;
  }): void {
    this.#deps.store.getState().actions.setRun({
      status: 'running',
      startedAt: started.at,
      exit: null,
      containment: started.containment,
      ideHelpers: started.ideHelpers,
      inputFile: started.inputFile,
      inputFileName: null,
      externalTerminal: started.externalTerminal,
      // A program that reads a file or its own window takes no typing here.
      inputOpen: !started.inputFile && !started.externalTerminal,
    });
    this.#showTab('console');
    // Typing goes to the program: move the focus into the terminal once it is shown, unless a
    // dialog has it.
    this.#deps.clock.setTimeout(() => {
      if (document.querySelector('[role="dialog"], [role="alertdialog"]') === null) {
        this.#deps.bridge.console().focus();
      }
    }, 0);
  }

  /**
   * The name of the file `session`'s program reads, for the header's _Input from “name”_
   * (w3-export-run.md §3.2): `run_input_file` `get`, which gives the name only. Should it fail,
   * the header keeps saying _Input from a file_.
   */
  async #nameInputFile(session: RunSession, handle: Handle): Promise<void> {
    let fileName: string | null;
    try {
      ({ fileName } = await this.#deps.ipc.runInputFile({ handle, action: 'get' }));
    } catch (error: unknown) {
      console.warn('run_input_file failed', failureCode(error));
      return;
    }
    if (this.#isCurrent(session, handle) && typeof fileName === 'string') {
      this.#deps.store.getState().actions.setRun({ inputFileName: fileName });
    }
  }

  #exited(exit: Extract<RunEvent, { kind: 'exit' }>): void {
    this.#deps.store.getState().actions.setRun({ status: 'exited', exit, inputOpen: false });
  }
}
