//! Shared helpers for the facade tests. They call the exports exactly as the
//! editor does (strings in, compact JSON out) and parse the JSON.

#![allow(dead_code, reason = "each test crate uses a different subset")]

pub(crate) mod lookup;

use std::path::{Path, PathBuf};

use serde_json::Value;

/// The repository root.
pub(crate) fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One example project.
pub(crate) struct Example {
    /// The file stem, e.g. `hello_world`.
    pub(crate) name: String,
    /// The file text.
    pub(crate) text: String,
}

/// Every `examples/*.b2c`, sorted by name.
pub(crate) fn examples() -> Vec<Example> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(repo_root().join("examples"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "b2c"))
        .collect();
    paths.sort();
    assert!(paths.len() >= 15, "examples are missing");
    paths
        .into_iter()
        .map(|path| Example {
            name: path.file_stem().unwrap().to_str().unwrap().to_owned(),
            text: std::fs::read_to_string(&path).unwrap(),
        })
        .collect()
}

/// Parses an export's output, checking that it is compact JSON (no line
/// breaks; strings escape theirs) and an object.
pub(crate) fn parse(output: &str) -> Value {
    assert!(!output.contains('\n'), "the output is not compact: {output:.200}");
    let value: Value =
        serde_json::from_str(output).unwrap_or_else(|e| panic!("not JSON ({e}): {output:.200}"));
    assert!(value.is_object(), "not an object: {output:.200}");
    value
}

/// `update` with the given indent width: the preview, with `textHash`.
pub(crate) fn update(document: &str, indent_width: u8) -> Value {
    parse(&b2c_core_wasm::update(
        document,
        &format!(r#"{{"indentWidth":{indent_width}}}"#),
    ))
}

/// Checks an `update` result against what the editor got from two loads
/// before `update` existed: its fields other than `textHash` are exactly
/// the native preview of the same text ([`b2c_core_wasm::preview_document`]),
/// and its hashes are those of `canonical` (`textHash` the SHA-256 of the
/// canonical text), or both `null` when the text does not load.
pub(crate) fn assert_update_matches(text: &str, indent_width: u8, result: &Value, what: &str) {
    let options =
        b2c_core_wasm::PreviewOptions::from_json(&format!(r#"{{"indentWidth":{indent_width}}}"#)).unwrap();
    let mut fields = result.as_object().unwrap().clone();
    let text_hash = fields
        .remove("textHash")
        .unwrap_or_else(|| panic!("{what}: no textHash"));
    let native = serde_json::to_value(b2c_core_wasm::preview_document(text, &options)).unwrap();
    assert!(Value::Object(fields) == native, "{what}: the preview differs");
    let canonical = parse(&b2c_core_wasm::canonical(text));
    if canonical["ok"] == true {
        let saved = canonical["text"].as_str().unwrap();
        assert_eq!(text_hash, canonical["textHash"], "{what}");
        assert_eq!(
            text_hash,
            b2c_model::hex(&<sha2::Sha256 as sha2::Digest>::digest(saved.as_bytes())),
            "{what}"
        );
        assert_eq!(result["contentHash"], canonical["hash"], "{what}");
    } else {
        assert_eq!(text_hash, Value::Null, "{what}");
        assert_eq!(result["contentHash"], Value::Null, "{what}");
        assert_eq!(result["diagnostics"], canonical["diagnostics"], "{what}");
    }
}

/// The codes of a list of diagnostics, in order.
pub(crate) fn codes(diagnostics: &Value) -> Vec<String> {
    diagnostics
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["code"].as_str().unwrap().to_owned())
        .collect()
}

/// Whether any diagnostic in the list is an error.
pub(crate) fn has_errors(diagnostics: &Value) -> bool {
    diagnostics
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["severity"] == "error")
}

/// The contents of a generated file, by path.
pub(crate) fn file<'a>(preview: &'a Value, path: &str) -> Option<&'a str> {
    preview["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == path)
        .map(|f| f["contents"].as_str().unwrap())
}

/// The analysis composed directly from the crates (load, resolve,
/// analyse), for comparing with the facade.
pub(crate) fn native_analysis(text: &str) -> b2c_lang::Analysis {
    let loaded = b2c_model::load(text.as_bytes()).unwrap();
    let catalog = b2c_catalog::core_catalog();
    let (document, _) = b2c_catalog::resolve(&loaded, catalog);
    b2c_lang::analyze_with(&document, catalog.sigs())
}

/// An example by file stem.
pub(crate) fn example(name: &str) -> String {
    std::fs::read_to_string(repo_root().join("examples").join(format!("{name}.b2c"))).unwrap()
}

