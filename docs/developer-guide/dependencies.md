# Dependencies

The desktop app's dependencies and why each one is there. Paths are relative to `apps/desktop/`.
A new dependency gets a row here, in the pull request that adds it, covering its purpose,
maintenance, licence, size and transitive count
([CONTRIBUTING.md](../../CONTRIBUTING.md#rules-for-every-change),
[§8.9](../spec/08-security.md#89-supply-chain)); `cargo deny` and pnpm's workspace settings
(`pnpm-workspace.yaml`, explained in [packages/README.md](../../packages/README.md)) enforce the
policy.

Every dependency is pinned to an exact version and was at least 7 days old when added, as the
workspace policy requires ([§8.9](../spec/08-security.md#89-supply-chain)), except a security fix:
one that fixes a named vulnerability may come in sooner, under §8.9's conditions, and is recorded
in the [notes](#notes). The tables list the
npm packages of the app and of the frontend packages (`packages/*` use the same development tools
at the same versions), and the crates that the desktop shell (milestone M0) and milestone M2 added
to the Cargo workspace.

- [npm packages](#npm-packages)
- [Crates](#crates)
- [Tools](#tools)
- [Notes](#notes)

## npm packages

| Package                                  | Version (released)   | Licence           | Why                                                                                                                                                                                                                                                                                                                                             |
| ---------------------------------------- | -------------------- | ----------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `react`, `react-dom`                     | 19.3.1 (2026-10-14)  | MIT               | UI framework ([§2.1](../spec/02-architecture.md#21-technology-stack))                                                                                                                                                                                                                                                                           |
| `blockly`                                | 12.5.1 (2026-03-20)  | Apache-2.0        | The block editor and its Zelos renderer ([ADR-0002](../adr/0002-block-editor-blockly.md))                                                                                                                                                                                                                                                       |
| `@blockly/continuous-toolbox`            | 7.0.9 (2026-04-09)   | Apache-2.0        | The Scratch-style continuous toolbox (§4.2): category bubbles and one scrolling flyout; Blockly team, npm provenance, no dependencies or install scripts, peer `blockly` ^12 (7.0.9 is the last release for Blockly 12; 13.x needs Blockly 13)                                                                                                  |
| `@tauri-apps/api`                        | 2.12.4 (2026-10-14)  | Apache-2.0 OR MIT | `invoke` for IPC; same minor version as the `tauri` crate                                                                                                                                                                                                                                                                                       |
| `@tauri-apps/cli` (dev)                  | 2.12.4 (2026-10-21)  | Apache-2.0 OR MIT | `tauri dev`, `tauri build`, `tauri icon`                                                                                                                                                                                                                                                                                                        |
| `vite` (dev)                             | 8.3.4 (2026-10-08)   | MIT               | Dev server and bundler                                                                                                                                                                                                                                                                                                                          |
| `@vitejs/plugin-react` (dev)             | 6.1.2 (2026-10-05)   | MIT               | JSX and React Fast Refresh for Vite                                                                                                                                                                                                                                                                                                             |
| `typescript` (dev)                       | 5.9.3 (2025-09-30)   | Apache-2.0        | Type checking; TypeScript 5 as in §2.1 (typescript-eslint 8 supports up to 6.0)                                                                                                                                                                                                                                                                 |
| `@types/react`, `@types/react-dom` (dev) | 19.3.0 (2026-09-09)  | MIT               | Types for React                                                                                                                                                                                                                                                                                                                                 |
| `eslint` (dev)                           | 10.13.0 (2026-10-16) | MIT               | Linting                                                                                                                                                                                                                                                                                                                                         |
| `@eslint/js` (dev)                       | 10.0.1 (2026-02-06)  | MIT               | ESLint's recommended rules (no dependencies)                                                                                                                                                                                                                                                                                                    |
| `typescript-eslint` (dev)                | 8.72.0 (2026-10-19)  | MIT               | `strict-type-checked` and `stylistic-type-checked` rules                                                                                                                                                                                                                                                                                        |
| `eslint-plugin-react-hooks` (dev)        | 5.2.0 (2025-02-28)   | MIT               | Rules of Hooks and effect dependencies                                                                                                                                                                                                                                                                                                          |
| `eslint-plugin-no-unsanitized` (dev)     | 4.1.5 (2026-02-19)   | MPL-2.0           | Flags HTML-injection sinks (§8.8)                                                                                                                                                                                                                                                                                                               |
| `eslint-plugin-jsx-a11y` (dev)           | 6.10.2 (2024-10-26)  | MIT               | Accessibility rules for JSX, the strict set (§9.1, WCAG 2.2 AA in §4.8)                                                                                                                                                                                                                                                                         |
| `prettier` (dev)                         | 3.9.10 (2026-10-10)  | MIT               | Formatting                                                                                                                                                                                                                                                                                                                                      |
| `vitest` (dev)                           | 4.1.12 (2026-10-15)  | MIT               | Unit and component tests (§9.2); uses the app's Vite configuration                                                                                                                                                                                                                                                                              |
| `@vitest/coverage-v8` (dev)              | 4.1.12 (2026-10-15)  | MIT               | Line coverage and the 75% frontend gate (§9.2)                                                                                                                                                                                                                                                                                                  |
| `happy-dom` (dev)                        | 21.0.4 (2026-10-20)  | MIT               | The DOM the tests run in, headless; Blockly runs in it. The isolation tests parse `index.html` with it. 21.0.4 fixes GHSA-834v-8h66-3h79 (see the notes)                                                                                                                                                                                        |
| `@testing-library/react` (dev)           | 16.3.3 (2026-08-27)  | MIT               | Renders components in tests and finds elements by role and name                                                                                                                                                                                                                                                                                 |
| `@testing-library/dom` (dev)             | 10.4.2 (2026-09-13)  | MIT               | The DOM queries behind `@testing-library/react` (its peer dependency)                                                                                                                                                                                                                                                                           |
| `axe-core` (dev)                         | 4.14.0 (2026-10-05)  | MPL-2.0           | Automated accessibility checks in component tests (`src/test/axe.ts`); no dependencies                                                                                                                                                                                                                                                          |
| `@testing-library/user-event` (dev)      | 14.6.8 (2026-10-13)  | MIT               | Types and tabs like a person in the keyboard tests (`src/app/layout/accessibility.test.tsx`); no dependencies                                                                                                                                                                                                                                   |
| `selenium-webdriver` (dev)               | 4.51.0 (2026-10-09)  | Apache-2.0        | The end-to-end tests' WebDriver client (`e2e/`, [ADR-0009](../adr/0009-e2e-tooling-and-test-seams.md)); WebdriverIO fails `trustPolicy: no-downgrade`. npm provenance; brings `ws`, `tmp`, `jszip` (with `lie`, `pako`, `readable-stream` 2 and their helpers) and `@bazel/runfiles`, all development-only, none with an install script         |
| `@types/selenium-webdriver` (dev)        | 4.35.7 (2026-09-14)  | MIT               | Types for `selenium-webdriver` (it ships none)                                                                                                                                                                                                                                                                                                  |
| `pixelmatch` (dev)                       | 8.0.0 (2026-10-06)   | ISC               | The visual diff's pixel comparison (`e2e/visual/`); no install script. Since 8.0 the threshold is a perceptual (OKLab HyAB) colour distance (see the notes)                                                                                                                                                                                     |
| `pngjs` (dev)                            | 7.0.0 (2023-02-20)   | MIT               | Reads and writes the visual diff's PNG screenshots and baselines; no dependencies                                                                                                                                                                                                                                                               |
| `@types/pngjs` (dev)                     | 6.0.5 (2024-05-02)   | MIT               | Types for `pngjs`                                                                                                                                                                                                                                                                                                                               |
| `@types/node` (dev)                      | 24.19.2 (2026-10-09) | MIT               | Node.js types for the end-to-end harness only (`e2e/tsconfig.json`); the app's own TypeScript configuration loads none. The same version as `b2c-core-wasm` and `catalog-gen`                                                                                                                                                                   |
| `markdownlint-cli2` (root, dev)          | 0.24.0 (2026-10-21)  | MIT               | The Markdown lint of `ci.yml`'s `lint` job (`.markdownlint-cli2.jsonc`), a root devDependency, not the app's. 93 development-only packages, no install scripts. `pnpm-workspace.yaml` overrides two to fixed releases: `katex` 0.18.2 (the math extension asks for 0.16) and `re2js` 2.8.8 (markdownlint 0.42 pins 2.8.6, GHSA-gg6h-894w-4m9c)  |
| `zustand`                                | 5.0.15 (2026-08-13)  | MIT               | The app's state store (`src/app/store/`); no dependencies                                                                                                                                                                                                                                                                                       |
| `@radix-ui/react-dialog`                 | 1.3.1 (2026-10-12)   | MIT               | Accessible, focus-trapped dialogs (§4.8), also for Blockly's prompts                                                                                                                                                                                                                                                                            |
| `@radix-ui/react-tabs`                   | 1.2.1 (2026-10-12)   | MIT               | The bottom dock's tabs: ARIA tab semantics and arrow-key navigation                                                                                                                                                                                                                                                                             |
| `@radix-ui/react-tooltip`                | 1.4.1 (2026-10-12)   | MIT               | Hints on the toolbar buttons, shown on hover and on keyboard focus                                                                                                                                                                                                                                                                              |
| `@codemirror/view`                       | 6.43.14 (2026-10-07) | MIT               | The read-only C++ view of the code panel (§4.3): decorations, gutters, no workers                                                                                                                                                                                                                                                               |
| `@codemirror/state`                      | 6.7.6 (2026-09-22)   | MIT               | CodeMirror's editor state (state fields and effects for highlights and diagnostics)                                                                                                                                                                                                                                                             |
| `@codemirror/language`                   | 6.13.1 (2026-10-07)  | MIT               | Syntax highlighting from the Lezer parse tree (`HighlightStyle`)                                                                                                                                                                                                                                                                                |
| `@codemirror/lang-cpp`                   | 6.0.3 (2025-06-19)   | MIT               | The Lezer C++ grammar (`@lezer/cpp`)                                                                                                                                                                                                                                                                                                            |
| `@lezer/highlight`                       | 1.2.5 (2026-09-28)   | MIT               | Highlighting tags for the code panel's colours (already a dependency of CodeMirror)                                                                                                                                                                                                                                                             |
| `@xterm/xterm`                           | 5.5.0 (2024-04-05)   | MIT               | The console (§4.5) with its DOM renderer; no dependencies                                                                                                                                                                                                                                                                                       |
| `@xterm/addon-fit`                       | 0.10.0 (2024-04-05)  | MIT               | Fits the terminal to the console panel                                                                                                                                                                                                                                                                                                          |

## Crates

| Crate                                        | Version (released)   | Licence           | Why                                                                                                                                                                                                                                                                                                                                                                                 |
| -------------------------------------------- | -------------------- | ----------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `tauri`                                      | 2.12.5 (2026-10-21)  | Apache-2.0 OR MIT | The desktop shell ([ADR-0001](../adr/0001-desktop-shell-tauri.md))                                                                                                                                                                                                                                                                                                                  |
| `tauri-build` (build)                        | 2.7.4 (2026-10-21)   | Apache-2.0 OR MIT | Embeds the configuration, capabilities and Windows resources. 2.7.3 replaced its own module that links the C runtime statically into Windows MSVC builds with the `static_vcruntime` crate 3.0.0 (2025-11-25; MIT OR Apache-2.0 OR Zlib, no dependencies, build time only)                                                                                                          |
| `tauri-plugin-dialog`                        | 2.8.3 (2026-10-14)   | Apache-2.0 OR MIT | Native open, save and message dialogs, from Rust only (no JavaScript permission). Default features off except `gtk3`: rfd 0.16.1's GTK 3 backend on Linux, no XDG portal and no D-Bus. Brings `tauri-plugin-fs` 2.7.1 (for its `FilePath` type; the fs plugin is not registered)                                                                                                    |
| `rfd` (Windows only)                         | 0.17.2 (2026-01-12)  | MIT               | The Windows trust dialog with _Stay in Restricted Mode_ as its first and default button (08 §8.3.1). No default features (no XDG portal or Wayland code), `common-controls-v6`. A newer release than the dialog plugin's 0.16.1, so Windows builds compile both (see the notes); its `windows-sys` 0.61.2 is already in the lockfile                                                |
| `tracing-subscriber`                         | 0.3.23 (2026-03-13)  | MIT               | The span registry under the app's own JSON-lines log layer. Features `registry` and `std` only: no `fmt`, ANSI, `log` bridge or `EnvFilter`                                                                                                                                                                                                                                         |
| `notify` (through `b2c-app`)                 | 8.2.0 (2025-08-03)   | CC0-1.0           | The file watcher of open projects (05 §5.10): inotify on Linux, `ReadDirectoryChangesW` on Windows, one non-recursive watch per project folder. No default features (no macOS FSEvents). Its events only wake the backend's own 300 ms debounce and SHA-256 check                                                                                                                   |
| `tracing` (through `b2c-build`, `b2c-app`)   | 0.1.44 (2025-12-18)  | MIT               | Structured logging with a span per build and run session (09 §9.1, 08 §8.11). No default features (`std` only): no `log` bridge and no attribute macros. Already in the lockfile through Tauri                                                                                                                                                                                      |
| `getrandom` (through `b2c-ipc`, `b2c-store`) | 0.4.3 (2026-06-17)   | MIT OR Apache-2.0 | 128 bits from the operating system's random number generator for every opaque IPC ID and recovery ID (02 §2.5.4). Already in the lockfile through `tempfile`; Tauri still brings 0.3.4 into the desktop app                                                                                                                                                                         |
| `ts-rs` (`b2c-ipc`, feature `ts` only)       | 12.0.1 (2026-01-31)  | MIT               | Generates the TypeScript IPC types of `packages/ipc-types` from the Rust types (ADR-0007). Only the generation test turns the feature on, so no app build compiles it. Brings `ts-rs-macros` 12.0.1 (MIT) and `termcolor` 1.4.1 (Unlicense OR MIT)                                                                                                                                  |
| `wasm-bindgen` (through `b2c-core-wasm`)     | 0.2.129 (2026-09-25) | MIT OR Apache-2.0 | The JavaScript glue of the WebAssembly core the editor runs (ADR-0003, ADR-0010). Pinned exactly, because the wasm-bindgen CLI that writes the glue must be the same version. Already in the lockfile through Tauri                                                                                                                                                                 |
| `libc` (through `b2c-process`, Unix only)    | 0.2.191 (2026-10-16) | MIT OR Apache-2.0 | Resets the signal mask and dispositions in a program's process before `exec`, which `rustix` does not offer. No default features. Already in the lockfile through `tempfile` and `getrandom`                                                                                                                                                                                        |
| `criterion` (dev, `b2c-core-wasm`)           | 0.8.2 (2026-02-04)   | Apache-2.0 OR MIT | The native pipeline benchmark (`crates/b2c-core-wasm/benches/pipeline`). No default features (no plotters, no rayon). Brings `anes`, `cast`, `ciborium` (with `-io` and `-ll`), `criterion-plot`, `crunchy`, `either`, `half`, `itertools` 0.13, `oorandom`, `tinytemplate`, and from 0.8 `alloca` 0.4.0 (MIT, compiles C; see the notes) and `page_size` 0.6.0 (MIT OR Apache-2.0) |

## Tools

Programs the build and the tests run, which are not workspace dependencies. Their versions are
pinned where they are installed, and [`BUILDING.md`](../../BUILDING.md) installs the ones a
build needs.

- **wasm-bindgen CLI** (MIT OR Apache-2.0): writes the WebAssembly core's JavaScript glue; it must
  be the version of the `wasm-bindgen` crate in `Cargo.lock`, and the core's build checks that
  ([`packages/b2c-core-wasm/README.md`](../../packages/b2c-core-wasm/README.md#build)).
- **binaryen's `wasm-opt`** (Apache-2.0, optional): makes the WebAssembly core smaller.
- **`tauri-driver`** (Apache-2.0 OR MIT): the end-to-end tests' WebDriver server, installed with
  `cargo install --locked` at the version the `e2e` job of `.github/workflows/desktop.yml` pins
  ([e2e/README.md](../../apps/desktop/e2e/README.md#running-them-locally-linux)). It is a tool,
  not a workspace crate.

## Notes

- **xterm.js 5.5.0, not 6.0.0:** xterm.js 6.0.0 assigns `toString` to a plain object while it
  loads. With Tauri's `freezePrototype: true` that assignment throws (the property is read-only
  on the frozen `Object.prototype`, and modules are strict), so the frontend would fail to start
  in release builds. 5.5.0 works with a frozen prototype; `src/panels/frozen-prototype.test.tsx`
  freezes `Object.prototype` before loading every panel and fails if an upgrade brings the
  problem back.
- **CodeMirror 6 and xterm.js** add about 740 kB minified (about 218 kB gzip) to the bundle. Both
  inject their styles at run time, which the `style-src 'unsafe-inline'` exception of §8.8
  already covers. Nothing is loaded from the network, and neither starts a worker. The
  `@codemirror/*` and `@lezer/*` packages declare a `prepare` script, which pnpm never runs for
  registry packages. `@codemirror/language` 6.13 brings `@codemirror/streamparser` 6.0.0 (MIT, by
  CodeMirror's author, no dependencies), which now holds the `StringStream` that `language`
  re-exports; the code panel uses no stream parser, so the bundle leaves it out. Like every
  `@codemirror` package it has no npm provenance; being the package's first release, it cannot
  fail `trustPolicy: no-downgrade`.
- **`eslint-plugin-react-hooks` 5.2.0**, not 7.x: versions 6 and 7 depend on `@babel/core`, which
  depends on `semver@6.3.1`, and `trustPolicy: no-downgrade` rejects that version (it was
  published without the provenance that earlier `semver` releases have). Version 5.2.0 has no
  dependencies. It declares ESLint up to 9 as its peer, so pnpm warns about an unmet peer, but
  both of its rules work with ESLint 10. Move to 7.x (which adds the React Compiler rules) once
  that chain is resolved.
- **Blockly 12.5.1**, the newest 12.x, as the specification names Blockly 12. Blockly 12 depends
  on `jsdom` (about 40 packages) for use under Node.js; the browser bundle never includes it.
  Blockly 13 makes `jsdom` a peer dependency, so it would still be installed.
- **Node.js types only for the end-to-end harness:** `@types/node` 22 depends on
  `undici-types@6.21.0`, which the trust policy also rejects, so the app's TypeScript configuration
  loads no Node.js types and `vite.config.ts` reads Blockly's media through Rolldown's plugin
  file-system API instead of `node:fs`. Only the end-to-end harness (`e2e/tsconfig.json`) loads
  them, with `@types/node` 24.19.2, whose `undici-types` passes the policy. (`happy-dom` brings
  `@types/node` 26 with `undici-types` 8 for its own types, which pass too.)
- **`eslint-plugin-jsx-a11y` 6.10.2** is the newest release and declares ESLint up to 9 as its
  peer, so pnpm warns about an unmet peer as for `eslint-plugin-react-hooks`. Its rules use only
  the parts of the rule API that ESLint 10 kept, and the lint fails on JSX accessibility problems
  as it should. It adds about 110 development-only packages to the lockfile, mostly small
  ECMAScript polyfills (`es-abstract` and its helpers).
- **No `eslint-plugin-react`**, which §9.1 names: it depends on `semver@6.3.1`, which
  `trustPolicy: no-downgrade` rejects (checked with 7.37.5, the newest version). The one security rule
  needed from it, `react/no-danger`, is a `no-restricted-syntax` rule on `dangerouslySetInnerHTML`
  in `eslint.config.js` instead.
- **Radix UI** (`@radix-ui/react-dialog`, `react-tabs`, `react-tooltip`) brings 41 runtime packages:
  its own primitives, `@floating-ui/*` for positioning hints, `react-remove-scroll` and
  `aria-hidden` for modal dialogs, and `tslib`. All are MIT except `tslib` (0BSD), none has an
  install script, and every version was at least 7 days old when added (dialog 1.3.1, tabs 1.2.1,
  tooltip 1.4.1 and the primitives updated with them came out on 2026-10-12). They work with
  `freezePrototype: true` (`src/app/freeze-prototype.test.tsx` checks this under Vitest; the
  end-to-end tests check the release build). Since `react-tooltip` 1.3 an open tooltip also
  describes its control, which already has a description with the same text, so `Hint`
  (`src/app/ui/Hint.tsx`) leaves the control's own description out while the hint is shown and a
  screen reader reads the text once (`Hint.test.tsx`).
- **Test tooling** (`vitest`, `@vitest/coverage-v8`, `happy-dom`, Testing Library, `axe-core`) adds
  about 70 development-only packages; none of it reaches the app bundle. Vitest 4.1.12 fixes
  GHSA-qxg6-89mg-rqv8 and GHSA-xp26-3454-mjgp in `@vitest/mocker`.
- **`happy-dom` 21.0.4** (published 2026-10-20 18:05 UTC) fixes GHSA-834v-8h66-3h79 (high: host
  code execution through an unsanitised import alias in its ECMAScript module compiler), which no
  20.x release fixes. It is a new major: since 21.0.0 CSS files and iframe pages no longer load
  unless `enableCSSFileLoading` or `enableIframePageLoading` is set, which no test relied on (the
  tests load no style sheet or iframe page; `accessibility.test.tsx` adds the style sheets itself).
  The other changes since 20.14.5 are security fixes (cookie scope, the server renderer's proxy
  and redirects, opaque-origin iframes) and a server-renderer option. The tests pass unchanged, and
  the tracked exceptions are gone.
- **`minimatch` and GHSA-g3hv-75wg-m249** (medium, published 2026-10-30): only minimatch 11.0.1
  and later fix it, and no 3.x, 9.x or 10.x release does. The lockfile's 10.2.6 (ESLint,
  `@eslint/config-array`, typescript-eslint) and 3.1.5 (`eslint-plugin-jsx-a11y`) are lint tooling
  only, and the slow preprocessing runs only at `optimizationLevel` 2 or higher, which none of
  them sets (3.x has no such code). An override onto 11 would go against their ^10 and ^3 ranges,
  change ESLint's partial matching of the folders it walks and bring a new dependency,
  `@isaacs/nonrecursive-glob-match` (first published 2026-10-26). So `osv-scanner.toml` and
  `auditConfig.ignoreGhsas` track it until they move to minimatch 11. The OSV entry expires on
  2027-02-04, the review date of both; the `pnpm audit` entry has no expiry, so it stays until it
  is removed.
- **`minimatch` and GHSA-c859-jr93-m5j4** (medium, in the audit from 2026-12-01): `escape()` can
  return a pattern that matches more or less than its literal input, in 7.4.0 to 11.0.7, so the
  lockfile's 10.2.6 but not 3.1.5. ESLint, `@eslint/config-array` and typescript-eslint build
  `Minimatch` objects from our lint configuration's patterns and never call `escape()` (Prettier
  bundles its own copy, which the lockfile does not list). Only 11.0.8 fixes it, so it is tracked
  beside GHSA-g3hv-75wg-m249, with the same review date, and goes with it.
- **`cross-spawn` and GHSA-ghv9-86vm-4v8m** (critical, in the audit from 2026-12-01): command
  injection on Windows when spawning batch files, fixed in 7.1.0 (published 2026-11-28). The
  lockfile's 7.0.6 comes in through ESLint only, which spawns a process only for `--init`,
  `--inspect-config` and `--env-info`; the lint scripts pass none of them and run on Linux. The
  7-day release age held 7.1.0 until 2026-12-05, and both scanners tracked it until then. On
  2026-12-06 the lockfile moved to 7.1.2 (published 2026-11-29, its dependencies unchanged) and
  both exceptions went.
  The same audit found `ws` 8.22.0 (GHSA-37g9-w4hg-h9qr, high, memory exhaustion through
  automatic pong replies) under jsdom, in Blockly's Node.js entry point and the test tooling;
  `ws` 8.23.0 (2026-11-12), which `happy-dom` already used, now serves jsdom too (by deduplicating
  the lockfile).
- **`pin-project-lite` 0.2.17 and its yank** (2026-12-02): 0.2.15 to 0.2.18 were yanked because
  their `pin_project!` accepts some invalid syntax that 0.2.19 rejects (`project_replace` with
  `PinnedDrop`, a handwritten `Drop` beside a cfg-disabled `PinnedDrop`, `PinnedDrop` for another
  type, unknown traits in `#[project(!Unpin)]`). Code valid under both expands the same way, and
  the whole workspace checks with 0.2.19 (all targets and features), so none of the crates that use
  it (`tracing`, `tokio`, `futures-util`, `hyper`, `tower`, …) writes that syntax. 0.2.19 was
  published on 2026-12-02, so the 7-day rule held it until 2026-12-09, and `deny.toml` ignored the
  yanked 0.2.17 until then. On 2026-12-09 `Cargo.lock` moved to 0.2.19 and the entry went.
- **`serde_json` 1.0.154, RUSTSEC-2026-0649 and RUSTSEC-2026-0650** (published 2026-12-07): both
  need serde_json's `raw_value` feature, which Tauri enables in the desktop build. In 0650 a value
  hidden behind the private `$serde_json::private::RawValue` key escapes the 128-level nesting
  limit and can overflow the stack. Project files go through `b2c-model`'s own parser, not
  serde_json, but IPC requests are decoded as `serde_json::Value`, so a hostile project could crash
  the app (an abort, not memory corruption). In 0649 a `RawValue` deserialized from a `Map` can hold
  more than one JSON value; our code never uses `RawValue`. The fix, 1.0.157, was published on
  2026-12-07, so the 7-day rule held it until 2026-12-14, and `deny.toml` and `osv-scanner.toml`
  tracked both until then. On 2026-12-14 `Cargo.lock` and `fuzz/Cargo.lock` moved to 1.0.157 and
  the entries went.
- **`serde_json` 1.0.154 and RUSTSEC-2026-0659** (published 2026-12-08): deserializing JSON text
  straight into a map with `bool` keys can build an error message that is not valid UTF-8. Our code
  has no such map. 1.0.156 fixes it; it went with the two advisories above on 2026-12-14.
- **`field-offset` 0.3.6 and its yank** (2026-12-27): 0.3.6 and 0.3.7 were yanked when 0.3.8 came
  out. 0.3.8 makes `FieldOffset` invariant in the struct and field types; it was covariant in the
  field's type, so safe code could convert an offset to a shorter lifetime and store, through
  `apply_mut`, a reference that outlives its referent. It comes in only through `gtk` 0.18 (Tauri's
  Linux webview), whose class structs are `'static`, and no crate of ours uses it. The workspace
  checks with 0.3.8, whose minimum Rust is older than the pinned toolchain
  ([`BUILDING.md`](../../BUILDING.md#what-you-need)). It is the first use of §8.9's _Security fixes
  before 7 days_ (the owner's decision of 2026-12-28): `Cargo.lock` took 0.3.8 on 2026-12-28, a day
  after its release, instead of `deny.toml` ignoring the yank until 2027-01-03. The diff from 0.3.6
  is the variance fix, the removal of the `rustc_version` build script (no build script now), and
  CI files; it brings no dependency (`memoffset` 0.9, as before). `fuzz/Cargo.lock` has no
  `field-offset`.
- **`serde` 1.0.229 and its yank** (2026-12-08): `serde`, `serde_core` and `serde_derive` 1.0.229
  were yanked, with no message, when 1.0.230 was published. The whole workspace checks with 1.0.230
  (all targets and features). The 7-day rule held 1.0.230 until 2026-12-15, and `deny.toml`
  ignored the three yanks until then. On 2026-12-20 `Cargo.lock` and `fuzz/Cargo.lock` moved to
  1.0.230 and the entries went.
- **`pixelmatch` 8.0.0** (Dependabot's pull request #22) measures a pixel's colour difference as an
  OKLab HyAB distance instead of a YIQ one, on the same 0-to-1 scale, so the visual diff's threshold
  of 0.1 (`e2e/visual/compare.ts`) is now a perceptual distance. On all 47 committed baselines (31
  Linux, 16 Windows), 7.2.0 and 8.0.0 both count no pixel for each channel ±3, blue +6 or
  brightness +10, count the same pixels for a 20 × 20 red square, and fail every baseline shifted
  by one pixel (8.0.0 counting 0.4% fewer to 8.3% more pixels), so the threshold stays 0.1;
  `compare.test.ts` checks the noise on every committed baseline. Those checks missed that 8.0.0
  no longer counts some slight recolourings that 7.2.0 counted: the W2 review's new Types and
  Files colours (2f747cf) move each pixel 0.060 to 0.084 in OKLab HyAB, and 8.0.0 counted none of
  them, where 7.2.0 would have failed the Files scenes (a YIQ difference of 719 and 850 against
  352 for 0.1) but not the Types scenes (229 and 267). So the baselines did not compare as
  before: `compare.ts` now adds a rule for colour changes too slight for any one pixel (the mean
  colour of 16×16 tiles; see `e2e/visual/README.md`). The API and the `pngjs`
  dependency are the same, and the new checkerboard blend applies only to semi-transparent pixels,
  which our screenshots do not have. 8.0.0 was published from its author's own npm account, where
  7.1.1 and 7.2.0 came from Mapbox's release accounts; no version has provenance, so
  `trustPolicy: no-downgrade` has nothing to compare.
- **`tauri` features:** `wry`, `compression`, `isolation`, `common-controls-v6` and `x11`.
  Left out: `devtools` (no built-in developer tools in release builds; WebKitGTK's remote
  inspector is a separate path, see 08 §8.8), `dynamic-acl` (capabilities are fixed
  at build time), `tray-icon`, and `dbus` (unused, and it would need libdbus to build).
- **Two `rfd` releases on Windows:** `tauri-plugin-dialog` 2.8.3, the newest on 2026-10-24, still
  requires `rfd` 0.16, while the Windows trust dialog uses `rfd` 0.17.2 directly (Dependabot's
  pull request #6, accepted on 2026-10-24). The two releases' Windows message dialog (the Task
  Dialog behind `MessageDialog::show`) is the same code; 0.17 dropped the `tokio` and `async-std`
  features and moved to `windows-sys` 0.61. Windows builds compile both copies, Linux builds only
  the plugin's. The plugin converts only its own release's answers, so `src-tauri/src/dialogs.rs`
  converts 0.17's itself (`from_rfd`). The copies become one when the plugin moves to 0.17. The
  plugin's copy, 0.16.1 since 2026-10-30, brings `windows-sys` 0.60.2 on Windows, which `notify`
  uses too.
- **`rfd`'s GTK 3 message dialog and `%`:** 0.16.0 handed a message dialog's text to
  `gtk_message_dialog_format_secondary_text` as its printf format, so a `%` in a project's name,
  folder or library names was read as a conversion when the trust dialog opened (TM-M2-9).
  `rfd` 0.16.1 (2026-10-22 21:30 UTC), the plugin's copy since 2026-10-30, passes the text as an
  argument after a `"%s"` format, so `src-tauri/src/dialogs.rs` passes the text unchanged (the
  doubling of every `%` it did with 0.16.0 is gone). A test in `dialogs.rs` fails once the
  plugin's locked `rfd` is any release other than 0.16.1. `rfd` 0.17.2 still uses the text as the
  format (the fix is unreleased on the 0.17 line), so the plugin moving to 0.17
  (`tauri-plugin-dialog` 2.8.4) needs the doubling back, or an `rfd` 0.17 release with the fix.
- **`lazy_static` 1.5.0** (through `tracing-subscriber`'s `sharded-slab`): 1.5.1 was less than 7
  days old when it was added. It is old enough now (2026-10-01), but it changes no code and, being
  a transitive crate, is in no Dependabot pull request, so it waits for a later Cargo update.
- **`proptest` 1.12** (test-only, every crate's property tests) moved to `rand` 0.10 and brings
  `rand` 0.10.3, `rand_core` 0.10.1, `rand_xorshift` 0.5.0, `chacha20` 0.10.2, `core_detect` 1.0.0,
  `bit-set` 0.11.1 and `bit-vec` 0.10.1 (all MIT OR Apache-2.0); `rand_chacha`, `ppv-lite86` and
  `rand` and `rand_core` 0.9 leave the lockfile. `borsh` and `borsh-derive` 1.8.1 (MIT OR
  Apache-2.0, and Apache-2.0) and `cfg_aliases` 0.2.2 (MIT) are listed in `Cargo.lock` only because
  `bit-vec` names them in an optional feature that nothing turns on, so they are never built
  (`cargo tree --all-features --target all -i borsh` finds nothing).
- **`criterion` 0.8** (Dependabot's pull request #5, held since 2026-10-12 and accepted on
  2026-10-24) varies the stack depth of each measured iteration with `alloca`, to even out
  memory-layout effects; the benchmark API we use and the `sample.json` files that
  `tools/bench-compare.py criterion` reads are unchanged. `alloca`'s build script compiles C for
  the target with the `cc` crate, so the lint job's Clippy check for `x86_64-pc-windows-gnu`, whose
  runner has no MinGW gcc, gives it clang (`CC_`, `CFLAGS_` and `AR_x86_64_pc_windows_gnu` in
  `ci.yml`); a check links nothing. On this container, two alternating runs each of 0.7.0 and 0.8.2
  put the gated `native.pipeline.preview` at 18.9 and 18.9 ms against 20.8 and 18.3 ms (medians),
  within the runs' own spread, so no `accepted.json` entry was added; if the nightly history trips
  on it, the harness change is a `redefined` entry.
- **`notify` 8.2.0**, the newest stable release (9.0 is still a release candidate). Without
  default features it brings `inotify`, `inotify-sys`, `mio`, `walkdir`, `notify-types`,
  `bitflags` and `log` on Linux (most already in the lockfile through Tauri), and `walkdir` and
  `windows-sys` 0.60 on Windows.
- Cargo has no minimum release age, so `Cargo.lock` holds Tauri's own crates and the crates it
  brought in at their newest versions that were at least 7 days old. Keep it that way when
  updating them, with `cargo update -p <crate> --precise <version>`. On 2026-10-30 that was
  `tauri` 2.12.5 with `tauri-build`, `tauri-codegen` and `tauri-macros` 2.7.4 and
  `tauri-runtime-wry` 2.12.3 (all 2026-10-21); `tauri-runtime` 2.12.2, `tauri-utils` 2.10.2,
  `tauri-plugin` 2.7.2 (the plugins' build helper) and `tauri-plugin-fs` 2.7.1 (2026-10-14) are
  unchanged, as no newer stable release exists. `wry` 0.57.1 and `tao` 0.37.2 (2026-10-23) are
  taken by hand, since `tauri-runtime-wry` asks only for 0.57 and 0.37. `tauri-codegen` 2.7.4
  brings `ico` 0.6.0 (2026-10-10, MIT), and the second copies of `png` (0.17) and `base64` (0.22)
  are gone. `tauri-plugin-dialog` stays 2.8.3: 2.8.4 (2026-10-28) has been old enough since
  2026-11-04, but it moves to `rfd` 0.17, so it waits for an `rfd` 0.17 release that passes the
  text after `"%s"` (see the `rfd` note above). Other crates are updated the same way: `tokio` is on
  1.53.3 (2026-10-13), which fixes RUSTSEC-2026-0386, because 1.54.0 was yanked and 1.54.1 came
  out on 2026-10-21. A `--precise` update can also move unrelated crates between the `windows-sys`
  (or `syn`) versions already in the lockfile, so read the `Cargo.lock` diff and keep only the
  intended changes. `fuzz/Cargo.lock` gets the same versions, since `cargo check --locked`
  of the fuzz targets fails once the workspace asks for a newer one.
