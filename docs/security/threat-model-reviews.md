# Threat-model reviews

Every milestone ends with a review of the threat model
([spec §8.13](../spec/08-security.md#813-continuous-security-process)): the
code of the milestone is checked against the threats of
[§8.12](../spec/08-security.md#812-threat-summary) and against every trust
boundary that changed. This file records one entry per milestone, newest
first. An entry is not edited after the milestone closes, except to link the
fix of one of its findings.

Each entry gives:

- **Date and commit:** when the review was made, and the commit it read.
- **Scope:** the parts of the code and the processes it looked at, with the
  checks that were run and their results.
- **Threats:** each item of §8.12, and whether the milestone meets it.
- **Findings:** each problem, with its severity (high, medium, low or
  informational), what goes wrong and when, and what was done about it.
- **Accepted residuals:** the risks that stay, and why they are accepted.
- **Open items:** what the next review must look at.

## M3: language breadth I

- **Date:** 2026-12-27.
- **Commit:** `87bda98` on branch `ccr-01f82d9b-v70u20`, after the R14
  work of the M3 close-out; the review is the plan's item W6b. Its two
  fixes are `3568237` and `06e26ec`.
- **Previous review:** M2, at `d4dfafb` (merged into `main` at `22c2532`).
  This review reads the 760 commits since `d4dfafb`.

### Scope

New or changed in M3, and therefore reviewed:

- the preview worker (ADR-0016): its entry, protocol, host and client
  (`packages/b2c-core-wasm/src/worker/`, `apps/desktop/src/editor/preview/`),
  its policy `WORKER_CSP` and where the backend adds it
  (`src-tauri/src/window.rs`), the build test of its bundle
  (`apps/desktop/vite/worker.test.ts`), the Trusted Types policy
  `b2c-core-worker`, and the scope index the page reads from it
  (`packages/b2c-core-wasm/src/scopeIndex.ts`);
- the core's exports and their argument readers
  (`crates/b2c-core-wasm/src/`): `slot_parse`, `quick_line`, the clipboard
  arguments of `args.rs` (block IDs, paste target, seed, what the editor
  already holds), the readers of `json.rs` and the scope index;
- expression slots: the editor's lexer and slot editor
  (`packages/blockly-ext/src/slots/`, `src/shadows/`), the slot parser,
  Quick Insert lines and their messages (`crates/b2c-lang/src/parser.rs`,
  `line.rs`, `slot_messages.rs`), their lowering, and code generation's
  printer, for any path from typed text to the C++;
- modules, *use header*, *use module* and *use namespace*: generated file
  names and `#include`s, and the names a `using namespace` writes short;
- the three new IPC commands, `project_export_dialog`, `run_close_input`
  and `run_input_file`, and the new parts of `settings_update`
  (`run.externalTerminal`, `appearance`, `editor`);
- export as a C++ project (`crates/b2c-build/src/export.rs`): the folder,
  the manifest read back from it, and what reaches `CMakeLists.txt` and the
  `Makefile`;
- running in a terminal window of its own
  (`crates/b2c-build/src/run/external.rs`), and a program's input from a
  file or closed (`crates/b2c-process/src/pty/`);
- the build of several modules (one object per unit, then a link);
- copy and paste, whose arguments now carry the editor's preview and scope
  answers;
- the dependencies added or updated since M2.

Checks run for this review, at `87bda98` unless another commit is named:

| Check | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | ok |
| `cargo test -p b2c-ipc --features ts` (the decoder, the schemas, and the generated allowlist, samples and TypeScript types against the command table) | 75 tests pass |
| `pnpm --filter @blocks2cpp/desktop run test:isolation` (the isolation hook) | 35 tests pass |
| `cargo test -p blocks2cpp-desktop --test consistency` (the handler list, the capability, the permissions, the allowlist, the CSP and `WORKER_CSP` against 08 §8.8) | 13 tests pass |
| `cargo test -p b2c-core-wasm` (the exports on hostile input, the clipboard, the scope index, the round trips) | 170 tests pass |
| `vitest run` in `packages/b2c-core-wasm` (the protocol, the host and client, the scope index against the core for every example and security project), with TM-M3-1's fix and the core built with `pnpm wasm:build` | 401 tests pass |
| `vitest run` of `apps/desktop`'s `src/editor/preview`, `src/lib/trustedTypes` and `vite/worker.test.ts` (the worker's real build: one entry, no bytes, no Tauri code, no IPC address or `eval`, the probe only in end-to-end builds) | 70 tests pass |
| `cargo deny --locked check licenses bans sources` (cargo-deny 0.20.2) | `bans ok, licenses ok, sources ok`; duplicate versions only warn |
| `cargo deny --locked check advisories` | `advisories ok` |
| `pnpm audit` | 2 moderate advisories, both recorded exceptions (`auditConfig.ignoreGhsas`); nothing new |
| `pnpm licenses list --json -r` (all 487 npm packages, development ones included) | the licences of M2's list; see below |
| `cargo +nightly fuzz run <target> -- -max_total_time=60` for `slot_parse` and `quick_line` (with the seeds of `fuzz/seeds/`), `clipboard` and `frontend` | 1,127,774, 671,623, 3,101,331 and 1,961,790 runs; no crash, no failed assertion |
| Seven crafted expression slots, put into `injection-operator-token.b2c` in place of its slot, through `b2c check` and `b2c generate` | see *Expression slots*; no payload reaches a generated file |
| Nightly run 51230023694 at `ec63248` (2026-12-23, dispatched): E2E security on `ubuntu-24.04` and `windows-2025` | both green, 32 tests in 8 files each, case 8 (the worker) on Windows for the first time; the Trusted Types table below |
| The same run: 12 fuzz targets, 30 min each | all green; `quick_line` was added after `ec63248` (`008ae44`) and has had only CI's smoke runs and this review's minute |
| Weekly run 50811386952 at `22c2532` on `main` (2026-12-21): `cargo-geiger` | green, and no crate is reported as failed; the reports themselves are in the job summary only (TM-M3-2) |

### Threats

Status of each threat of §8.12 in M3, as in the M2 entry.

| ID | Threat | M3 | Evidence and notes |
| --- | --- | --- | --- |
| T1 | Code runs on project open | Met | Unchanged since M2: opening never builds or runs. The preview worker analyses and generates in the page, which runs nothing. E2E case 1 (both systems) opens every file of `tests/security/projects`, now 110, and sees no compiler start. |
| T2 | Code runs at compile time | Met | `build_start` and `run_start` refuse a restricted project (E2E case 2). M3 has no Raw C++ block. Defines reach a build as one argument each and an export as a CMake bracket argument or one quoted `Makefile` word, with `#`, `;` and `$` refused there (`B2C-T1019`). Export runs nothing and is allowed in Restricted Mode (see *Export*). The *created here* handle is still open for M4 (R-3). |
| T3 | Injection through block text | Met | Expression slots reach the C++ only through the parsed tree: numbers through `NumLit`, text and characters through `StrLit` and `CharLit`, references as symbol IDs, operators, library functions and cast types from closed tables (see *Expression slots*). File stems are `FileStem`s; headers come from the header table; a namespace is the standard table's or a declared one's. |
| T4 | Hidden code | Met | Encoders unchanged; the slot editor shows the characters a project file refuses as placeholders, and a slot's tokens are shown with invisible characters made visible (`tokenDisplay`). Diagnostics that quote a token show its control and invisible characters as `<U+…>` (`messages::shown`). |
| T5 | Parser denial of service | Met, with a residual | Every new export bounds its argument before parsing it (`MAX_SLOT_REQUEST_BYTES`, 256 KiB; the clipboard arguments as in M2); the slot parser stops at depth 64 and 512 tokens; the export manifest is read at most 256 KiB and 1,024 entries. The worker's replies are checked field by field before use. Residual R-1 as in M2. |
| T6 | Prototype pollution | Met | The worker's entry freezes `Object.prototype` before anything else runs (a build test checks the bundle starts with it); the protocol accepts only plain objects with exactly their keys; the core's readers refuse repeated and unknown keys. |
| T7 | XSS in the webview | Met, with a residual | Text-only rendering, the CSP, ESLint bans (no new sink in `blockly-ext` or the app), E2E case 5. The worker has no DOM. Trusted Types still in trial (see below). Residual: webview engine bugs. |
| T8 | IPC abuse after XSS | Met, with residuals | See *IPC commands*. The worker has no IPC: its own policy refuses every request, and it has neither the invoke key nor the isolation frame (E2E case 8 on both systems). Residuals R-1 to R-3 as in M2. |
| T9 | Path traversal and overwriting | Met | No command takes a path. Module file names are `FileStem`s; export writes only into a folder named from the project name under a folder picked in a native dialog, never through a link, and replaces only the files its manifest lists, with names checked again (see *Export*). The input file is chosen in a native dialog and must be a regular file. |
| T10 | Binary planting | Met, with the residual of §8.12 | Unchanged since M2. The terminals of *run in a terminal window* are looked for only in `/usr/bin` and `/bin`, never through `PATH`. |
| T11 | Environment tampering | Met | The compiler's environment is unchanged. A program in a terminal window of its own runs with the run environment, except under `gnome-terminal` (see TM-M3-3). |
| T12 | Runaway compiler or program | Met, with residuals | Several modules build one unit per invocation under the same limits. A program in a terminal window runs in its cgroup scope (Linux; no terminal without one) or its Job Object (Windows), except under `gnome-terminal` (TM-M3-3, R-10). Residual R-7 as in M2. |
| T13 | Malicious library pack | Not in M3 | Packs arrive in M4. |
| T14 | Debugger script execution | Not in M3 | The debugger arrives in M5. |
| T15 | Dependency compromise | Met, with a residual | As in M2; no new direct dependency (see *Dependencies*). Residual R-9; npm licences still have no gate (TM-M2-6). |
| T16 | CI or release compromise | Met for CI; releases not in M3 | As in M2. |
| T17 | Malicious update | Not in M3 | The updater arrives in M6. |

### The preview worker

The page starts the worker from `workers/core.worker-<hash>.js`, a module
script from the app's origin, through the Trusted Types policy
`b2c-core-worker`, whose `createScriptURL` accepts only that URL; script in
the page cannot start a `blob:` or `data:` worker (E2E case 8). The backend
adds `WORKER_CSP` (`default-src 'none'; script-src 'self'
'wasm-unsafe-eval'; worker-src 'none'`) to every JavaScript response of the
app's origin under `/workers/` (`add_worker_csp`, with unit tests for the
other platform's origin, other hosts, ports and schemes, other folders and
other content types); the consistency test compares it with 08 §8.8.

- **No IPC.** The worker's bundle has no `@tauri-apps` code, no `__TAURI`
  name, no IPC address and no `eval` outside end-to-end builds, and does
  not hold the embedded WebAssembly bytes (`vite/worker.test.ts`, a real
  build; CI runs it with `B2C_REQUIRE_WASM`). It gets the compiled
  `WebAssembly.Module` from the page. In the nightly at `ec63248` the probe
  read, on Windows, `{"eval":"blocked","request":"blocked","directives":
  ["connect-src","script-src"]}`, and on Linux
  `{"eval":"blocked","request":"failed","directives":[]}` (WebKitGTK raises
  no violation event in a worker, as 08 §8.8 says), while the page's own
  request to the endpoint, the control, was answered on both.
- **The protocol** (`protocol.ts`): every message carries version 1 and
  exactly its keys; a structured clone with any other prototype, a missing,
  extra or mistyped field, an ID that is not a positive safe integer, a
  negative or non-finite time, a message over 512 characters or a probe
  with an unknown directive is refused. The host ignores and logs what it
  refuses, without its text; the client replaces a worker that sends one.
  Requests are handled one at a time, and a trap replaces the worker's
  instance from the module it holds.
- **The scope index** is read by `ScopeIndex.parse` against the preview it
  came with (its content hash), with every index checked against the
  length of what it points into; an index that fails leaves the editor
  without a scope answer for that preview (`NO_SCOPE`) and is logged
  without project text. One field, the list of names,
  was checked by length only (TM-M3-1, fixed).
- **What the worker can reach**: the document the page sends and the
  core's answer; it runs no project code. A document that breaks the core
  traps the worker's instance, which is replaced; the backend parses again
  whatever is saved or built.

### Expression slots

A slot is stored as tokens (05 §5.4): `num`, `str`, `chr`, `op`, `kw`,
`text` (a draft's, only with `draft: true`) and `ref` (a symbol ID). The
editor's lexer replaces with placeholders the characters a project file
refuses (NUL, C0 controls but tab and newline, bidi controls, lone
surrogates). The backend trusts none of it: the parser refuses any `op`
outside the grammar, any `kw` but `true`, `false`, `static_cast` and the
library's closed table, any `text` token, and any draft; lowering turns a
number's text into a `NumLit` (or refuses it), a string's or character's
value into a `StrLit` or `CharLit`, a reference into its symbol, and a
cast's type into one of four types. The printer writes only `&'static`
generator text (`Printer::fixed`, whose `std::` shortening under a
`using namespace` works on that text alone), identifiers, file stems and
the encoded literals; no token text is written. `quick_line` and
`slot_parse` only answer the editor: the blocks a Quick Insert line becomes
are ordinary blocks, checked again on save and build.

The same seven payloads were put into one slot of a `print` block and
given to `b2c check` and `b2c generate`: a `num` token
`1;std::system("id");//` (`B2C-E0310`), a `kw` token `system` and one
`asm("nop")` (`B2C-E0440`), a `text` token without a draft, a `chr` token
`'); std::system("id"); //` and `op` `;` between two numbers (each an
error), and a `str` token `"); std::system("id"); //`, which is accepted and
printed as `"\"); std::system(\"id\"); //"`. Every case with an error
generated nothing. The suite already holds `injection-operator-token.b2c`;
the frontend fuzz target checks that every generated file has a plain name
and no raw control, bidi or invisible character, and runs the slot parser
on every slot.

### Modules and `use` blocks

Each module's files are named by `FileStem` (`[a-z][a-z0-9_-]{0,63}`, not
a Windows device name, not starting with `b2c`), or `module<N>` for a name
that is refused, taken or kept; the suite's module-name files (traversal,
absolute, device names, case clashes, tag characters, the most modules)
are unchanged and pass. *use header* holds a value of the header table;
*use module* names a module of the program, whose header the layout
includes once; *use namespace* names a standard namespace from its table
or a declared namespace, so no text of the project reaches an `#include`
or a `using namespace` directive.

