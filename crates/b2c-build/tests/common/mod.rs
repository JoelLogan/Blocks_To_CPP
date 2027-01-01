//! Helpers shared by the build session tests: the real g++, fake compilers,
//! example projects and event recording; and, in [`run_data`], building a
//! program and checking it against golden-style run data.

// Test helpers fail the test by panicking; not every test file uses every
// helper.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dead_code)]

pub(crate) mod acceptance;
pub(crate) mod run_data;

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use b2c_build::{BuildJob, Configuration, FrontendOptions, ToolchainForBuild};
use b2c_ipc::dto::{BuildEvent, BuildOutcome};
use b2c_ipc::sink::testing::RecordingSink;
use b2c_toolchain::fingerprint::Fingerprint;
use b2c_toolchain::probe::{ProbeOptions, Toolchain, probe};

/// The repository root.
pub(crate) fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The bytes of `examples/<name>.b2c`.
pub(crate) fn example(name: &str) -> Vec<u8> {
    std::fs::read(repo_root().join("examples").join(format!("{name}.b2c"))).unwrap()
}

/// `examples/<name>.b2c` as JSON, to change before building.
pub(crate) fn example_json(name: &str) -> serde_json::Value {
    serde_json::from_slice(&example(name)).unwrap()
}

/// JSON back to project bytes.
pub(crate) fn bytes(document: &serde_json::Value) -> Vec<u8> {
    serde_json::to_vec_pretty(document).unwrap()
}

/// The g++ on `PATH`, if any; panics when there is none but
/// `B2C_REQUIRE_GXX` is set (as in CI). The path is canonical as the
/// toolchain crate makes it ([`b2c_toolchain::paths::canonical`]): on
/// Windows not the verbatim `\\?\` form, from which g++ cannot find
/// `cc1plus`.
pub(crate) fn gxx() -> Option<PathBuf> {
    let name = if cfg!(windows) { "g++.exe" } else { "g++" };
    let found = std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|dir| dir.join(name))
            .find(|candidate| candidate.is_file())
    });
    assert!(
        found.is_some() || std::env::var_os("B2C_REQUIRE_GXX").is_none(),
        "B2C_REQUIRE_GXX is set but g++ was not found"
    );
    found.map(|path| b2c_toolchain::paths::canonical(&path).unwrap())
}

/// The probed g++ on `PATH` (probed once per test binary), or `None`
/// without one.
pub(crate) fn real_toolchain() -> Option<Toolchain> {
    static PROBED: OnceLock<Option<Toolchain>> = OnceLock::new();
    PROBED
        .get_or_init(|| {
            let path = gxx()?;
            let toolchain = probe(&path, &ProbeOptions::default()).unwrap();
            assert!(toolchain.is_usable(), "{:#?}", toolchain.problems);
            Some(toolchain)
        })
        .clone()
}

/// A ready toolchain for a build.
pub(crate) fn ready(toolchain: Toolchain) -> ToolchainForBuild {
    ToolchainForBuild::Ready {
        toolchain: Box::new(toolchain),
        notes: Vec::new(),
    }
}

/// No usable toolchain (`B2C-T1001`).
pub(crate) fn unavailable() -> ToolchainForBuild {
    ToolchainForBuild::Unavailable {
        diagnostics: vec![b2c_toolchain::codes::no_toolchain()],
    }
}

/// A build of `document` with the given toolchain (handed over when the
/// session asks for it): debug, IDE helpers on, indent width 4.
pub(crate) fn job(project_key: &str, document: Vec<u8>, toolchain: ToolchainForBuild) -> BuildJob {
    BuildJob {
        project_key: project_key.to_owned(),
        document,
        configuration: Configuration::Debug,
        toolchain: Box::new(move |_| toolchain),
        frontend: FrontendOptions::default(),
        ide: true,
    }
}

