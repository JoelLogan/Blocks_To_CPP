/**
 * Programs in a terminal window of their own (docs/plans/m3-contracts/w3-export-run.md §3.3), seen
 * from the test runner: whether this machine can host such a window, the terminal process a
 * program runs in, and the key that lets a Windows program's window close.
 *
 * - **Whether a window can be had** is decided as the app decides (`ExternalTerminal::find` in
 *   `crates/b2c-build/src/run/external.rs`): on Linux only where a run is contained by a cgroup
 *   scope, which the app reports (no _Process group only_ notice after a run), and only with one
 *   of its terminals in `/usr/bin` or `/bin` (`x-terminal-emulator` only when it leads to a
 *   terminal that keeps its window in its own process); on Windows, where a run is in a Job
 *   Object, a console window of its own always.
 * - **Linux:** the terminal runs `/bin/sh`, which runs the program, so the terminal is the
 *   program's nearest ancestor that is not a shell.
 * - **Windows:** the program's console window waits for a key once the program has ended (the IDE
 *   init unit's `_getch`). {@link pressKeyInConsole} attaches Windows PowerShell to that console
 *   and writes an Enter key into its input, as a person pressing it would.
 */
import { execFile } from 'node:child_process';
import { accessSync, constants, realpathSync, statSync } from 'node:fs';
import path from 'node:path';

import type { OsProcess } from './processes';

/** How long pressing the key may take (Windows PowerShell compiles a small class first). */
const PRESS_TIMEOUT_MS = 60_000;

/** The folders the app looks for a terminal in (`TERMINAL_DIRS`). */
export const LINUX_TERMINAL_DIRS: readonly string[] = ['/usr/bin', '/bin'];

/**
 * The terminals the app tries, in its order (`TERMINALS`). `gnome-terminal` is not one: it hands
 * its window to `gnome-terminal-server`, outside the run's cgroup scope (W3-D9).
 */
export const LINUX_TERMINALS: readonly string[] = [
  'x-terminal-emulator',
  'konsole',
  'xfce4-terminal',
  'kitty',
  'alacritty',
  'foot',
  'xterm',
];

/** What `x-terminal-emulator` may stand for (`LINKABLE_TERMINALS`). */
export const LINKABLE_TERMINALS: readonly string[] = [
  'xterm',
  'uxterm',
  'lxterm',
  'kitty',
  'alacritty',
  'foot',
  'urxvt',
];

/** The shells between a terminal and the program (`/bin/sh` is `dash` on Debian and Ubuntu). */
const SHELLS: ReadonlySet<string> = new Set(['sh', 'dash', 'bash', 'busybox']);

/** What {@link findLinuxTerminal} reads of the file system; tests pass their own. */
export interface TerminalFiles {
  /** Whether `file` is a regular file (after links) that may be run. */
  isExecutableFile(file: string): boolean;
  /** `file` with every link resolved, or `null` when that fails. */
  realpath(file: string): string | null;
}

/** The real file system. */
export const REAL_FILES: TerminalFiles = {
  isExecutableFile: (file) => {
    try {
      accessSync(file, constants.X_OK);
      return statSync(file).isFile();
    } catch {
      return false;
    }
  },
  realpath: (file) => {
    try {
      return realpathSync(file);
    } catch {
      return null;
    }
  },
};

/** The terminal the app would use on Linux (its path), or `null` when it would find none. */
export function findLinuxTerminal(
  files: TerminalFiles = REAL_FILES,
  dirs: readonly string[] = LINUX_TERMINAL_DIRS,
): string | null {
  for (const name of LINUX_TERMINALS) {
    for (const dir of dirs) {
      const file = path.posix.join(dir, name);
      if (!files.isExecutableFile(file)) {
        continue;
      }
      if (name === 'x-terminal-emulator') {
        const target = files.realpath(file);
        if (target === null || !LINKABLE_TERMINALS.includes(path.posix.basename(target))) {
          continue;
        }
      }
      return file;
    }
  }
  return null;
}

/** Whether a program can run in a window of its own here, and if not, why. */
export interface WindowHost {
  readonly canHost: boolean;
  readonly reason: string;
}

/**
 * Whether this machine can host a program's terminal window, from what the app reported about
 * its last run (`processGroupOnly`: the header's _Process group only_ notice) and, on Linux, the
 * terminal it would find.
 */
export function windowHost(
  platform: NodeJS.Platform,
  processGroupOnly: boolean,
  linuxTerminal: () => string | null = () => findLinuxTerminal(),
): WindowHost {
  if (processGroupOnly) {
    return {
      canHost: false,
      reason:
        'the app contains programs by process group only (no cgroup scope), so it uses no terminal window here (w3-export-run.md §3.3)',
    };
  }
  if (platform === 'win32') {
    return { canHost: true, reason: 'Windows gives the program a console window of its own' };
  }
  const terminal = linuxTerminal();
  return terminal === null
    ? {
        canHost: false,
        reason: `none of the app's terminals is in ${LINUX_TERMINAL_DIRS.join(' or ')}`,
      }
    : { canHost: true, reason: `the app finds the terminal ${terminal}` };
}