### IPC commands

39 commands (36 in M2): 27 take a `request`, `app_subscribe` a channel,
and the 11 of R-2 none; all three new commands take a request.

- `project_export_dialog` takes a document and the handle, and returns
  whether it was cancelled, the folder's name (never its path) with hidden
  characters made visible, and a file count. The folder comes from a native
  dialog that starts in the project's folder; the replace question is a
  native dialog.
- `run_close_input` takes a run ID and ends the program's input (a pipe is
  closed; a terminal gets its end-of-file character).
- `run_input_file` takes the handle and `get`, `choose` (a native dialog)
  or `clear`, and returns the file's name only, cut to 100 characters with
  hidden characters made visible; the path stays in the backend until the
  app ends. `run_start` opens it read-only and refuses anything but a
  regular file (on Linux non-blocking, checked with `fstat` first), so a
  FIFO or device cannot hang or feed a run.
- `settings_update` gains booleans and closed enums only
  (`run.externalTerminal`, `appearance.theme`, `editor.blockLabels`,
  `editor.showAdvanced`), checked in the hook, the schema and the store.

Each passed the generated-file checks above. Script that took over the
webview can, as before, only do what the editor can: it can open the two
new native dialogs (one at a time) and switch programs to a terminal
window, which it gains nothing from.

### Export

