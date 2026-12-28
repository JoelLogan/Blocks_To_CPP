# M3 contracts: W3, export, run options and the runtime items

What this part of wave W3 builds ([next steps §3.2 and §3.4](../next-steps.md#34-waves)):
everything under _Projects, build and run_ that does not depend on
multi-module projects (L18, a separate part of W3). In the order it is built:

1. ending a program's input (_close-input_) in `b2c-process`, the build
   crate, the IPC contract and the console;
2. three items of the M2 runtime audit: open-ended `g++-N` names (S7-8),
   pruning sandbox folders (S7-7) and `run_start` reusing the build's
   analysis (S7-5);
3. run options: arguments, working directory, standard input from a file
   and an external terminal, with the UI;
4. export to CMake and Make (`b2c-build`, `b2c generate --export`, the
   desktop's `project_export_dialog`);
5. the project settings dialog.

It follows [ADR-0004](../../adr/0004-project-format.md),
[ADR-0005](../../adr/0005-no-compiler-flags-in-projects.md) (no compiler
flags, paths or commands in projects),
[ADR-0007](../../adr/0007-backend-crates-and-ipc-contract.md) (the generated
IPC contract), [ADR-0008](../../adr/0008-pty-and-containment-in-b2c-process.md)
(our own PTY and containment) and
[ADR-0013](../../adr/0013-additive-format-keys.md) (additive format keys),
and the owner's M3-D3 (a program touches only what it is given; the app
touches only the open project's folder, its own machine folders and what
the user picks in a dialog) and M3-D5 (the external terminal).

## 1. Close-input

### 1.1 What it means

_End input_ tells the program that nothing more will be typed: its next read
of standard input returns end-of-file (C++: `std::cin` sets `eofbit`,
`std::getline` fails), as if the input came from a file that has ended.
Without it, a program that reads "until the input ends" (word counts, sums
of a list) can only be finished with Stop, which loses its result.

| Connection | What _End input_ does | Afterwards |
| --- | --- | --- |
| Pipes (Linux and Windows) | closes this process's end of the program's input pipe | every read gives end-of-file |
| Linux PTY | writes the terminal's end-of-file character (`VEOF`, normally `Ctrl+D`) once, or twice when a partly typed line may be waiting (the first then hands over that line without a line break, as in any terminal) | the next read gives end-of-file; a program that clears the error and reads again waits, as in a terminal |
| Windows `ConPTY` | writes `Ctrl+Z` and Enter, after an Enter of its own when a partly typed line may be waiting (that line then reaches the program with a line break) | the next read gives end-of-file |

"A partly typed line may be waiting" is decided from the last byte written:
anything but `\r` or `\n` (or nothing written yet: no). A wrong guess is
harmless on Linux (a second `VEOF` gives one more empty read) and costs one
empty line on Windows. A program that switched its terminal out of
canonical mode gets the bytes as keystrokes, which is what pressing the keys
would do.

**Alternatives considered.** Closing the PTY's master side ends input on
Linux but hangs the terminal up (`SIGHUP`, output lost); `ConPTY` has no
end-of-input operation, and closing its input pipe ends the pseudo console.
A Windows input of only `Ctrl+Z` is not end-of-file in the console's
cooked mode until Enter.

### 1.2 Layers

* `b2c-process`: `PtyWriter::close_input()` (for every clone; idempotent).
  Afterwards writes fail with `BrokenPipe`. Pipes: the end is closed once
  writes in flight have finished. Tests: `tests/pty_unix.rs` (PTY and
  pipes: `cat` ends; a partly typed line is delivered; writes fail
  afterwards; idempotent) and `tests/pty_windows.rs` (`sort.exe` ends in
  `ConPTY` and with pipes), Windows through CI.
* `b2c-build`: `RunSessions::close_input(run_id)` queues the close behind the
  input already queued (the writer thread does both, in order). Later
  `run_input` calls give the new error `inputClosed` (from the start for a
  program that reads an input file or runs in a window of its own); a
  second close succeeds. Tests in `tests/run_sessions.rs` with a compiled C++ program that
  counts lines until end-of-file, in PTY and pipe mode, on both systems
  (Windows through CI, with `B2C_REQUIRE_GXX`).
* IPC: `run_close_input { runId }` → `{}`; errors `unknownRun`,
  `notRunning`. New error code `inputClosed` for `run_input` after it.
* Console: an **End input** button in the header while a program runs and
  its input is open (it then says _Input ended_). In pipe mode, where the
  terminal cannot turn `Ctrl+D` into end-of-file, `Ctrl+D` typed in the
  console does the same; in PTY mode `Ctrl+D` (Linux) and `Ctrl+Z` Enter
  (Windows) keep working as in a real terminal.

## 2. The runtime audit items

### 2.1 S7-8: open-ended `g++-N`

Linux discovery tries, in each folder, `g++`, then every file named `g++-N`
(N a whole number from 11, written without leading zeros, at most 3 digits)
newest first, instead of the fixed `g++-16` … `g++-11`. The folder is
listed once; nothing else changes (canonical dedup, exclusions, execute bit).
Tests: `g++-17` and `g++-21` are found in the right order, `g++-10`,
`g++-011`, `g++-13.2` and `g++-1x` are not.

### 2.2 S7-7: pruning sandbox folders

A run in a sandbox (`<cache>/sandbox/<projectFolder>/`) marks it used: a
sibling lock file `<cache>/sandbox/<projectFolder>.lock` (owner-only,
outside the folder the program sees) gets its modification time set and a
shared lock held for as long as the program runs (`cache::hold_sandbox`).
Startup maintenance removes sandboxes whose lock is older than 30 days and
not held, with the build cache's safety rules: no links followed, every
level checked to be a real folder inside the canonical `sandbox/` folder,
the lock taken exclusively during the deletion, the lock file removed last.
A sandbox without a lock file (made by M2) counts from its folder's own
modification time. Only the app prunes; the CLI never does. Tests in
`b2c-build/tests/cache.rs`: old and unlocked is removed, old but held is
kept, recent is kept, a link named like a sandbox is removed as a link and
its target kept, an M2 sandbox is judged by its folder's time.

### 2.3 S7-5: `run_start` reuses the build's analysis

A build records what its analysis depended on (today the generator options;
from M5 also the lint levels) and how many analyser errors it found. A
successful build has none. `run_start` re-runs the front end only when the
latest document's hash or those inputs differ from the build's; since it
already refuses a build whose hash is not the latest document's
(`staleBuild`), in practice it re-runs only after a settings change. The
check order of 07 §7.6.1 is unchanged. Test: `b2c-app` counts front-end
runs (a test seam on the backend) and sees none for a fresh build, one
after the indent width changed.

## 3. Run options

### 3.1 Which belong where

| Option | Stored | Why |
| --- | --- | --- |
| Arguments | project, `run.args` (format 1, exists) | part of how the program is meant to run; an argv list, never a shell string |
| Working directory | project, `run.workingDirectory` (format 1, exists) | `project` or `sandbox`, a closed enum |
| Input from a file | this computer, per project, for the app session | a path (ADR-0005), and the app opens only what the user picks in a dialog (M3-D3) |
| Run in an external terminal | this computer: `settings.json` `run.externalTerminal` | about the user's desktop, not the program; a project should not open windows |

So **no project-format change**: the two project keys exist since format 1
and stay in it.

### 3.2 Input from a file

* `run_input_file { handle, action }` with `action` one of `get`, `choose`
  (a native open dialog raised by the backend, starting in the project's
  folder, or the documents folder for a project without a file) and
  `clear` → `{ fileName, cancelled }`, where `fileName` is the chosen file's
  name only (never its path) or `null`. The path stays in the backend, keyed
  by the project's ID, until the app ends.
* `run_start` opens the file read-only. It must be a regular file (not a
  folder, FIFO or device; on Linux opened with `O_NONBLOCK` checked by
  `fstat` before use), else `io` (`notFound` or `other`). The program then
  runs with pipes: standard input is the file itself (it can seek), output
  goes to the console as usual, and the console's input is closed from the
  start (the header says _Input from `name`_).
* `b2c-process`: `spawn_piped` accepts `Stdin::File` (on Windows the file
  handle joins the explicit handle list).
* An input file and the external terminal together: the input file wins and
  the run uses the console (the dialog says so).

### 3.3 External terminal (M3-D5)

* Setting `run.externalTerminal` (default `false`), on the Settings page and
  in the project settings dialog's run section (marked _this computer_).
* **Linux:** the first of `x-terminal-emulator -e` (only when it leads to
  `xterm`, `uxterm`, `lxterm`, `kitty`, `alacritty`, `foot` or `urxvt`,
  terminals that keep the window in the process started), then a fixed list
  (`konsole --nofork -e`, `xfce4-terminal --disable-server -x`, `kitty`,
  `alacritty -e`, `foot`, `xterm -e`), each found only in `/usr/bin` and
  `/bin` (never `PATH` or the project). `gnome-terminal` is not used
  (W3-D9, as amended): it hands its window to `gnome-terminal-server`,
  outside the run's scope. The terminal runs `/bin/sh -c <fixed script>
  b2c-run <status file> <program> <args…>`: the program and its arguments
  are positional parameters, never part of the script, so no argument is
  ever parsed by a shell. The script
  runs the program, writes its exit status into the status file (in a new
  owner-only folder) and waits for Enter; when the working folder cannot be
  opened it says so in the window and writes no status. The terminal is in
  the run's cgroup scope, so Stop ends it and the program, which terminals
  start in a session of their own. With process-group containment only,
  Stop could reach the terminal but not the program, so no terminal is used
  there (`noExternalTerminal`). The exit event reports the program's status
  from the file, or, when the file is missing (the window was closed
  first), _how the program ended is not known_
  with the neutral `stopped` status, never the terminal's own.
* **Windows:** the program is created with `CREATE_NEW_CONSOLE` (a `conhost`
  window, or the user's default terminal), suspended, put in its Job Object
  and resumed, so Stop and closing the app end it. The IDE init unit, which
  only IDE builds contain, waits for a key (`_getch`) before the window
  closes when the app set `B2C_EXTERNAL_TERMINAL=1` (it removes the variable
  first, so the program's own children never see it); a program that
  crashes closes its window at once, and the console says how it ended. The
  exit status is the program's.
* No terminal found: `run_start` gives the new error `noExternalTerminal`,
  and the console offers to run in the app instead.

## 4. Export to CMake and Make

### 4.1 What is written

```text
<chosen folder>/<project-folder-name>/
├── src/                 the generated .cpp/.hpp, without the banner
├── CMakeLists.txt       CMake ≥ 3.20 (target b2c_program, OUTPUT_NAME the program)
├── Makefile             g++ and GNU make; the program is <program>-<config>[-nosanitize][-noharden]
├── README.md            how to build, what the flags are
└── .b2c-export.json     { format, formatVersion: 3, projectId, files: [{ path, sha256 }, ...] }
```

`<project-folder-name>` is the project's name in lower-case ASCII letters,
digits and `-` (`export::folder_name`), or the program's name when nothing
is left of it. The manifest records the project's ID (format 2; format 1,
which did not, is read as "unknown project"), and a replacement is refused
when it names another project. Since W3's second part the manifest is
format 3, with each file's SHA-256 ([w3-modules.md §2.8](w3-modules.md#28-export)).
With several modules, `src/` holds each module's `<stem>.cpp` and
`<stem>.hpp` and `b2c_support.hpp`; the `Makefile` builds every source in
one g++ command, and the README says that a project whose command passes
8,000 characters needs the MSYS2 shell or CMake (cmd.exe takes 8,191). The CMake target has a fixed name so that a
program called `install`, `test` or `clean` builds; C++26 is given as a
compile flag (`-std=c++2c`, `/std:c++latest`) since CMake before 3.25 knows
no C++26. `check_cxx_compiler_flag` links with the flag it checks, so a
sanitizer is found where the compiler can link it. The generated code is what
the app compiles minus the IDE init unit (06 §6.11). Flags come from the
same lists `b2c-toolchain` builds the app's command lines from (one
function per group: standard, encoding, warnings, optimisation and
assertions, sanitizers, hardening), so they cannot drift:

* both files: the standard (`-std=c++20`, `gnu++` with GNU extensions), UTF-8
  input and execution character sets, the warning level and _warnings as
  errors_, `-O*`, `-g`, `-fno-omit-frame-pointer`,
  `-D_GLIBCXX_ASSERTIONS` or `-DNDEBUG`, the project's defines (each
  validated as for a build, `B2C-T1019`; a text define holding `#`, `;` or
  `$` is refused with `B2C-T1019` too, as CMake and make cannot pass those
  unchanged), `-pthread` when the program uses threads;
* CMake: `Debug` and `Release` from the project's two configurations
  (default `Debug`, as the app); sanitizers and hardening flags only where
  `check_cxx_compiler_flag` / `check_linker_flag` accept them (the app's
  probes, done by CMake), Windows rules as the app's (no AddressSanitizer,
  the UBSan trap, `-static`); MSVC gets `/permissive- /Zc:__cplusplus
  /utf-8` and `/W4`;
