# 7. Toolchain, Compilation and Execution

> Status: **Draft v0.1** · Crates: `b2c-toolchain`, `b2c-process`, `b2c-build`, `b2c-store`, `b2c-app`, `b2c-cli` · Related ADR: [0008](../adr/0008-pty-and-containment-in-b2c-process.md)

## 7.1 Supported toolchains

| Toolchain | Minimum | Recommended | Notes |
| ----------- | --------- | ------------- | ------- |
| GCC (g++) | **11** | **13+** | 11: C++20 core, `-fdiagnostics-plain-output`. 13: `std::format`, SARIF diagnostics. 14: `<print>`, `-fhardened`. 15: `-fdiagnostics-add-output`. |
| Windows flavours | MinGW-w64 (UCRT or MSVCRT runtime) with GCC 11 or newer: MSYS2, WinLibs, Scoop/Chocolatey `mingw`, Strawberry Perl's bundled GCC | MSYS2 UCRT64 | Cygwin GCC is detected and **warned against** (binaries need `cygwin1.dll`). Legacy mingw.org (`C:\MinGW`) is flagged as outdated. TDM-GCC is detected, but its newest release (GCC 10.3) is below the minimum and flagged too old (`B2C-T1004`). |
| Linux | Distro GCC, `g++-NN` side-by-side versions, RHEL `gcc-toolset-N`, Homebrew-on-Linux | Distro GCC 13+ | |
| Clang | — | — | Detected and labelled *not supported yet*. The driver abstraction (`trait Toolchain`) leaves room for it post-1.0. |

## 7.2 Discovery

