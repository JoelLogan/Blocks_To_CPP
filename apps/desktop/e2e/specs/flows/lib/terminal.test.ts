/** Deciding whether a terminal window can be had, finding a program's terminal, and the key script. */
import { describe, expect, it } from 'vitest';

import type { OsProcess } from './processes';
import {
  findLinuxTerminal,
  pressKeyCommand,
  type TerminalFiles,
  terminalOf,
  windowHost,
} from './terminal';

/** A file system holding the executables `files`, with `links` resolved as given. */
function filesOf(files: readonly string[], links: Record<string, string> = {}): TerminalFiles {
  return {
    isExecutableFile: (file) => files.includes(file),
    realpath: (file) => links[file] ?? (files.includes(file) ? file : null),
  };
}

describe('findLinuxTerminal', () => {
  it('finds the terminals in the app’s order, in /usr/bin and /bin only', () => {
    expect(findLinuxTerminal(filesOf([]))).toBeNull();
    expect(findLinuxTerminal(filesOf(['/usr/local/bin/xterm']))).toBeNull();
    expect(findLinuxTerminal(filesOf(['/bin/xterm']))).toBe('/bin/xterm');
    expect(findLinuxTerminal(filesOf(['/usr/bin/xterm', '/usr/bin/konsole']))).toBe(
      '/usr/bin/konsole',
    );
  });

  it('never takes gnome-terminal, whose window is in gnome-terminal-server', () => {
    expect(
      findLinuxTerminal(filesOf(['/usr/bin/gnome-terminal', '/bin/gnome-terminal'])),
    ).toBeNull();
    const link = filesOf(['/usr/bin/x-terminal-emulator', '/usr/bin/gnome-terminal'], {
      '/usr/bin/x-terminal-emulator': '/usr/bin/gnome-terminal',
    });
    expect(findLinuxTerminal(link)).toBeNull();
  });

  it('takes x-terminal-emulator only when it leads to a terminal that keeps its window', () => {
    // Debian's xterm package makes it a link to lxterm, which starts xterm.
    const xterm = filesOf(['/usr/bin/x-terminal-emulator', '/usr/bin/lxterm', '/usr/bin/xterm'], {
      '/usr/bin/x-terminal-emulator': '/usr/bin/lxterm',
    });
    expect(findLinuxTerminal(xterm)).toBe('/usr/bin/x-terminal-emulator');
    const wrapper = filesOf(['/usr/bin/x-terminal-emulator', '/usr/bin/xterm'], {
      '/usr/bin/x-terminal-emulator': '/usr/bin/gnome-terminal.wrapper',
    });
    expect(findLinuxTerminal(wrapper)).toBe('/usr/bin/xterm');
  });
});

describe('windowHost', () => {
  const xterm = () => '/usr/bin/xterm';
  const none = () => null;

  it('has no window where programs are contained by process group only', () => {
    const host = windowHost('linux', true, xterm);
    expect(host.canHost).toBe(false);
    expect(host.reason).toContain('process group');
    expect(windowHost('win32', true, xterm).canHost).toBe(false);
  });

  it('needs a terminal on Linux, and none on Windows', () => {
    expect(windowHost('linux', false, xterm)).toEqual({
      canHost: true,
      reason: 'the app finds the terminal /usr/bin/xterm',
    });
    const without = windowHost('linux', false, none);
    expect(without.canHost).toBe(false);
    expect(without.reason).toContain('/usr/bin or /bin');
    expect(windowHost('win32', false, none).canHost).toBe(true);
  });
});

describe('terminalOf', () => {
  const tree: OsProcess[] = [
    { pid: 10, ppid: 1, exe: '/opt/app/blocks2cpp-desktop', commandLine: null },
    { pid: 20, ppid: 10, exe: '/usr/bin/xterm', commandLine: null },
    { pid: 30, ppid: 20, exe: '/usr/bin/dash', commandLine: null },
    { pid: 40, ppid: 30, exe: '/profile/cache/b/program', commandLine: null },
  ];

  it('is the program’s nearest ancestor that is not a shell', () => {
    expect(terminalOf(tree, 40)?.pid).toBe(20);
  });

  it('is null for a program not listed, or with no such ancestor', () => {
    expect(terminalOf(tree, 99)).toBeNull();
    expect(terminalOf(tree.slice(2), 40)).toBeNull();
    const loop: OsProcess[] = [
      { pid: 1, ppid: 2, exe: '/bin/sh', commandLine: null },
      { pid: 2, ppid: 1, exe: '/bin/sh', commandLine: null },
    ];
    expect(terminalOf(loop, 1)).toBeNull();
  });
});

describe('pressKeyCommand', () => {
  it('attaches to the process’s console and writes Enter down and up', () => {
    const script = pressKeyCommand(4242);
    expect(script).toContain('[B2cConsoleKey]::Press(4242)');
    expect(script).toContain('AttachConsole(pid)');
    expect(script).toContain('VirtualKeyCode = 0x0D');
    expect(script).toContain("UnicodeChar = '\\r'");
    // The here-string's end stands at the start of its line.
    expect(script).toMatch(/\n'@\n/);
  });

  it('refuses what is not a process ID', () => {
    expect(() => pressKeyCommand(0)).toThrow('Not a process ID');
    expect(() => pressKeyCommand(1.5)).toThrow('Not a process ID');
  });
});