`b2c_build::export` writes `src/`, `CMakeLists.txt`, `Makefile`,
`README.md` and `.b2c-export.json` into `<picked folder>/<name>`, where
`<name>` is the project name in lower-case ASCII letters, digits and `-`
(else the program's name, itself a checked stem). The picked folder is
canonicalised. A new folder must be missing or empty; a folder with other
files, a link, or another project's export is refused before any question.
The manifest read back is untrusted (the folder may have been copied):
at most 256 KiB and 1,024 entries, each path one of the three build files
or `src/<plain name>` (letters, digits, `_`, `-`, `.`, not starting with a
dot), unique ignoring case, hashes of 64 hex digits; a listed file is
replaced or removed only if it is a regular file whose content still has
the recorded hash, and no folder it writes into is a link. Each file is
written through a temporary file and a rename.

What a project controls in the build files: the program name (a checked
stem), the standard and GNU-extension choice (enums), the configurations'
switches (enums and booleans, mapped to the app's own flag lists) and the
defines: a name is an identifier and a text value is first encoded as a
C++ string (`StrLit`), so it has no raw newline or control character;
`#`, `;` and `$` are refused for an export (`B2C-T1019`); CMake gets the
define as a bracket argument and `make` as one single-quoted word with `$`
doubled and `#` escaped. Machine-only flags never reach an export.

Export is allowed in Restricted Mode: it writes files and runs nothing,
and what it writes is the generator's own text. Whoever then runs `make`
or `cmake` on it runs a restricted project's code outside the app's trust
gate, as they would compile any C++ they were given. With Raw C++ and
libraries (M4), an export will carry project text that the app does not
encode; this is an open item.

### Running in a terminal window, and the input file

On Linux the terminal is the first of a fixed list found in `/usr/bin` or
`/bin`, never through `PATH`; `x-terminal-emulator` is used only when it
leads to a terminal that keeps its window in its own process. It runs
`/bin/sh -c <constant script> blocks2cpp-run <folder> <status file>
<program> <args…>`: the folder, the status file, the program and the
project's arguments are positional parameters, never part of the script,
and every listed terminal takes the words after its command option as the
command's argv (a unit test passes `$(rm -rf ~)` through unchanged). The
status file is in a new owner-only folder and is read as a number. Without
a cgroup scope no terminal is used. On Windows the program is created with
`CREATE_NEW_CONSOLE` directly (no `cmd.exe`), suspended, put in its Job
Object and resumed. No new `unsafe` code was added since M2 (the
`b2c-process` sites of the M2 table are the ones there are).

`gnome-terminal`, used last, hands its window to `gnome-terminal-server`,
so the program runs outside the run's scope and the run's environment;
Stop then ends only the waiting client (TM-M3-3).

### Trusted Types trial

The E2E security jobs of nightly run 51230023694 at `ec63248` printed the
table for the security specs (the M2 open item). On both systems all 13
tests had the report-only policy active, and 12 saw **no violation**. The
worker test saw 9, of `require-trusted-types-for` and `worker-src`: these
are its own attacks (script in the page starting `blob:` and `data:`
workers with plain strings), which the policies must refuse, so they are
expected and are not app code. The M6 criterion should count violations of
the app's own code only. The Windows table, as the job printed it (the
Linux one is the same, row for row):

| Test | Platform | Violations | Directives | Report-only policy active |
| --- | --- | ---: | --- | --- |
| runs no script and shows the text literally in every view | win32 | 0 | — | yes |
| returns the project to Restricted Mode when a define changes in the file | win32 | 0 | — | yes |
| returns the project to Restricted Mode when trust.json is edited outside the app | win32 | 0 | — | yes |
| shows Restricted Mode again after Reload when a define changed outside the open project | win32 | 0 | — | yes |
| refuses blob: and data: workers, and the preview worker runs under its own policy | win32 | 9 | require-trusted-types-for, worker-src | yes |
| opens every file only in Restricted Mode, or not at all, and never starts a compiler | win32 | 0 | — | yes |
| shows a rejected file as not opened and an accepted one in Restricted Mode, and F5 builds nothing | win32 | 0 | — | yes |
| refuses build_start and run_start with restricted when called through the internal invoke | win32 | 0 | — | yes |
| drops commands that are not on the allowlist before the backend sees them (3) | win32 | 0 | — | yes |
| drops malformed messages of every command at the isolation hook (4) | win32 | 0 | — | yes |
| refuses oversized payloads, out-of-range sizes and forged IDs at the hook or in the backend (4) | win32 | 0 | — | yes |
| refuses messages sent around the isolation frame (3, 4) | win32 | 0 | — | yes |
| keeps the window on the app and opens no other window | win32 | 0 | — | yes |

### `unsafe` code and the weekly report

No `unsafe` block was added since M2 (`git diff d4dfafb` of
`crates/b2c-process` adds none; `b2c-core-wasm` still has only the glue
`#[wasm_bindgen]` generates). The weekly `cargo-geiger` job at `22c2532`
(run 50811386952) passed with a report for every crate, the first since
TM-M2-3's fix on `main`; the counts are in its job summary only, which
this review cannot read (TM-M3-2).

### Dependencies

No direct dependency was added since M2, in either ecosystem; versions
moved (among them `tauri` 2.12.5, `tauri-plugin-dialog` 2.8.3, `rfd` 0.16.1
for the plugin and 0.17.2 for the Windows trust dialog, `criterion` 0.8.2,
`proptest` 1.12.0, `rand` 0.10; `happy-dom` 21 and `pixelmatch` 8 for
tests). The lockfile went from 522 to 529 crates; the new transitive ones
(`alloca`, `borsh`, `borsh-derive`, `cfg_aliases`, `chacha20`,
`core_detect`, `page_size`, `static_vcruntime`) pass cargo-deny's
allowlist. `rfd` 0.17.2 has the printf call of TM-M2-9 only in its GTK
backend, which is not built for Windows; the Linux plugin's `rfd` is still
pinned to 0.16.1 by the test of TM-M2-9. `serde_json`'s `unbounded_depth`
is a feature of `b2c-core-wasm`'s and the fuzz crate's development
dependencies only (and of `cargo_metadata` in Tauri's build tools), so
neither the WebAssembly core nor the app's backend gets it. Across the 487
npm packages, `pnpm licenses list` finds the licences of M2's list (MIT
422, Apache-2.0 21, ISC 13, BSD-2-Clause 9, BSD-3-Clause 7, MPL-2.0 4, and
the same single ones); the production set is MIT, Apache-2.0,
`Apache-2.0 OR MIT`, BSD, ISC, MIT-0 and 0BSD.

### Files and paths a program may touch (M3-D3)

Decided by the owner (next-steps §3.3): a program may touch any path its
blocks name, as the user who runs it; the editor offers relative paths
under the project folder. This is 08 §8.14's first residual (a trusted
program is fully privileged), unchanged: the blocks only read and write
the file a block names, and none deletes, lists or creates folders until
M4's filesystem pack and its threat review (07 §7.6.2).

### Findings

**TM-M3-1 (informational): the scope index's names were checked by count
only.** Fixed in this review (`3568237`).

- *What:* `ScopeIndex.parse` checked every index of the worker's scope
  index against the list it points into, but read the list of names only
  for its length. A name that is not a text made the parse fail with a
  `TypeError` instead of the documented protocol error.
- *Effect:* none beyond the error's kind: `scopeOf` catches any error, logs
  it without project text and leaves the preview without a scope answer,
  as for any unreadable index, and only a worker the page started can send
  one.
- *Fix:* `parse` refuses a list of names that holds anything but texts
  (`a name is not a text`); two cases in
  `packages/b2c-core-wasm/test/scopeIndex.test.ts` (it failed before the
  fix).

**TM-M3-2 (low): the weekly `cargo-geiger` reports are not kept anywhere
durable.** Fixed in this review (`06e26ec`); the first weekly run with the
fix is still to come.

- *What:* TM-M2-3 made the job keep a report for every crate, but only in
  the job summary, which expires with the run and cannot be read through
  the API, the same gap TM-M2-4 closed for the Trusted Types tables. This
  review can confirm that every crate was reported at `22c2532`, not what
  the counts were.
- *Fix:* the job uploads the reports as the artifact `geiger-reports`,
  kept for 90 days, whether or not cargo-geiger failed for a crate.

**TM-M3-3 (low): under `gnome-terminal` a program runs outside the app's
containment, and the specification does not say so.** Fixed on 2026-12-27
(`12ff9b6`), by the owner's decision.

- *What:* decision W3-D9 (w3-export-run.md) uses `gnome-terminal --wait`
  last, and `external.rs` documents that it hands the window to
  `gnome-terminal-server`, so the program is neither in the run's cgroup
  scope nor started with the run's environment. 07 §7.6.2 says instead that
  "the terminal is in the run's cgroup scope, so Stop ends it and the
  program", and 08 §8.14's list of residuals has no item for it.
- *Scenario:* on a GNOME desktop with no other listed terminal, a student
  turns on *Run in a terminal window* and runs a program that loops; *Stop*
  ends the waiting `gnome-terminal` client and the console reports the run
  ended, while the program keeps running in its window, outside the
  scope's limits, until the window is closed. Only trusted
  projects run, and the setting is the user's own.
- *Proposed:* say it in 07 §7.6.2 and add it to 08 §8.14 item 3, or show
  in the run status that the containment is the terminal's; accepted here
  as R-10 until then.
- *Fix:* the owner amended W3-D9 to drop `gnome-terminal`: `external.rs`
  no longer lists it, so every terminal used keeps the program in the run's
  scope, and a machine with none of the others gets `noExternalTerminal`; a
  unit test checks it is never chosen (it failed before the fix), and 07
  §7.6.2 says it is not used.

No finding of this review is a vulnerability that a project file, a
clipboard payload or a web page can exploit.

### Accepted residuals

Carried from M2, re-checked at `87bda98`:

- **R-1** (§8.12, T5 and T8): Tauri (2.12.5) still parses an IPC message
  body before the handler checks its size. Holds.
- **R-2** (§8.12, T8): the 11 argument-less commands can still be called
  around the isolation frame; M3 added none. Holds; checked nightly (the
  security spec *refuses messages sent around the isolation frame*, green
  at `ec63248`).
- **R-3** (§8.3.1, T2 and T8): `build_start` builds the document the
  editor sends, so a *created here* handle could build a document copied
  from a restricted project. M3 builds no Raw C++ and encodes defines, so
  it still gains nothing. Must be decided before M4.
- **R-4** (§8.12, T10): unchanged. Holds.
- **R-5**: as in M2; `settings_update`'s new fields are booleans and enums,
  and the new writes (`project_export_dialog`, `run_input_file`) each need
  a native dialog. Holds.