Discovery runs at startup (in the background, with cached results shown
immediately), on *Rescan*, and when a cached toolchain's fingerprint changes.
Starting the app never probes: it loads `toolchains.json`, and the background
discovery sends the `toolchainsUpdated` app event when it finishes
([02 §2.5](02-architecture.md#25-ipc-surface)). A rescan probes at most four
compilers at a time. A build that finds no usable toolchain, or not the
selected one, waits for a running discovery (at most 30 s) or starts one
when none has run, then chooses again. Cancelling the build ends its wait
at once; the discovery itself goes on and updates the list.

**Search order:**

1. The user-selected toolchain from settings (validated again before use).
   It is changed only by `toolchain_select`. Before each build its
   fingerprint is checked again, and a changed compiler is probed again
   (`B2C-T1009`). When the selected toolchain is missing or unusable, the
   build falls back to the first usable toolchain in discovery order and
   reports the warning `B2C-T1022`, never silently
   ([toolchain diagnostics](../reference/diagnostics/toolchain.md)).
2. **Windows**
   * `PATH` entries, **absolute paths only**: empty, relative and `.`
     entries are skipped, because on Windows they would resolve against the
     current directory.
   * Well-known locations: `C:\msys64\{ucrt64,mingw64,mingw32}\bin`, MSYS2
     installs found via the uninstall registry key's `InstallLocation`,
     `%USERPROFILE%\scoop\apps\{gcc,mingw,mingw-winlibs}\current\bin`,
     `%ProgramData%\chocolatey\lib\mingw\tools\install\mingw64\bin`,
     `%LOCALAPPDATA%\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.*\mingw64\bin`,
     `C:\TDM-GCC-64\bin`, `C:\Strawberry\c\bin`, `C:\MinGW\bin` (legacy).
   * Only files named exactly `g++.exe` are accepted. **`.bat`/`.cmd` files
     are never executed** (they go through `cmd.exe` parsing; see
     CVE-2024-24576 "BatBadBut").
3. **Linux**
   * `PATH` entries (absolute only): `g++`, then `g++-16` … `g++-11`.
     Linux (M3): `g++`, then every `g++-N` with N ≥ 11, newest first.
   * `/usr/bin`, `/usr/local/bin`, `/opt/rh/gcc-toolset-*/root/usr/bin`,
     `/home/linuxbrew/.linuxbrew/bin`.

`PATH` is the app's own, as it was when the app started: a rescan does not
see a later change of the user's path, so a compiler added to the path needs
a restart of the app (or *Choose g++ manually…*), and taking a folder off the
path never hides a compiler in a well-known location.

**Never searched:** the open projects' folders, each as a tree, except that
a project folder which is the user's home folder or a file-system or drive
root is excluded as that folder only; the build cache; the process's current
directory (that folder only); removable or network (UNC) paths (a UNC
toolchain can be added manually, with a warning); and relative `PATH`
entries. This prevents *binary planting*, where a project folder ships its
own `g++.exe`. "That folder only" means the files directly in it, not its
subfolders, so that starting the app from `/`, or saving a project directly
in the home folder, never hides `/usr/bin` or `~/.local/bin`. At startup the
app makes an empty owner-only folder (`<cache>/cwd/`) its current directory,
where no dialog of the app starts; the CLI keeps the caller's. The same
folder rule applies to a rescan, to the build-time check (`B2C-T1002`: a
selected or discovered toolchain whose canonical path lies in the open
project's canonical folder is refused) and to *Choose g++ manually…*. A
compiler a search skips is listed with its reason: inside an open project's
folder, inside the build cache, in the current directory, or on a network
folder. Its file is looked at, but it is never run; folders on a network
share are not looked into at all.

**Adding a compiler manually** (*Choose g++ manually…*,
`toolchain_add_dialog`): the user picks the file in a native dialog. The
dialog starts in a system folder (the system drive's root on Windows,
`/usr/bin` on Linux) with no file name filled in, never in the folder used
last, which is usually the folder a project was just opened from. On
Windows only a file named exactly `g++.exe` is accepted (`.bat`, `.cmd` and
anything else give `B2C-T1002`); a network path is accepted with the warning
`B2C-T1020`. The file is canonicalised; a file whose canonical path lies
inside an open project's folder (with the folder rule above) or the build
cache is refused with `B2C-T1002` before it is probed, because probing runs
it (the current directory is not refused here: a compiler chosen by its full
path does not depend on it). Otherwise
the file is probed and stored with the source *manual*, even when it fails
health checks (it is then listed as not usable, with its problems). Only a
file that is refused, or that cannot be probed at all, is not added: the
command returns `toolchainRejected` with the problems
([02 §2.5.5](02-architecture.md#255-errors)).

Each candidate is **canonicalised** (symlinks resolved; on Windows the path is
normalised and checked to be a regular file, not a reparse point into an
unexpected location), deduplicated by canonical path, and **fingerprinted**:
`(canonical path, size, mtime, SHA-256 of the driver binary, -dumpfullversion,
-dumpmachine)`.

The UI names a toolchain by its **toolchain ID**: `tc_` followed by the first
16 hex digits of the SHA-256 of its canonical driver path (UTF-8, or UTF-16LE
on Windows). The ID is stable across restarts, so the selection in the
settings survives them.

## 7.3 Capability probing

Probes run once per fingerprint, in parallel. Each probe has a 10 s timeout and
runs in a private temporary directory (inside the owner-only
`<cache>/probe-tmp/`) with the sanitised environment from §7.5.2. Results are stored in `toolchains.json` in the machine folder
([02 §2.7](02-architecture.md#27-persistence-locations); format in
[05 §5.9](05-project-format.md#59-machine-local-data)), which the app and the
CLI share.

A compiler whose probe timed out is probed once more with a 30 s timeout
before it is reported unusable (security software can delay the first start
of a new program); the setup page says so while that runs ("Checking g++
again…"). A probe in which an essential check timed out (the version and
target questions, `cc1plus`, hello world, the standards, the library
features, the diagnostics formats) reports `B2C-T1023` (it timed out; check
it again with *Rescan*) instead of "did not run" or "broken", is not usable,
and is not reused: the compiler is probed again the next time it is needed.
An optional check that times out (sanitizers, hardening, static linking)
only makes that capability unavailable, as when it fails: a sanitizer's test
program that hangs on this system never makes the compiler unusable.

| Probe | Method | Used for |
| ------- | -------- | ---------- |
| Version | `g++ -dumpfullversion` (fallback `-dumpversion`) | Minimum-version check, feature defaults |
| Target | `g++ -dumpmachine` (`x86_64-w64-mingw32`, `x86_64-linux-gnu`, `*-cygwin`, …) | Platform flags, Cygwin warning |
| Integrity | `g++ -print-prog-name=cc1plus` exists and runs; trivial compile+link+run of a hello-world probe | Detect broken or partial installs (common on Windows) |
| Clang masquerade | `g++ --version` mentions `clang` | Classify as Clang |
| Standards | `-std=c++17/20/23/26` (`c++2c` before GCC 14) with `-fsyntax-only` on an empty TU | Standard dropdown |
| Library features | `-fsyntax-only` snippets: `<format>`, `<print>`, `<stacktrace>`, `std::ranges`, `std::jthread`, `contains`, designated initialisers | Feature gating and fallbacks ([06 §6.10](06-compiler-pipeline.md#610-includes-and-support-helpers)) |
| Diagnostics format | Accepts `-fdiagnostics-add-output=sarif:…`? else `-fdiagnostics-format=sarif-file`? else `json`? else plain text | §7.5.3 ladder |
| Sanitizers | Link (and run) probe with `-fsanitize=address,undefined`; and with `-fsanitize=undefined -fsanitize-undefined-trap-on-error` | Debug configuration ([§7.4.3](#743-sanitizers-and-hardening)) |
| Hardening | `-D_FORTIFY_SOURCE=3`, `-fstack-protector-strong`, `-fstack-clash-protection`, `-fcf-protection` accepted and link OK; `-fhardened` links with `-O2` and prints no diagnostic | Release hardening |
| Static link | `-static` link of the probe (Windows) | Standalone `.exe` default |
| Debugger (M5) | `gdb` alongside g++ (same `bin`), `gdb --version` ≥ 10 | Debugger availability |

Over IPC the app shows each toolchain as `{ id, version, target, flavor,
displayPath, source, usable, selected, capabilities, problems }`.
`capabilities` lists the supported standards and whether `std::format`,
sanitizers and SARIF diagnostics are available; `problems` holds the probe's
diagnostics. `flavor` is a display name derived from the location (*MSYS2
UCRT64*, *WinLibs*, *System*, …) or `null`, and `source` is `path`,
`wellKnown` or `manual`. With the list come the compilers the last discovery
skipped, each as `{ displayPath, reason }` with `reason` one of
`projectFolder`, `buildCache`, `currentFolder` and `networkFolder`, and
`rechecking`, which is `true` while a second probe after a timeout runs.

## 7.4 From build options to `argv`

The backend constructs every compiler command line itself from **closed
enums** in the project's build configuration
([05 §5.3](05-project-format.md#53-top-level-structure)), plus machine-local
settings. Commands are built as `Vec<OsString>` and passed to the OS directly,
**never through a shell**.

### 7.4.1 Base flags

| Purpose | Flags |
| --------- | ------- |
| Standard | `-std=c++20` (or `gnu++20` with *GNU extensions*) |
| Encoding | `-finput-charset=UTF-8 -fexec-charset=UTF-8` |
| Stable output | `-fdiagnostics-color=never -fdiagnostics-urls=never -fmessage-length=0` + the diagnostics-format flags from §7.5.3 |
| Safety net | `-Wbidi-chars=any` (GCC 12+; [08 §8.4](08-security.md#84-code-injection-through-block-content)) |
| Project headers | `-iquote <build>/gen` |
| Misc | `-pipe` |
| Defines | `-D<Ident>=<value>` from validated `defines` (value rendered by the emitter's literal printer) |
| IDE-only | `-include <build>/ide/b2c_ide.hpp` (trace macros) only for *trace* builds (M5); the IDE init TU `<build>/ide/b2c_ide_init.cpp` compiled into IDE builds only (§7.6.3) |

### 7.4.2 Warning levels

| Level | Flags |
| ------- | ------- |
| `minimal` | `-Wall` |
| `helpful` (default) | `-Wall -Wextra -Wpedantic` |
| `strict` | `helpful` + `-Wshadow -Wconversion -Wsign-conversion -Wold-style-cast -Wnon-virtual-dtor -Woverloaded-virtual -Wnull-dereference -Wdouble-promotion -Wformat=2 -Wimplicit-fallthrough` |
| *warnings as errors* (toggle) | `-Werror` |

### 7.4.3 Sanitizers and hardening

| Configuration | Linux | Windows (MinGW-w64) |
| --------------- | ------- | --------------------- |
| **Debug** | `-O0 -g -fno-omit-frame-pointer -D_GLIBCXX_ASSERTIONS`, plus `-fsanitize=address,undefined -fno-sanitize-recover=undefined` when probed OK | `-O0 -g -fno-omit-frame-pointer -D_GLIBCXX_ASSERTIONS`, plus `-fsanitize=undefined -fsanitize-undefined-trap-on-error` when probed OK (ASan is not available for MinGW GCC; the UI says so) |
| **Release** | `-O2 -DNDEBUG` | `-O2 -DNDEBUG` |
| **Hardening** (default on) | `-fhardened` on GCC 14+ for optimised builds without AddressSanitizer (it includes `_FORTIFY_SOURCE` and `_GLIBCXX_ASSERTIONS`, which debug builds handle themselves), where the probe's optimised build with it printed nothing (Ubuntu's GCC defines `_FORTIFY_SOURCE` itself, so `-fhardened` warns there, `-Whardened`); otherwise `-U_FORTIFY_SOURCE -D_FORTIFY_SOURCE=3` (2 on GCC < 12) `-D_GLIBCXX_ASSERTIONS -fstack-protector-strong -fstack-clash-protection -fcf-protection -fPIE -pie -Wl,-z,relro,-z,now -Wl,-z,noexecstack` (each probe-gated) | `-fstack-protector-strong` (probe-gated) and `-Wl,--dynamicbase,--nxcompat,--high-entropy-va` (defaults in modern binutils, stated explicitly) |
| **Link** | dynamic (standard); `-pthread` when concurrency is used | `-static` by default so `.exe` files run anywhere (setting: *dynamic*); `-pthread` when concurrency is used |

Sanitizer and hardening choices that a toolchain cannot satisfy are dropped,
with an info diagnostic. They never fail the build.

### 7.4.4 Libraries and library profiles

A project (or library pack) **requests libraries by name** (`"libraries":
["sfml-graphics"]`). Names are resolved against machine-local **library
profiles**:

```json
{ "sfml-graphics": {
    "includeDirs": ["C:\\libs\\SFML-3.0\\include"],
    "libDirs":     ["C:\\libs\\SFML-3.0\\lib"],
    "link":        ["sfml-graphics", "sfml-window", "sfml-system"],
    "runtimeDirs": ["C:\\libs\\SFML-3.0\\bin"],
    "subsystem":   "console" } }
```

* These become `-isystem <dir>`, `-L <dir>` and `-l<name>` arguments. Every
  directory is chosen via a native dialog, canonicalised and verified to
  exist. Link names are validated against `[A-Za-z0-9_+.-]{1,64}`.
* **Linux pkg-config integration.** A profile may say `"pkgConfig": "sfml-all"`.
  The output of `pkg-config --cflags --libs` is tokenised and **allowlisted**
  to `-I`, `-isystem`, `-L`, `-l`, `-D<ident>[=<value>]` and `-pthread`.
  Anything else is dropped with a warning.
* An unresolved library name stops the build with a guided fix: *"This
  project needs the library `sfml-graphics`. Set it up…"*.
* `subsystem: "windows"` (GUI apps without a console) maps to `-mwindows` on
  Windows. It is a closed enum.

### 7.4.5 Machine-local extra flags (advanced)

Experienced users may add extra compiler or linker flags in **machine
settings**, never in projects:

* They are entered as an argv list (one flag per row), not a shell string.
* **Changing them requires a native confirmation dialog raised by the
  backend**, so script running in a compromised webview cannot set them
  silently.
* A denylist rejects flags that execute code, write files or break the
  pipeline: `-fplugin*`, `-B*`, `-wrapper`, `-specs*`/`--specs*`, `@<file>`
  (response files), `-o`, `-x`, `-save-temps*`, `-fdump-*`, `-M*`/`-MF`,
  `-fprofile-*=<path>`, `-fdiagnostics-*`, `-Wl,-plugin*`/`-Xlinker -plugin`,
  `-fuse-ld=<path>`, `--sysroot`, `-iplugindir*`, `-print-*`, `-v`/`-###`.
  The denylist is unit-tested and documented.

## 7.5 Compiling

### 7.5.1 Build directory

```text
<cache>/builds/<projectFolder>/<config>-<optionsHash8>/
├── lock                     held by the build using this folder; its mtime is the entry's last use
├── gen/                     generated sources (rewritten only when content changes)
│   ├── main.cpp  main.hpp  player.cpp  player.hpp  b2c_support.hpp
├── ide/                     IDE-only init unit and trace header (never exported)
├── obj/<tu>-<keyHash12>.o   content-addressed objects, with <tu>-<keyHash12>.messages.json beside each (M3)
├── tmp/                     private temporary folder (the compiler's TMP/TMPDIR); a unit's object and messages while it compiles
├── diag/<tu>.sarif          per-TU diagnostics
├── out/<slug>[.exe]         final executable (mode 0700 on Linux)
├── sourcemap.json
└── build-manifest.json      projectHash, toolchain fingerprint, IDE flag, argv per step, executable hash, result
```

* `<cache>` is the cache root of [02 §2.7](02-architecture.md#27-persistence-locations)
  (`%LOCALAPPDATA%\Blocks2Cpp\` on Windows, `$XDG_CACHE_HOME/blocks2cpp/` on
  Linux), shared by the app and the CLI.
* Directories are created with `create_dir` (not `create_dir_all` past the
  cache root), refusing to follow symlinks or junctions inside the cache. They
  are owner-only on Linux.
* File names derive only from validated module names
  (`[a-z0-9_-]{1,64}`, lower-cased). They never come from user text, and a
  name that is a Windows device name is refused.
* `<projectFolder>` (also used for the sandbox folder, §7.6.2) is the project
  ID in lower case plus the first 8 hex digits of the SHA-256 of its exact
  spelling, for example `prj_hello-1a2b3c4d`. IDs that differ only in case
  never share a folder on a case-insensitive file system, and no ID can name
  a Windows device (`CON`, `NUL`, `COM1`, …).
* `<config>-<optionsHash8>` is the configuration (`debug` or `release`) and
  the first 8 hex digits of a hash over everything that changes the output
  besides the project content: the toolchain's SHA-256 and canonical path,
  the build configuration, the language settings, the defines, the indent
  width and whether this is an IDE build. IDE and CLI builds of the same
  project therefore never share an executable (only IDE builds contain the
  init unit, §7.6.3).
* A build holds an exclusive lock on `lock` from checking whether the program
  is up to date until it records the result, so two builds of the same project
  at once (two copies of a project file keep its ID) never leave an
  executable that does not match its recorded inputs.
* **`build-manifest.json`** records a successful build:
  `{ format: "blocks2cpp/build-manifest", formatVersion: 1, projectHash,
  toolchain: { path, size, modifiedNs, sha256, version, target }, ide,
  steps: [{ kind, argv }], executable: { name, size, sha256 },
  result: "success" }`, where a step's `kind` is `compileAndLink`, `compile`
  or `link`. It is written atomically only after success and deleted when a
  build is cancelled or fails, so a manifest always describes the executable
  next to it. Before a program starts, `run_start` reads it again and checks
  the executable's size and SHA-256 (`staleBuild` on a mismatch). It replaces
  M1's build stamp; `sourcemap.json` stays.
* A build is **up to date** when the manifest matches the project hash, the
  toolchain and the IDE flag, the executable matches its recorded size and
  hash, and no generated or IDE file changed on disk. A build that has to
  rewrite any of those files deletes the manifest first, so a new generator
  version that produces different code for the same project hash always
  recompiles. (M5) A build whose generated files are byte-identical to the
  last successful build's is up to date even when the project hash changed,
  so editing a parked block does not recompile
  ([ADR-0012](../adr/0012-parked-blocks.md)).
* **Object cache key** = SHA-256(toolchain fingerprint ‖ normalised argv
  without output paths ‖ TU contents ‖ contents of all generated project
  headers ‖ support header). System headers are covered by the toolchain
  fingerprint. This is simpler and more reliable than modification times.
  The object cache matters only for multi-module projects and arrives with
  them in M3; until then a project's translation units are compiled straight
  into `out/`.
* **In M3** (wave W3) `gen/` holds exactly the generated files: after
  writing, the build deletes every regular file of `gen/` (found with
  `symlink_metadata`, never through a link) whose name passes the
  generated-name rule and is not among this build's generated files, so a
  renamed or deleted module leaves no stale file; a deletion counts as a
  change, and a `gen/` file that cannot be deleted fails the build. `b2c
  generate`, which writes into a folder the user chose, never deletes.
* **The object cache** (M3, wave W3) applies to builds of several units.
  The key above uses the build manifest's toolchain fingerprint (path, size,
  modification time, SHA-256, version, target), the compile argv without its
  source and output paths, the unit's text and every generated header in
  path order with `b2c_support.hpp`. A unit is compiled to `tmp/<stem>.o`,
  its parsed messages written to `tmp/<stem>.messages.json`, and both are
  renamed into `obj/<stem>-<key12>.o` and `obj/<stem>-<key12>.messages.json`
  once it has compiled. The temporaries keep the source's stem because GCC
  13 and 14 name a unit's SARIF file after the output's stem. A unit whose
  two files exist is not compiled again: its messages file
  (`{"format": 1, "output": …}`, at most 4 MiB, a regular file, read with
  unknown fields refused) is replayed and mapped with the current source
  map, so a reused unit's warnings are still reported; anything wrong with
  it is a miss. A failed or cancelled build removes only its temporaries
  and the executable, so after fixing an error in one unit only that unit
  compiles. After a successful link, `obj/` keeps only that build's files;
  this pruning is best effort (a file that cannot be deleted is logged and
  left, since its key is in its name and it is never reused by mistake).
  Progress counts reused units as compiled at once.
* LRU eviction when the cache exceeds 2 GiB (`buildCache.maxBytes`, an
  option of the Settings page from M5). Entries untouched for 30 days are
  pruned at startup and after each build. *Clear build cache* is on the
  Settings page.

**Eviction and clearing:**

* The unit is one `builds/<projectFolder>/<config>-<optionsHash8>/` folder.
  Its last use is the modification time of its `lock` file, which every build
  and run touches. A build touches it when it takes the lock and again, still
  holding the lock, when it finishes as `built` or `upToDate`.
* After each finished build and at startup, the app removes the entries
  unused for 30 days, then the least recently used entries while the cache is
  larger than `buildCache.maxBytes` (default 2 GiB,
  [05 §5.9](05-project-format.md#59-machine-local-data)). The eviction after
  a build never removes that build's own folder, even when another build or
  run used an entry since, so the program the user is about to run is still
  there.
* The most recently used entry is never evicted for size, and a run holds a
  shared lock on its entry's `lock` file for as long as it runs. An entry
  whose lock is held (a build or run is using it) is skipped, and so is an
  entry whose `lock` is a link or not a regular file. Links
  and junctions are never followed, every folder is checked to lie inside the
  canonical cache root before it is deleted, and project folders left empty
  are removed. Only `builds/` is touched: `sandbox/` and `toolchains.json`
  are never evicted. (M3) Sandbox folders unused for 30 days are removed at
  startup unless a program runs in them. A run in a sandbox marks it used:
  its lock file beside it, `<cache>/sandbox/<projectFolder>.lock`
  (owner-only, outside the folder the program sees), gets its modification
  time set, and a shared lock on it is held for as long as the program
  runs. The removal keeps the rules above (no link followed, every level a
  real folder inside the canonical `sandbox/` folder; a link there is
  removed itself), holds the lock exclusively while it deletes the folder,
  and removes the lock file last. A sandbox without a lock file (made
  before M3) is given one and so counts from then. Only the app prunes.
* Only the app evicts. The CLI never deletes cache entries.
* *Clear build cache* (on the Settings page, [04 §4.12](04-user-interface.md#412-settings-page);
  `build_cache_clear`) deletes everything in `builds/` except entries in use
  and reports the bytes freed and the number of entries skipped.

### 7.5.2 Invocation

* **Executable:** the toolchain's canonical absolute path.
* **Working directory:** `<build>/diag` (so SARIF files land there).
* **Environment (allowlist, not denylist):**
  * Windows: `SystemRoot`, `windir`, `SystemDrive`, `TEMP`/`TMP` → a private
    temp dir, `PATH` → `<toolchain bin>;%SystemRoot%\System32;%SystemRoot%`,
    `LANG=C`.
  * Linux: `PATH` → `<toolchain dir>:/usr/local/bin:/usr/bin:/bin`, `HOME`,
    `TMPDIR` → a private temp dir, `LC_ALL=C.UTF-8` (fallback `C`).
  * Plus a user-configured pass-through list (machine settings) for unusual
    setups.
  * Removed by construction: `CPATH`, `CPLUS_INCLUDE_PATH`, `LIBRARY_PATH`,
    `COMPILER_PATH`, `GCC_EXEC_PREFIX`, `DEPENDENCIES_OUTPUT`,
    `SUNPRO_DEPENDENCIES`, `GCC_COLORS`, `LD_PRELOAD`, … This gives
    determinism and defence in depth against environment-based tampering.
* **Parallelism:** TUs compile concurrently, up to `min(cores, 8)`. Linking
  starts when all TUs have succeeded. A single-TU project is compiled and
  linked in one invocation.
* **Object paths** (M3, wave W3). In the compiler's argv the objects are
  relative to its working directory: `../obj/<stem>-<key12>.o` for a cached
  unit, `../tmp/<stem>.o` while it compiles, and `../out/<stem>.o` without
  the cache; the executable and the sources stay absolute. So 257 objects
  with 64-character stems keep the link argv under 26,000 characters, below
  Windows' 32,767 with room for what collect2 and ld add (the nightly
  256-module Windows build checks it). Everything that opens or deletes an
  output uses the step's absolute path, never the argv's text.
* **Limits:**
  * Timeout per TU: 120 s (a setting from M5).
  * Memory: 4 GiB per invocation. On Windows, a Job Object
    `JobMemoryLimit`. On Linux, a cgroup-v2 transient scope (`MemoryMax`)
    when a user systemd instance is available; otherwise `RLIMIT_AS`, which
    the compiler process sets on itself between `fork` and `exec` (so every
    process it starts inherits it; never above the limit it would inherit),
    plus an RSS watchdog.
  * Process count: Job Object `ActiveProcessLimit` 32 / cgroup `pids.max`.
  * Captured stderr is capped at 4 MiB and the rest is truncated with a
    notice.
  * Template bombs or `#include "/dev/zero"` in Raw C++ hit these limits and
    produce a clear *"The compiler ran out of time/memory"* message.

**Linux containment in detail** ([ADR-0008](../adr/0008-pty-and-containment-in-b2c-process.md)):

* **cgroup v2 scopes.** When the app starts, it checks once that cgroup v2
  controllers exist, that `systemd-run` exists at `/usr/bin/systemd-run` or
  `/bin/systemd-run` (an absolute path, never `PATH`), that
  `XDG_RUNTIME_DIR` is set, and that a trial scope
  (`systemd-run … -- cat /proc/self/cgroup`, which also shows where the
  manager creates scopes) succeeds within 5 s. If so, each compiler (and each
  program, §7.6.2) runs as
  `systemd-run --user --scope --quiet --collect --expand-environment=no --unit=b2c-build-<appPid>-<16 hex> -p MemoryMax=4G -p MemorySwapMax=0 -p TasksMax=32 -- <g++> <args>`.
  `--expand-environment=no` (systemd 254 and later; left out for older
  versions, which reject it) stops `systemd-run` from expanding `$VARS` in the
  arguments. The scope also catches processes that leave the process group.
  `TasksMax` counts threads as well as processes. Without the `memory` or
  `pids` controller in the scope, the same limits fall back to the watchdogs
  below, counting the scope's processes.
* `systemd-run` needs `XDG_RUNTIME_DIR` (and `DBUS_SESSION_BUS_ADDRESS`, when
  set) to reach the user's service manager. These two are the only variables
  added to the compiler's allowlisted environment, and only when a scope is
  used; `systemd-run` itself also sets `INVOCATION_ID`.
* Stopping writes `1` to the scope's `cgroup.kill`, falling back to `SIGKILL`
  for every process in `cgroup.procs` until it is empty. An `oom_kill` in
  `memory.events` is reported as running out of memory (a `C:limit`
  diagnostic for compilers). After `--collect` has removed an empty scope, a
  run that failed counts as out of memory when the parent folder's
  hierarchical `oom_kill` count grew while it ran; an out-of-memory kill in a
  sibling group at the same moment can therefore be misreported, which is
  harmless.
* **Fallback.** Without cgroups, the compiler runs in its own process group
  with `RLIMIT_AS`, and an **RSS watchdog** adds up the resident memory
  (`VmRSS` in `/proc`) of the group's processes every 100 ms and kills the
  group above 4 GiB, reported the same way. A process's resident memory
  never exceeds its address space, so in practice `RLIMIT_AS` refuses a
  compiler process memory before the watchdog sees it. GCC then stops with
  its own *virtual memory exhausted* or *`<program>`: out of memory
  allocating …* line on stderr (outside its diagnostics, so the SARIF or JSON
  output has no error for it). A compiler run that fails with such a line is
  reported the same way, as a `C:limit` diagnostic with that text attached.
  It is never reported as `C:failed` or as a compiler crash (`C:crashed`),
  even when `cc1plus` then crashes, and it is not retried with plain-text
  diagnostics as a crash is.
* At startup, `b2c-*` scopes left behind by an app instance that no longer
  runs are killed ([08 §8.14](08-security.md#814-residual-risks-accepted-documented-to-users)).

### 7.5.3 Diagnostics capture and mapping

**Format ladder** (chosen from the probe results):

| GCC | Mechanism | Human-readable text |
| ----- | ----------- | --------------------- |
| 15+ | `-fdiagnostics-add-output=sarif:file=<tu>.sarif`; when one invocation compiles several sources, `sarif:version=2.1` without `file=`, so GCC names one file per source | Kept on stderr as normal |
| 13–14 | `-fdiagnostics-format=sarif-file` (writes `<source>.sarif` into the working directory) | Reconstructed from SARIF |
| 11–12 | `-fdiagnostics-format=json` (stderr) | Reconstructed from JSON |
| other / unknown | `-fdiagnostics-plain-output`, parsing `file:line:col: severity: message [-Woption]` + `note:` continuation lines | Raw text |

**Mapping:**

1. Parse the results with strict, size-limited parsers (SARIF/JSON via
   `serde` with minimal structs; the text parser is hand-written and
   fuzz-tested).
2. Map file + line + column through the source map to the innermost
   block/part ([06 §6.9](06-compiler-pipeline.md#69-source-maps)). Include
   chains (`In file included from…`) and template-instantiation notes become
   `related` locations.
3. Apply the **friendly message catalog**: rules keyed by GCC option and/or
   anchored message patterns, with tests against fixtures recorded from each
   supported GCC. For example:
   * `no match for 'operator<<'` → *"Can't print a value of type `Point`.
     Tick **printable** on the struct, or print its fields."*
   * `undefined reference to 'foo(int)'` (linker) → *"`foo` is declared but
     has no body. Check its **define** block or library setup."*
   * Errors inside Raw C++ → shown on the raw block, with the line underlined
     in its editor.

   **In M3** (wave W4) the rules run in the frontend, on the diagnostics the
   build reports, so the backend's messages and the IPC are unchanged. A rule
   matches the diagnostic's option (`-Werror=` read as `-W`) or an anchored
   pattern of the first line of g++'s message in `raw`, and puts in the
   names g++ quotes. Its text replaces the message's g++ part (a warning
   reads *g++ warns:* and the text; a generator-bug error keeps its label
   and gains the text after it); `raw` is kept, so *Show C++ compiler
   message* shows g++'s own words, and a message no rule matches is left as
   it is. The rules cover a missing header and a program file that cannot
   be written (neither labelled a generator bug), an undefined reference,
   printing a value that cannot be printed, a compiler without
   `std::format`, and the warnings of `-Wconversion`, `-Wfloat-conversion`,
   `-Wsign-conversion`, `-Wsign-compare`, `-Wshadow`, `-Wunused-variable`,
   `-Wunused-but-set-variable`, `-Wmaybe-uninitialized`, `-Wuninitialized`,
   `-Wdiv-by-zero`, `-Woverflow`, `-Wdouble-promotion`,
   `-Wimplicit-fallthrough` and `-Wnull-dereference` (which g++ names
   `-Wimplicit-fallthrough=`, as an option with a level). Their fixtures
   are recorded from each GCC as a build reports the messages (b2c-build's
   `friendly_fixtures` test: one program per rule, built with the *strict*
   warnings in the compiler's environment), one file per GCC major version
   and system; CI records them again with every GCC it has (11 to 15 on
   Linux, MSYS2's on Windows) and fails when they differ from the committed
   file.
4. **Several units** (M3, wave W3). Every unit that includes a header
   reports that header's messages: a message several units report at one
   place, with the same code, severity and text, is kept once, with the
   later copies' related places and raw text merged into it. An unmapped
   place goes to its file's module, and one in `b2c_support.hpp` to the
   project. A reused unit's messages are replayed from the object cache
   (§7.5.1). The build output keeps every unit's raw text.
5. **Generator bug detection.** Code generated from non-raw blocks should
   never fail to compile when the analyser reported no errors. If it does,
   the diagnostic is labelled *"This looks like a bug in Blocks2Cpp"* and
   offers *Copy bug report* (a sanitised report with the minimal block
   subtree, generated C++ and g++ version, copied to the clipboard; nothing is
   sent anywhere).

### 7.5.4 Cancellation

A new build for the same project, *Stop*, or closing the project cancels the
session. This means killing the compiler process tree (Job Object termination
on Windows; `SIGTERM` to the process group on Linux, then `SIGKILL` after 2 s)
and discarding partial outputs. Cached objects are only ever written by
atomic rename after a successful compile, so the cache cannot be corrupted.

* The 2 s grace applies to the compiler runs of builds, both on cancel and on
  timeout. Capability probes are killed at once.
* A cancelled build deletes its partial outputs and its build manifest and
  finishes with the outcome `cancelled`, whatever the step it was in had
  found (a project with errors cancelled while its C++ is generated is
  `cancelled`, not `projectErrors`). Cancelling a build that has already
  finished does nothing.
* A cancelled session stops at its next check: between the stages of the
  front end (after loading, resolving and analysing), while the toolchain is
  chosen (including the wait for a running discovery, §7.2, and the probe of
  a changed compiler), while it waits for the build folder's lock, and
  between compiler steps. A build replaced by a newer one therefore stops
  within one stage instead of generating C++ nobody will use.
* A build runs as a *session* on its own thread with a cancellation token;
  `build_start` returns its `buildId` at once, and the session reports
  progress, diagnostics and exactly one `finished` event through its channel
  ([02 §2.5](02-architecture.md#25-ipc-surface)). The toolchain is chosen on
  the session's thread, after `build_start` has returned, and only for a
  project without errors; a choice that waits for the startup discovery (at
  most 30 s) never delays `build_start`. The record of a build
  (outcome, project hash, executable, the document it built) is kept until
  its project closes, at most 8 per project: older build IDs become unknown
  (`unknownBuild`).
* Progress counts translation units. A single-unit build, compiled and linked
  in one invocation, reports `compile` 0/1, then `compile` 1/1 and `link`
  1/1.

## 7.6 Running programs

### 7.6.1 Preconditions

* The project is **trusted** ([08 §8.3](08-security.md#83-workspace-trust-and-restricted-mode)).
* A successful build exists whose `projectHash` and options match. Otherwise
  Run builds first.
* The analyser reports no errors with the current lint levels
  ([06 §6.6](06-compiler-pipeline.md#66-stage--types-flow-checks-and-lints)).
  Lint levels are not part of the project hash, so this is checked even when
  a matching build exists. It applies to ⟲ Run again too.

`run_start` reuses the build's own analysis (M3): a build records what its
analysis depended on (the generator options) and how many analyser errors
it found, and `run_start` runs the front end again only when the latest
document's hash or those inputs differ from the build's, which in practice
means after a settings change.

The backend checks these itself and never relies on the UI:

* `build_start` validates the document and keeps it as the project's latest
  document, then checks trust: a restricted project gives `restricted`, and
  no build folder is created and no process is started.
* `run_start` refuses, in this order: a build of a project that is no longer
  open (`unknownBuild`); a project that is not trusted now (`restricted`); a
  build whose outcome is not `built` or `upToDate` (`buildNotSuccessful`); a
  build whose `projectHash` differs from the hash of the latest document the
  backend received for the project, or whose executable no longer matches its
  build manifest (`staleBuild`); and a document with analyser errors
  (`projectErrors`, with the count).
* Closing the project, or shutting down, while `build_start` or `run_start`
  is still preparing never leaves its compiler or program behind: once the
  build or program exists, the command checks again, and if the project was
  closed meanwhile it cancels the build or stops the program and answers
  `unknownHandle` (build) or `unknownBuild` (run), or `internal` after
  shutdown. The close removes the project before it stops its work, so
  either the close sees the new build or program, or the command sees the
  close.

### 7.6.2 Spawning

* **PTY:** our own PTY layer in `b2c-process` (ConPTY on Windows 10 1809+,
  `openpty` on Linux; [ADR-0008](../adr/0008-pty-and-containment-in-b2c-process.md))
  with the size of the xterm.js viewport. When the console is resized the
  program gets the new size (`run_resize`): new rows at once, new columns
  once the console's width has stayed the same for 100 ms, as each change of
  width reflows the whole scrollback. *Pipe mode* is a fallback
  (and the CLI default when not attached to a terminal). On Linux the program
  is a session leader with the PTY as its controlling terminal; on Windows it
  is created suspended, assigned to the Job Object, and only then resumed.
* **argv:** `[<out>/<slug>, ...runArgs]` from the run options list, passed
  without a shell.
* **Working directory:** the project folder (default) or a per-project
  sandbox folder in the cache. Users choose; the choice is stored per project
  as an enum.
* **In M2** the arguments and the working directory come from the document
  that was built (`run.args`, `run.workingDirectory`); `run_start` takes only
  the terminal size. A project that has never been saved has no folder, so it
  always runs in its sandbox folder, `<cache>/sandbox/<projectFolder>/`.
* **Input from a file** (M3). `run_input_file` (`get`, `choose` with a
  native open dialog the backend raises, or `clear`) answers only the
  chosen file's name; the path stays in the backend, keyed by the project,
  until the app ends. `run_start` opens the file read-only and refuses
  anything but a regular file (`io`; on Linux it is opened non-blocking and
  checked with `fstat` first). The program then runs with pipes: its
  standard input is the file itself, its output goes to the console, and
  its console input is closed from the start (`inputClosed`). An input file
  wins over the external terminal.
* **External terminal** (M3, `run.externalTerminal`). On Linux the terminal
  is the first found, only in `/usr/bin` and `/bin`, of
  `x-terminal-emulator -e` (only when it leads to `xterm`, `uxterm`,
  `lxterm`, `kitty`, `alacritty`, `foot` or `urxvt`), `konsole --nofork -e`,
  `xfce4-terminal --disable-server -x`, `kitty`, `alacritty -e`, `foot`,
  `xterm -e` and `gnome-terminal --wait --`. It runs
  `/bin/sh -c <fixed script> b2c-run <status file> <program> <args…>`: the
  program and its arguments are positional parameters, never part of the
  script, so no shell parses them. The script runs the program, writes its
  exit status into a status file in a new owner-only folder and waits for
  Enter; the terminal is in the run's cgroup scope, so Stop ends it and the
  program. `gnome-terminal`, tried last, is the exception: it hands its
  window to `gnome-terminal-server`, so the program runs outside the run's
  scope, limits and environment, and Stop ends only the waiting client
  (decision W3-D9; residual §8.14 item 3). The exit event reports the status from the file, or, without one
  (the window was closed first), that how the program ended is not known,
  as `stopped`. With process-group containment only, Stop could not reach
  the program, so no terminal is used. On Windows the program is created
  with `CREATE_NEW_CONSOLE`, suspended, put in its Job Object and resumed,
  and the IDE init unit waits for a key before its window closes (§7.6.3).
  When no terminal can be used, `run_start` gives `noExternalTerminal` and
  the console offers to run there instead.
* **Files the program touches** (decision M3-D3). A program reads and
  writes only the files its blocks name, as the user who runs it: a path
  that is not a full path is relative to the working directory. *for each
  line in file*, *open file* for reading and *file exists* read; *open file*
  for writing or adding to the end writes the path its block holds (since
  M3's wave W2). No block deletes, lists or creates folders: those blocks
  wait for M4's filesystem pack and its threat review
  ([03 §3.7.10](03-block-language.md#3710-files)).
* **Environment:** the user's own environment (programs legitimately need it)
  minus IDE-internal variables, plus:
  * `TERM=xterm-256color` (Linux)
  * Library-profile `runtimeDirs` (and the toolchain `bin` when linked
    dynamically on Windows) prepended to `PATH` / `LD_LIBRARY_PATH`. A
    Windows program is linked dynamically only when static linking does not
    work with the toolchain (`B2C-T1013`); its build record then names the
    toolchain's `bin` folder, which goes first on `PATH` (separated by `;`,
    keeping the variable's own spelling), so the program finds the
    compiler's DLLs before any other copy. A statically linked program's
    `PATH` is the user's.
  * `ASAN_OPTIONS=halt_on_error=1:detect_leaks=1` and
    `UBSAN_OPTIONS=print_stacktrace=1:halt_on_error=1` for sanitizer builds
  * `B2C_EVENTS=<channel>` (IDE runs only, §7.7)
* The **IDE-internal variables** removed are `B2C_*`, `TAURI_*`, `WEBVIEW2_*`,
  `WEBKIT_*`, `APPDIR`, `APPIMAGE`, `ARGV0` and `OWD`. `detect_leaks=0`
  replaces `detect_leaks=1` where leak detection is not available
  (`B2C-T1021`). In M2 `B2C_EVENTS` is never set, because the event channel
  arrives in M5. How the AppImage's library path is handled is settled with
  the AppImage bundle (M6).
* **Containment:** Windows Job Object with `KILL_ON_JOB_CLOSE`, so closing the
  app always kills the program tree. Linux: a new process group, and a
  cgroup-v2 scope when available (which also catches double-forked or
  `setsid` children).
* On Linux the scope is created as for compilers (§7.5.2), named
  `b2c-run-<appPid>-<16 hex>`, without memory or task limits. `RLIMIT_AS` is
  never applied to programs, because it breaks AddressSanitizer; the optional
  memory cap of the settings (M5) is enforced by the RSS watchdog instead. The
  `started` run event reports the containment that was actually used
  (`jobObject`, `cgroup` or `processGroupOnly`) and whether the program runs
  in a PTY or with pipes.

### 7.6.3 IDE init unit

For IDE runs only, a small extra translation unit (`ide/b2c_ide_init.cpp`) is
linked in. It **never appears in the generated code view or in exports**, and
the console header says *"Running with IDE helpers"*. Its static initialiser:

* **Windows:** sets the console input/output code pages to UTF-8, so
  `std::cout << "héllo ✓"` displays correctly.
* Installs a `std::set_terminate` handler that reports an uncaught exception's
  type and `what()` (and a `<stacktrace>` when the toolchain supports it) to
  the event channel, then calls `std::abort()`.
* Opens the event channel if `B2C_EVENTS` is set and is otherwise a no-op.

Keeping this in a separate TU keeps `<windows.h>` and IDE plumbing out of the
user's code. Its stem cannot clash with a module's: a module name that
starts with `b2c` does not build (`B2C-E0221`,
[05 §5.6](05-project-format.md#56-validation-limits)).

**In M2** the unit does only the first item. It is written to
`<build>/ide/b2c_ide_init.cpp` for IDE builds, compiled in the same g++
invocation as `main.cpp` and linked on both systems; on Windows its static
initialiser sets the console code pages to UTF-8, and elsewhere it does
nothing. It never reads `B2C_EVENTS`. The terminate handler and the event
channel arrive in M5. **In M3**, when the app runs the program in a window
of its own on Windows, it sets `B2C_EXTERNAL_TERMINAL=1`; the unit removes
the variable first, so the program's own children never see it, and waits
for a key (`_getch`) before the window closes. A program that crashes
closes its window at once, and the console says how it ended. Because the
IDE flag is part of the build folder's
options hash (§7.5.1), builds with and without the unit never share an
executable, and the CLI's builds never contain it. A compiler diagnostic
located in `ide/` is reported as *"This looks like a bug in Blocks2Cpp"*
(§7.5.3).

### 7.6.4 Exit decoding

| Outcome | Shown as |
| --------- | ---------- |
| Exit code 0 | *Finished (exit code 0)* |
| Exit code n | *Finished with exit code n*; a non-zero code is highlighted |
| Linux `SIGSEGV` / Windows `0xC0000005` | *Crashed: the program tried to use memory it doesn't own (segmentation fault / access violation).* Common causes are listed: an index out of range with *fast unchecked access*, a null pointer, or a dangling reference. |
| Windows `0xC00000FD` / Linux `SIGSEGV` with a stack-overflow pattern | *Crashed: stack overflow, probably infinite recursion*; from M5 also *in `<function>`* |
| `SIGFPE` / `0xC0000094` | *Crashed: integer division by zero* |
| `SIGABRT` / exit code 3 / `0xC0000409` | *Stopped itself: an uncaught error or failed check*, plus the details from the event channel if any |
| Sanitizer report | Parsed (`ERROR: AddressSanitizer: heap-buffer-overflow …`), summarised, and mapped to blocks via the stack frames |
| Stopped by the user | *Stopped* |

Runtime diagnostics (`R:*`) appear in the Problems panel and on blocks when a
location could be mapped.

The texts are those of `b2c_process::ExitStatus::describe`, which also covers
illegal instructions from safety checks, `Ctrl+C`, termination, kills,
running out of memory, heap corruption, a missing DLL, a broken pipe and
resource limits. A crash message ends with its technical name in brackets,
for example *(SIGFPE)* or *(exception 0xC00000FD)*. The `exit` run event
carries the status, a closed `crash` kind and this message
([02 §2.5](02-architecture.md#25-ipc-surface)).

**Sanitizer reports in M2.** The backend scans the program's output for
`==<pid>==ERROR: AddressSanitizer: <kind>` and UndefinedBehaviorSanitizer's
`runtime error:` at the start of a line, with at most 4 KiB of state. The exit
message then summarises the report, for example *Crashed:
heap-buffer-overflow (AddressSanitizer)*, and the `exit` event carries
`{ tool, kind }`. Mapping the report to blocks through its stack frames, and
naming the function, arrive in M5. The scanner is fuzzed. LeakSanitizer
reports (`ERROR: LeakSanitizer`) are not matched in M2, so a Debug program
that only leaks shows *Finished with exit code 23*; whether to summarise them
is decided with the M5 runtime diagnostics.

### 7.6.5 Run limits

* No wall-clock limit by default (interactive programs), with a prominent
  **Stop** button. The CLI has `--timeout`.
* Optional memory cap and process cap (Job Object / cgroup) in settings.
* **Output flood protection:** the backend coalesces output into batches every
  ≤ 16 ms. If the frontend falls behind, intermediate output beyond the
  scrollback cap is dropped with a *"… 1,204,331 lines skipped"* marker,
  so the UI never freezes.
* **Memory and process limits** stop the program at once (no grace period).
  Its `exit` event then reports `crash: outOfMemory` with *Crashed: the
  program ran out of memory*, or `crash: resourceLimit` with *Stopped: the
  program started too many processes*, rather than the signal that ended it.
  A program the system's out-of-memory killer ends inside its cgroup scope
  is reported the same way. In M2 programs have no caps, so only the system
  can end one this way.

How the flood protection works ([02 §2.5](02-architecture.md#25-ipc-surface)):

* Output batches are numbered from 1. The console acknowledges what it has
  written with `run_ack`, at most every 100 ms.
* While more than 4 MiB is unacknowledged, the backend keeps only the last
  `console.scrollbackLines` lines (at most 8 MiB) and counts the lines it
  drops. When the acknowledgements catch up, it sends a `skipped` event with
  the exact count, then the kept tail. Without acknowledgements the backend
  still keeps only the tail, so its memory stays bounded. The console also
  counts as behind when more than 1,024 batches are unacknowledged, so a
  console that never acknowledges costs bounded memory even when output only
  trickles.
* The `skipped` count is the number of line breaks dropped. A single line
  longer than 8 MiB can be cut without its break, so `lines` can be 0.
* An acknowledgement after the program ended succeeds (late acknowledgements
  are normal); `run_input`, `run_resize` and `run_stop` then give
  `notRunning`. An acknowledgement above the last batch sent gives
  `invalidRequest`. The last 64 ended runs are remembered, so calls for them
  give `notRunning` rather than `unknownRun`. Only the number of batches an
  ended run sent is kept: its pseudo-terminal or pipes and its process
  handles are released when it ends.
* The `exit` event always follows the last output batch: its `afterSeq` names
  the number of batches before it.
* **Ending the input** (M3, `run_close_input`, the console's *End input*)
  tells the program that nothing more will be typed, behind the input
  already queued: with pipes the program's input pipe is closed; in a Linux
  pseudo-terminal the terminal's end-of-file character is written once, or
  twice when a partly typed line may be waiting (the first hands that line
  over); in a Windows pseudoconsole `Ctrl+Z` and Enter are written, after an
  Enter of its own when a partly typed line may be waiting. A second close
  succeeds, and `run_input` afterwards gives `inputClosed`.
* **Input** (`run_input`) is at most 64 KiB per call and is rate-limited to
  200 calls and 1 MiB per second per program. At most 64 calls wait for a
  program that is not reading its input; more give `rateLimited`.
* At most 8 programs run at once in the app, and one per project.
* Program input and output are never written to the log.

## 7.7 Runtime event side channel

A dedicated channel, separate from stdout/stderr, carries structured events
from the IDE init unit and trace instrumentation. Escape sequences in the
terminal stream are not used, because ConPTY may rewrite or drop unknown
sequences, and mixing with user output is fragile.

* **Windows:** a named pipe `\\.\pipe\b2c-<128-bit random>` created with
  `FILE_FLAG_FIRST_PIPE_INSTANCE`, `PIPE_REJECT_REMOTE_CLIENTS`, and a
  security descriptor granting only the current user.
* **Linux:** a Unix domain socket in a `0700` per-run directory.
* **Protocol:** newline-delimited JSON records of at most 4 KiB, at most 1,000
  records/s (excess dropped). Record types are `uncaught_exception`, `trace`
  and `stacktrace`.
* **Validation:** records are untrusted (the program can write anything).
  They are parsed with strict schemas, and block IDs must exist in the current
  build's source map. Everything else is ignored.
* **Trace mode:** codegen inserts `B2C_TRACE(<index>)` at each statement. The
  macro is defined only via the IDE `-include` header and records the latest
  block index. The channel sends it at most every 16 ms, which yields
  Scratch-like glow with modest overhead (documented; off by default).

## 7.8 Debugger (later phase)

* GDB from the same toolchain directory, run as `gdb --interpreter=mi3 -nx
  -iex "set auto-load off" -iex "set debuginfod enabled off" -iex "set confirm
  off"`.
  * `-nx` and `auto-load off` prevent **`.gdbinit` and auto-loaded Python
    scripts** (which could ship in an untrusted folder) from executing.
  * Disabling debuginfod avoids unexpected network access.
* GDB runs inside the same Job Object / process group as the program.
* Breakpoints on blocks map to the first line of the block's source-map range.
  Block-level stepping repeats `-exec-next`/`-exec-step` until the current
  line maps to a different block.
* Variable names in generated code equal user identifiers, so the Variables
  panel needs no name demangling beyond hiding generator temporaries.
* MI output is parsed with a strict, fuzz-tested parser.

## 7.9 Command-line interface

```text
b2c check     <project.b2c> [--format text|json] [--no-machine-lints]
b2c generate  <project.b2c> --out <dir> [--export [--replace]] [--no-machine-lints]
b2c build     <project.b2c> [--config debug|release] [--toolchain <g++ path>] [--out <file>] [--no-machine-lints]
b2c run       <project.b2c> [--config …] [--stdin <file>] [--timeout <dur>] [--no-machine-lints] [-- <program args>…]
b2c toolchains [--format text|json]
b2c migrate   <project.b2c> [--in-place]
b2c fmt       <project.b2c> [--check]
```

* `generate --export` writes the export layout of
  [06 §6.11](06-compiler-pipeline.md#611-export) into `--out`, which must be
  missing or empty; with `--replace` it replaces an earlier export of the
  same project there, rewriting or removing only the files that export
  wrote and that are unchanged since, keeping every other file and naming
  the changed ones it kept on standard error.
* Same pipeline, same limits and same argv construction as the app. Once
  the project loads, `b2c check` and the build run the catalog check and
  the analyser together, as the editor's preview does, so the CLI lists the
  same problems as the app ([06 §6.1](06-compiler-pipeline.md#61-overview));
  warnings alone, such as a parked block's `B2C-W0505`, never fail them.
* The CLI does not consult the GUI trust store. Running `b2c build` on a named
  file is an explicit user decision, like running `make`. This is documented
  prominently.
* The CLI shares the cache root and `toolchains.json` with the app
  ([02 §2.7](02-architecture.md#27-persistence-locations)), but its builds
  never include the IDE init unit, so they use their own build folders
  (§7.5.1). Only the app evicts cache entries; the CLI never deletes them.
* The CLI does not read the code style from the machine settings, so it
  always generates C++ with an indent width of 4. On Windows its first action
  is the same DLL search hardening as the app's
  ([08 §8.7](08-security.md#87-process-execution-safety)).
* Lint levels come from the project file and the machine's `settings.json`,
  exactly as in the app ([06 §6.6](06-compiler-pipeline.md#66-stage--types-flow-checks-and-lints)).
  The CLI reads only the lint levels from that file and never writes it. A
  file or entry that is not valid gets a warning on standard error and is not
  used. A machine without a settings file, such as a CI runner, uses the
  project's levels, and so does `--no-machine-lints`, so a teacher can check
  exactly as CI does.
* **Exit codes:** `0` success; `1` project errors; `2` usage (including an
  input file that cannot be read); `3` toolchain problem. `b2c run` returns the
  program's own exit code, `124` if `--timeout` stopped it, `125` if it could
  not build or start the program, and on Linux `128 + N` if signal `N` killed
  it (the shell convention). The reference is
  [docs/reference/cli.md](../reference/cli.md).
* `--format json` output is versioned and documented for teachers' and CI
  tooling.