* Make: `make` (debug) or `make CONFIG=release`; sanitizers on Linux debug
  builds unless `SANITIZE=0`, hardening unless `HARDEN=0`, with the
  portable subset (README says how to turn either off when g++ lacks them);
  `-static` on Windows.
* Machine-only flags (extra flags, library profile paths, the diagnostics
  format, `-iquote <build>/gen`, `-pipe`) are never written. Library
  profiles arrive in M4; until then a project names no libraries.

### 4.2 Where and how

* `b2c-build::export`: `export_project(document, generated, target, mode)`
  writes the layout into `target` atomically per file, with the build
  folder's file rules (no link followed, names only from validated module
  names). `mode` is `New` (the folder must be missing or empty) or `Replace`
  (the folder must hold a `.b2c-export.json`; only the files it lists are
  replaced or removed, anything else is kept, and a file the new export
  would write that the earlier one did not list refuses the export). Since
  format 3, a listed file is replaced or removed only while its content
  still has the recorded hash; a file changed since, or one an older
  manifest records without a hash, is kept, named in the result
  (`Written { files, kept }`, assembled by `export::assemble`) and kept in
  the manifest with its earlier hash. An export first writes a manifest that
  accepts each touched file's content before and after (`previous` beside
  `sha256`), then removes and writes, then writes the final manifest, so an
  interrupted _Replace_ leaves a folder a later _Replace_ accepts. The
  manifest is read as a regular file of at most 256 KiB and 1,024 entries,
  no path twice even ignoring case.
