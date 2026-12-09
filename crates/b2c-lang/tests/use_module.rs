//! *use header of module* (`program.use_module`), the rest of W3's package
//! S built as R9b (`docs/plans/m3-contracts/modules.md` §7.3, w3-modules.md
//! §5.2 S): the module's `.cpp` includes the header of the module the block
//! names by ID, when that module has one, once and merged with the includes
//! computed automatically (§3.5); a module that shares nothing adds
//! nothing; a rename keeps the ID, so the include follows; a module that is
//! gone is the catalog's `B2C-E0607`; and nothing reaches a header, so no
//! circle of headers (`B2C-E0422`) can come of it.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stderr,
    clippy::needless_pass_by_value
)]

mod common;

use b2c_codegen::{CodegenOptions, generate};
use b2c_ir::ids::{BlockId, ModuleId};
use b2c_ir::sast::ItemKind;
use b2c_model::Document;
use common::{analyze, analyze_checked, assert_clean, doc_modules, render_all};
use serde_json::{Value, json};

/// `use header of module [<module>]`, by module ID.
fn use_module(id: &str, module: &str) -> Value {
    json!({"id": id, "type": "program.use_module", "v": 1, "x": 400, "y": 40,
           "fields": {"MODULE": module}})
}

/// `when program starts` with these statements.
fn main_block(body: Vec<Value>) -> Value {
    json!({"id": "main", "type": "program.main", "v": 1, "statements": {"BODY": body}})
}

/// `define <name>` returning `int` (`return 1`), shared or not.
fn simple(sym: &str, name: &str, shared: bool) -> Value {
    json!({
        "id": format!("fn_{sym}"), "type": "func.define", "v": 1,
        "fields": {"NAME": {"sym": sym, "name": name}, "RETURNS": "int", "SHARED": shared},
        "extra": {"params": []},
        "statements": {"BODY": [{"id": format!("ret_{sym}"), "type": "func.return", "v": 1,
                                 "inputs": {"VALUE": {"expr": [{"num": "1"}]}}}]}
    })
}

/// `print <sym>()`.
fn print_call(id: &str, sym: &str) -> Value {
    json!({"id": id, "type": "io.print", "v": 1, "extra": {"itemCount": 1},
           "fields": {"NEWLINE": true, "SEP": "none", "STREAM": "out"},
           "inputs": {"ITEM0": {"expr": [{"ref": sym}, {"op": "("}, {"op": ")"}]}}})
}

fn ids(list: &[ModuleId]) -> Vec<&str> {
    list.iter().map(ModuleId::as_str).collect()
}

/// The `#include "…"` lines of the generated file `name`.
fn project_includes(document: &Document, name: &str) -> Vec<String> {
    let analysis = analyze(document);
    assert_clean(&analysis);
    let project = generate(&analysis.program, &CodegenOptions::default());
    let file = project
        .files
        .iter()
        .find(|file| file.path == name)
        .unwrap_or_else(|| {
            panic!(
                "no {name} among {:?}",
                project.files.iter().map(|f| &f.path).collect::<Vec<_>>()
            )
        });
    file.contents
        .lines()
        .filter(|line| line.starts_with("#include \""))
        .map(str::to_owned)
        .collect()
}

/// `main` (module `mod_0`) with these blocks besides *when program starts*
/// printing `main_body`, and `utils` (`mod_1`) sharing `area`, or sharing
/// nothing.
fn two_modules(main_extra: Vec<Value>, main_body: Vec<Value>, utils_shares: bool) -> Document {
    let mut main = vec![main_block(main_body)];
    main.extend(main_extra);
    doc_modules(vec![
        ("main", main),
        ("utils", vec![simple("s_area", "area", utils_shares)]),
    ])
}

#[test]
fn the_cpp_includes_the_header_of_the_module_named() {
    let document = two_modules(vec![use_module("u1", "mod_1")], vec![], true);
    let analysis = analyze(&document);
    assert_clean(&analysis);
    let items: Vec<&ItemKind> = analysis.program.modules[0]
        .items
        .iter()
        .map(|item| &item.kind)
        .collect();
    assert!(
        items
            .iter()
            .any(|kind| matches!(kind, ItemKind::UseModule { module } if module.as_str() == "mod_1")),
        "{items:?}"
    );
    let layout = &analysis.program.layout;
    assert_eq!(ids(&layout.modules[0].source_includes), ["mod_1"]);
    // Nothing reaches a header: `main` has none, and `utils.hpp` includes
    // nothing.
    assert!(!layout.modules[0].header);
    assert!(layout.modules[1].header_includes.is_empty());
    assert_eq!(
        project_includes(&document, "main.cpp"),
        ["#include \"utils.hpp\""]
    );
}

#[test]
fn a_module_without_a_header_adds_nothing() {
    // `utils` shares nothing, so it has no header: no include, no problem.
    let document = two_modules(vec![use_module("u1", "mod_1")], vec![], false);
    let analysis = analyze(&document);
    assert_clean(&analysis);
    assert!(analysis.program.layout.modules[0].source_includes.is_empty());
    assert!(project_includes(&document, "main.cpp").is_empty());
}