- **R-6** (§8.1): unchanged; the new status folder of a terminal run is
  owner-only. Holds.
- **R-7** (§8.14): unchanged; a terminal window is used only with a cgroup
  scope, except as R-10 says. Holds.
- **R-8** (§8.8): unchanged; the worker adds nothing a remote inspector
  could not already reach. Holds.
- **R-9** (T15): unchanged. Holds.

New in M3:

- **R-10** (§8.14, T12; TM-M3-3): a program run in a terminal window under
  `gnome-terminal` is outside the run's scope, limits and environment, and
  outlives *Stop* until its window is closed. Accepted with the owner's
  W3-D9 until the specification states it. Closed (2026-12-27): fixed with
  TM-M3-3 in `12ff9b6`.
- **R-11** (§8.3, T2): export is allowed in Restricted Mode, so a
  restricted project's C++ can be built outside the app by whoever runs
  `make` or `cmake` on the export. Accepted for M3, where the export holds
  only generated text and encoded defines.

### Open items for the M4 review

- R-3: decide whether `build_start` on a *created here* handle must ask for
  trust, before Raw C++ blocks exist.
- Pasting Raw C++ blocks into a trusted project, which the in-app edit rule
  of §8.3 would then trust on the next save (carried from M2).
- Export with Raw C++ and library packs (R-11): whether a restricted
  project may be exported, and what the export's README says, once project
  text reaches the build files or the sources unencoded.
- TM-M3-3: the specification's text for `gnome-terminal`, or a change to
  how it is used (done: fixed in `12ff9b6`).
- The first weekly `cargo-geiger` artifact (TM-M3-2), read into that entry.
- A nightly run of the `quick_line` fuzz target (added after `ec63248`).
- TM-M2-6, the npm licence gate, still open.
- M4's filesystem pack and its threat review (M3-D3).

## M2: desktop editor MVP

- **Date:** 2026-10-15.
- **Commit:** `d4dfafb` on branch `ccr-01f82d9b-v70u20`, after wave W5 of
  the M2 polish wave; the review is the plan's item W7-3.
- **Previous review:** none; this is the first recorded review. M0 and M1
  were reviewed in the adversarial reviews of their waves, which left no
  record of this form.

### Scope

New in M2, and therefore reviewed in full:

- the IPC surface: the 36 commands of `crates/b2c-ipc`, their adapters in
  `apps/desktop/src-tauri/src/commands`, the isolation hook and the allowlist
  generated from the command table, the capability and the generated
  permissions, and the Content Security Policy;
- `settings_update` with its `ui.layout` part (polish item W3-4);
- the app's current directory, `<cache>/cwd`, and where the native dialogs
  start (W3-10 and its review fix);
- block upgrades when a document is loaded (W4-1);
- copy and paste through the validated clipboard format;
- `unsafe` code in `crates/b2c-process`;
- the stores of `crates/b2c-store`: file modes, atomic writes, `trust.json`
  and the recovery snapshots;
- the Trusted Types trial;
- the licences of the dependencies added since M1 (`43a1389`, the last
  commit of M1).

Checks run for this review, at `d4dfafb` unless the fix below is named:

| Check | Result |
| --- | --- |
| `cargo deny --locked check licenses bans sources` (cargo-deny 0.20.2) | `bans ok, licenses ok, sources ok`; duplicate versions only warn |
| CI at `d4dfafb`: cargo-deny with advisories, `pnpm audit`, gitleaks, CodeQL, OSV-Scanner | all green |
| `pnpm licenses list --json -r` (all 484 npm packages, development ones included) | no copyleft-only licence; see below |
| `cargo test -p b2c-ipc --features ts` (the decoder, the schemas, and the generated allowlist, samples and TypeScript types against the command table) | all pass |
| `pnpm --filter @blocks2cpp/desktop run test:isolation` (the isolation hook) | 31 tests pass |
| `cargo test -p b2c-store`, with the fix of TM-M2-1 | all pass |
| Desktop workflow at `d4dfafb`: end-to-end tests on Linux and Windows | green |
| Nightly at `bee5c0a` (2026-10-14): E2E security tests | Linux green; Windows did not start (see TM-M2-5) |
| Nightly at `3f6f608` (2026-10-15, run 38787205549, dispatched by hand): E2E security tests | Linux and Windows green; Windows 31 passed in 7 files (TM-M2-5 closed) |
| Desktop workflow at `7e8fcc7` (run 38799106518): the Trusted Types trial | 48 tests on each system, no violation, policy active in all (TM-M2-4 closed) |
| Weekly `cargo-geiger` report (runs at `205ab1d` and `9e9bd35`) | no report: the job counted every crate as failed (TM-M2-3) |
| `cargo geiger` 0.13.0, run locally as the weekly job runs it, for `b2c-process` and `b2c-app` | reports written, exit status 1 (TM-M2-3); numbers below |
| Dependency and advisory check of 2026-10-24 at `095e62b`: `cargo deny --all-features --locked check` with a fresh advisory database, `pnpm audit`, the plugin's `rfd` read against its GTK 3 source | `cargo deny` ok; `pnpm audit` reports only GHSA-834v-8h66-3h79 (`happy-dom`, dev only, a dated exception until its fix is old enough); the printf format of TM-M2-9 |

The desktop crate (`blocks2cpp-desktop`) was read, not built, for this
review.

### Threats

Status of each threat of §8.12 in M2. *Met* means every mitigation the table
names for it is implemented and tested; *not in M2* means the feature the
threat needs does not exist yet.

| ID | Threat | M2 | Evidence and notes |
| --- | --- | --- | --- |
| T1 | Code runs on project open | Met | Opening never builds or runs. Trust is evaluated on open, reload and restore, after the §5.6 limits and after block upgrades, which keep the security hash. E2E security case 1 opens every file of `tests/security/projects` and sees no compiler start. |
| T2 | Code runs at compile time | Met | `build_start` and `run_start` refuse a restricted project in the backend (`b2c-app/src/build_run.rs`; E2E case 2). No flags in projects. M2 has no Raw C++ block, so a document with one has an error and is never built. The *created here* handle is open for M4 (§8.3.1). |
| T3 | Injection through block text | Met | The typed encoders of M1 are unchanged. Parked blocks are never generated (ADR-0012); a property test shows they never change the C++. |
| T4 | Hidden code | Met | Encoders unchanged since M1; the code panel and the block fields show invisible and bidi characters as placeholders. |
| T5 | Parser denial of service | Met, with a residual | The strict loader's limits apply to files, IPC documents (size checked before parsing) and clipboard payloads. An upgraded document is checked against the limits again. Residual: Tauri parses an IPC body before the handler (§8.12, accepted). |
| T6 | Prototype pollution | Met | The isolation hook refuses `__proto__`, `constructor` and `prototype` keys and anything but plain objects; the backend schema refuses the same keys; `freezePrototype` is on; the WASM core builds fresh typed objects. |
| T7 | XSS in the webview | Met, with a residual | Text-only rendering, the CSP of §8.8 (checked by `src-tauri/tests/consistency.rs`), ESLint bans; E2E case 5. Residual: webview engine bugs. Trusted Types are only in trial (see below). |
| T8 | IPC abuse after XSS | Met, with residuals | See *IPC commands*. Residuals: bodies parsed by Tauri before the handler, argument-less commands reachable around the isolation frame (§8.12), and `build_start` on a *created here* handle (§8.3.1, M4). |
| T9 | Path traversal and overwriting | Met | No command takes a path (opaque `ph_`, `rc_`, `sn_`, `bd_`, `rn_`, `tc_` IDs). Files come from native dialogs or backend locations; writes refuse links at the target and replace a link at the `.bak`. |
| T10 | Binary planting | Met, with the residual of §8.12 | W3-10: the app works in an empty owner-only `<cache>/cwd`; discovery excludes the cache, the current directory and the open projects' folders; the build-time check and *Choose g++ manually…* use the same rule. Residual as §8.12 states (a home-folder or root project's subfolders). |
| T11 | Environment tampering | Met | The compiler's environment is allowlisted (M1, in the mutation scope). |
| T12 | Runaway compiler or program | Met, with the residual of §8.14 | Time, memory, process and output limits; Job Objects on Windows, cgroup v2 scopes or the RSS watchdog on Linux; Stop kills the tree. Residual: without cgroups a daemonising program can outlive Stop. |
| T13 | Malicious library pack | Not in M2 | Packs arrive in M4. |
| T14 | Debugger script execution | Not in M2 | The debugger arrives in M5. |
| T15 | Dependency compromise | Met, with a residual | Lockfiles, pnpm's 7-day minimum release age and build-script allowlist, cargo-deny, OSV-Scanner, `pnpm audit`, Dependabot, the per-dependency justification in the developer guide's [dependency table](../developer-guide/dependencies.md). Residual: Cargo has no tool-enforced minimum release age (it is checked by hand). |
| T16 | CI or release compromise | Met for CI; releases not in M2 | Actions pinned by SHA, `permissions: {}` by default, zizmor, Scorecard, gitleaks. Signing, protected release environments and attestations come with releases (M6). |
| T17 | Malicious update | Not in M2 | The updater arrives in M6. |

