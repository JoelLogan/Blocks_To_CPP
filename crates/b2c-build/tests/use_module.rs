//! *use header of module* builds and runs (`docs/plans/m3-contracts/modules.md`
//! §7.3, w3-modules.md §5.2 S; package R9b of the M3 rework): a project of
//! four modules whose `main` includes two other modules' headers explicitly,
//! one whose shared function it also calls (one include line, not two) and
//! one it uses nothing of, and names a module that shares nothing (no
//! header, so nothing). Built as the golden tests build (the debug
//! configuration, the first g++ on `PATH`, no diagnostic but a note) under
//! C++17 and C++20, it prints what `main` asks for. Once a module the block
//! names is deleted, the build stops at `B2C-E0607` on that block.
//!
//! Without g++ the build part does nothing, unless `B2C_REQUIRE_GXX` is set.

// Test helpers fail the test by panicking.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use b2c_build::{FrontendOptions, ProgramExit, ProgramInput, RunRequest, run_frontend, run_program_captured};
use b2c_ir::Severity;
use common::run_data::{RUN_TIMEOUT, build_project, output_text};
use serde_json::{Value, json};

/// `use header of module [<module>]`, by module ID.
fn use_module(id: &str, module: &str, y: i64) -> Value {
    json!({"id": id, "type": "program.use_module", "v": 1, "x": 400, "y": y,
           "fields": {"MODULE": module}})
}

/// `define <name>(int x)` returning `int`, shared, its body `return x * <factor>`.
fn times(sym: &str, name: &str, factor: &str) -> Value {
    let x = format!("{sym}_x");
    json!({
        "id": format!("fn_{sym}"), "type": "func.define", "v": 1, "x": 40, "y": 40,
        "fields": {"NAME": {"sym": sym, "name": name}, "RETURNS": "int", "SHARED": true},
        "extra": {"params": [{"sym": x, "name": "x", "type": "int", "mode": "copy"}]},
        "statements": {"BODY": [{"id": format!("ret_{sym}"), "type": "func.return", "v": 1,
                                 "inputs": {"VALUE": {"expr": [{"ref": x}, {"op": "*"}, {"num": factor}]}}}]}
    })
}

/// The project: `main` includes `utils.hpp` and `tools.hpp` explicitly,
/// calls `utils`' `area`, and names `notes`, which is empty and so shares
/// nothing.
fn project(standard: &str) -> Value {
    let main = json!({
        "id": "main", "type": "program.main", "v": 1, "x": 40, "y": 40,
        "statements": {"BODY": [{
            "id": "p1", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
            "fields": {"NEWLINE": true, "SEP": "none", "STREAM": "out"},
            "inputs": {"ITEM0": {"expr": [{"ref": "s_area"}, {"op": "("}, {"num": "7"}, {"op": ")"}]}}
        }]}
    });
    json!({
        "format": "blocks2cpp/project",
        "formatVersion": 1,
        "generator": {"app": "0.1.0", "catalog": "1.3.0"},
        "project": {"id": "prj_use_module", "name": "Use module", "language": {"standard": standard}},
        "modules": [
            {"id": "mod_main", "name": "main", "workspace": {"blocks": [
                main,
                use_module("u_utils", "mod_utils", 200),
                use_module("u_tools", "mod_tools", 260),
                use_module("u_notes", "mod_notes", 320),
            ]}},
            {"id": "mod_utils", "name": "utils", "workspace": {"blocks": [times("s_area", "area", "6")]}},
            {"id": "mod_tools", "name": "tools", "workspace": {"blocks": [times("s_twice", "twice", "2")]}},
            {"id": "mod_notes", "name": "notes", "workspace": {"blocks": []}}
        ]
    })
}

/// The generated `main.cpp` of a project, which must give no diagnostic
/// but a note.
fn main_cpp(project: &Value) -> String {
    let frontend = run_frontend(&serde_json::to_vec(project).unwrap(), &FrontendOptions::default());
    let reported: Vec<String> = frontend
        .diagnostics
        .iter()
        .filter(|d| d.severity != Severity::Info)
        .map(|d| format!("{} {:?}: {}", d.code.0, d.primary, d.message))
        .collect();
    assert!(reported.is_empty(), "{reported:#?}");
    let generated = frontend.generated.expect("generated");
    generated
        .files
        .iter()
        .find(|file| file.path == "main.cpp")
        .expect("main.cpp")
        .contents
        .clone()
}

#[test]
fn main_includes_the_headers_it_names_once_each() {
    let cpp = main_cpp(&project("c++20"));
    let includes: Vec<&str> = cpp
        .lines()
        .filter(|line| line.starts_with("#include \""))
        .collect();
    // `notes` shares nothing, so it has no header; `utils.hpp` is written
    // once, though `main` also calls `area`.
    assert_eq!(
        includes,
        ["#include \"tools.hpp\"", "#include \"utils.hpp\""],
        "{cpp}"
    );
}

#[test]
fn the_project_builds_and_runs_under_cpp17_and_cpp20() {
    if common::gxx().is_none() {
        return;
    }
    let cache = tempfile::tempdir().unwrap();
    for standard in ["c++17", "c++20"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.b2c");
        std::fs::write(&path, serde_json::to_vec_pretty(&project(standard)).unwrap()).unwrap();
        let executable =
            build_project(&path, cache.path()).unwrap_or_else(|problem| panic!("{standard}: {problem}"));
        let run = run_program_captured(&RunRequest {
            executable,
            args: Vec::new(),
            input: ProgramInput::Bytes(Vec::new()),
            timeout: Some(RUN_TIMEOUT),
            working_directory: dir.path().to_path_buf(),
        })
        .unwrap();
        assert_eq!(run.exit, ProgramExit::Code(0), "{standard}");
        assert_eq!(output_text(&run.stdout), "42\n", "{standard}");
    }
}

#[test]
fn a_deleted_module_stops_the_build_at_e0607() {
    // `tools` is deleted; `main` named it but uses nothing of it.
    let mut deleted = project("c++20");
    deleted["modules"].as_array_mut().unwrap().remove(2);
    let frontend = run_frontend(
        &serde_json::to_vec(&deleted).unwrap(),
        &FrontendOptions::default(),
    );
    let errors: Vec<(&str, Option<&str>)> = frontend
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            (
                d.code.0.as_str(),
                d.primary.block.as_ref().map(b2c_ir::BlockId::as_str),
            )
        })
        .collect();
    assert_eq!(errors, [("B2C-E0607", Some("u_tools"))]);
    assert!(frontend.generated.is_none());
}