/// The names in a JSON list of symbols, in order.
pub(crate) fn names(symbols: &Value) -> Vec<String> {
    symbols
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The front half of the pipeline composed directly from the crates (load,
/// resolve, analyse, generate), for comparing with the facade.
pub(crate) fn native_generation(text: &str, indent_width: u8) -> b2c_codegen::Generation {
    let loaded = b2c_model::load(text.as_bytes()).unwrap();
    let catalog = b2c_catalog::core_catalog();
    let (document, _) = b2c_catalog::resolve(&loaded, catalog);
    let analysis = b2c_lang::analyze_with(&document, catalog.sigs());
    let options = b2c_codegen::CodegenOptions {
        project_name: document.project.name.clone(),
        app_version: String::from(env!("CARGO_PKG_VERSION")),
        do_not_edit_banner: true,
        indent_width,
    };
    b2c_codegen::generate_with_report(&analysis.program, &options)
}

/// Characters that must never reach generated text or a message raw:
/// controls other than line feed, bidirectional controls and invisible
/// format characters (spec 08 §8.4).
pub(crate) fn is_unsafe_to_show(c: char) -> bool {
    (c.is_control() && c != '\n')
        || b2c_ir::text::is_invisible(c)
        || matches!(c,
            '\u{00AD}' | '\u{061C}' | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}')
}

/// A project where module main has its own global `::count` and function
/// `::area` and module utils shares `geo::count` and `geo::area`, or, with
/// `swap`, the other way round. Main's `when program starts` reads and calls
/// all four; utils has a function `use_geo` (block `b_use`) whose print
/// (block `b_use_print`) reads and calls its own two.
pub(crate) fn two_namespaces(swap: bool) -> String {
    let global = |id: &str, sym: &str, shared: bool| {
        serde_json::json!({"id": id, "type": "var.global", "v": 1,
            "fields": {"KIND": "variable", "TYPE": "int", "NAME": {"sym": sym, "name": "count"},
                       "SHARED": shared},
            "inputs": {"VALUE": {"expr": [{"num": "0"}]}}})
    };
    let define = |id: &str, sym: &str, shared: bool| {
        serde_json::json!({"id": id, "type": "func.define", "v": 1,
            "fields": {"NAME": {"sym": sym, "name": "area"}, "RETURNS": "int", "SHARED": shared},
            "extra": {"params": []},
            "statements": {"BODY": [{"id": format!("{id}_r"), "type": "func.return", "v": 1,
                "inputs": {"VALUE": {"expr": [{"num": "1"}]}}}]}})
    };
    let print = |id: &str, count: &str, area: &str| {
        serde_json::json!({"id": id, "type": "io.print", "v": 1, "extra": {"itemCount": 2},
            "fields": {"NEWLINE": true, "SEP": "none", "STREAM": "out"},
            "inputs": {"ITEM0": {"block": {"id": format!("{id}_c"), "type": "var.get", "v": 1,
                                           "fields": {"VAR": {"ref": count}}}},
                       "ITEM1": {"block": {"id": format!("{id}_a"), "type": "func.call", "v": 1,
                                           "fields": {"FUNC": {"ref": area}},
                                           "extra": {"argCount": 0}}}}})
    };
    let geo = |id: &str, sym: &str, members: Vec<Value>| {
        serde_json::json!({"id": id, "type": "program.namespace", "v": 1,
            "fields": {"NAME": {"sym": sym, "name": "geo"}},
            "statements": {"DEFINITIONS": members}})
    };
    let main_own = vec![
        global("b_m_count", "m_count", false),
        define("b_m_area", "m_area", false),
    ];
    let utils_shared = vec![
        global("b_u_count", "u_count", true),
        define("b_u_area", "u_area", true),
    ];
    let (main_defs, utils_defs) = if swap {
        (vec![geo("b_geo_main", "ns_geo_main", main_own)], utils_shared)
    } else {
        (main_own, vec![geo("b_geo", "ns_geo", utils_shared)])
    };
    let mut main_blocks = vec![serde_json::json!({"id": "b_main", "type": "program.main", "v": 1,
        "statements": {"BODY": [print("b_print_own", "m_count", "m_area"),
                                print("b_print_shared", "u_count", "u_area")]}})];
    main_blocks.extend(main_defs);
    let mut utils_blocks = utils_defs;
    utils_blocks.push(serde_json::json!({"id": "b_use", "type": "func.define", "v": 1,
        "fields": {"NAME": {"sym": "u_use", "name": "use_geo"}, "RETURNS": "void"},
        "extra": {"params": []},
        "statements": {"BODY": [print("b_use_print", "u_count", "u_area")]}}));
    serde_json::json!({
        "format": "blocks2cpp/project", "formatVersion": 1,
        "generator": {"app": "0.1.0", "catalog": "1.3.0"},
        "project": {"id": "prj_two_namespaces", "name": "Two namespaces",
                    "language": {"standard": "c++20"}},
        "modules": [
            {"id": "mod_main", "name": "main", "workspace": {"blocks": main_blocks}},
            {"id": "mod_utils", "name": "utils", "workspace": {"blocks": utils_blocks}}
        ]
    })
    .to_string()
}
