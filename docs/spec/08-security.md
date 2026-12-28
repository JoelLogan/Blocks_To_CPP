# 8. Security Design and Threat Model

> Status: **Draft v0.1** · Reviewed at every milestone and whenever a trust boundary changes; the reviews are recorded in [threat-model-reviews.md](../security/threat-model-reviews.md) (last: M2, 2026-10-15). The reporting policy is in [/SECURITY.md](../../SECURITY.md) · Related ADRs: [0007](../adr/0007-backend-crates-and-ipc-contract.md), [0008](../adr/0008-pty-and-containment-in-b2c-process.md), [0010](../adr/0010-wasm-delivery-under-the-csp.md), [0014](../adr/0014-extending-blockly.md)

## 8.1 Scope and assumptions

Blocks2Cpp is a **development tool**. Its purpose is to compile and run
native code on the user's machine with the user's privileges. Security work
therefore focuses on **making sure nothing runs or changes that the user did
not knowingly ask for**, and on not adding new weaknesses to the user's
system.

**In scope:**

* Malicious or malformed **project files**, clipboard content and library
  packs from untrusted sources (downloads, email, shared drives, classmates)
* **Code injection** through block content into generated C++
* Attacks on the **webview** (content injection) and the **IPC** boundary
* **Compiler-invocation abuse** (flags, environment, binary planting)
* **Filesystem abuse** (path traversal, symlink races, overwriting files)
* **Resource exhaustion** of the app, the compiler or the user's machine
* **Supply-chain** compromise of our dependencies, CI, or update channel

**Out of scope, documented as residual risk:**

* A program that the user **deliberately trusts and runs** can do anything
  the user can. We warn, but do not sandbox, by default.
* Malware already running as the same user. It can modify our settings,
  toolchain or binaries directly.
* Vulnerabilities inside g++ itself. GCC's own security policy states that
  compiling untrusted sources can result in arbitrary code execution in the
  compiler and should be sandboxed. We respond to this by **not compiling
  untrusted projects** (§8.3).
* Physical access, OS compromise, and kernel or webview-engine zero-days
  (mitigated only by keeping the engines updated).

## 8.2 Assets, actors and trust boundaries

| Asset | Why it matters |
| ------- | ---------------- |
| User's files and accounts (everything the user can access) | Running code has full user privileges |
| User's projects | Integrity (no silent corruption or injection), availability |
| Settings, trust store, toolchain selection | Control which code runs and how it is compiled |
| Our release artifacts and update channel | A compromise would reach every user |

| Actor | Capabilities |
| ------- | -------------- |
| **Project author (untrusted)** | Fully controls the contents of a `.b2c` file, clipboard payloads and library packs the user installs |
| **Remote web content** | None: the app loads no remote content (§8.8) |
| **Dependency / CI attacker** | Could tamper with npm/crates packages, GitHub Actions or build infrastructure |
| **Local user** | Trusted; owns the machine |

```text
 untrusted ─────────────────────────────────────────────────────────────────────────────────► trusted
 .b2c file / clipboard / pack ─[B1: validator]─► webview ─[B2: IPC + capabilities]─► Rust backend
                                                                                      │
                                                     [B3: trust gate] ─► g++ ─► executable
                                                     [B4: trust gate] ─► run executable (user privileges)
```

## 8.3 Workspace trust and Restricted Mode

**Principle: opening a file is always safe. Building or running it is a
decision the user makes explicitly, once, per project.**

* **Trusted:** projects created in this app on this machine (recorded at first
  save), and projects or folders the user explicitly trusts.
* **Restricted Mode (everything else):** the user can open, view, edit and
  inspect the generated C++ (our own hardened generator only). **Build, Run,
  Debug and Export-and-build are disabled.** Export alone stays allowed: the
  exported folder holds only generated text and encoded defines, and whoever
  runs `make` or `cmake` on it builds outside the app's trust gate (residual
  R-11 of the M3 threat-model review, to be looked at again once Raw C++ and
  packs exist).
* **Why gate building too:** g++ is not hardened against hostile source (see
  §8.1). Raw C++ could also exhaust resources or read local files into the
  binary at compile time (`#include`, `#embed`, `.incbin`).
* **The trust dialog is native,** raised by the backend (the webview cannot
  fake or bypass it). It explains in plain language that *"Running this
  project lets it do anything a program on your computer can do"*, lists the
  project's Raw C++ blocks, library requirements and file-system blocks, and
  offers **Trust this project**, **Trust everything in this folder**, or
  **Stay in Restricted Mode**.
* **Mark-of-the-Web:** on Windows, files whose `Zone.Identifier` stream says
  they came from the Internet (zone 3 or higher) get an additional, stronger
  warning.
* **Re-check on outside change:** the trust record stores a hash of
  security-relevant content: all Raw C++ text, library requirements, pack
  references and defines. If those change **outside the app** (detected at
  load), the project returns to Restricted Mode. Edits inside the app update
  the record.
* **Library packs installed by the user are code.** Installing one shows its
  manifest, block templates and requested libraries, and requires explicit
  confirmation. Packs bundled with the app are part of the signed release.

### 8.3.1 How trust is decided