### IPC commands

The command table (`crates/b2c-ipc/src/commands.rs`) is the single source of
the TypeScript client, the isolation allowlist and its samples, and is
compared by `src-tauri/tests/consistency.rs` with the handler list, the
capability and the generated permission files. Of the 36 commands, 11 take
no arguments (`app_info`, `app_quit`, `project_open_dialog`, `recent_list`,
`recovery_list`, `toolchain_list`, `toolchain_rescan`,
`toolchain_add_dialog`, `toolchain_setup_info`, `build_cache_clear`,
`settings_get`), `app_subscribe` takes only a channel, and 24 take a
`request`.

Each request passes three checks that can only refuse:

1. the isolation hook (`src-tauri/isolation/validate.js`): the command name,
   the exact message and argument keys, plain objects only, no reserved key
   at any depth, string lengths (UTF-16 units), base64 alphabet and decoded
   size, ID formats, integer ranges and enum values;
2. `b2c_ipc::decode` in the backend: the same schema (exact keys, `null` is
   not an absent key, UTF-8 sizes), then serde with `deny_unknown_fields`,
   then the request's own `validate` (base64 contents, ranges again);
3. the backend services: 32 open projects, 8 programs, one dialog at a time,
   one `trust_grant` per project every 2 s, 200 `run_input` calls and 1 MiB
   per second, documents parsed by the strict loader after a size check.

What the requests carry: opaque IDs (`ph_`, `rc_`, `sn_`, `bd_`, `rn_` with
32 hex digits, `tc_` with 16), project documents (at most 33,554,432 units in
the hook and 32 MiB in the backend), program input (base64 of at most 64 KiB),
terminal sizes (2–1000 × 1–1000), `run_ack`'s sequence number (up to
2⁵³ − 1), closed enums (`template`, `config`, `linkId`, `onErrors`) and the
settings patch below. No request carries a path, a URL, a flag or a command.

The capability (`capabilities/main-window.json`) applies to the `main`
window only and lists one `allow-<command>` per command and nothing else: no
`core:*`, dialog, fs, shell, http, process or opener permission. The dialog
plugin is registered from Rust; it depends on `tauri-plugin-fs`, which is
compiled in but never registered, so the dialog plugin's scope extension has
nothing to extend and the webview can call neither plugin. The CSP in
`tauri.conf.json` is the one of §8.8; `withGlobalTauri` is off,
`freezePrototype` on, and `dangerousDisableAssetCspModification` covers
`style-src` only. Navigation is limited to this platform's app origin and new
windows are denied (`src-tauri/src/window.rs`; E2E case 6).

The generated files are current: `cargo test -p b2c-ipc --features ts`
compares the allowlist, the samples and `packages/ipc-types` with what the
command table generates, and it passed.

### `settings_update` and `ui.layout`

`settings_update` takes a partial patch of `codeStyle`, `run`, `console` and
`ui.layout`; `toolchain`, `newProject` and `buildCache` cannot be changed
over IPC. Each layout value is an integer in its range (toolbox 160–1200,
C++ dock 200–960, bottom dock 96–720) or a boolean, checked in the hook, in
the backend schema, again in `SettingsPatch::validate` and again in the
store's `update`; unknown keys are refused at every level. When the file is
read, each value is checked on its own and an invalid one is reset with a
notice. The values only size the layout, as numbers in CSS. The nightly
IPC-abuse test builds its generic cases from the generated samples, so
`settings_update` with its `ui` part gets them end to end (extra and reserved
keys, a missing or malformed request, each top-level field of another type).
Since TM-M2-7 was fixed, when the review was merged, it also sends an unknown
field, a `constructor` key and each field of another type inside every
nested object of the request: `codeStyle`, `run`, `console`, `ui` and
`ui.layout`. Only out-of-range sizes are still tested in unit tests alone,
the hook's (`isolation-tests/validate.test.js`) and the backend's (`b2c-ipc`,
`b2c-store`): a mutation changes a value's type, never its range.

Every update writes the whole `settings.json` (at most 1 MiB, `0600`,
atomic). There is no rate limit: the 500 ms batching is the frontend's.
Script that took over the webview could make the app rewrite the file in a
loop; that costs disk writes, which it can cause in larger amounts with
`project_save` or `recovery_save`, and is accepted (R-5).

### The current directory and the dialogs' start folders

At start the desktop app makes `<cache>/cwd` its current directory
(`enter_working_folder` in `src-tauri/src/lib.rs`): created owner-only one
level at a time without following links (`b2c_store::ensure_private_dir`),
refused if it is a link or a file, and never written to. The cache root comes
from absolute `XDG_CACHE_HOME`/`HOME` or `LOCALAPPDATA` values without `..`
parts. If entering it fails, the app keeps its start folder and discovery
still excludes that folder. On Windows the DLL search order is restricted
before anything else runs, so the current directory never supplies a DLL.

The project dialogs start in the project's own folder, else the documents or
home folder (`project_start_folder`), never in `<cache>/cwd`; on Windows only
the project's folder is passed. *Choose g++* starts in `/usr/bin` or the
system drive's root with no file chosen, and the backend refuses a compiler
in an open project's folder or the cache before running it. The suggested
file name of *Save as* is made from the project name with only letters,
digits, space, `-`, `_` and `.`, trimmed, never a Windows device name
(`b2c_store::project_file::is_device_name`, the rule the project file's
path checks use, which includes `COM¹`–`COM³` and `LPT¹`–`LPT³`; TM-M2-8).

### Block upgrades on load

`b2c_catalog::upgrade_document` runs after the strict loader has applied the
§5.6 limits and before trust is evaluated: in `load_file` (open, open recent,
reload), in `recovery_restore`, in the WASM `load` and `paste_prepare`, and in
`resolve`. Each upgraded block is checked against the limits again; the whole
document is then checked once more, and if its security hash or security
summary changed, or it no longer loads, every upgrade of the document is
undone and each upgraded block reports `B2C-E0603`. Trust is therefore
evaluated on a document whose security hash equals the file's
(§8.3.1). `upgrade.rs` is in the resolve fuzz target and in the
mutation-testing scope.

### Copy and paste

The clipboard carries the canonical payload as
`application/x-blocks2cpp+json` and the C++ as `text/plain`, through the
webview's own `copy`, `cut` and `paste` events; there is no clipboard
plugin and no IPC command. Only the custom type is read back, at most
32 MiB + 1 units, and it is never parsed in TypeScript: the WASM core's
`paste_prepare` loads it with the strict clipboard loader (the §5.6 limits,
no duplicate keys, `B2C-E0138` for anything that is not clipboard data),
gives every block a fresh ID, upgrades it, and
binds its references by name in the target's scope. The result becomes
Blockly blocks, whose text is rendered as text. Whatever the editor then
saves or builds is parsed again by the backend. The WASM core is not a trust
boundary for the backend; a payload that breaks it only harms the page that
pasted it. Pasted blocks keep a reference whose symbol ID the target declares
with the same kind (projects made from one template share IDs); that is a
correctness matter, documented in `crates/b2c-core-wasm/src/clipboard.rs`.

### `unsafe` code

`unsafe_code` is `forbid` in every crate through the workspace lints, except
two crates at `deny`: `b2c-process`, where only the modules `os`, `platform`
and `pty` and three Windows test files allow it, and `b2c-core-wasm`, where
only the glue that `#[wasm_bindgen]` generates contains it (no hand-written
`unsafe`; `forbid` could not be lifted for the generated code). This review
corrected §8.9, which said `forbid` everywhere else. `b2c-process` denies
Clippy's `undocumented_unsafe_blocks`, so each of its 46 `unsafe` sites
carries a `SAFETY` comment. All were read:

| File | Sites | What they call | Justification (from the `SAFETY` comments, checked) |
| --- | --- | --- | --- |
| `os/windows.rs` | 3 | `MoveFileExW` (`atomic_replace`), `SetDefaultDllDirectories` (`harden_dll_search`), `ShellExecuteW` (`open_https_url`) | NUL-terminated UTF-16 strings owned by the function and alive for the call; valid flag combinations; no caller memory written. `open_https_url` validates the URL before the call (§8.7). |
| `platform/create.rs` | 16 | `CreateProcessW` with an extended startup list, `InitializeProcThreadAttributeList` (twice), `UpdateProcThreadAttribute` (in the `unsafe fn AttributeList::set`, whose contract the callers state), `DeleteProcThreadAttributeList`, `CreatePipe`, `SetHandleInformation`, `DuplicateHandle`, `ResumeThread`, `TerminateProcess`, `WaitForSingleObject`, `GetExitCodeProcess`, and `OwnedHandle::from_raw_handle` for each new handle | Buffers sized by the first `InitializeProcThreadAttributeList` call and pointer-aligned; the attribute list and the values it points to outlive the process creation; each handle is valid, owned once and closed once by `OwnedHandle`. |
| `platform/windows.rs` | 18 | Job objects (`CreateJobObjectW`, `SetInformationJobObject` twice, `AssignProcessToJobObject`, `TerminateJobObject`), the job's completion port (`CreateIoCompletionPort`, `GetQueuedCompletionStatus`), resuming a suspended process's thread (`CreateToolhelp32Snapshot`, `Thread32First`, `Thread32Next`, `OpenThread`, `ResumeThread`), the handle list of a captured run, `GetStdHandle`, and `from_raw_handle` for the job, port, snapshot and thread | Results checked against null or `INVALID_HANDLE_VALUE` before use; information structures initialised and sized exactly; the completion port's "overlapped" value is a process ID and never dereferenced; the standard input handle is duplicated, never closed. |
| `platform/unix.rs` | 1 | `Command::pre_exec` with `prlimit64(RLIMIT_AS)` | Between `fork` and `exec` only one system call through rustix's raw backend, no allocation or locks, a `Copy` limit computed before the fork; lowering a limit needs no privilege. |
| `pty/unix.rs` | 3 | `Command::pre_exec` (`setsid`, `TIOCSCTTY`), `libc::signal` and `sigemptyset` with `pthread_sigmask` | Only async-signal-safe functions in the child; the child has one thread; errors are built without allocating. Resets ignored signals so Ctrl+C and Stop work. |
| `pty/windows.rs` | 5 | `CreatePseudoConsole`, `ResizePseudoConsole`, `ClosePseudoConsole`, and the pseudo-console and handle-list attributes | The console handle is passed as the attribute's value, as documented; the console stays open until the process is created and is closed once, on drop. |

No site was found whose comment does not hold.

`cargo geiger` 0.13.0, run locally on Linux (the host target only, so the
Windows code counts as present but unused): `b2c-process` uses 8 of the 168
`unsafe` expressions in its source and has 1 `unsafe` method (the
attribute-list setter); its dependencies `libc`, `rustix`, `errno` and
`linux-raw-sys` hold the rest of its tree's `unsafe`. The whole backend tree
below `b2c-app` uses 132 of 635 `unsafe` functions, 5,836 of 33,456
expressions, 29 of 851 impls, 2 of 32 traits and 231 of 2,757 methods, all
in third-party crates except `b2c-process`. The other workspace crates of
that tree have no `unsafe`; the tool marks them "missing
`#![forbid(unsafe_code)]`" only because it looks for the attribute in the
source, while the workspace sets the lint in `Cargo.toml`.

### The stores

- **Folders** are created one level at a time, `0700`, never through a link;
  the store's own folder must be a real folder, and is made `0700`, which
  fails unless the user owns it.
- **Atomic writes** (`b2c_store::atomic`): a temporary file in the same
  folder, created exclusively with a random name, written, synced and renamed
  over the target (`MoveFileExW` with write-through on Windows, `rename` and a
  directory sync on Linux). A link or folder at the target is refused; a link
  at the `.bak` is replaced, never followed; the previous version is opened
  without blocking and compared with what was inspected, so a FIFO swapped in
  cannot hang a save. Machine-local files (settings, recent list, trust,
  toolchains, build manifests) and recovery snapshots are `0600`, also when an
  older file was wider.
- **Project file modes** (decision Q13, 10 §10.3; D16(6) of the polish plan):
  a new project file must get the user's default mode, `0666` less the umask.
  The code gave it `0600` (TM-M2-1, fixed by this review); a saved project
  keeps its mode, and so does its `.bak`.
- **`trust.json`** is read with a 4 MiB bound and only as a regular file; a
  missing, oversized or invalid file trusts nothing. Changes are serialised
  across app instances by an exclusive lock on a `0600` lock file. Only the
  backend writes it, in the three cases of §8.3.1.
- **Recovery snapshots** live in the owner-only recovery folder, one folder
  per running instance under an exclusive lock; documents and metadata are
  written as pairs that a crash cannot split, read with bounds and validated
  strictly; a snapshot restores as trusted only under the rules of §8.3.1,
  and in Restricted Mode when its recorded path now resolves elsewhere.
- **Logs** are `0600` in a `0700` folder, rotated at 5 × 5 MiB, and hold no
  project content; paths appear at debug level only.

### Trusted Types trial

The backend adds `Content-Security-Policy-Report-Only: require-trusted-types-for
'script'` to the app's own HTML in every build
(`add_trusted_types_report_only` in `src-tauri/src/window.rs`), and the E2E
jobs of `desktop.yml` and `nightly.yml` write each test's violation count, its
directives, and whether the policy was active, to their job summaries and
logs.

The summaries were at first only GitHub Actions job summaries, which this
review could not read and which expire with the run; the job logs of the
nightly at `3f6f608` do not hold the table either. Since `7e8fcc7` the E2E
jobs print it to the log too and keep `trusted-types.jsonl` and
`trusted-types.md` as an artifact for 90 days (TM-M2-4).

**Result at `7e8fcc7`** (Desktop workflow run 38799106518, 2026-10-15): the
48 tests of its E2E jobs (the flows, the exit test and the visual diff; the
security specs run in the nightly) saw **no violation** on WebView2
(`windows-2025`), and the report-only policy reached the page in every one
(the probe's deliberate HTML-sink call was reported). The Linux job
(`ubuntu-24.04`, WebKitGTK) gave the same table, row for row. The trial
never fails a test and stays report-only; this is the first recorded result
toward the roadmap's enforcement criterion (M6: no violations on WebView2
for a milestone). The Windows table, as the job printed it (one test name is
cut short by the report):

| Test | Platform | Violations | Directives | Report-only policy active |
| --- | --- | ---: | --- | --- |
| wraps the statement an if from the toolbox is dropped on, in one undo step | win32 | 0 | — | yes |
| wraps a loop’s statements from the top of its body | win32 | 0 | — | yes |
| shows a second run below the first, after a New run line | win32 | 0 | — | yes |
| fits the terminal inside its box at three dock heights, and nothing around it scrolls | win32 | 0 | — | yes |
| scrolls a header taller than the smallest dock by itself, to its buttons | win32 | 0 | — | yes |
| brings a new run into view after scrolling up, and Clear empties it once the program has ended | win32 | 0 | — | yes |
| scrolls back with the wheel while a program prints, and stays there | win32 | 0 | — | yes |
| deletes it anywhere over the categories and the open block list, at any height, after each rebuild | win32 | 0 | — | yes |
| snaps a block dropped off its connection into an empty C-block at 90 % and at 52 % | win32 | 0 | — | yes |
| deletes only the dragged block dropped on the toolbox or the trash can while a place is previewed, and Ctrl+Z brings it  | win32 | 0 | — | yes |
| is assembled from the Empty template, built with F5, played to "Correct!" and stopped | win32 | 0 | — | yes |
| shows a program that prints more than 8 KiB at once in the console (channel fetch) | win32 | 0 | — | yes |
| leaves the canvas 200 px and shows the C++ dock at 800 × 560 | win32 | 0 | — | yes |
| leaves the canvas 200 px and shows the C++ dock at 1024 × 700 | win32 | 0 | — | yes |
| leaves the canvas 200 px and shows the C++ dock at 1028 × 749 | win32 | 0 | — | yes |
| leaves the canvas 200 px and shows the C++ dock at 1280 × 800 | win32 | 0 | — | yes |
| widens the toolbox’s flyout with its splitter, keeping the blocks clear of it | win32 | 0 | — | yes |
| keeps the toolbox’s width and the docks after a restart | win32 | 0 | — | yes |
| lists the variables in scope in the ask and getter menus | win32 | 0 | — | yes |
| refuses a text block in repeat (10) times, where a number connects | win32 | 0 | — | yes |
| selects the block of the C++ line that is clicked | win32 | 0 | — | yes |
| drags a block from every toolbox category | win32 | 0 | — | yes |
| keeps the chosen category selected at every zoom level | win32 | 0 | — | yes |
| draws the main menu above the toolbox, where Close project works at its left edge | win32 | 0 | — | yes |
| leaves the canvas 200 px beside the toolbox at the Windows runner’s size | win32 | 0 | — | yes |
| draws the Debug/Release drop-down readable and no taller than the buttons | win32 | 0 | — | yes |
| zoom in twice, then show all blocks at the same zoom, then reset to 100 % | win32 | 0 | — | yes |
| zoom from the keyboard on the canvas, say the new zoom, and come next in the Tab order | win32 | 0 | — | yes |
| shows the skipped marker for 10,000,000 lines and keeps the editor responsive | win32 | 0 | — | yes |
| keeps the editor responsive and stops a program that floods the console within 5 s | win32 | 0 | — | yes |
| renames, saves to the same file, and reopens from the recent list with the new name | win32 | 0 | — | yes |
| undoes a block move with Ctrl+Z outside the canvas, and redoes it with Ctrl+Y | win32 | 0 | — | yes |
| lets Run go ahead with a print left loose on the canvas | win32 | 0 | — | yes |
| opens a copied example restricted, trusts it through the dialog and revokes the trust | win32 | 0 | — | yes |
| reloads the changed file, keeps mine with Save as, and offers only Keep mine for a deleted file | win32 | 0 | — | yes |
| restores the autosaved blocks after the app was killed | win32 | 0 | — | yes |
| leaves the toolbox as it is: Variables lists every variable of the module | win32 | 0 | — | yes |
| shows the exit code of exit_code.b2c | win32 | 0 | — | yes |
| shows the 07 §7.6.4 text for a Release program that divides by zero | win32 | 0 | — | yes |
| shows the platform install command without g++, and Rescan finds g++ once it is back | win32 | 0 | — | yes |
| keep main’s variables in the toolbox and in their own menus | win32 | 0 | — | yes |
| copies, pastes and cuts blocks with the keyboard | win32 | 0 | — | yes |
| applies indent width 2 to the C++ panel at once and keeps it after a restart | win32 | 0 | — | yes |
| stops an endless loop with the console button and with Shift+F5 | win32 | 0 | — | yes |
| builds with Ctrl+B, finds nothing to rebuild, and runs a program that reads input | win32 | 0 | — | yes |
| runs a countdown whose change block has -1 typed into it | win32 | 0 | — | yes |
| opens a saved project with the same blocks, and saves it again byte for byte | win32 | 0 | — | yes |
| draws the guessing game as this system’s baseline does | win32 | 0 | — | yes |