* CLI: `b2c generate <project> --out <dir> --export` writes the layout into
  `<dir>` (`--replace` to replace an earlier export). Without `--export` it
  writes the generated files as before, with the banner; `--export` without
  the layout (M2's meaning) is gone.
* App: `project_export_dialog { handle, document }` → `{ cancelled: true }`
  or `{ cancelled: false, folderName, files }`. The backend raises a native
  folder dialog, creates `<project-folder-name>/` in the chosen folder; when
  that already holds an earlier export of this project it asks in a native
  dialog whether to replace it (default _Cancel_); a non-empty folder that is
  not an export, or another project's export, gives `io` (`alreadyExists`)
  before any question, and a define only the export cannot use gives
  `defineNotExportable`. Allowed in Restricted Mode (it only writes code, as
  the code view shows it; 08 §8.3 disables Export-and-build, which does not
  exist yet). Menu: _Export as C++ project…_ in `≡`.
* Tests: unit tests of both files' text for each configuration, defines with
  quotes and backslashes, refused with `#`, `;` and `$`; replace keeps
  foreign files and never writes over one; refuses a link as target; `tests/export.rs` builds an exported example with `make`
  and, when present, `cmake --build` and runs it, comparing its output with
  the app's build (run when the tools exist, required with
  `B2C_REQUIRE_GXX`, `make` being in every CI image; `cmake` checked when
  present).

