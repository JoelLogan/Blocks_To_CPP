/**
 * The console header's texts (docs/spec/04-user-interface.md §4.5, 07 §7.6.4): the run state, the
 * exit text with a non-zero exit highlighted, the elapsed time and the notices.
 */
import { visibleInvisibles } from '../shared/invisibles';
import type { ExitStatus, RunExit } from '../types';

/** Where the program is. */
export type ConsoleState = 'idle' | 'running' | 'exited';

/**
 * Notices next to the state: IDE helpers linked in, no cgroup on Linux (08 §8.14), input from a
 * file, and a program in a terminal window of its own.
 */
export type ConsoleNotice = 'ideHelpers' | 'processGroupOnly' | 'inputFile' | 'externalTerminal';

/** What the header shows. */
export interface ConsoleHeader {
  state: ConsoleState;
  /** How the last run ended; only used in the `exited` state. */
  exit: RunExit | null;
  /** How long the current or last run took. */
  elapsedMs: number;
  notices: readonly ConsoleNotice[];
  /**
   * While a program runs: whether its input is still open, so *End input* can end it. Absent
   * means closed.
   */
  inputOpen?: boolean;
  /**
   * The name (never the path) of the file the program reads as its input, for the *inputFile*
   * notice; absent or `null` while it is not known.
   */
  inputFileName?: string | null;
  /**
   * Whether the console offers to run the program in the app instead, after a Run that could not
   * open a terminal window of its own (`noExternalTerminal`).
   */
  consoleOffer?: boolean;
}

/** How an exit is highlighted; the icon and the text always say the same as the colour. */
export type ExitTone = 'neutral' | 'ok' | 'warning' | 'error';

/** The state line of the header. */
export interface HeaderStatus {
  readonly text: string;
  readonly tone: ExitTone;
  /** A symbol before the text, hidden from screen readers (the text says it all). */
  readonly icon: string;
}

/** The most characters of the backend's exit message shown. */
export const MAX_EXIT_MESSAGE_CHARS = 300;

/**
 * What the console says when a program could not run in a terminal window of its own
 * (`noExternalTerminal`, docs/plans/m3-contracts/w3-export-run.md §3.3 and §13 item 13): why, and
 * what its offer to run the program here does.
 */
export const CONSOLE_OFFER_TEXT =
  'The program could not run in a separate window: no terminal program was found, or this system cannot keep a program in one under the app’s control (Stop could not end it). Run in the console runs it here instead, and from then on programs run in the console (Settings, Where programs run).';

/** The button that takes the console's offer. */
export const CONSOLE_OFFER_BUTTON = 'Run in the console';

/** The most characters of the input file's name shown in its notice. */
export const MAX_NOTICE_NAME_CHARS = 60;

/** The text of each notice. */
export const NOTICE_TEXT: Readonly<Record<ConsoleNotice, string>> = {
  ideHelpers: 'Running with IDE helpers',
  processGroupOnly: 'Process group only',
  inputFile: 'Input from a file',
  externalTerminal: 'In a separate window',
};

/** A longer explanation of each notice, for its tooltip. */
export const NOTICE_DETAIL: Readonly<Record<ConsoleNotice, string>> = {
  ideHelpers:
    'A small helper is linked into IDE runs (it sets up the console); the C++ you see is unchanged.',
  processGroupOnly:
    'This Linux system cannot put the program in a cgroup, so it is contained by its process group only.',
  inputFile:
    'The program reads its input from the file chosen in Project settings, so typing here does not reach it.',
  externalTerminal:
    'The program runs in a terminal window of its own (Settings); its output is there, and this console shows how it ended.',
};

/**
 * The text of a notice in `header`: the input file's notice names the file, _Input from
 * “answers.txt”_ (docs/plans/m3-contracts/w3-export-run.md §3.2), shortened and with invisible
 * characters shown; until its name is known it says _Input from a file_.
 */