#[test]
fn the_block_s_own_module_adds_nothing_more() {
    // `utils` names itself: its `.cpp` includes its own header anyway, once.
    let document = doc_modules(vec![
        ("main", vec![main_block(vec![])]),
        (
            "utils",
            vec![simple("s_area", "area", true), use_module("u1", "mod_1")],
        ),
    ]);
    assert_eq!(
        project_includes(&document, "utils.cpp"),
        ["#include \"utils.hpp\""]
    );
    // In a project of one module, the module has no header at all.
    let single = doc_modules(vec![(
        "main",
        vec![main_block(vec![]), use_module("u1", "mod_0")],
    )]);
    let analysis = analyze(&single);
    assert_clean(&analysis);
    let project = generate(&analysis.program, &CodegenOptions::default());
    assert_eq!(project.files.len(), 1);
    assert!(!project.files[0].contents.contains("#include \""));
}

#[test]
fn one_include_line_beside_the_automatic_one() {
    // `main` calls `area`, so it includes `utils.hpp` anyway (§3.5); the
    // block, twice, adds no second line.
    let document = two_modules(
        vec![use_module("u1", "mod_1"), use_module("u2", "mod_1")],
        vec![print_call("p1", "s_area")],
        true,
    );
    let analysis = analyze(&document);
    assert_clean(&analysis);
    assert_eq!(
        ids(&analysis.program.layout.modules[0].source_includes),
        ["mod_1"]
    );
    assert_eq!(
        project_includes(&document, "main.cpp"),
        ["#include \"utils.hpp\""]
    );
}

#[test]
fn a_rename_keeps_the_id_so_the_include_follows() {
    let mut document = two_modules(vec![use_module("u1", "mod_1")], vec![], true);
    "tools".clone_into(&mut document.modules[1].name);
    assert_eq!(
        project_includes(&document, "main.cpp"),
        ["#include \"tools.hpp\""]
    );
}

#[test]
fn includes_both_ways_never_make_a_circle_of_headers() {
    // Each module shares a function and names the other's header: the two
    // `.cpp` files include both headers, the headers include nothing, and
    // there is no `B2C-E0422`.
    let document = doc_modules(vec![
        (
            "main",
            vec![
                main_block(vec![]),
                simple("s_one", "one", true),
                use_module("u1", "mod_1"),
            ],
        ),
        (
            "utils",
            vec![simple("s_two", "two", true), use_module("u2", "mod_0")],
        ),
    ]);
    let analysis = analyze(&document);
    assert_clean(&analysis);
    let layout = &analysis.program.layout;
    assert_eq!(ids(&layout.modules[0].source_includes), ["mod_0", "mod_1"]);
    assert_eq!(ids(&layout.modules[1].source_includes), ["mod_0", "mod_1"]);
    assert!(
        layout
            .modules
            .iter()
            .all(|files| files.header_includes.is_empty())
    );
}

#[test]
fn a_deleted_module_is_e0607_and_adds_nothing() {
    // §5.2 S: the block names `utils`, which is then deleted. The catalog
    // reports the ID it keeps; the analyser adds nothing of its own.
    let mut document = two_modules(vec![use_module("u1", "mod_1")], vec![], true);
    document.modules.truncate(1);
    let report = b2c_catalog::resolve_report(&document, b2c_catalog::core_catalog());
    let codes: Vec<&str> = report.diagnostics.iter().map(|d| d.code.0.as_str()).collect();
    assert_eq!(codes, ["B2C-E0607"]);
    assert_eq!(
        report.diagnostics[0].primary.block.as_ref().map(BlockId::as_str),
        Some("u1")
    );
    let analysis = analyze_checked(&report.document, &report.diagnostics, &report.unchecked);
    assert_clean(&analysis);
    assert!(
        analysis.program.modules[0]
            .items
            .iter()
            .all(|item| !matches!(item.kind, ItemKind::UseModule { .. })),
        "{}",
        render_all(&analysis)
    );
    assert!(analysis.program.layout.modules[0].source_includes.is_empty());
}

#[test]
fn a_disabled_block_adds_nothing() {
    let mut block = use_module("u1", "mod_1");
    block["disabled"] = json!(true);
    let document = two_modules(vec![block], vec![], true);
    let analysis = analyze(&document);
    assert_clean(&analysis);
    assert!(analysis.program.layout.modules[0].source_includes.is_empty());
}

#[test]
fn e0213_names_the_block_that_includes_the_header() {
    // `main` has an `area` it does not share, and `utils` shares one:
    // `B2C-E0213` either way (W3M-D10), and with the block its message
    // names why `main.cpp` includes `utils.hpp`.
    let document = two_modules(
        vec![use_module("u1", "mod_1"), simple("s_area_main", "area", false)],
        vec![],
        true,
    );
    let analysis = analyze(&document);
    let found: Vec<_> = analysis
        .diagnostics
        .iter()
        .filter(|d| d.code.0 == "B2C-E0213")
        .collect();
    assert_eq!(found.len(), 1, "{}", render_all(&analysis));
    assert_eq!(
        found[0].message,
        "`area` is also shared by module `utils`, whose header `utils.hpp` this file includes because a \
         'use header of module' block names it. Rename this `area`."
    );
    let notes: Vec<(Option<&str>, &str)> = found[0]
        .related
        .iter()
        .map(|r| (r.location.block.as_ref().map(BlockId::as_str), r.message.as_str()))
        .collect();
    assert_eq!(
        notes,
        [
            (Some("u1"), "this file includes `utils.hpp` here"),
            (Some("fn_s_area"), "the shared `area`"),
        ]
    );
}