### Licences of dependencies added since M1

Every Cargo dependency passes cargo-deny's allowlist
(`deny.toml`: Apache-2.0, BSD, BSL-1.0, CC0-1.0, CDLA-Permissive-2.0, ISC,
MIT, MIT-0, MPL-2.0 for unmodified dependencies, Unicode-3.0, Zlib). The
lockfile grew from 478 to 522 crates. The direct dependencies added since
M1:

| Crate | Version | Licence | Where |
| --- | --- | --- | --- |
| `getrandom` | 0.4.3 | MIT OR Apache-2.0 | `b2c-ipc`, `b2c-store` |
| `tracing` | 0.1.44 | MIT | `b2c-build`, `b2c-app`, the desktop app |
| `tracing-subscriber` | 0.3.23 | MIT | the desktop app |
| `tauri-plugin-dialog` | 2.8.1 | Apache-2.0 OR MIT | the desktop app |
| `rfd` | 0.16.0 | MIT | the desktop app, Windows only |
| `notify` | 8.2.0 | CC0-1.0 | `b2c-app` |
| `libc` | 0.2.190 | MIT OR Apache-2.0 | `b2c-process`, Unix only |
| `wasm-bindgen` | 0.2.129 | MIT OR Apache-2.0 | `b2c-core-wasm` |
| `ts-rs` | 12.0.1 | MIT | `b2c-ipc`, feature `ts` only (never in an app build) |
| `criterion` | 0.7.0 | Apache-2.0 OR MIT | `b2c-core-wasm`, development only |

The npm direct dependencies added since M1 are listed with their licences in
the [dependency table](../developer-guide/dependencies.md): the shipped ones (`zustand`, three `@radix-ui`
packages, five CodeMirror and Lezer packages, `@xterm/xterm`,
`@xterm/addon-fit`, `@blockly/continuous-toolbox`) are MIT or Apache-2.0.
Across all 484 npm packages, development ones included, `pnpm licenses list`
found MIT (419), Apache-2.0 (21), ISC (13), BSD-2-Clause (9), BSD-3-Clause
(7), MPL-2.0 (4: `axe-core` and `eslint-plugin-no-unsanitized` for tests and
lint, `lightningcss` and its Linux binary in the build), `Apache-2.0 OR MIT`
(3), and one each of
0BSD, BlueOak-1.0.0, CC0-1.0, MIT-0, `MIT AND Zlib`, PSF-2.0/Python-2.0
(`argparse`) and `MIT OR GPL-3.0-or-later` (`jszip`, a development
dependency of `selenium-webdriver`, used under MIT). The production set
(`pnpm licenses list --prod`) is MIT, Apache-2.0, `Apache-2.0 OR MIT`, BSD,
ISC, MIT-0 and 0BSD. Unlike Cargo, npm has no licence gate in CI (TM-M2-6).

### Findings

**TM-M2-1 (low): new project files were owner-only, against decision Q13.**
Fixed in this review.

- *What:* the owner decided on 2026-10-10 (Q13 in 10 §10.3; D16(6) of the
  polish plan) that a new project file gets the permissions any new file of
  the user gets. `write_atomic_keeping_mode` created it `0600`, and neither
  05 §5.10 nor 08 §8.6 said what a new project's mode is (polish plan §5
  items 41 and 55 had not been applied).
- *Scenario:* under the usual umask `022`, a student saves a new project into
  a folder shared with a class group; the file is `0600`, so the teacher's
  account cannot open it, while a file the student copies there is `0644`.
  Nothing becomes more exposed than the user's own umask allows.
- *Fix:* `crates/b2c-store/src/atomic.rs` creates the temporary file of a
  new project with mode `0666`, which the system narrows by the umask, and no
  longer resets it; a replaced project keeps its mode; machine-local files
  and recovery snapshots stay `0600`. 05 §5.10 and 08 §8.6 now say so.
  Tests: `atomic::tests::projects_keep_their_mode_and_new_ones_get_the_users_default`
  and `tests/store.rs`'s
  `machine_local_files_become_owner_only_and_projects_keep_their_mode`
  compare a new project's mode with that of a file created the ordinary way;
  both failed before the fix (umask `022`: `0600` against `0644`).

**TM-M2-2 (informational): spec text that no longer matched the code.**
Fixed in this review.

- §8.9 said `unsafe_code` is forbidden everywhere except `b2c-process`'s
  platform modules; `b2c-core-wasm` is at `deny` for `#[wasm_bindgen]`'s
  generated glue. The row now says so, and that the weekly geiger report is
  informational.
- §8.3.1 named the dialog plugin as 2.8.0; the lockfile pins 2.8.1.
- §8.13 named this file without linking it; it now links it, and 09 §9.4 lists
  it with the other documents.
- The adapter of `settings_update`
  (`apps/desktop/src-tauri/src/commands/settings.rs`) still says in its module
  documentation that the webview may change only the code style, the
  Run-on-errors choice and the scrollback; it may also change `ui.layout`.
  Fixed when the review was merged: the module documentation names the
  layout too.

**TM-M2-3 (low): the weekly `cargo-geiger` report has never produced a
report.** Fixed when the review was merged; the first weekly run with the fix
is still to come.

- *What:* §8.13 lists a weekly `cargo-geiger` report of `unsafe` use. In all
  three weekly runs so far (`205ab1d` on 2026-10-05, `9e9bd35` twice on
  2026-10-12) the `geiger` job of `weekly.yml` reported every crate of the
  workspace as failed, and passed by design (a tool failure is only a
  warning), so its summary holds no report.