/** The base name of a process's executable, or `null`. */
function baseName(entry: OsProcess): string | null {
  return entry.exe === null ? null : path.basename(entry.exe);
}

/**
 * The terminal process that `program` runs in: its nearest ancestor that is not a shell, or `null`
 * when the program is not listed or has no such ancestor.
 */
export function terminalOf(processes: readonly OsProcess[], program: number): OsProcess | null {
  const byPid = new Map(processes.map((entry) => [entry.pid, entry]));
  const seen = new Set<number>();
  let current = byPid.get(program);
  while (current !== undefined && !seen.has(current.pid)) {
    seen.add(current.pid);
    const parent = byPid.get(current.ppid);
    if (parent === undefined) {
      return null;
    }
    const name = baseName(parent);
    if (name !== null && !SHELLS.has(name)) {
      return parent;
    }
    current = parent;
  }
  return null;
}

/**
 * The Windows PowerShell command that attaches to the console of process `pid`, writes an Enter
 * key (down and up) into its input and prints `pressed <window>` (the console's window handle, 0
 * when it has none), or what failed.
 */
export function pressKeyCommand(pid: number): string {
  if (!Number.isSafeInteger(pid) || pid <= 0) {
    throw new Error(`Not a process ID: ${String(pid)}`);
  }
  return `$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class B2cConsoleKey {
  [StructLayout(LayoutKind.Explicit, CharSet = CharSet.Unicode)]
  public struct KeyRecord {
    [FieldOffset(0)] public ushort EventType;
    [FieldOffset(4)] public int KeyDown;
    [FieldOffset(8)] public ushort RepeatCount;
    [FieldOffset(10)] public ushort VirtualKeyCode;
    [FieldOffset(12)] public ushort VirtualScanCode;
    [FieldOffset(14)] public char UnicodeChar;
    [FieldOffset(16)] public uint ControlKeyState;
  }
  [DllImport("kernel32.dll", SetLastError = true)] static extern bool FreeConsole();
  [DllImport("kernel32.dll", SetLastError = true)] static extern bool AttachConsole(uint pid);
  [DllImport("kernel32.dll")] static extern IntPtr GetConsoleWindow();
  [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
  static extern IntPtr CreateFileW(string name, uint access, uint share, IntPtr security, uint disposition, uint flags, IntPtr template);
  [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
  static extern bool WriteConsoleInputW(IntPtr input, KeyRecord[] records, uint count, out uint written);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
  public static string Press(uint pid) {
    FreeConsole();
    if (!AttachConsole(pid)) { return "attach failed " + Marshal.GetLastWin32Error(); }
    try {
      long window = GetConsoleWindow().ToInt64();
      IntPtr input = CreateFileW("CONIN$", 0xC0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
      if (input == new IntPtr(-1)) { return "CONIN$ failed " + Marshal.GetLastWin32Error(); }
      KeyRecord[] records = new KeyRecord[2];
      for (int i = 0; i < 2; i++) {
        records[i].EventType = 1;
        records[i].KeyDown = i == 0 ? 1 : 0;
        records[i].RepeatCount = 1;
        records[i].VirtualKeyCode = 0x0D;
        records[i].VirtualScanCode = 0x1C;
        records[i].UnicodeChar = '\\r';
      }
      uint written;
      bool ok = WriteConsoleInputW(input, records, 2, out written);
      int error = Marshal.GetLastWin32Error();
      CloseHandle(input);
      return ok && written == 2 ? "pressed " + window : "write failed " + error;
    } finally {
      FreeConsole();
    }
  }
}
'@
[B2cConsoleKey]::Press(${String(pid)})`;
}

/**
 * Presses Enter in the console window of Windows process `pid`. Returns the console's window
 * handle (non-zero when the program has a window of its own).
 *
 * @throws Error when the key could not be written.
 */
export async function pressKeyInConsole(pid: number): Promise<number> {
  // -EncodedCommand (UTF-16LE in base64), so no quote of the script is read by a command line.
  const encoded = Buffer.from(pressKeyCommand(pid), 'utf16le').toString('base64');
  const answer = await new Promise<string>((resolve, reject) => {
    execFile(
      'powershell.exe',
      [
        '-NoLogo',
        '-NoProfile',
        '-NonInteractive',
        '-ExecutionPolicy',
        'Bypass',
        '-EncodedCommand',
        encoded,
      ],
      { timeout: PRESS_TIMEOUT_MS, windowsHide: true, encoding: 'utf8' },
      (error, stdout, stderr) => {
        if (error === null) {
          resolve(stdout.trim());
        } else {
          reject(new Error(`Windows PowerShell failed: ${error.message} ${stderr.trim()}`.trim()));
        }
      },
    );
  });
  const match = /^pressed (\d+)$/.exec(answer);
  if (match === null) {
    throw new Error(`No key could be pressed in the console of process ${String(pid)}: ${answer}`);
  }
  return Number(match[1]);
}