export function noticeText(header: ConsoleHeader, notice: ConsoleNotice): string {
  const name = header.inputFileName;
  if (notice !== 'inputFile' || name === undefined || name === null || name === '') {
    return NOTICE_TEXT[notice];
  }
  const short =
    name.length > MAX_NOTICE_NAME_CHARS ? `${name.slice(0, MAX_NOTICE_NAME_CHARS)}…` : name;
  return `Input from “${visibleInvisibles(short)}”`;
}

/** Whether the running program reads what is typed in the console (not a file, not a window). */
export function takesTyping(header: ConsoleHeader): boolean {
  return !header.notices.includes('inputFile') && !header.notices.includes('externalTerminal');
}

/** The state line for a header. */
export function headerStatus(header: ConsoleHeader): HeaderStatus {
  switch (header.state) {
    case 'idle':
      return { text: 'Not running', tone: 'neutral', icon: '' };
    case 'running':
      // Said here, in the status line that is announced, once End input has ended it.
      return {
        text:
          header.inputOpen === false && takesTyping(header) ? 'Running, input ended' : 'Running',
        tone: 'neutral',
        icon: '▶',
      };
    case 'exited':
      return header.exit === null
        ? { text: 'Finished', tone: 'neutral', icon: '' }
        : exitStatus(header.exit);
  }
}

function exitStatus(exit: RunExit): HeaderStatus {
  const tone = exitTone(exit.status);
  const icon = { neutral: '■', ok: '✓', warning: '⚠', error: '✖' }[tone];
  const message = exit.message.trim();
  const text =
    message === ''
      ? describeStatus(exit.status)
      : visibleInvisibles(
          message.length > MAX_EXIT_MESSAGE_CHARS
            ? `${message.slice(0, MAX_EXIT_MESSAGE_CHARS)}…`
            : message,
        );
  return { text, tone, icon };
}

/** Exit code 0 is good, another exit code is highlighted, a crash is an error, a stop is neutral. */
export function exitTone(status: ExitStatus): ExitTone {
  switch (status.type) {
    case 'exited':
      return status.code === 0 ? 'ok' : 'warning';
    case 'stopped':
      return 'neutral';
    case 'signaled':
    case 'exception':
      return 'error';
  }
}

/**
 * The 07 §7.6.4 wording for a status, used only if the backend's message is missing (it always
 * sends one; the full crash texts come from `b2c_process::ExitStatus::describe`).
 */
export function describeStatus(status: ExitStatus): string {
  switch (status.type) {
    case 'exited':
      return status.code === 0
        ? 'Finished (exit code 0)'
        : `Finished with exit code ${String(status.code)}`;
    case 'stopped':
      return 'Stopped';
    case 'signaled':
      return `Crashed (signal ${String(status.signal)})`;
    case 'exception':
      return `Crashed (exception 0x${(status.ntstatus >>> 0).toString(16).toUpperCase().padStart(8, '0')})`;
  }
}

/** Elapsed time as `m:ss`, or `h:mm:ss` from an hour on. */
export function formatElapsed(ms: number): string {
  const total = Number.isFinite(ms) && ms > 0 ? Math.floor(ms / 1000) : 0;
  const seconds = total % 60;
  const minutes = Math.floor(total / 60) % 60;
  const hours = Math.floor(total / 3600);
  const ss = String(seconds).padStart(2, '0');
  return hours > 0
    ? `${String(hours)}:${String(minutes).padStart(2, '0')}:${ss}`
    : `${String(minutes)}:${ss}`;
}

/**
 * The marker written into the terminal where output was dropped (07 §7.6.5), in inverse video on
 * a line of its own: `… 1,204,331 lines skipped`. The count is the number of line breaks dropped;
 * 0 means part of a single line (longer than the backend keeps) was cut without its break, which
 * gives `… output skipped`. `null` for a count that is not a non-negative integer.
 */
export function skippedMarker(lines: number): string | null {
  if (!Number.isSafeInteger(lines) || lines < 0) {
    return null;
  }
  const text =
    lines === 0
      ? 'output skipped'
      : `${lines.toLocaleString('en-US')} ${lines === 1 ? 'line' : 'lines'} skipped`;
  return `\r\n\u001b[0;7m … ${text} \u001b[0m\r\n`;
}