- *Cause (reproduced locally with the job's command):* cargo-geiger writes
  the report to standard output and then exits with status 1 whenever it
  warns, and it warns about every dependency file it did not scan: the
  `out/private.rs` that the build scripts of `serde`, `serde_core` and
  `thiserror` generate, and the `README.md` that several crates include as
  documentation. Every workspace crate depends on one of them. The job treats
  any non-zero status as a failure and drops the report.
- *Effect:* no count of `unsafe` in the dependency tree has been recorded
  before this review. The `unsafe_code` lints and review still gate the
  project's own code, so this is a gap in monitoring, not in the gate.
- *Fix:* the `geiger` job of `weekly.yml` counts a crate as reported when
  its report is not empty, whatever the exit status, and gives the exit
  status and the number of `WARNING` lines next to each crate's report; only
  an empty report counts as a failure. Replaying this review's recorded
  `cargo geiger` run (report, warnings, exit status 1) through the job's
  step: before the fix every crate was "failed" and no report was kept;
  after it, every crate's report is in the summary and the step passes.

**TM-M2-4 (low): the Trusted Types trial's results are not recorded
anywhere durable.** Closed (2026-10-15).

- *What:* the per-test counts go only to GitHub Actions job summaries, which
  expire with the run, and no milestone record holds them. The roadmap's M6
  criterion ("no violations on WebView2 for a milestone") needs one.
- *Next step:* before M2 closes, copy the Trusted Types table of a green
  Windows E2E job of the polish build into this entry; and have the E2E jobs
  upload `trusted-types.jsonl` as an artifact (or append it to the nightly's
  kept history) so later milestones can cite it.
- *Progress (2026-10-15):* the Windows logs of the nightly at `3f6f608` (run
  38787205549) hold no table: the summary step wrote only to the job summary.
  The E2E jobs of `desktop.yml` and `nightly.yml` now print the table to the
  log as well, which can be read from here, and upload `trusted-types.jsonl`
  and `trusted-types.md` as the artifacts `trusted-types-<os>`,
  `nightly-trusted-types-<os>` and `nightly-security-trusted-types-<os>`,
  kept for 90 days.
- *Closed by:* the Windows table of Desktop run 38799106518 at `7e8fcc7`,
  read from the job's log and copied into "Trusted Types trial" above: 48
  tests, no violation, the policy active in all of them.

**TM-M2-5 (informational): the nightly Windows E2E security job did not
run its checks at `bee5c0a`.** Closed (2026-10-15).

- The app did not become ready within 30 s (`window.__B2C_E2E__.ready()`), so
  none of the Windows security cases ran that night; Linux passed. The
  Windows E2E of the Desktop workflow at `d4dfafb` passed. The M2 close needs
  a green Windows run of the security specs on the polish build.
- *Fix:* the ready wait is 60 s, the page-load timeout, and each E2E launch
  keeps the web view's data under its own test root (`B2C_E2E_ROOT`, or
  `B2C_E2E_WEBVIEW_DATA` for a flow's later launches) instead of sharing the
  app's local data folder (merged at `828c72f`; the record is in the polish
  plan's W7 section).
- *Closed by:* the nightly dispatched at `3f6f608` (run 38787205549): E2E
  security (windows-2025) passed, 31 tests in 7 files, and so did Linux.

**TM-M2-6 (informational): npm licences have no automated gate.** Open,
proposed for M3.

- cargo-deny enforces an allowlist for crates; for npm packages the licence
  is checked by hand, in the pull request that adds the package and its row
  in `docs/developer-guide/dependencies.md`. Today's set is acceptable (see
  above), but a new transitive package with a copyleft-only licence would
  not fail CI. Proposed: a check of `pnpm licenses list --prod --json`
  against the `deny.toml` allowlist next to `ci.yml`'s `pnpm audit` job.

**TM-M2-7 (informational): the end-to-end IPC abuse cases stop at the
request's top level.** Fixed when the review was merged.

- `hookMutations` in `apps/desktop/e2e/specs/security/lib/abuse.ts` replaces
  each top-level field of a request with a value of another type, but does
  not descend into nested objects (`settings_update`'s `codeStyle`, `run`,
  `console` and `ui.layout`). The nested rules run in the same validator and
  decoder that the unit tests cover, so the gap is in end-to-end evidence
  only; polish item W3-4 asked to confirm that the nightly test covers
  `settings_update{ui}`, and it does so only at the top level.
- *Fix:* `hookMutations` also mutates every object nested in a request, at
  any depth (an unknown field, a `constructor` key, and each field of another
  type), so `settings_update`'s `codeStyle`, `run`, `console`, `ui` and
  `ui.layout` and `run_start`'s `runOptions` are covered end to end; a case
  in `helpers.e2e.ts` checks the nested cases (it failed before the fix).

**TM-M2-8 (low): the suggested name of *Save as* could be a device name.**
Fixed at the M2 close review.

- *What:* the suggested name keeps every character Rust counts as
  alphanumeric, which includes the superscript digits `¹`, `²` and `³`, but
  `b2c-app`'s own device-name check accepted only an ASCII digit after `COM`
  and `LPT`. A project with no file yet, named `COM¹`, got `COM¹.b2c`, a name
  Windows reserves for a device; saving it failed instead of offering a
  usable default. Nothing reached a device: the save path refuses anything
  that is not a regular file.
- *Fix:* `b2c-app` uses `b2c_store::project_file::is_device_name`, the rule
  the project file's path checks already had (with `¹`, `²`, `³`, `CONIN$`
  and `CONOUT$`), so the two checks cannot drift apart; `suggested_names`
  checks `COM¹`, `lpt²` and `Com³.v2` (it failed before the fix), and the
  property test checks that no suggested name is a device name.

**TM-M2-9 (high): a project's name could be read as a printf format on
Linux.** Found on 2026-10-24, while the open Dependabot updates were checked;
fixed the same day.

- *What:* on Linux the dialog plugin shows message dialogs with `rfd` 0.16.0,
  whose GTK 3 backend passes the dialog's text to
  `gtk_message_dialog_format_secondary_text` as its printf format (its title
  goes through a `"%s"` format and is safe). The trust dialog, which opens
  when the user asks to trust a restricted project (`trust_grant`), names the
  project, its folder and its libraries, all written by whoever made the
  project, and `display_text` keeps `%`. A project named `%s%s%n` could crash
  the app, or write to memory, as that dialog opened. The *Replace file?*
  question named a file the user typed, the same way. The webview has no
  dialog-plugin permission, so these two backend calls were the only paths.
  `rfd` 0.17.2 has the same call; 0.16.1 (2026-10-22) passes the text as an
  argument, and is under the 7-day release age until 2026-10-29. There is no
  RUSTSEC advisory yet.
- *Fix:* `apps/desktop/src-tauri/src/dialogs.rs` doubles every `%` in a
  message dialog's text where `rfd` uses GTK (`plugin_message_text`), so GTK
  shows one. A test builds the trust dialog's text for a project named
  `%s%s%n` and checks it (it failed before the fix); a second test reads the
  plugin's `rfd` from `Cargo.lock` and fails when it is a release not known
  to need the doubling, so the doubling goes when the plugin moves to
  `rfd` 0.16.1, where a doubled `%` would show as two.
- *2026-10-30:* the plugin's `rfd` is 0.16.1, which passes the text as an
  argument; the doubling is gone, and a test
  (`the_plugins_rfd_shows_a_message_as_text`) pins the plugin's `rfd` to the
  releases known to do this (0.17.2 does not, so `tauri-plugin-dialog` 2.8.4,
  which moves to `rfd` 0.17, is not taken as it is); a second test checks
  that the trust dialog's text keeps each `%` as typed. Checked on Linux
  (Xvfb, GTK 3.24) with a scratch program that shows the trust dialog's
  text through `rfd`'s GTK 3 message dialog, as the plugin does, for a
  project named `%s%s%n` in `/home/ada/%x%x` with the library `lib%d`: with
  0.16.1 the dialog showed each name as typed, one `%` each, and closed
  cleanly on Escape; with 0.16.0 the same program crashed (SIGSEGV) before
  the dialog appeared, and showed the dialog when the names held no `%`.

Apart from TM-M2-9, no finding of this review is a vulnerability that a
project file, a clipboard payload or a web page can exploit.

### Accepted residuals

- **R-1** (§8.12, T5 and T8): Tauri parses an IPC message body before the
  handler checks its size; only a compromised webview that bypasses the
  isolation hook can send one. Accepted for M2.
- **R-2** (§8.12, T8): script in the editor's frame can call the 11
  argument-less commands around the isolation frame; each is on the
  allowlist anyway. Accepted for M2; checked nightly.
- **R-3** (§8.3.1, T2 and T8): `build_start` builds the document the editor
  sends, so a *created here* handle could build a document copied from a
  restricted project. M2 builds no Raw C++ and encodes defines and library
  names, so it gains nothing. Must be decided before M4.
- **R-4** (§8.12, T10): a compiler in a subfolder of a home-folder or root
  project folder is found when the user picks it or has it on `PATH`.
- **R-5**: `settings_update`, like `project_save` and `recovery_save`, has
  no rate limit; a compromised webview can make the app write files
  repeatedly within the size limits. Accepted: it can do no more than write
  the user's own files, which it may anyway.
- **R-6** (§8.1): the log file and the trust store's lock are opened after a
  link check, without `O_NOFOLLOW`; in their owner-only folders only the
  same user (out of scope) can race the check.
- **R-7** (§8.14): without cgroups a daemonising program can outlive Stop or
  a crash of the app; trusted programs run with the user's privileges.
- **R-8** (§8.8): WebKitGTK's remote inspector, when whoever sets the app's
  environment turns it on, exposes the page and its IPC.
- **R-9** (T15): no tool enforces a minimum release age for crates; it is
  checked by hand when a version is added.

### Open items for the M3 review

- The Web Worker preview (ADR-0016): the worker's CSP on both webviews, no
  IPC in the worker, and the scope index.
- The first weekly `cargo-geiger` report after TM-M2-3's fix (run
  38780624565 at `2053c23` passed, with the reports in its job summary
  only), and the Trusted Types table of the nightly's security specs, which
  the E2E security job now prints to its log.
- Before M4: R-3, and pasting Raw C++ blocks into a trusted project, which
  the in-app edit rule of §8.3 would then trust on the next save.
