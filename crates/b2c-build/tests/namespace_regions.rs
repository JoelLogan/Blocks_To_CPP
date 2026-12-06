//! The differential test of *use namespace … here* (06 §6.14.13,
//! w3-modules.md §5.2 S; package R9a of the M3 rework, deviation W3-17):
//! every example, generated with *Textbook style* off and on and with each
//! standard namespace the project's standard has (`std`, `std::chrono`,
//! `std::this_thread`, `std::filesystem` and, from C++20, `std::numbers`,
//! `std::ranges`, `std::views`) opened by a statement block at the top of
//! each function body, builds without a warning as a C++17 project and as a
//! C++20 one and prints exactly its golden run data, as the golden tests
//! build it. The catalog blocks' default cases are compiled the same way in
//! `catalog_syntax.rs`. A region's `using namespace std;` is written only
//! where Textbook style does not write it already (`B2C-I0523`, an info).
//!
//! Without g++ this test does nothing, unless `B2C_REQUIRE_GXX` is set.

// Test helpers fail the test by panicking.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::path::Path;

use b2c_build::{FrontendOptions, run_frontend};
use b2c_ir::Severity;
use b2c_ir::source_map::GeneratedProject;
use common::repo_root;
use common::run_data::{RunData, build_project_allowing};
use serde_json::{Value, json};

/// `project` as a `standard` project with Textbook style `textbook`.
fn variant(project: &Value, standard: &str, textbook: bool) -> Value {
    let mut project = common::open_every_namespace(project, standard);
    project["project"]["language"]["standard"] = json!(standard);
    if project["formatVersion"].as_u64().unwrap_or(1) < 2 {
        project["formatVersion"] = json!(2);
    }
    let options = &mut project["project"]["options"];
    if !options.is_object() {
        *options = json!({});
    }
    options["usingNamespaceStd"] = json!(textbook);
    project
}

/// The generated files of `project`, or every diagnostic but a note, or
/// how its `using namespace std;` lines disagree with the analysis
/// (`common::textbook_directives`).
fn generate(project: &Value, textbook: bool) -> Result<GeneratedProject, String> {
    let frontend = run_frontend(&serde_json::to_vec(project).unwrap(), &FrontendOptions::default());
    let reported: Vec<String> = frontend
        .diagnostics
        .iter()
        .filter(|d| d.severity != Severity::Info)
        .map(|d| format!("{} {:?}: {}", d.code.0, d.primary, d.message))
        .collect();
    match frontend.generated {
        Some(generated) if reported.is_empty() => {
            common::textbook_directives(frontend.program.as_ref().unwrap(), &generated, textbook)?;
            Ok(generated)
        }
        _ => Err(format!("{reported:#?}")),
    }
}

/// Builds `project` (written into `dir`) as the golden tests do and checks
/// its run against `data`.
fn build_and_check(project: &Value, dir: &Path, cache: &Path, data: &RunData) -> Result<(), String> {
    let path = dir.join("project.b2c");
    std::fs::write(&path, serde_json::to_vec_pretty(project).unwrap()).unwrap();
    build_project_allowing(&path, cache, &[]).and_then(|executable| data.check(&executable))
}

#[test]
fn every_example_gives_the_same_output_with_each_namespace_opened_in_each_body() {
    if common::gxx().is_none() {
        return;
    }
    let cache = tempfile::tempdir().unwrap();
    let mut failures = Vec::new();
    let mut names: Vec<String> = std::fs::read_dir(repo_root().join("tests/golden"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_str().unwrap().to_owned())
        .collect();
    names.sort();
    assert!(names.len() >= 10, "{names:?}");
    for name in names {
        let bytes = std::fs::read(repo_root().join("examples").join(format!("{name}.b2c"))).unwrap();
        let project: Value = serde_json::from_slice(&bytes).unwrap();
        let data = RunData::read(&repo_root().join("tests/golden").join(&name)).unwrap();
        for standard in ["c++17", "c++20"] {
            for textbook in [false, true] {
                let what = format!("{name} ({standard}, Textbook style {textbook})");
                let changed = variant(&project, standard, textbook);
                let generated = match generate(&changed, textbook) {
                    Ok(generated) => generated,
                    Err(problem) => {
                        failures.push(format!("{what}: {problem}"));
                        continue;
                    }
                };
                // Each sub-namespace's directive is written in every body.
                let written = generated
                    .files
                    .iter()
                    .any(|file| file.contents.contains("    using namespace std::chrono;"));
                if !written {
                    failures.push(format!("{what}: no `using namespace std::chrono;` in a body"));
                }
                let dir = tempfile::tempdir().unwrap();
                if let Err(problem) = build_and_check(&changed, dir.path(), cache.path(), &data) {
                    failures.push(format!("{what}: {problem}"));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} failure(s):\n--- {}",
        failures.len(),
        failures.join("\n--- ")
    );
}