* **The trust store** is `trust.json` in the machine folder
  ([05 §5.9](05-project-format.md#59-machine-local-data)). Only the backend
  writes it, and only in three cases: after the native trust dialog, at the
  first save of a project created in the app, and when a trusted project is
  saved in the app (to record its new security hash). A missing or corrupt
  file means nothing is trusted.
* **The security hash** (`b2c_model::security_hash`) is SHA-256 over the
  ASCII bytes `b2c-trust-v1`, a line feed, and then the compact JSON object
  `{"rawCpp": […], "libraries": […], "packs": […], "defines": […]}`:
  * `rawCpp`: `[blockId, fieldName, text]` for every text field of every block
    whose type starts with `raw.`, in all modules, nested or not, disabled or
    not, sorted by block ID and then field name;
  * `libraries`: the project's library names, sorted;
  * `packs`: the pack references `{id, version}`, sorted by ID and then
    version;
  * `defines`: the project's defines in file order, in their file shape.

  It is stored as lower-case hex in `rawCodeHashAtGrant`. Moving blocks,
  comments and ordinary block edits never change it. Trust is evaluated on
  the upgraded document, whose security hash equals the file's
  ([05 §5.7](05-project-format.md#57-versioning-and-migration)).
* **Matching.** A project record applies only when both the project ID and
  the canonical path are equal (paths compared ignoring ASCII letter case on
  Windows). The project is trusted when the hash is equal too. When the ID and
  path match but the hash differs, its security-relevant content changed
  outside the app, and it opens restricted (*changed outside*). A copy of a
  trusted file at another path has no record (*no record*).
* **Folder trust** covers a canonical folder and everything below it,
  compared by path components (ignoring ASCII letter case on Windows). It
  stores no hash, so a project in a trusted folder is not re-flagged after an
  outside change; the user trusted everything there. A whole drive or the
  file-system root cannot be trusted as a folder, and paths with `.` or `..`
  parts never match a record.
* **Letter case.** On Windows the case of the ASCII letters `a`–`z` is
  ignored; every other character, non-ASCII letters included, must match
  exactly. Windows file systems compare names with the upper-case table
  stored on each volume, which keeps letters such as `ı` (U+0131) and `ſ`
  (U+017F) apart from `I` and `S` and lacks newer case pairs, so folding by
  Unicode case rules would make a lookalike sibling folder (`Assıgnments`
  next to a trusted `Assignments`) trusted. Canonical paths keep the
  spelling stored on disk, so the same file always matches; a rename that
  changes only the case of a non-ASCII letter makes the user confirm trust
  again.
* **Revoking** (`trust_revoke`) removes only the project's own record. A
  project inside a trusted folder stays trusted, and the response says that
  the trust comes from the folder, so the UI can explain why.
* **New projects** (`project_new`) are trusted in memory (*created here*), so
  they can be built and run before the first save; until then their build
  folder is keyed by the project ID and they run in their sandbox folder. The
  first save records trust for the chosen path. *Save as* of a trusted
  project records trust for the new path; *Save as* of a restricted project
  leaves it restricted.

  **Open for M4.** `build_start` takes the document to build from the
  editor, so script that took over the webview could create a project and
  build, under that trusted handle, a document copied from a restricted
  project. In M2 this gives it nothing the trust gate holds back: M2 builds
  no Raw C++ (the M2 catalog has no such block, so a document with one has
  errors and is never built), and defines and library names are typed and
  encoded (§8.4). Before Raw C++ blocks and library packs arrive (M4),
  decide whether `build_start` on a *created here* handle must ask for trust
  when the document's security summary is not empty. Writing the nightly E2E
  security tests (§8.13) brought this up.
* **Restored snapshots** ([05 §5.10](05-project-format.md#510-saving-and-recovery)):
  a snapshot of a project that was never saved restores as trusted (*created
  here*). A snapshot with a file path restores as trusted only when that
  path's trust record still exists and either its hash equals the snapshot's
  security hash or the snapshot was written while the project was trusted.
  The record is looked up at the recorded path itself: when that path now
  resolves to another one (its file, or a folder above it, was replaced by a
  link, so whoever controls that location would choose the record), the
  snapshot restores in Restricted Mode. Every other snapshot restores in
  Restricted Mode too.
* **What the dialog lists.** The dialog lists the Raw C++ blocks, the library
  requirements and the file-system blocks (`b2c_model::security_summary`) of
  the latest document the backend received for the project (when it was
  opened, saved, built or snapshotted), and granting trust records that
  document's security hash. The file-system blocks are every block whose
  type starts with `file.`; they are listed for the user to see, but they do
  not enter the security hash, which holds the Raw C++ text, the libraries,
  the packs and the defines. Since M3's wave W2 an example has one:
  `word_count`'s *for each line in file* is listed in its summary, and its
  security hash is still that of a document with nothing to trust.
* **The dialog itself** is raised from Rust with `tauri-plugin-dialog`'s Rust
  API; the webview has no dialog permission. It is one native message dialog
  with the three choices as its buttons: the pinned plugin (2.8.3) supports
  three buttons with custom labels on both systems, so the fallback of two
  questions in turn was not needed. On Linux it is a GTK 3 dialog without the
  XDG portal, so without D-Bus. The plugin is a new dependency justified
  under §8.9. On Windows the dialog uses the plugin's dialog library (`rfd`,
  in a newer release of its own) directly, with **Stay in Restricted Mode**
  as the first button:
  the Task Dialog's default button is its first one, so Enter (also a held
  or repeated one) never grants trust, and the plugin cannot show that
  order (it reports Escape as the third button). Cancelling, Escape and
  closing the dialog are the same as staying in Restricted Mode, and
  `trust_grant` then returns the unchanged trust. There is at most one
  `trust_grant` per project every 2 s, and one native dialog at a time.
* **Mark-of-the-Web.** The backend reads the file's `Zone.Identifier` stream
  (at most 64 KiB) and parses `ZoneId` in its `[ZoneTransfer]` section
  strictly. A zone of 3 or higher (Internet, Restricted sites) marks the
  project, and the dialog shows the stronger warning. It never changes the
  trust state by itself, and a missing stream or a parse failure means no
  mark.
* **What the UI is told:** `{ state, source, restrictedReason, markOfTheWeb }`,
  with `state` `trusted` or `restricted`, `source` `createdHere`, `project`,
  `folder` or `null`, and `restrictedReason` `noRecord`, `changedOutside` or
  `null`. Trust is evaluated again on every open, reload and restore.

## 8.4 Code injection through block content

**Threat:** a project shows harmless-looking blocks (`print "Hello"`), but
crafted field text breaks out of its C++ context and injects code (e.g. a
string `"); std::system("…"); //`), or hides code from a reviewer.

**Mitigation architecture** (see [06 §6.1](06-compiler-pipeline.md#61-overview)):
all user text reaches the C++ output **only** through typed CAST leaves with
dedicated encoders; expressions are re-printed from parsed ASTs; and the only
unescaped paths are Raw C++ blocks (visible, trust-gated) and catalog templates
(validated at pack load; packs are trust-gated). Each encoder below has
exhaustive unit tests, property tests (proptest) and a fuzz target.

### 8.4.1 Identifiers

An identifier is accepted only if **all** of these hold:

1. It matches `^[A-Za-z][A-Za-z0-9_]{0,63}$`. ASCII only, no leading
   underscore. This removes reserved `_Upper` and global `_lower` names and
   Unicode homoglyph attacks.
2. It contains no `__` (reserved anywhere in C++).
3. It is not a C++ keyword (all standards up to C++26), an alternative token
   (`and`, `or`, `not`, `xor`, `bitand`, `bitor`, `compl`, `and_eq`, `or_eq`,
   `xor_eq`, `not_eq`), or a contextual keyword (`final`, `override`,
   `import`, `module`).
4. It is not a standard or predefined macro name or a common problem name:
   `assert`, `errno`, `NULL`, `EOF`, `stdin`, `stdout`, `stderr`, `offsetof`,
   `EXIT_SUCCESS`, `RAND_MAX`, `INT_MAX`, … and **`linux` / `unix`, which
   GCC predefines as macros in `gnu++` modes**. The list lives in the catalog
   and is tested by compiling a declaration of every allowed sample name
   under each supported standard and mode.
5. It is not reserved by the generator: `main` (except for `main` itself),
   `std`, `b2c`, the `B2C_` prefix, or generator temporaries.
6. Module names are additionally unique **case-insensitively** and are not
   Windows device names (`CON`, `PRN`, `AUX`, `NUL`, `COM0`–`COM9`,
   `LPT0`–`LPT9`), because they become file names. A module name that starts
   with `b2c`, in any case, does not build (`B2C-E0221`): the prefix is kept
   for the files Blocks2Cpp writes itself (`b2c_support.hpp`, the IDE init
   unit), so a module can never replace one of them. The file stem of every
   module comes from one function of the layout (`FileStem`), which writes
   `module<N>` for a name that is refused, taken or kept, so no two
   generated files share a name.

### 8.4.2 String and character literals

Encoder for `StrLit` (UTF-8 input; **NUL is rejected** at validation):

| Input | Output | Reason |
| ------- | -------- | -------- |
| `\` | `\\` | |
| `"` | `\"` | |
| `?` directly after another `?` | `\?` | The output never contains `??`, so it cannot form a trigraph (`??/`) even if trigraphs were ever enabled. A lone `?` stays as it is, so prompts read naturally (`"Age? "`) |
| newline, tab, carriage return | `\n`, `\t`, `\r` | |
| Other C0 controls U+0001–U+001F and U+007F | **3-digit octal** `\001` | `\x` escapes are *greedy*: `"\x41BC"` is a single, out-of-range escape (verified with GCC 13). Octal escapes stop at 3 digits. |
| Bidi controls (U+061C, U+200E–U+200F, U+202A–U+202E, U+2066–U+2069), all format characters (Unicode category Cf: zero-width spaces/joiners, U+FEFF, …), C1 controls U+0080–U+009F, U+0085, U+2028, U+2029 | `\uXXXX` universal character names | Defeats **Trojan Source** (CVE-2021-42574) visual reordering and invisible text, while preserving the exact runtime string |
| Everything else | Literal UTF-8 | Readability (`"héllo ✓"`) |

`CharLit` uses the same table, with `'` → `\'`. Non-ASCII `char` values are
rejected by the analyser, which suggests a string or `char32_t`.

**Property test:** for random Unicode strings (no NUL), the generated program
`std::cout << <encoded>` must output exactly the input's UTF-8 bytes. This
runs in CI under every supported GCC version.

### 8.4.3 Comments

Block comments become `//` lines. The encoder:

1. Splits on **every** line terminator: `\r\n`, `\n`, `\r`, U+0085, U+2028,
   U+2029, vertical tab and form feed. This prevents a "single-line" comment
   from ending early and turning the rest of the text into code.
2. Replaces controls, bidi characters and Cf characters with visible
   placeholders (`<U+202E>`).
3. Trims trailing whitespace. **If a line then ends with `\`, it appends a
   space and the sentinel `//`.** A backslash at the end of a line, **even when followed by
   spaces**, splices the next physical line into the comment in GCC. Verified
   with GCC 13: `// note \␠` followed by `x = 2;` silently swallowed the
   assignment. Without this rule, a comment could hide the next statement
   from the compiler while it stays visible in the block view. A line ending
   in `??/` gets the same sentinel: it would splice the next line if
   trigraphs were enabled, and GCC's `-Wtrigraphs` (part of `-Wall`) warns
   about it.
4. Never emits `/*` block comments, so there is no `*/` termination to
   attack.

Trigraphs are never enabled: the minimum standard is C++17, where they no
longer exist, and `-trigraphs` is on the extra-flags denylist.

### 8.4.4 Numbers

`NumLit` accepts only the C++ literal grammar (decimal, `0x`, `0b`, octal with
an explicit dropdown; digit separators `'`; suffixes `u`, `l`, `ll`, `z`, `f`).
**In M3** the suffixes and their combinations are read and checked, then
refused (`E0310`, naming the type C++ would give and what to write), until
the unsigned, `long`, `float` and `std::size_t` types exist (M4); *number*
has no octal dropdown, so a leading zero is refused with its own message
([03 §3.4](03-block-language.md#34-expression-slots)).
It is range-checked against the target type; overflow is error `E0517`, and
so is a constant calculation or *convert* to `int` whose result does not fit
([06 §6.6](06-compiler-pipeline.md#66-stage--types-flow-checks-and-lints)).
`inf`/`nan` are emitted as `std::numeric_limits<T>::infinity()` /
`quiet_NaN()`. The printed form is normalised; it is not the user's raw text.

### 8.4.5 Expression slots and templates

* Slot text is tokenised by our lexer and parsed by our grammar
  ([03 §3.4](03-block-language.md#34-expression-slots)). Any token outside the
  grammar is a parse error. Identifiers must resolve to known symbols. The
  output is re-printed from the AST. The lexer runs in the editor and is
  no trust boundary: the parser and the lowering check every token,
  whatever made it (a file, the clipboard, the lexer), so a member name is
  checked against the left operand's struct or the closed library table, a
  library `kw` outside that table is an error, and a `text` token makes the
  slot a draft, which is an error and never reaches the C++. Literals reach
  the C++ only through `StrLit`, `CharLit` and `NumLit`, names through the
  symbol table's identifiers, and operators and library names through
  closed tables. A slot is at most 2,000 characters and 512 tokens, a Quick
  Insert line 200 characters, and the core's `slot_parse` and `quick_line`
  bound their request to 256 KiB before parsing it and never repeat what
  they refuse; both have fuzz targets. Quick Insert keeps no typed text as
  code: a block's fields come from the parsed answer and its slots are
  tokens ([03 §3.14](03-block-language.md#314-quick-insert-type-to-block)).
* Library-pack templates are lexed at pack load: no preprocessor, no
  comments, balanced brackets, no `;` in expression templates. Holes receive
  only emitted sub-expressions, parenthesised by precedence
  ([03 §3.11.2](03-block-language.md#3112-template-lowering-library-blocks)).
* **Type terms** in files and clipboard payloads
  ([05 §5.4](05-project-format.md#54-block-nodes)) are data, never text: a
  term is measured first (8 levels, 32 names, `B2C-E0140`), its names follow
  the name rule (1 to 64 ASCII letters, digits and `_`, joined by `::` or
  single spaces) and are looked up in closed type tables, and a reference
  must name a declared struct or enum. The C++ type is composed from the
  generator's tables and validated identifiers
  ([06 §6.8.2](06-compiler-pipeline.md#682-typed-text-parse-dont-validate)),
  so no text of a term reaches the output.
* **Headers** come only from the closed table of standard headers
  ([06 §6.10](06-compiler-pipeline.md#610-includes-and-support-helpers)):
  a block's `headers`, a dropdown option's headers and a `header` field's
  value are checked against it, so no path or other text can reach an
  `#include`.

### 8.4.6 Raw C++ and hidden-text defences

* Raw C++ is opaque by design, and is visible, badged and trust-gated (§8.3).
* The Raw editor and code panel render bidi and invisible characters as
  visible placeholders, and so do block fields and tooltips
  ([04 §4.3](04-user-interface.md#43-code-panel-live-c)). The analyser warns (`W0520`) and g++ runs with
  `-Wbidi-chars=any`. A project file cannot lower `W0520`
  ([05 §5.3](05-project-format.md#53-top-level-structure)); only the user's
  own machine settings can.

## 8.5 Compiler invocation safety

| Threat | Mitigation |
| -------- | ------------ |
| Code execution through flags (`-fplugin=`, `-B`, `-wrapper`, `-specs=`, `@file`, linker plugins) | **Project files cannot contain flags** ([ADR-0005](../adr/0005-no-compiler-flags-in-projects.md)). The backend builds argv from closed enums. Machine-local extra flags go through a denylist **and** a native confirmation ([07 §7.4.5](07-toolchain-build-run.md#745-machine-local-extra-flags-advanced)). |
| File writes through flags (`-o`, `-MF`, `-save-temps`, `-fdump-*`) | Same as above. Output paths are always backend-generated inside the build directory. |
| Shell injection | No shell anywhere. `Vec<OsString>` argv. Clippy `disallowed_methods` bans `std::process::Command` outside `b2c-process`. |
| `.bat`/`.cmd` argument-injection (BatBadBut, CVE-2024-24576) | Only `g++.exe` is accepted. MSRV is well above the Rust fix (1.77.2). |
| Binary planting (`g++.exe` in the project folder or CWD) | Discovery never searches an open project's folder (with its whole tree) or the current directory (that folder only; the desktop app starts in an empty owner-only `<cache>/cwd/`), skips relative `PATH` entries, and uses canonical absolute paths ([07 §7.2](07-toolchain-build-run.md#72-discovery)). A project folder that is the user's home folder or a file-system or drive root is excluded as that folder only (its own files, not its subfolders), so that `/usr/bin` and `~/.local/bin` stay findable. *Choose g++ manually…* and the build-time check (`B2C-T1002`) refuse a file inside an open project's folder, by the same rule, or the build cache before running it, and the dialog starts in a system folder with no file chosen. The status bar names the toolchain a build will use, with its full path in its tooltip and accessible name (characters that hide or reorder text shown as placeholders); the toolchain page shows every path. |
| Toolchain swapped after selection | Fingerprint re-checked before each build. A change triggers a re-probe and a notice. |
| Environment influence (`CPATH`, `GCC_EXEC_PREFIX`, `LD_PRELOAD`, …) | Allowlisted environment ([07 §7.5.2](07-toolchain-build-run.md#752-invocation)) |
| `pkg-config` output injecting flags | Tokenised and allowlisted to `-I`, `-isystem`, `-L`, `-l`, `-D`, `-pthread` |
| Compiler resource exhaustion | Time, memory, process and output limits. Process-tree kill. |

## 8.6 Filesystem safety

* **Opaque handles:** the webview never sends paths. Every path comes from a
  native dialog in the backend or from backend-owned locations
  ([02 §2.5](02-architecture.md#25-ipc-surface)).
* **Generated file names** derive only from validated module names. They are
  never built from free text.
* **Pruning and deletion** (M3, wave W3): a build deletes only regular files
  of `gen/` whose names pass the generated-name rule and that it did not
  generate, and of `obj/` only the cache's own files that the build did not
  use, found with `symlink_metadata` and never through a link. Every output
  is deleted by its absolute path, never by the text of a compiler argument.
  `b2c generate` never deletes in a folder the user chose
  ([07 §7.5.1](07-toolchain-build-run.md#751-build-directory)).
* **Containment:** every write target is canonicalised (its parent directory)
  and verified to lie inside the intended root (build dir, export dir, recovery
  dir) before writing.
* **No link following** when creating directories or files in the cache:
  `symlink_metadata` checks, Windows reparse-point attribute checks,
  `O_NOFOLLOW`/`O_EXCL` for new files, and per-user `0700` roots.
* **Windows specifics:** reserved device names, trailing dots/spaces,
  alternate data streams (`:`), case-insensitive collisions, and long paths
  (the app manifest declares `longPathAware`).
* **Atomic writes** for projects and settings ([05 §5.10](05-project-format.md#510-saving-and-recovery)).
  Exports never overwrite files they did not create (manifest-based), nor a
  file changed since: *Replace* deletes or overwrites a listed file only
  while its SHA-256 matches the manifest (format 3), and keeps and names any
  other ([06 §6.11](06-compiler-pipeline.md#611-export)). The manifest is
  read as a regular file of at most 256 KiB with at most 1,024 entries, and
  no path may be listed twice, even ignoring case. The export's scripts
  hold no user text but the folder and program names, which come from
  validated names.
* **Project file permissions** (Linux): a new project file gets mode
  `0666 & ~umask`, what any new file of the user gets (decision Q13 of
  [10 §10.3](10-roadmap.md#103-product-decisions)); its temporary file is
  created with that mode. A saved project, and its `.b2c.bak`, keeps the
  mode the file had. Machine-local files and recovery snapshots are always
  `0600`, also when an older one was left wider.
* **Size-bounded reads:** files are read up to *limit + 1* bytes, so oversized
  files are rejected without being fully loaded.
* **Temporary files:** the `tempfile` crate (random names, exclusive
  creation, `0600`; a project's temporary file in its own folder gets the
  project's mode, above), otherwise always in private directories, never in
  shared `/tmp` paths with predictable names.
* **Machine-local data** ([02 §2.7](02-architecture.md#27-persistence-locations)):
  every folder is created one level at a time, without following links, with
  mode `0700` on Linux (Windows: the user-profile ACL), and every file is
  `0600`. Every machine-local file (settings, trust, recent files,
  toolchains, recovery snapshots, build manifests) is written atomically, and
  the `.bak` copy of a project through its own temporary file, so a link
  planted at the `.bak` path is replaced, never followed. Every read is
  size-bounded (1 MiB for settings and recent files, 4 MiB for trust and
  toolchains, the project limit for documents) and reads only regular files.
* **No overwriting changed files:** `project_save` re-hashes the file before
  writing and refuses when it changed outside the app since it was opened or
  last saved ([05 §5.10](05-project-format.md#510-saving-and-recovery)).

## 8.7 Process execution safety

* Programs run only after the trust gate. The backend re-checks trust and the
  build hash in `run_start` and does not rely on the UI.
* Programs run in a Job Object (Windows) or process group/cgroup (Linux) so the
  whole tree is killed on Stop or app exit.
* Children inherit only the PTY/pipe handles they need (explicit handle lists
  on Windows).
* At startup, the app calls `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32
  | LOAD_LIBRARY_SEARCH_APPLICATION_DIR)` on Windows to prevent DLL
  planting against the app itself.
* GDB runs with `-nx` and `set auto-load off`, so `.gdbinit` and Python
  auto-load scripts in a project folder cannot execute
  ([07 §7.8](07-toolchain-build-run.md#78-debugger-later-phase)).
* Event side-channel records are untrusted, schema-validated and
  rate-limited ([07 §7.7](07-toolchain-build-run.md#77-runtime-event-side-channel)).
* **Optional sandboxed run (post-1.0, best-effort):** Linux via
  `bubblewrap` (read-only system binds, private `/tmp`, no network, project
  folder bind) and/or Landlock; Windows via an AppContainer. This is offered
  as *"Run in sandbox"* for untrusted projects and is explicitly labelled as
  reducing risk, not eliminating it.

**How M2 implements these** ([ADR-0008](../adr/0008-pty-and-containment-in-b2c-process.md)):

* On Windows a program is created suspended, assigned to its Job Object
  (`KILL_ON_JOB_CLOSE`) and only then resumed, so it cannot start anything
  outside the job. A program in a pseudo console inherits no handles; in pipe
  mode it gets exactly its three pipe ends through
  `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`. Captured compiler runs take the same
  path (`CreateProcessW` with a handle list, suspended start, job). The CLI's
  `b2c run`, which shares the terminal, keeps the standard library's spawn
  with a suspended start and the job.
* The platform calls sit in `b2c_process::os` as safe wrappers with
  `// SAFETY:` comments: `atomic_replace`, `harden_dll_search` and
  `open_https_url`. The CLI calls `harden_dll_search` as the first statement
  of `main`, the app as the first statement of `blocks2cpp_desktop::run` (all
  its `main` does); if it fails, a warning is logged (on stderr while there is
  no log file) and startup continues.
* `open_https_url` accepts only a URL that starts with `https://` and is
  printable ASCII of at most 2,048 characters without spaces or quotes. On
  Linux it runs `/usr/bin/xdg-open` or `/bin/xdg-open` (an absolute path, never
  `PATH`) with the URL as the only argument, in its own process group; on
  Windows it calls `ShellExecuteW`. It is reached only through
  `open_help_link` (§8.8).
* Every build and run tree is killed when the app quits or exits; see
  §8.14 for what happens after a crash of the app itself.

## 8.8 Webview and IPC hardening

**Content Security Policy** (release builds):

```text
default-src 'none';
script-src 'self' 'wasm-unsafe-eval';
style-src 'self' 'unsafe-inline';
img-src 'self' data:;
font-src 'self';
connect-src ipc: http://ipc.localhost;
worker-src 'self';
base-uri 'none'; form-action 'none'; frame-ancestors 'none'; object-src 'none'
```

* `'wasm-unsafe-eval'` permits compiling our bundled WASM core only. It does
  **not** permit JavaScript `eval`. The core's bytes are embedded in a
  lazily imported script from `'self'`, because `connect-src` forbids
  fetching them ([ADR-0010](../adr/0010-wasm-delivery-under-the-csp.md)).
* `style-src 'unsafe-inline'` is a **tracked exception**: Blockly injects its
  stylesheet at runtime. Inline *styles* do not execute script. We will remove
  the exception if Blockly supports nonce or constructable-stylesheet
  injection.
* **No remote content:** all assets are bundled, nothing comes from a CDN, and
  there are no remote fonts. Navigation away from the app origin is blocked,
  and new windows are denied. The app origin is exactly the one the platform
  serves the bundled frontend at, `tauri://localhost` on Linux and
  `http://tauri.localhost` on Windows; the other platform's form (and any
  other scheme or port for the same host) is a network address there, not
  the app, and is blocked too. Help links open in the OS browser through
  `open_help_link` with fixed IDs only.

**The preview worker's policy** ([ADR-0016](../adr/0016-preview-in-a-web-worker.md)).
A dedicated worker runs under its own script's policy, not the page's, and
Tauri adds its policy to HTML only. The backend therefore adds this
`Content-Security-Policy` (`WORKER_CSP`) to every response of the app's own
frontend whose path starts with `/workers/` and whose type is JavaScript
(`text/javascript` or `application/javascript`), in the
`on_web_resource_request` handler that adds the Trusted Types trial's
header. A policy already on the response stays, so the worker runs under
both, and this one is never added twice; adding it is logged at debug level
with the path. The report-only Trusted Types header is not added to worker
scripts.

```text
default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'none'
```

* The worker may compile WebAssembly and nothing more: no `eval`, no
  request of any kind (the IPC endpoint is out of its reach, and it has
  neither Tauri's invoke key nor the isolation frame) and no nested worker
  (`worker-src 'none'`, which would otherwise fall back to `script-src`). It
  is a packaged module script from `'self'`, never a `blob:` or `data:`
  worker; the page's `worker-src 'self'` does not change.
* Its entry first freezes `Object.prototype`, as `freezePrototype` does for
  the page, so its glue and host run frozen. Nothing it loads holds the
  embedded WebAssembly bytes or `@tauri-apps` code, and outside end-to-end
  builds no `eval` and no IPC address (a build test).
* Its replies and the scope index are checked before use (the protocol
  version, every kind, field and index), and a worker that misbehaves is
  replaced, never trusted. Its error messages and log entries name no
  project text.
* End-to-end builds give it a probe (ADR-0009's seam) that tries `eval` and
  a request to the IPC endpoint, which the page's policy allows, with the
  same request from the page as a control. On both webviews `eval` is
  refused, and the page reaches the endpoint while the worker does not, so
  the worker runs under its own policy. WebKitGTK raises no
  `securitypolicyviolation` event in a worker, so there the probe reports
  the request as failed rather than blocked.

**Help links.** `open_help_link` maps a closed set of IDs to fixed URLs and
opens them from Rust (§8.7); the webview has no opener permission and cannot
pass a URL:

| `linkId` | URL |
| --- | --- |
| `msys2Install` | `https://www.msys2.org/` |
| `winlibs` | `https://winlibs.com/` |
| `diagnosticsReference` | The published diagnostics reference of the project's documentation (the exact URL is in `b2c_ipc::LinkId`) |

Links to individual diagnostic codes and bundled offline help come in M5.

**Tauri configuration:**

* The capabilities file grants only our custom commands, and only to the
  `main` window. The `fs`, `shell`, `http` and `process` plugins are **not
  included**, and `dialog` is used from Rust only.
* `withGlobalTauri: false`. DevTools are disabled in release builds.
* **WebKitGTK's remote Web Inspector** still works in them: a process
  started with `WEBKIT_INSPECTOR_SERVER` or `WEBKIT_INSPECTOR_HTTP_SERVER`
  set lets whoever connects to that address inspect and script every page,
  whatever the app's own settings (checked with WebKitGTK 2.52.6). The
  [performance profile](../manual-tests/m2-performance-profile.md) uses it,
  so no build turns on Tauri's `devtools` feature for profiling. Only whoever
  sets the app's environment can turn it on: the user, on purpose, or
  same-user malware, which is out of scope (§8.1). While it is on, anything
  that reaches the address controls the page and can call every IPC command
  the page can, such as saving projects and building and running trusted
  ones: other accounts on the same computer through `127.0.0.1`, and with
  `WEBKIT_INSPECTOR_HTTP_SERVER` any web page open in a browser, because its
  WebSocket accepts every origin. The protocol therefore
  uses `WEBKIT_INSPECTOR_SERVER` on `127.0.0.1`, for one session. On
  Windows the corresponding variable, `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`,
  has no effect in release builds: the browser arguments wry sets take
  precedence over it.
* The **Isolation pattern** is enabled. An isolated iframe validates every IPC
  message against an allowlist of command names and payload shapes before the
  backend sees it.
* Every command re-validates its input (`deny_unknown_fields`, size limits,
  enum checks) and is rate-limited where relevant (`run_input`).

In detail ([02 §2.5](02-architecture.md#25-ipc-surface)):

* **Capabilities.** `capabilities/main-window.json` applies to the window
  `main` only (local content) and lists exactly one `allow-<command>`
  permission per registered command. It grants no `core:*` permission, so the
  webview can neither `listen()` to events nor use the window API (the dirty
  marker is therefore shown inside the app, not in the title), and no `fs`,
  `shell`, `http`, `process`, `dialog` or opener permission.
* **The isolation hook** loads three scripts: the allowlist generated from
  `b2c-ipc` (`allowlist.generated.js`), the validator (`validate.js`) and the
  hook. For every message it checks the command name and then the exact set
  of top-level keys (Tauri itself ignores extra ones), accepts only plain
  objects, rejects `__proto__`, `constructor` and `prototype` keys at any
  depth, and checks types, string lengths (a document at most 33,554,432
  UTF-16 units, program input at most 87,384 characters), ID formats, integer
  ranges and enum values. Channel arguments must look like
  `__CHANNEL__:<1–10 digits>`. Tauri's internal `plugin:__TAURI_CHANNEL__|fetch`
  with a `null` payload is allowed, because large channel messages are
  delivered through it. Anything else throws, so the message is never sent
  and the call is never answered. The hook has its own tests with a valid
  sample of every command and every kind of malformed message. A `__proto__`
  key in the arguments of Tauri's internal `invoke` never reaches the hook:
  Tauri's serializer in the editor's frame copies the arguments by
  assignment, which turns such a key into the copy's prototype, and
  structured cloning keeps own properties only. The hook judges what is left
  (a field hidden behind `__proto__` arrives missing), so its `__proto__`
  check matters for messages built some other way; `constructor` and
  `prototype` keys do arrive and are refused.
* **The backend re-validates everything** (`b2c_ipc::decode`) and enforces the
  resource bounds: 32 open projects, 8 running programs, one native dialog at
  a time, one `trust_grant` per project every 2 s, and 200 calls and 1 MiB
  per second of program input.
* `freezePrototype` is on, and `dangerousDisableAssetCspModification` is limited
  to `style-src`, as in M0.

**Frontend coding rules** (enforced by ESLint and CI):

* Banned: `innerHTML`, `outerHTML`, `insertAdjacentHTML`, `document.write`,
  `eval`, `new Function`, string-argument `setTimeout`/`setInterval`, and
  React `dangerouslySetInnerHTML` (`eslint-plugin-no-unsanitized`,
  `no-restricted-syntax` and `no-restricted-properties` rules;
  `eslint-plugin-react` is not used, see [ADR-0009](../adr/0009-e2e-tooling-and-test-seams.md)).
* User content (block text, comments, compiler output, program output) is
  always rendered as **text**: React text nodes, SVG text nodes in Blockly
  fields, and xterm.js cells. Custom Blockly fields and tooltips go through a
  review checklist ([custom-field-review-checklist.md](../security/custom-field-review-checklist.md)).
* Help pages are rendered from our Markdown **at build time** with a
  sanitising renderer. No Markdown or HTML is rendered from project content.
* xterm.js: OSC 52 (clipboard) is disabled. OSC 8 links require
  confirmation and only open `http`/`https`. In M2 the confirmation only
  shows the URL with a *Copy link* button; nothing is opened.
* Trusted Types: evaluated in report-only mode, and enforced once Blockly
  runs cleanly under it. The app has one policy, `b2c-core-worker`, created
  once and only when the webview has Trusted Types: its `createScriptURL`
  accepts exactly the preview worker's script URL, made absolute against
  the document's base URI, and throws for anything else, and the page
  creates the worker through it. The enforced CSP will list it
  (`trusted-types b2c-core-worker`). The worker itself uses no sink (a
  module worker has no `importScripts`; the coding rules above apply to it).

**The Trusted Types trial (M2).** The backend adds the response header
`Content-Security-Policy-Report-Only: require-trusted-types-for 'script'` to
the app's own HTML responses, in every build; the enforced CSP is unchanged.
The frontend counts `securitypolicyviolation` events, recording only the
directive, never sample text. E2E builds expose the counts, and the E2E jobs
write them to their summaries on both systems, with a column that says
whether the policy was active. WebKitGTK may ignore the header, so the trial
is meaningful on WebView2. Adding the header is logged at debug level
(*"added the Trusted Types report-only policy"*, with the path), so a test can
confirm the main document carries it without a backend command. The
preview worker's security test (§8.13) makes `blob:` and `data:` worker
attacks on purpose, so its own violations are expected and are not counted
against the "no Trusted Types violations" criterion.

## 8.9 Supply chain

| Control | Detail |
| --------- | -------- |
| **Minimal dependencies** | Each new dependency needs a PR justification covering purpose, maintenance health, licence, size and transitive count. Prefer the standard library and platform APIs. |
| **Lockfiles** | `Cargo.lock` and `pnpm-lock.yaml` are committed. CI uses `cargo --locked` and `pnpm install --frozen-lockfile`. |
| **pnpm 11 hardening** (`pnpm-workspace.yaml`) | `minimumReleaseAge: 10080` (7 days) to avoid freshly published compromised versions, with `minimumReleaseAgeStrict` (a too-new version fails the install instead of being exempted); `trustPolicy: no-downgrade` (fail if a version's publishing provenance is weaker than earlier versions'); `allowBuilds` allowlist with `strictDepBuilds` (an unlisted install script fails the install); `blockExoticSubdeps: true` (no git/tarball transitive deps) |
| **Security fixes before 7 days** (the owner's decision of 2026-12-28) | Keeping the app safe comes before the release age. A version that fixes a vulnerability in a dependency we lock may be taken before it is 7 days old, in Cargo and in npm, when the fix is named: a published advisory (RustSec, GHSA or OSV), or a security or soundness bug its maintainers name, as when they yank the versions it affects. Every other control still applies. Take the smallest release that fixes it (a patch over a newer minor); its publishing provenance is no weaker (`trustPolicy` stays on); it brings no new install script and no new dependency without the review of a new dependency; read the diff from the locked version for anything beyond the fix; and CI is green. In npm the exception is a `minimumReleaseAgeExclude` entry in `pnpm-workspace.yaml` for that exact version (`name@x.y.z`), with the advisory and the date beside it, removed once the version is 7 days old; in Cargo, which has no release age, `cargo update -p <crate> --precise <version>`. Each use is recorded in the notes of [dependencies](../developer-guide/dependencies.md#notes). Dependabot's security updates already skip its cooldown and are reviewed under the same rule. A fix that no release can bring in yet (a parent's range holds it back) stays a tracked exception, below. |
| **cargo-deny** | `advisories` (deny), `licenses` (allowlist), `bans` (duplicate/forbidden crates), `sources` (crates.io only) |
| **Vulnerability scanning** | RustSec via `cargo-deny`/`cargo-audit`, `pnpm audit`, **OSV-Scanner** across both ecosystems, **CodeQL** (JS/TS, Rust, Actions), GitHub Dependabot alerts. An advisory that does not affect Blocks2Cpp (for example, in code nothing calls) may be recorded as a **tracked exception** in `osv-scanner.toml` with the reason and an expiry date, after which the scan fails again until it is re-checked; an advisory that `pnpm audit` reports is also listed in `auditConfig.ignoreGhsas` of `pnpm-workspace.yaml`, with the same reason and review date. High or critical advisories in shipped dependencies are never excepted. |
| **Updates** | Dependabot for cargo, npm and github-actions (weekly). Minor and patch updates are grouped per ecosystem, and each major update gets its own pull request. The Tauri crates and the `@tauri-apps` packages have a group of their own in each ecosystem, and the two pull requests are combined by hand, because `tauri build` refuses a `tauri` crate and an `@tauri-apps/api` of different minor versions. Version updates to new majors of Blockly and its plugins, xterm.js, TypeScript and Vitest are ignored until a roadmap item schedules the migration; xterm.js's 0.x add-ons, whose minor versions follow its majors, wait with it. New majors of `@types/node` are ignored as well: its major moves with the Node.js runtime the project supports (`.node-version`), not with the newest Node.js release. Security updates are raised immediately and are merged with priority after review. An advisory for one of the ignored packages is still raised by OSV-Scanner and `pnpm audit`, which fail CI, and is fixed by hand under the same rule, even when the fix needs the ignored major. |
| **Patched dependencies** | `patchedDependencies` in pnpm only with an ADR ([ADR-0014](../adr/0014-extending-blockly.md)). Each patch file is reviewed as code (CODEOWNERS), names its upstream issue, is re-applied and re-reviewed on every update of the package, and is removed once upstream ships the fix. Cargo `[patch]` is not used. |
| **CI hardening** | Actions pinned by full commit SHA; `permissions: {}` by default with per-job least privilege; `persist-credentials: false`; no `pull_request_target` with PR checkout, and a pull request's code runs only in `pull_request` runs, never in a run that can write the default branch's Actions cache ([09 §9.3](09-quality-and-delivery.md#93-continuous-integration)); **zizmor** workflow audits; **OpenSSF Scorecard** |
| **Secrets** | gitleaks in CI, GitHub secret scanning + push protection. Signing keys live only in a protected `release` environment with required reviewers. |
| **Reproducibility** | Pinned Rust toolchain (`rust-toolchain.toml`), exact pnpm version (`packageManager`) and Node.js major version (`.node-version`, so CI picks up Node security patches); `SOURCE_DATE_EPOCH`; `--remap-path-prefix` |
| **Provenance** | CycloneDX SBOMs (Rust + npm) and GitHub artifact attestations (SLSA build provenance) attached to every release |
| **Unsafe Rust** | `unsafe_code = "forbid"` in every crate (the workspace lints), with two exceptions at `deny`: `b2c-process`, where only the platform modules (`os`, `platform`, `pty`) and the Windows tests allow it, and `b2c-core-wasm`, where only the glue that `#[wasm_bindgen]` generates contains it (`forbid` cannot be lifted for generated code; hand-written `unsafe` is still refused). Every `unsafe` block needs a `// SAFETY:` comment (Clippy's `undocumented_unsafe_blocks`, denied in `b2c-process`) and CODEOWNERS review. A weekly `cargo-geiger` report (informational). |

## 8.10 Releases and updates

* **Windows:** installers and executables are Authenticode-signed (key in an
  HSM-backed signing service).
* **Linux:** AppImage/`.deb`/`.rpm` with published SHA-256 sums signed by the
  release key (minisign). Signed package repositories follow later.
* **Updater:** the Tauri updater plugin over HTTPS, with **Ed25519
  signature verification** against a public key embedded in the app. Update
  checks are opt-in (asked on first run). Downgrades are refused.
* **Release gate:** no open high/critical advisories in shipped dependencies,
  all security workflows green, threat model reviewed for the milestone, and
  the malicious-project regression suite passing (§8.12).

## 8.11 Privacy and logging

* No telemetry and no analytics. There is no network access except opt-in
  update checks and user-clicked links.
* Local logs rotate (5 × 5 MiB) and contain no project contents. Paths appear
  only at debug log level.
* **Log format (M2):** JSON lines with an RFC 3339 UTC timestamp, the level,
  the target, the span fields and the message. The files are `blocks2cpp.log`
  and, after rotation at 5 MiB, `blocks2cpp.1.log` to `blocks2cpp.4.log`
  (five files at most), each `0600` in the `0700` logs folder
  ([02 §2.7](02-architecture.md#27-persistence-locations)). The default level
  is `info`; `B2C_LOG=debug` raises it. No level ever records project
  content: no block text, generated C++, compiler output, or program input or
  output. A panic hook logs the panic's location, not its message.
* *Copy bug report* (M3,
  [07 §7.5.3](07-toolchain-build-run.md#753-diagnostics-capture-and-mapping)) puts a
  report on the clipboard after the user has read it; nothing is sent. It
  always holds the app's and the catalog's versions, the platform, the
  toolchain's kind, version, target and capabilities (never its path), the
  project's C++ standard and build configuration, and the diagnostic's code
  and source, with g++'s message in which every quoted name, path and file
  name is replaced and the lines that quote source code are left out. Only
  when the user ticks *Include my blocks and the generated C++* (unticked by
  default) does it also hold g++'s whole message (paths still replaced), the
  diagnostic's top block as the project file stores it and the generated
  C++ of its module (the project's name and paths replaced); never another
  module, the project's name or a path.
* *Help → Export diagnostics bundle* collects logs, toolchain info and
  settings (no project content unless ticked) into a file the user can review
  before sharing.

## 8.12 Threat summary

| ID | Threat | Vector | Mitigations | Residual |
| ---- | -------- | -------- | ------------- | ---------- |
| T1 | Code runs on project open | Malicious `.b2c` | No build/run on open; Restricted Mode; parser limits | — |
| T2 | Code runs at compile time | Hostile Raw C++, flags | Trust gate before build; no flags in projects; argv from enums | User trusts a malicious project |
| T3 | Injection via block text | Crafted strings/comments/identifiers | Typed encoders (§8.4), re-printing from AST, property tests and fuzzing | Generator bug (mitigated by tests) |
| T4 | Hidden code (Trojan Source, line splices) | Bidi/invisible chars, trailing `\` in comments | §8.4.2–8.4.3 encoders; visible placeholders; `-Wbidi-chars=any` | — |
| T5 | Parser DoS / memory exhaustion | Huge or deep JSON, duplicate keys | Size/depth/count limits before allocation; flat statement arrays | — |
| T6 | Prototype pollution (frontend) | `__proto__` keys | Keys rejected; data validated in WASM into fresh typed objects | — |
| T7 | XSS in webview | Project text, compiler/program output | Text-only rendering, strict CSP, ESLint bans, isolation pattern | Webview engine bugs |
| T8 | IPC abuse after XSS | Calls to backend commands | Opaque handles; no path parameters; native dialogs for trust and flag changes; isolation hook with a generated allowlist; backend re-validation; rate limits and resource bounds | Oversized bodies parsed by Tauri before the handler (accepted, see below) |
| T9 | Path traversal / overwrite | Module names, export, symlinks | Name validation; containment checks; no-follow; manifest-based export | — |
| T10 | Binary planting | `g++.exe` in project folder or CWD | Never searched (a home-folder or root project folder: its own files only); absolute canonical paths; fingerprinting | Same-user malware; a compiler in a subfolder of a home-folder or root project folder (`E:\tools\g++.exe` beside `E:\game.b2c` on a USB stick) that the user picks by hand or has on `PATH` |
| T11 | Environment tampering | `CPATH`, `LD_PRELOAD`, … | Allowlisted environment for the compiler | — |
| T12 | Runaway compiler/program | Template bombs, infinite loops, fork bombs | Limits; Job Objects/cgroups; Stop kills the tree; flood protection | Process-group escape without cgroups (Linux) |
| T13 | Malicious library pack | Templates, link requests | Pack-load validation; trust confirmation; no raw flags | User trusts a malicious pack |
| T14 | Debugger script execution | `.gdbinit`, auto-load scripts | `-nx`, `auto-load off`, debuginfod off | — |
| T15 | Dependency compromise | npm/crates | Lockfiles, min release age, build-script allowlist, scanners, review | Undetected zero-day compromise |
| T16 | CI / release compromise | Workflow injection, stolen keys | Pinned actions, least privilege, zizmor, protected environments, attestations | — |
| T17 | Malicious update | Update channel | Signature verification, HTTPS, no downgrade, opt-in | Signing-key compromise |

**Accepted IPC exposure.** Tauri parses an IPC message body before our
handler runs, so the backend's own size check (§8.8) comes after that parse.
The isolation hook rejects oversized documents and program input before they
are sent, which leaves this exposure to a compromised webview on the same
machine that bypasses the hook. That is accepted for M2. Reading raw request
bodies in the handlers is adopted only if profiling shows a need.

Script in the editor's frame can also send a message straight to the IPC
endpoint with Tauri's internal `postMessage`, around the isolation frame. A
message with a body is refused, because only the isolation frame can
encrypt it. A message with an empty body is not decrypted at all (Tauri 2.12
decrypts only a payload), so a command that takes no arguments runs that
way without the hook. Every such command is on the allowlist anyway:
`app_info`, `app_quit`, `project_open_dialog`, `recent_list`,
`recovery_list`, `toolchain_list`, `toolchain_rescan`, `toolchain_add_dialog`,
`toolchain_setup_info`, `build_cache_clear` and `settings_get`. Commands with
arguments, and every command the capability does not grant, are refused.
This is accepted for M2 as well, and the nightly E2E security tests (§8.13)
check it.

**Malicious-project regression suite:** `tests/security/projects/` holds a
crafted `.b2c` file for **every** threat above that a file can express:
injection strings, comment splices, bidi text, deep nesting, duplicate keys,
oversized numbers, Windows device names, prototype-pollution keys, type
terms that are too deep or too wide or carry injected or bidi text,
prototype keys or a list where one argument belongs, a damaged declaration
that must not read as a type, and template abuse in packs. Since M3's wave
W2 it also holds `deep-struct-nesting.b2c`: 64 structs, each holding the one
before it by value, the innermost with 64 field rows (the most a row extra
takes), which loads, resolves and analyses clean and builds. Each has an
asserted outcome (rejected, or emitted safely), and the suite runs on every
PR. `tests/security/clipboard/` does the same for clipboard payloads.

## 8.13 Continuous security process

| Cadence | Activity |
| --------- | ---------- |
| **Every PR** | CodeQL · cargo-deny · `pnpm audit` · OSV-Scanner · Clippy (`-D warnings`, security-relevant lints) · ESLint security rules · gitleaks · zizmor (when workflows change) · fuzz smoke run (60 s per target) · escaping property tests · malicious-project suite · security checklist in the PR template (new IPC? new `unsafe`? new dependency? new file write?) |
| **Nightly** | Extended fuzzing (30 min per target, with a persisted corpus) · full OSV scan against the default branch (`osv-scanner.yml`, daily) · E2E security tests on Windows and Linux |
| **Weekly** | Dependabot update PRs · OpenSSF Scorecard · review of open security alerts (triaged within the week) · mutation testing of the encoders and validators · dependency health report · `cargo-geiger` report of `unsafe` use |
| **Per milestone** | Threat-model review (this document), recorded in [`docs/security/threat-model-reviews.md`](../security/threat-model-reviews.md), one entry per milestone (date, commit, scope, findings, accepted residuals) · manual review of all new IPC commands, `unsafe` blocks and file/process code paths · dependency licence and health review |
| **Per release** | Release gate (§8.10) · SBOM + provenance · signed artifacts |

**Nightly E2E security tests** run in the real app on both systems
([09 §9.2](09-quality-and-delivery.md#92-testing-strategy)) and check that:

1. every file in `tests/security/projects/` is rejected or opens in
   Restricted Mode, and no compiler process is ever started;
2. `build_start` and `run_start` called directly through Tauri's internal
   invoke on a restricted project are refused with `restricted`;
3. an unknown command is dropped by the isolation hook: the call is never
   answered, and the backend never sees it (its debug log names none);
4. unknown fields, an oversized document, program input over 64 KiB, an
   out-of-range terminal size and forged handles are refused;
5. HTML and script text in a project's strings and comments is shown
   literally and runs nothing (a canary global stays unset);
6. navigation to an external URL and `window.open` are blocked;
7. a trust-relevant change made outside the app (editing `trust.json`, or a
   define in the project file) returns the project to Restricted Mode;
8. script in the page cannot start a worker from a `blob:` or `data:` URL,
   while the app's own worker script starts, and the preview worker
   ([ADR-0016](../adr/0016-preview-in-a-web-worker.md)) runs under its own
   policy (§8.8): `eval` is refused there, and the IPC endpoint, which the
   page reaches, is not.

They are the specs in `apps/desktop/e2e/specs/security/`, whose README lists
every case, and `nightly.yml`'s `e2e-security` job runs them on Ubuntu and
Windows. They act as script injected into the editor would: through Tauri's
internal `invoke` and `postMessage` (§8.12), never through the app's IPC
client or the test hook, except that case 8 asks the test hook to probe the
editor's worker, which script in the page cannot reach. Their probes have
positive controls (a trusted build that the compiler watch must see, a
marked element that the injection probe must find, a reload that the
navigation check must notice, the app's worker script that must start), so
a broken probe cannot pass for a refused attack.

**Vulnerability handling.** Reports come in through GitHub private
vulnerability reporting ([/SECURITY.md](../../SECURITY.md)). Fixes are
developed in a private fork, released with a GitHub Security Advisory (and a
CVE where applicable), and noted in the changelog.

## 8.14 Residual risks (accepted, documented to users)

1. **Trusted code is fully privileged.** Once a user trusts a project, its
   program can do anything they can. Mitigations are clear warnings, Raw C++
   visibility and the optional sandbox (post-1.0).
2. **Webview engine vulnerabilities.** WebView2 is evergreen (auto-updating).
   WebKitGTK depends on the distribution, so we document keeping it updated.
3. **Linux process escape without cgroups.** A program that daemonises can
   outlive *Stop* when cgroup v2 user scopes are unavailable. This is
   documented, and the run status shows when containment is "process group
   only". The same applies when the app itself crashes: the app kills every
   build and run when it quits normally, but it does not use
   `PR_SET_PDEATHSIG`, so after a crash a program can keep running. With
   cgroups, the next start of the app kills the `b2c-*` scopes whose owner has
   died; without them, a process group can outlive the crash.
4. **Same-user malware** can tamper with anything we store. This is outside
   any user-space application's control.
