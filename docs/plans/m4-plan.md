# M4 plan

_Language breadth II_ ([10 §M4](../spec/10-roadmap.md#m4-language-breadth-ii)).
Drafted on 2027-01-01 from the roadmap, the items M3 moved to M4 (the M3
contracts, [next steps](next-steps.md) §3.8 to §3.11, the
[threat-model reviews](../security/threat-model-reviews.md#open-items-for-the-m4-review))
and the state of `main` at `dd20b41`; the structure is M3's
([next steps §3](next-steps.md#3-m3-plan-draft)). **Approved on 2027-01-01:**
the owner accepted every recommendation of §3 (M4-D1 to D11).

## 1. Goal and exit

The roadmap's exit: the C++ coverage matrix
([03 §3.12](../spec/03-block-language.md#312-c-coverage-matrix)) is fully
green for 1.0 rows, and a sample SFML or raylib project builds through a
library profile.

As with M3's exit, "green" needs a check before work starts. So the first
piece of M4 work is M4-D1 (§3): one acceptance program per 1.0 row, each an
example project with a golden test, checked against a reference C++ program
until its block project exists, in `tests/matrix/` beside M3's
`tests/assignments/`. Progress is then the rows turning green.

Where the matrix stands at M3's end:

| Row | At M3's end | M4 work |
| --- | --- | --- |
| Fundamental types, literals, `auto`, `const`, `constexpr` | `int`, `double`, `bool`, `char`, `string`; `constexpr` chosen by the analyser | `unsigned`, `long`, `long long`, `std::size_t`, `float`; `const` and `auto` in the type picker; number suffixes as types (EXP-6) |
| All operators | All but `->`, unary `*` and `&`, `<=>` | The EXP-5 forms, with the types they need |
| Control flow, functions (overloads, defaults, references, recursion) | Green | _moved_ parameters (`&&`) |
| Lambdas, captures, `std::function` | Not started | Lambda blocks, `std::function` in the type picker, _sort_ with a lambda (03 §3.13.2) |
| Structs, classes, access, constructors, destructors, initialiser lists | Structs only | The class blocks of 03 §3.7.9 |
| Inheritance, `virtual`/`override`/`final`/abstract | Not started | `inherits`, the method `⚙`, the virtual-destructor default |
| Operator overloading, `friend`, static members | Not started | Class members, `⚙` |
| Enums, type aliases, namespaces | Enums and namespaces | _type alias_ |
| Templates and concepts (simplified) | Not started | _for any type_ with constraints; template arguments in slots |
| Pointers, references, smart pointers, move | Reference parameters only | The Memory blocks of 03 §3.7.12 |
| Raw `new`/`delete` (opt-in) | Not started | Behind _manual memory_ |
| C arrays (partial) | Not started | C arrays in the type picker (advanced); unions and bit-fields through Raw C++ |
| Strings, `string_view`, formatting, `<iomanip>` | Most of it | `string_view`; what the `std` pack adds |
| Containers, `pair`/`tuple`/`optional`/`variant` | The containers | The four wrappers in the type picker; the structured binding |
| `<algorithm>`, `<numeric>`, ranges | A closed table of calls | The `std` pack and the generic member and function blocks |
| Streams, files, `<filesystem>` | Files a block opened | The filesystem pack (_delete file_, _create folder_, _for each file in folder_) and the console stream blocks (_read word_) |
| Exceptions | Standard errors | User exception classes |
| Threads, mutexes, atomics, `async`/`future`, condition variables | Not started | The Concurrency blocks; the rest from the pack |
| `<chrono>`, `<random>` | Random integers and decimals, _wait_ | A seed, the clock, the stopwatch; the rest from the pack |
| Multiple files, command-line arguments, exit codes | Green | Classes in headers (out-of-line members) |
| Raw rows (`goto`, variadic templates, macros, coroutines, unions, …) | Not started | The Raw C++ blocks (03 §3.10) |
| Third-party libraries | Not started | Library packs and profiles (07 §7.4.4) |
| Calling existing C/C++ code | Not started | _Declare external function/type_ |

## 2. Scope

From the roadmap and what M3 moved, grouped by where the work lands:

- **Types II** (Rust, `b2c-ir`, `b2c-lang`, ADR-0017's open representation):
  - the numeric types and their suffixes;
  - `const`, references and pointers as types;
  - class types with member scopes;
  - template parameters and constraints;
  - `std::function`, `pair`, `tuple`, `optional`, `variant`, `std::array`, C arrays;
  - type aliases, and the opaque type of Raw C++.
- **Classes and memory:**
  - the class, field, method, constructor, destructor and operator blocks, `this`, `friend`, static members, with the `⚙` options and safety defaults of 03 §3.7.9;
  - inheritance, including multiple;
  - user exception classes;
  - classes in headers (ADR-0019's M4 part), and the lookup model's class scopes (ADR-0006, W3 contract §1.8);
  - the Memory blocks, _moved_ parameters with `move` and its lint, and _manual memory_.
- **Lambdas, generics, concurrency:**
  - lambda blocks with captures;
  - _for any type_ on functions and classes;
  - the Concurrency blocks of 03 §3.7.12.
- **Expression slots and Quick Insert:** the forms M3 left to M4.
  - EXP-5: `->`, unary `*` and `&`, `this`, `nullptr`, `const_cast`, `dynamic_cast`, template arguments on a name, `<=>`;
  - EXP-6: the number suffixes as types;
  - library names beyond M3's closed table;
  - EXP-10: _Insert as Raw C++_.
- **Library packs and the build:**
  - the pack system (03 §3.11), the `std` pack complete, the generic member block and the _Libraries_ category;
  - the filesystem pack with its threat review (M3-D3), the chrono and random additions and the console stream blocks;
  - library profiles, with the settings UI, the native dialogs, the pkg-config allowlist and `subsystem`;
  - _declare external function/type_;
  - machine-local extra flags and the environment pass-through list (07 §7.4.5, ADR-0005);
  - the SFML or raylib sample.
- **Raw C++ and trust:**
  - the three Raw C++ blocks, with the CodeMirror modal, the hazard border and the _Contains Raw C++ (n)_ indicator;
  - their listing in the Restricted Mode dialog;
  - R-3, pasting Raw C++ into a trusted project, and R-11's export question (§3).
- **Editor leftovers from M3:**
  - Textbook style's preview, _Rename all and turn on_ and the hovers that explain `::`;
  - the background probe of a toolchain newer than the standard-name table;
  - the type picker's new rows.
- **Performance and platform:**
  - Blockly 13, continuous-toolbox 13 and xterm.js 6.1 (M3-3), and the render patch with a linear `getDescendants` (M3-2), under M3-D7's and ADR-0014's conditions;
  - stopping a click's restyle of the whole page, and drawing the flyout lazily (the owner's decision A of 2026-12-27);
  - the calibrated benchmark gate for Windows and Linux's drag (09 §9.2);
  - from R14's record, if time allows: a saving pass that makes room for a speed-optimised core, and one hash per preview update.
- **Quality and security:**
  - the M4 threat-model review: T13 (malicious pack), the filesystem pack, Raw C++, the extra flags and library profiles, R-3;
  - TM-M2-6 (the npm licence gate);
  - the `quick_line` fuzz target in the nightly;
  - the first `cargo-geiger` artifact read (TM-M3-2);
  - fuzz targets for the pack loader and the profile and flag parsers;
  - toolchain cells for the library builds.

**Not in M4** (M5 and later, [10 §M5](../spec/10-roadmap.md#m5-organisation-debugging-and-polish)):
the debugger, outline and organisation tools, i18n, code style options, the
N2–N5 and N12 targets, and the user guide beyond the getting-started page.
User-supplied library packs are M5 or later if M4-D8 is accepted.

## 3. Decisions before M4 starts

Each with a recommendation. **Decided 2027-01-01:** the owner accepted every
recommendation as written.

| ID | Question | Recommendation |
| --- | --- | --- |
| M4-D1 | How is "green for 1.0 rows" checked? | One acceptance program per row of §1's table that is not green, about 20 in all, each an example project with a golden test in `tests/matrix/`, checked against a reference C++ program until its block project passes (M3-D1's method). The Raw rows get one program that uses each Raw block. The worked example of 03 §3.13.3 (classes, inheritance, polymorphism) is one of them |
| M4-D2 | SFML or raylib for the sample? | SFML, if W0 confirms that the Windows runner's MSYS2 has a version whose API matches Ubuntu 24.04's `libsfml-dev` 2.6.1 (or a subset both share); otherwise raylib, built in CI from a pinned, checksummed release, since Ubuntu 24.04 has no raylib package. W0 checks both before the pack is written |
| M4-D3 | R-3: does a project created in the app ask for trust once it holds Raw C++ or libraries? | Yes, once: the first build after a _created here_ project gains a Raw C++ block or a library request shows the trust dialog, listing them. Pasted Raw C++ blocks are listed there as pasted, whatever their source, so a paste cannot carry code past the review (the paste question carried from M2) |
| M4-D4 | R-11: may a restricted project be exported once it holds Raw C++ or libraries? | Yes, since export runs nothing, but its README says the project is unreviewed and lists the Raw C++ blocks and libraries, and the export dialog says so too |
| M4-D5 | Where do library packs come from in M4? | Built-in packs only (`std`, filesystem, chrono and random, the sample's library), as data the app ships. User-supplied packs (T13) wait for M5 or later with their own review; _declare external function/type_ covers the user's own code meanwhile |
| M4-D6 | The WebAssembly budget (1,950,000 bytes; the core is 1,806,732, and M3 added about 735 KB) | Keep it. Packs load as data at run time, not compiled into the core (today the core catalog's 61 KB of TOML is compiled in). W0 measures what the class and template analysis costs; if the budget cannot hold M4, the owner decides with the numbers, as in M3 |
| M4-D7 | Blockly 13 timing | Run W0's spike again against the newest Blockly 13 and continuous-toolbox 13. Upgrade in W1 if it is clean, before the class blocks add more subclasses; otherwise stay on 12 for M4 and make the render patch (M3-2) against 12. xterm.js 6.1 once it has a stable release |
| M4-D8 | Templates: how simplified? | _for any type T_ on functions and classes, with an optional constraint from a closed list (`std::integral`, `std::floating_point`, `std::totally_ordered`, …; C++20, or no constraint in C++17). Specialisation, variadics and SFINAE stay Raw C++, as the matrix says |
| M4-D9 | Concurrency: how much native? | 03 §3.7.12's blocks (a thread that joins at the end of its scope, _wait for thread_, _with lock on_, _run in background_ and its result), plus an atomic counter and a condition variable's wait and notify; the rest from the `std` pack. No race analysis; the run limits still apply, and the golden tests use programs whose output is deterministic (joined threads, locked counters) |
| M4-D10 | Budget and cut line | As in M2 and M3: a must-have set (what the coverage programs and the sample need, Raw C++, the trust decisions, the click restyle, the lazy flyout and the calibrated gate) and an if-time set (the render patch, the speed-optimised core, the single hash, Textbook style's preview, the `::` hovers, the background probe) that moves to M5 without sign-off when the budget is spent |
| M4-D11 | The M3 manual items still open | Carry the screen-reader and usability sessions and the toolchain cells as the owner's, as in M3, not gating M4's start; M4's usability protocol adds tasks for classes and libraries |

### 3.1 W0 findings

- **M4-D2, the sample library (2027-01-01): raylib.** Ubuntu 24.04's
  `libsfml-dev` is SFML 2.6.1, while MSYS2's UCRT64 package
  (`mingw-w64-ucrt-x86_64-sfml`, packages.msys2.org) is SFML 3.1.0, whose
  API differs from 2.6's (events, vectors, scoped enums), so an SFML sample
  would differ by system. Under M4-D2 the sample is raylib: MSYS2's
  `mingw-w64-ucrt-x86_64-raylib` is 6.2 on Windows, and Linux CI builds the
  same 6.2 from its tagged source release (`raylib-6.2.tar.gz`), pinned by
  checksum, since Ubuntu 24.04 has no raylib package. raylib's C API (plain
  functions and structs) also needs no class support in its pack. W4
  writes the pack, the profile and the CI steps.

## 4. Waves

Each wave works as M3's did: contracts first, packages in parallel
worktrees, one integrator, review lenses with adversarial verification, a
fixer, then Linux E2E locally and Windows through CI before anything is
pushed.

| Wave | Content | Depends on | Size |
| --- | --- | --- | --- |
| W0 | The §3 decisions. The coverage programs as acceptance tests (M4-D1). ADRs: classes and class scopes in the lookup model; library packs, profiles and their trust (with M4-D3 to D5); generic types. Contracts for W1. The Blockly 13 spike (M4-D7), the SFML and raylib checks on both runners (M4-D2), the budget measurement (M4-D6), the calibration design for the benchmark gate | — | M |
| W1 | Types II in `b2c-ir` and `b2c-lang` (no new blocks yet), the pack format and loader as data, the type picker's new rows. In parallel, since they touch other files: the click restyle, the lazy flyout, the calibrated gate; Blockly 13 if the spike is clean | W0 | XL |
| W2 | Classes and memory: the class blocks, inheritance, operators, static and `friend`, user exception classes, classes in headers, class scopes in the lookup model; the Memory blocks, _moved_ parameters, `move` and its lint, _manual memory_ | W1 | XL |
| W3 | Lambdas, generics and concurrency; the wrappers and the structured binding; the EXP-5 and EXP-6 slot forms | W1; W2 for the class forms (`->`, `this`, `dynamic_cast`) | L |
| W4 | Library packs and the build: the `std` pack, the generic member block, the _Libraries_ category, the filesystem pack and its review, chrono, random and the console streams, library profiles, _declare external_, extra flags and the environment list, the sample project | W1 (the pack format); W2 for packs that name classes | L |
| W5 | Raw C++ and trust: the three blocks, the indicator, the Restricted Mode listing, _Insert as Raw C++_, M4-D3 and D4 | W1 (the opaque type) | M |
| W6 | Editor and platform: the M3 editor leftovers, the render patch, xterm.js 6.1, and the if-time performance items | W2 (the class blocks' drawing) | M |
| W7 | Close-out: the coverage matrix green, the threat-model review, the toolchain cells with the libraries, docs and the getting-started guide's new pages, the M4 usability protocol, a green nightly and weekly with Windows gated again | all | M |

W4 and W5 can run beside W2 and W3 once W1 has merged, since they touch the
pack loader, the build and the trust code rather than the analysis of
classes. As in M3, the integration step of each wave decides the order of
files two packages share.

## 5. Critical path and risks

- **Classes and the lookup model are the critical path.** Every later row
  (exceptions, operators, templates of classes, `->`, packs that name classes)
  depends on class types and class scopes. C++'s lookup in classes (hiding,
  base classes, `using`) is where silent mistakes would hide. Mitigation: an
  ADR and a contract before code, M3's differential tests extended (the
  generated C++ compiled by every g++ the CI has, and the lookup checked
  against g++'s answer on generated cases), and the case programs of ADR-0006
  as regression tests.
- **Security surface grows the most since M2.** Raw C++ passes text to g++
  unparsed, packs and profiles add include paths, link names and pkg-config
  output, and the extra flags reach the command line. Mitigation: M4-D3 to
  D5 first; the denylist and allowlists unit-tested and fuzzed; the
  malicious-project suite gains a case for each (a Raw block in a restricted
  project, a profile path outside its folder, a pkg-config output with a
  plugin flag, a flag on the denylist set through the webview); the M4
  threat-model review before the close-out, not at it.
- **The WebAssembly budget** (M4-D6): about 143 KB are left, and the class
  and template analysis is larger than M3's. Mitigation: packs as data, the
  measurement in W0, and the size check in CI on every push, as in M3.
- **Libraries on the runners** (M4-D2): a version skew between Ubuntu's and
  MSYS2's SFML would make the sample differ by system. Mitigation: the W0
  check on both runners before the pack is written.
- **Template and class errors from g++** are long and unfriendly.
  Mitigation: the friendly g++ rules gain cases for the common ones (an
  abstract class instantiated, a missing override, a constraint not met),
  recorded from GCC 13 and checked on 11 and 15, as M3's were.
- **Concurrency in golden tests** could flake. Mitigation: deterministic
  programs only (M4-D9), and a test that runs each one many times in CI.
- **Preview speed with classes and packs:** the preview and edit benchmarks
  stay gated on Linux; the calibrated gate (W1) brings Windows back; the
  click restyle and the lazy flyout (W1) give back what M3 accepted.
- **Blockly 13** (M4-D7): the spike decides, as in M3.

## 6. First steps once M4 is approved

1. Ask the M4-D questions in one batch, with the recommendations above.
2. Write the coverage programs as acceptance tests (M4-D1), each with a
   reference C++ program that produces its golden output, so progress is
   visible as rows turning green. Done on 2027-01-01:
   [`tests/matrix/`](../../tests/matrix/README.md) holds 21 programs, one
   for each 1.0 row (or part of a row) not green at M3's end, each with a
   reference solution checked on its run data by
   `crates/b2c-build/tests/matrix.rs` (`M4 matrix: 0 of 21 green`). Two
   findings for the contracts: `3uz` is C++23, so a `std::size_t` literal
   is a cast in C++20 (`number_types`); and _manual memory_'s lint is a
   note, which an example must not have (`manual_memory`).
3. Run the W0 checks: the Blockly 13 spike, the libraries on both runners,
   the budget measurement.
4. Draft the ADRs (classes and lookup, packs and profiles with their trust,
   generic types) and the W1 contracts, each reviewed before code as in M3.
5. Then W1, with the must-have and if-time sets agreed (M4-D10).