## 5. Project settings page

A full-window page like Settings (`≡` → _Project settings…_; the
`projectSettings` screen), rather than a modal dialog: it reuses the pages'
frame (a heading that takes the focus, _Back_), and the editor stays mounted
under it. Three sections, each a native form control with a label:

* **Language:** C++ standard (`c++17`…`c++26`), _GNU extensions_.
* **Build:** for _Debug_ and _Release_: optimisation, debug information,
  sanitizers (address, undefined), warning level, warnings as errors,
  hardening. Defines: a list of name, type (`int`, `bool`, text) and value
  rows, with _Add_ and _Remove_; a name is checked as a C++ identifier as the
  user types (the backend's `B2C-T1019` remains the rule).
* **Run:** arguments (one row per argument, never a shell string; _Add_,
  _Remove_, _Move up_, _Move down_), working directory (project folder or
  sandbox), input file (_Choose…_, _Clear_; this computer), _Run in a
  separate terminal window_ (this computer).
* Options that M3's generator reads (`checkedIndexing`, `formattingStyle`)
  appear when the generator uses them; the page shows none it ignores yet.

_Save changes_ applies the project changes as one edit (an unsaved change,
`•`), like renaming, and closes the page; _Cancel_ and _Back_ discard them.
The machine settings apply at once (as on the Settings page). Every problem
is shown under its field (`aria-invalid`, `aria-describedby`, `role="alert"`)
once the field is changed, or for all fields after a refused _Save changes_,
which also moves the focus to the first one.

## 6. IPC changes (all additive; mirrored in `b2c-ipc`, `packages/ipc-types` regenerated)

| Command / type | Change |
| --- | --- |
| `run_close_input` | new: `{ runId }` → `{}` |
| `run_input_file` | new: `{ handle, action }` → `{ fileName, cancelled }` |
| `project_export_dialog` response | `{ cancelled, folderName, files }` (`folderName` `null` when cancelled) |
| `project_export_dialog` | new: `{ handle, document }` → `{ cancelled, folderName?, files? }` |
| `RunEvent.started` | adds `inputFile: boolean` and `externalTerminal: boolean` |
| `IpcError` | adds `inputClosed`, `noExternalTerminal`, `inputFileUnreadable` (`run_start` with an input file that is gone) and `defineNotExportable` (`project_export_dialog`) |
| settings `run` | adds `externalTerminal: boolean` (get and patch) |

Each new command goes into the command table, the desktop's handler list,
permissions and capability, and the isolation allowlist, as the
consistency tests require.

## 7. Files

**Owned:** `crates/b2c-process/src/pty/`, `crates/b2c-process/tests/pty_*.rs`;
`crates/b2c-build/src/run/`, `src/cache.rs`, `src/build_dir.rs`,
`src/session/record.rs`, `src/ide.rs`, new `src/export.rs`, their tests;
`crates/b2c-toolchain/src/discovery.rs`, `src/command.rs`;
`crates/b2c-ipc/src/` (commands, dto, error); `crates/b2c-app/src/build_run.rs`,
`backend.rs`, `settings.rs`, `dialogs.rs`, new `export.rs`;
`crates/b2c-store/src/settings.rs`; `crates/b2c-cli/src/`;
`apps/desktop/src-tauri/` (commands, capability, isolation allowlist);
`apps/desktop/src/features/build-run/`, `features/project/` and a new
`features/project-settings/`; `packages/ipc-types` (generated).

**Not touched** (W2's): `catalog/`, `crates/b2c-lang`, `crates/b2c-codegen`,
`crates/b2c-catalog`, `packages/blockly-ext/src`, `packages/catalog-gen`,
`apps/desktop/src/editor/toolbox/`, `editor/services/symbols.ts`,
`docs/spec/`, `CHANGELOG.md`, `docs/plans/next-steps.md`, `w2.md`,
`tests/assignments/`, `examples/`, `tests/golden/`.

## 8. Security notes

* No path crosses IPC: the input file and the export folder come from native
  dialogs raised by the backend; responses carry file names only.
* The input file is opened read-only, must be a regular file, and is never
  logged (its name only at debug level).
* The external terminal's script is a constant; the program and its
  arguments are positional parameters of `/bin/sh`. Terminals are found
  only in `/usr/bin` and `/bin`. On Windows no shell is involved.
* Export writes only under the folder the user chose, never follows links,
  and replaces only files its own manifest lists.
* Sandbox pruning keeps the build cache's deletion rules (§2.2).
* `B2C_EXTERNAL_TERMINAL` is an IDE-internal variable: the user's own
  `B2C_*` variables are still removed, and the init unit removes it.

## 9. Accessibility notes

The End input button and the dialog's controls are native buttons, inputs
and selects with visible labels; state changes (_Input ended_, _Exported to
`folder`_) are announced through the existing status region; the dialog
traps focus only while open and returns it.

## 10. Specification sections to change later (`docs/spec/` is read-only here)

* 02 §2.5.2: the three new commands, the `started` fields, the error codes;
  drop "Not in M2: project_export_dialog".
* 04 §4.1 (project settings dialog), §4.5 (End input, run options without
  the "In M2" paragraph), §4.10 (Export), §4.12 (external terminal setting).
* 05 §5.9: `run.externalTerminal` in `settings.json`.
* 06 §6.11: the layout and the flags as built; "in M1/M2" paragraph removed.
* 07 §7.2 (open-ended `g++-N`, done), §7.5.1 (sandboxes pruned, the lock
  file), §7.6.1 (S7-5), §7.6.2 (input file, external terminal, the init
  unit's pause), §7.6.5 (close-input), §7.9 (`--export --replace`).
* `docs/reference/cli.md`: `generate --export --replace`.

_Done on 2026-12-20_ (`de45a06`): 04 §4.5, §4.10 and §4.12, 05 §5.9, and
07 §7.5.1, §7.6.1, §7.6.2, §7.6.3, §7.6.5 and §7.9; the others were done by
W3's docs step ([next-steps §3.9](../next-steps.md#39-w3-done-and-what-remains)).

## 11. Needs from W2

None so far. The dialog's _Textbook style_ switch (`options.usingNamespaceStd`,
format 2) is W2's and W4's; the dialog leaves room for it.

## 12. Decisions for the owner (each with a recommendation)

| ID | Question | Recommendation |
| --- | --- | --- |
| W3-D1 | Where the input file is kept | In memory per project for the app session (this contract); persisting it per project in a machine file can follow in M4 if users ask |
| W3-D2 | External terminal per project or per computer | Per computer (`settings.json`), as here; the spec's "persisted per project" changes |
| W3-D3 | Linux terminal list | As §3.3; `x-terminal-emulator` first (Debian's choice) |
| W3-D4 | Windows window after the program ends | The init unit waits for a key (`_getch`, only in the external window) |
| W3-D5 | Export in Restricted Mode | Allowed (it runs nothing) |
| W3-D6 | Makefile defaults | Sanitizers in debug on Linux and hardening on, both switchable (`SANITIZE=0`, `HARDEN=0`) |
| W3-D7 | Close-input on Windows with a partly typed line | Accept that the line arrives with a line break (Linux: without) |
| W3-D8 | Project settings as a page or a modal dialog | A page, as built (the spec says dialog); a modal can follow if usability tests ask for one |
| W3-D9 | Linux terminals with a server process (`gnome-terminal`) | Used last, with `--wait`; the program then runs outside the app's containment, which the contract states. **Amended by the owner on 2026-12-27: `gnome-terminal` is dropped** (the M3 threat-model review's TM-M3-3): Stop ended only the waiting client and the program ran outside the run's scope, limits and environment. Without another listed terminal the run gives `noExternalTerminal` and the console offers to run in the app |

## 13. Status

### Done

* **Close-input** (§1): `PtyWriter::close_input` in `b2c-process` (pipes,
  Linux PTY, `ConPTY`), `RunSessions::close_input`, `run_close_input`,
  `inputClosed`; the console's _End input_ button and `Ctrl+D` with pipes.
  Tested on Linux (PTY and pipes) and on Windows (`ConPTY` and pipes) in CI.
* **S7-8, S7-7, S7-5** (§2): open-ended `g++-N` discovery; sandbox folders
  held by a shared lock while a program runs and pruned at start-up under an
  exclusive one; `run_start` reuses the build's analysis
  (`BuildRecord.analysed_with`).
* **Run options** (§3): arguments and working folder in the project; the
  input file per project for the app session (`run_input_file`, native
  dialog); the external terminal as `run.externalTerminal` in
  `settings.json` (new console window on Windows, a terminal from a fixed
  list on Linux), on the Settings page and the project settings page.
* **Export** (§4): `b2c-build::export`, `b2c generate --export [--replace]`,
  `project_export_dialog` and _Export as C++ project…_; `tests/export.rs`
  builds four examples with `make` (debug and release) and two with
  `cmake`, and compares their output with the golden run data.
* **Project settings** (§5): a page (W3-D8), saved as one edit.
* A review of the whole branch found, and this branch fixed: text defines
  that CMake or make cannot pass (now refused with `B2C-T1019`), a
  replacement export writing over a file the earlier export did not list,
  `x-terminal-emulator` standing for a terminal with a server process
  (`tilix`, `terminator`), and input to a program that reads none.

### The coordinator's review (17 findings)

Each is fixed with a test written to fail without the fix (checked by removing the fix for 1; 8 runs on Windows only, in CI).

1. CMake never enabled AddressSanitizer: `b2c_flags` sets
   `CMAKE_REQUIRED_LINK_OPTIONS` to the flag it checks.
   `exported_examples_build_with_cmake` checks that the compile check
   agrees with the link check and that the Debug flags have
   `-fsanitize=address,undefined` (it failed without the fix).
2. Every project exported into `<folder>/main`: the folder is now named
   after the project (`export::folder_name`), the manifest records the
   project's ID (format 2, additive; format 1 is read as unknown), and the
   app refuses another project's export with `io` (`alreadyExists`) before
   any question, `write()` with `OtherProject`. Tests:
   `an_export_is_never_replaced_by_another_projects` (b2c-build) and the
   second project in `a_project_is_exported_into_a_folder_of_its_own`
   (b2c-app). The confirmation's wording is now true. **For the owner:** the
   export manifest gained `projectId` (`formatVersion` 2); it is the
   export's own file, not the project format.
3. The Makefile builds a program file per choice
   (`<program>-<config>[-nosanitize][-noharden]`, at first in `bin/`, see
   the second check below), so changing the configuration builds again; the README says where the
   program is. `exported_examples_build_with_make` runs without `-B` and
   checks that each configuration compiles.
4. C++26 in CMake: no `CMAKE_CXX_STANDARD 26`; the flag is given per
   compiler (`-std=c++2c`, MSVC `/std:c++latest`). Unit test of the text;
   `exports_with_reserved_names_build` builds a C++26 export when g++ takes
   `-std=c++2c` (GCC 14 and newer; this container's GCC 13 does not, CI's
   g++ decides). `std_flag`'s comment said GCC 13 took `c++2c`; it does not.
5. Reserved program names: the CMake target is `b2c_program` with
   `OUTPUT_NAME`; the Makefile's program is `<program>-<config>…`, so
   `clean` no longer collides. Tests for `install`, `clean` and `all` (text), and
   CMake and make builds of `install` and `clean`.
6. A terminal that ran nothing reported its own status: the status is now
   `stopped` (neutral), with no crash or sanitizer report; the script says
   in the window when the working folder cannot be opened and writes no
   status. Tests: `an_external_terminal_that_ran_nothing_reports_no_status_of_its_own`
   and the script's unit test.
7. A sandbox without a lock (M2) is given one at the first prune and a full
   30 days from then, never judged by its folder's time.
   `a_sandbox_without_a_lock_gets_one_and_a_full_period`.
8. The `ConPTY` close-input test now checks sort's own output after the
   echoed `^Z` (both lines, sorted), which the echo cannot satisfy;
   control sequences are left out first. Runs on Windows in CI only.
9. `b2c generate --export` creates the missing parents of `--out`; CLI test
   with `<tmp>/a/b`.
10. Replace checks that every folder it writes into or removes from is a
    real folder (or missing) before it touches anything.
    `a_linked_source_folder_is_never_followed_to_remove_a_file` (Unix).
11. A define only the export cannot use gives the new error
    `defineNotExportable` (backend: `ExportError::DefineNotExportable`), whose
    message names the setting and the Project settings page; the page notes
    such a text define under its value (`aria-describedby`) without blocking
    saving. Tests in b2c-app, the export feature and the page.
12. A missing or replaced input file gives the new error
    `inputFileUnreadable` with its own message (choose it again or clear it).
    `a_program_reads_its_input_file_with_pipes` and a messages test.
13. Process-group containment on Linux: no terminal window is used there
    (`ExternalTerminal::find` gives `None`, so `noExternalTerminal`, whose
    message now says why), as Stop could not reach a program the terminal
    starts in a session of its own. Unit test of the rule; the module
    documentation and §3.3 say it.
14. Focus and announcements: _End input_ uses `aria-disabled` and moves the
    focus to the terminal; the status line (`role="status"`) says _Running,
    input ended_. The input-file buttons use `aria-disabled` with a guard,
    the _Input: …_ line is a status, and removing or moving a row moves the
    focus to the next row or to the button that is still usable. Tests in
    the console panel and the page.
15. Visible labels: a Name / Type / Value header above the defines and a
    visible label on each row (_Define 1_, _Argument 1_), which name the
    fields (`aria-labelledby`); an axe check of the page.
16. _End input_ is not shown for a program that reads a file or runs in its
    own window; typing then makes no `run_input` call, and the input sender
    stops at `inputClosed`. Tests in the console panel and the feature.
17. A failed input file is logged by its file name and the error's kind
    only; `a_program_reads_its_input_file_with_pipes` captures the log and
    checks that the folder is not in it.

### The coordinator's second check (3 points)

1. The Makefile's `mkdir -p` needed a POSIX shell for every build: the
   program files now go into the export folder itself
   (`<program>-debug`, `<program>-release-nosanitize`, …), the recipe is
   the compiler alone, and `make clean` removes exactly those eight names.
   The README and the Makefile's header say which shells it supports on
   Windows (MSYS2 or another `sh.exe`; `mingw32-make` from cmd.exe or
   PowerShell builds a project without defines, but defines and
   `make clean` need a POSIX shell). Tests: the recipe is one `$(CXX)`
   line and no `mkdir` (`reserved_program_names_and_cpp26_are_written_for_both_tools`);
   the make builds use the new names.
2. `SANITIZE` and `HARDEN` other than 0 and 1 reused the flagged build's
   file: the suffixes now come from the same test as the flags (anything
   but 1 is off). `sanitize_and_harden_values_other_than_1_build_a_file_of_their_own`
   checks the text and runs `make -n` with `SANITIZE=no`, `HARDEN=off` and
   both at 0: the target's name and the absence of `-fsanitize` agree.
3. The doc comments of `ProjectExportDialogRequest` and the export feature
   say the folder is named after the project; `packages/ipc-types` was
   regenerated with `B2C_UPDATE_IPC=1`.

### Not done, and why

* **Reworked to the contract on 2026-11-30 (`39b1451`, `37cb192`,
  `a44c671`, `e6b27e6`, `e4278c2`).**
  No E2E flow for _End input_, the input file or the external terminal; the
  Rust tests cover the three on both systems, and the console's button and
  the pages have Vitest tests. An E2E flow can follow with W5's sweep.
* Known limits, kept as they are: on Windows the external window closes at
  once after a crash or `abort` (the key wait is an `atexit` handler of the
  IDE init unit); the input file is keyed by project ID, so two open copies
  of one project share it; the exported Makefile quotes defines for a POSIX
  shell (MSYS2's `make` uses one; `cmd.exe` does not).
* The WebAssembly core was built locally without `wasm-opt`
  (`B2C_SKIP_WASM_OPT=1`): this container has binaryen 108, not CI's 133.

### CI on the branch head

* CI on the head (`3fd1ef2`): green, Linux and Windows (including `ConPTY`
  close-input). An earlier Windows failure in
  `close_input_ends_a_programs_input` (`ConPTY` put a title sequence inside
  the checked line) was fixed by comparing text without control sequences.
* Desktop on `fd1101d` (the last commit with code; the head only changes
  this contract): the App jobs, Frontend, Vitest with the coverage gate and
  every E2E flow on Linux and Windows pass. Only the visual diff fails:
  * `chrome-menu-open` (Linux, Windows) and `chrome-menu-open-dark` (Linux):
    **this branch**, the menu's two new items (_Project settings…_,
    _Export as C++ project…_). Baselines not updated, as asked.
  * `chrome-toolbox-*` scenes: the branch's merge base (`df4b4f5`) predates
    W2's new toolbox baselines (`8cbdb24`); not this branch's.
  * `canvas-guessing-game` (Windows): red on the base branch too.
* OSV-Scanner: red before this branch; no lockfile changed here.

### Merge notes

* Expected conflicts: the generated IPC files (`packages/ipc-types`
  generated files, `apps/desktop/src-tauri/isolation/allowlist.generated.js`,
  `isolation-tests/samples.generated.json`, the permissions and the
  capability, `crates/b2c-ipc/tests/snapshots/*`) and the command and error
  counts (`crates/b2c-ipc/tests/schema.rs`,
  `apps/desktop/src-tauri/tests/consistency.rs`,
  `packages/ipc-types/src/client.test.ts`,
  `apps/desktop/src-tauri/isolation-tests/{index,validate}.test.js`) if
  another wave adds commands: regenerate with `B2C_UPDATE_IPC=1` and add
  the counts.
* Files touched outside this contract's own list: `clippy.toml` (`CMake`
  as a doc identifier), `docs/manual-tests/m2-toolchains.md`,
  `docs/reference/cli.md`, `docs/reference/diagnostics/toolchain.md`,
  `apps/desktop/e2e/support/app.ts`, `apps/desktop/src-tauri/src/{lib.rs,
  dialogs.rs, e2e.rs}`, `apps/desktop/src/app/{App.tsx, commands.ts,
  editor-types.ts, panels.tsx, layout/MainMenu.tsx, store/state.ts,
  testing/fixtures.ts}` and three of its tests,
  `apps/desktop/src/editor/sync/session.ts`, `apps/desktop/src/features/index.ts`,
  `apps/desktop/src/features/settings/*`, `apps/desktop/src/panels/console/*`.
  No W2-owned path was changed.