/// Writes an executable shell script and returns its canonical path.
#[cfg(unix)]
pub(crate) fn write_script(dir: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let path = dir.join(name);
    // Written next to its final name and renamed, so no process ever runs a
    // half-written script.
    let temp = dir.join(format!(".{name}.tmp"));
    std::fs::write(&temp, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::rename(&temp, &path).unwrap();
    path.canonicalize().unwrap()
}

/// The real toolchain, but with its driver replaced by `script` (which
/// usually ends by running the real g++). Its fingerprint is the script's,
/// so it is current until the script changes.
pub(crate) fn fake_toolchain(real: &Toolchain, script: &Path) -> Toolchain {
    let mut fake = real.clone();
    fake.fingerprint = Fingerprint::compute(script).unwrap();
    fake
}

/// A recording event sink.
pub(crate) fn sink() -> Arc<RecordingSink<BuildEvent>> {
    Arc::new(RecordingSink::new())
}

/// Waits for the `finished` event (at most `timeout`) and returns every
/// event so far.
pub(crate) fn wait_finished(sink: &RecordingSink<BuildEvent>, timeout: Duration) -> Vec<BuildEvent> {
    let started = Instant::now();
    loop {
        let events = sink.events();
        if events
            .iter()
            .any(|event| matches!(event, BuildEvent::Finished { .. }))
        {
            return events;
        }
        assert!(
            started.elapsed() < timeout,
            "no finished event after {timeout:?}: {events:#?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The outcome and project hash of the one `finished` event, which must be
/// the last event.
pub(crate) fn outcome(events: &[BuildEvent]) -> (BuildOutcome, Option<String>) {
    let finished: Vec<&BuildEvent> = events
        .iter()
        .filter(|event| matches!(event, BuildEvent::Finished { .. }))
        .collect();
    assert_eq!(finished.len(), 1, "{events:#?}");
    match events.last() {
        Some(BuildEvent::Finished {
            outcome,
            project_hash,
            ..
        }) => (*outcome, project_hash.clone()),
        other => panic!("the last event is not finished: {other:?}"),
    }
}

/// Every diagnostic in the events.
pub(crate) fn diagnostics(events: &[BuildEvent]) -> Vec<b2c_ipc::diag::Diagnostic> {
    events
        .iter()
        .filter_map(|event| match event {
            BuildEvent::Diagnostics { items } => Some(items.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// The progress events as `(stage, done, total)`.
pub(crate) fn progress(events: &[BuildEvent]) -> Vec<(String, u32, u32)> {
    events
        .iter()
        .filter_map(|event| match event {
            BuildEvent::Progress { stage, done, total } => Some((stage.as_str().to_owned(), *done, *total)),
            _ => None,
        })
        .collect()
}

/// How long a build may take in these tests (CI machines are slow, and a
/// changed compiler is probed again).
pub(crate) const BUILD_TIMEOUT: Duration = Duration::from_mins(3);

/// The standard headers the `.cpp` of each module of `generated` includes,
/// itself, through `b2c_support.hpp` or through a project header, directly
/// or not (06 §6.14.3 rule 2), as the `#include <…>` lines of those files
/// name them; by module, in `program`'s layout order.
pub(crate) fn standard_includes(
    program: &b2c_ir::sast::Program,
    generated: &b2c_ir::source_map::GeneratedProject,
) -> Vec<std::collections::BTreeSet<String>> {
    let file = |path: &str| generated.files.iter().find(|file| file.path == path);
    program
        .layout
        .modules
        .iter()
        .map(|files| {
            let mut headers = std::collections::BTreeSet::new();
            let mut seen = std::collections::BTreeSet::new();
            let mut queue = vec![format!("{}.cpp", files.stem.as_str())];
            while let Some(path) = queue.pop() {
                if !seen.insert(path.clone()) {
                    continue;
                }
                let Some(found) = file(&path) else {
                    continue;
                };
                for line in found.contents.lines() {
                    if let Some(rest) = line.strip_prefix("#include <") {
                        headers.insert(format!("<{rest}"));
                    } else if let Some(rest) = line.strip_prefix("#include \"") {
                        queue.push(rest.trim_end_matches('"').to_owned());
                    }
                }
            }
            headers
        })
        .collect()
}

/// Checks Textbook style's directive against the generated files (06
/// §6.14.3 rule 2, w3-modules.md §1.4): the analyser's answer to which
/// `.cpp` files include a standard header (`b2c_ir::standard_headers`, and
/// the header of a standard sub-namespace a file block names) is what
/// their `#include` lines say; with `textbook`, a `.cpp` holds
/// Textbook style's `using namespace std;` exactly when it includes a
/// standard header, not counting the `<cstddef>` a *use namespace std*
/// block adds to a file with none; and the analysis nominates `std` from
/// the setting (`DirectiveSource::Setting`) in exactly those files, so the
/// spellings, `B2C-E0215` and `B2C-I0523` follow the directive code
/// generation writes. A `.cpp` holds `using namespace std;` at all only
/// when Textbook style or a block writes it, in the file or (*use namespace
/// std here*) in a function.
pub(crate) fn textbook_directives(
    program: &b2c_ir::sast::Program,
    generated: &b2c_ir::source_map::GeneratedProject,
    textbook: bool,
) -> Result<(), String> {
    use b2c_ir::spelling::DirectiveSource;
    let mut problems = Vec::new();
    // The analyser's answer, which its spellings and code generation's
    // directives follow (`b2c_ir::standard_headers`).
    let headers = b2c_ir::standard_headers::StandardHeaders::of(
        &program.modules,
        &program.symbols,
        &program.layout,
        program.standard,
    );
    let all = standard_includes(program, generated);
    for (m, (files, includes)) in program.layout.modules.iter().zip(all).enumerate() {
        let path = format!("{}.cpp", files.stem.as_str());
        let Some(cpp) = generated.files.iter().find(|file| file.path == path) else {
            problems.push(format!("{path} is missing"));
            continue;
        };
        let directives = program.spellings.directives.get(&files.module);
        let source = directives.and_then(|directives| directives.std.clone());
        // A *use namespace std here* block writes the line in a function.
        let here = directives.is_some_and(|directives| directives.std_here);
        let block = matches!(source, Some(DirectiveSource::Block(_))) || here;
        // The `<cstddef>` a block adds to a file with no standard header does
        // not count; the header of a standard sub-namespace a file block
        // names does, which the analyser adds to what the Semantic AST needs.
        let standard = includes.iter().any(|header| !block || header != "<cstddef>");
        let sub = directives.is_some_and(|directives| !directives.sub.is_empty());
        let setting = source == Some(DirectiveSource::Setting);
        if (headers.source(&program.layout, m) || sub) != standard {
            problems.push(format!(
                "{path}: includes a standard header: {standard} ({includes:?}), yet `StandardHeaders` says {}",
                !standard
            ));
        }
        if setting != (textbook && standard) {
            problems.push(format!(
                "{path}: includes a standard header: {standard} ({includes:?}), Textbook style: {textbook}, \
                 yet the analysis nominates `std` from the setting: {setting}"
            ));
        }
        let written = cpp
            .contents
            .lines()
            .any(|line| line.trim_start() == "using namespace std;");
        if written != (setting || block) {
            problems.push(format!(
                "{path}: `using namespace std;` written: {written}, the analysis's source: {source:?}"
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// The value of each standard namespace a *use namespace* block may name
/// in a project for `standard` (`c++17`, `c++20`, …): `std` and its
/// sub-namespaces, from C++20 with `std::numbers`, `std::ranges` and
/// `std::views` (06 §6.14.1, §6.14.3 rule 6).
pub(crate) fn nominable_namespaces(standard: &str) -> Vec<&'static str> {
    let mut values = vec![
        "::std",
        "::std::chrono",
        "::std::this_thread",
        "::std::filesystem",
    ];
    if standard != "c++17" {
        values.extend(["::std::numbers", "::std::ranges", "::std::views"]);
    }
    values
}

/// `project` with each standard namespace `standard` has opened by a *use
/// namespace … here* block at the top of each function body, `main`'s
/// among them, at any depth of namespaces (06 §6.14.13, the differential
/// test of R9a, W3's package S).
pub(crate) fn open_every_namespace(project: &serde_json::Value, standard: &str) -> serde_json::Value {
    fn walk(value: &mut serde_json::Value, values: &[&str], made: &mut usize) {
        match value {
            serde_json::Value::Object(map) => {
                let function = matches!(
                    map.get("type").and_then(serde_json::Value::as_str),
                    Some("program.main" | "func.define")
                );
                for child in map.values_mut() {
                    walk(child, values, made);
                }
                if function {
                    let statements = map.entry("statements").or_insert_with(|| serde_json::json!({}));
                    let body = statements
                        .as_object_mut()
                        .unwrap()
                        .entry("BODY")
                        .or_insert_with(|| serde_json::json!([]));
                    let opened: Vec<serde_json::Value> = values
                        .iter()
                        .map(|value| {
                            *made += 1;
                            serde_json::json!({
                                "id": format!("b_region_{made}"),
                                "type": "program.use_namespace_here",
                                "v": 1,
                                "fields": {"NS": value},
                            })
                        })
                        .collect();
                    let list = body.as_array_mut().unwrap();
                    list.splice(0..0, opened);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    walk(item, values, made);
                }
            }
            _ => {}
        }
    }
    let mut project = project.clone();
    let mut made = 0;
    walk(
        &mut project["modules"],
        &nominable_namespaces(standard),
        &mut made,
    );
    project
}
