//! *use namespace … here* and the standard sub-namespaces in the generated
//! code, package R9a of the M3 rework (W3's package S,
//! `docs/plans/m3-contracts/w3-modules.md` §1.4, §5.2 S; 06 §6.14.1,
//! §6.14.3, §6.14.5): a statement block writes `using namespace N;` at its
//! place and the standard names short from there to the end of its
//! statement list, nested lists included; one another source covers writes
//! nothing; a standard sub-namespace adds its header, in a function and in
//! a file; a user namespace is declared first and named from the global
//! namespace where an enclosing namespace has one of its name. Each program
//! is compiled and run with every g++, under C++17 and, for the C++20
//! namespaces, C++20.

// The block builders take their parts by value, as `json!` reads them.
#![allow(clippy::needless_pass_by_value)]

use b2c_ir::source_map::GeneratedProject;
use serde_json::{Value, json};

use super::tests::compilers;
use super::w3_tests::{analyse, compile_and_run_as, generate, render};

/// A one-module project of `blocks` for `standard`, with *Textbook style*
/// on or off.
fn project(blocks: Value, standard: &str, textbook: bool) -> Value {
    json!({
        "format": "blocks2cpp/project",
        "formatVersion": 2,
        "generator": {"app": "0.1.0", "catalog": "1.3.0"},
        "project": {"id": "prj_regions", "name": "Regions", "language": {"standard": standard},
                    "options": {"usingNamespaceStd": textbook}},
        "modules": [{"id": "mod_main", "name": "main", "workspace": {"blocks": blocks}}]
    })
}

/// `use namespace <value> here` (block `id`).
fn here(id: &str, value: &str) -> Value {
    json!({"id": id, "type": "program.use_namespace_here", "v": 1, "fields": {"NS": value}})
}

/// `use namespace <value> in this file` (block `id`).
fn uses(id: &str, value: &str) -> Value {
    json!({"id": id, "type": "program.use_namespace", "v": 1, "fields": {"NS": value}})
}

/// A value made of expression tokens.
fn tokens(tokens: Value) -> Value {
    json!({"expr": tokens})
}

/// `print` (block `id`) of `items`, separated by spaces.
fn print(id: &str, items: Vec<Value>) -> Value {
    let count = items.len();
    let inputs: serde_json::Map<String, Value> = items
        .into_iter()
        .enumerate()
        .map(|(i, item)| (format!("ITEM{i}"), item))
        .collect();
    json!({"id": id, "type": "io.print", "v": 1, "extra": {"itemCount": count},
           "fields": {"NEWLINE": true, "SEP": "space", "STREAM": "out"}, "inputs": inputs})
}

/// `if true` (block `id`) with `body`.
fn if_true(id: &str, body: Vec<Value>) -> Value {
    json!({"id": id, "type": "control.if", "v": 1,
           "inputs": {"COND0": {"block": {"id": format!("{id}_cond"), "type": "logic.boolean", "v": 1,
                                          "fields": {"VALUE": "true"}}}},
           "statements": {"DO0": body}})
}

/// *wait* (block `id`) for no time.
fn wait(id: &str) -> Value {
    json!({"id": id, "type": "control.wait", "v": 1, "inputs": {"SECONDS": tokens(json!([{"num": "0"}]))}})
}

fn main_block(body: Vec<Value>) -> Value {
    json!({"id": "b_main", "type": "program.main", "v": 1, "statements": {"BODY": body}})
}

/// A global `int` `count` (symbol `s_count`) starting at 4.
fn count() -> Value {
    json!({"id": "gl_count", "type": "var.global", "v": 1,
           "fields": {"KIND": "variable", "TYPE": "int", "NAME": {"sym": "s_count", "name": "count"}},
           "inputs": {"VALUE": tokens(json!([{"num": "4"}]))}})
}

/// Compiles and runs a project with every g++ under each of `flags`, if
/// there is a g++.
fn runs(project: &GeneratedProject, flags: &[&str], output: &str) {
    let compilers = compilers();
    if compilers.is_empty() {
        return;
    }
    for flag in flags {
        let dir = tempfile::tempdir().unwrap();
        compile_and_run_as(flag, project, &compilers, dir.path(), "", output);
    }
}

/// The text of `main.cpp`.
fn main_cpp(project: &GeneratedProject) -> &str {
    &project
        .files
        .iter()
        .find(|file| file.path == "main.cpp")
        .unwrap()
        .contents
}

/// Whether `text` holds each of `parts`, in that order.
fn in_order(text: &str, parts: &[&str]) -> bool {
    let mut rest = text;
    for part in parts {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    true
}

/// A region from the block to the end of its list, nested lists included:
/// `std::cout` before it, `cout` after it and in the `if` after it, and
/// the global `count` read `::count` in it. The file includes `<iostream>`,
/// so no `<cstddef>`.
#[test]
fn a_statement_directive_shortens_names_to_the_end_of_its_list() {
    let blocks = json!([
        main_block(vec![
            print("p_before", vec![tokens(json!([{"ref": "s_count"}]))]),
            if_true(
                "b_if",
                vec![
                    here("b_inner", "::std"),
                    print("p_inner", vec![tokens(json!([{"ref": "s_count"}]))]),
                ]
            ),
            print("p_between", vec![tokens(json!([{"ref": "s_count"}]))]),
            here("b_here", "::std"),
            print("p_after", vec![tokens(json!([{"ref": "s_count"}]))]),
            if_true(
                "b_if2",
                vec![print("p_nested", vec![tokens(json!([{"ref": "s_count"}]))])]
            ),
        ]),
        count(),
    ]);
    let generated = generate(&analyse(&project(blocks, "c++17", false), &[]));
    insta::assert_snapshot!("r9a_statement_directive", render(&generated));
    let main = main_cpp(&generated);
    assert!(
        in_order(
            main,
            &[
                "std::cout << count << '\\n';",
                "using namespace std;",
                "cout << ::count << '\\n';",
                "}",
                "std::cout << count << '\\n';",
                "using namespace std;",
                "cout << ::count << '\\n';",
                "cout << ::count << '\\n';",
            ]
        ),
        "{main}"
    );
    assert!(!main.contains("<cstddef>"), "{main}");
    runs(&generated, &["-std=c++17", "-std=c++20"], "4\n4\n4\n4\n4\n");
}

/// A sub-namespace in a function: `<chrono>` or `<thread>` is included,
/// the directive names it in full, and the names it declares are written
/// without it (`duration<double>`, `sleep_for`); with `std` nominated too,
/// the rest are written short from `std` (`this_thread::sleep_for`).
#[test]
fn a_sub_namespace_region_adds_its_header_and_shortens_its_names() {
    let blocks = json!([main_block(vec![
        wait("w_before"),
        here("b_chrono", "::std::chrono"),
        wait("w_chrono"),
        if_true("b_if", vec![here("b_std", "::std"), wait("w_both")]),
        if_true(
            "b_if2",
            vec![here("b_thread", "::std::this_thread"), wait("w_thread")]
        ),
        print("p_done", vec![tokens(json!([{"num": "1"}]))]),
    ])]);
    let generated = generate(&analyse(&project(blocks, "c++17", false), &[]));
    insta::assert_snapshot!("r9a_sub_namespaces", render(&generated));
    let main = main_cpp(&generated);
    for header in ["#include <chrono>", "#include <thread>"] {
        assert!(main.contains(header), "{main}");
    }
    assert!(
        in_order(
            main,
            &[
                "std::this_thread::sleep_for(std::chrono::duration<double>(0));",
                "using namespace std::chrono;",
                "std::this_thread::sleep_for(duration<double>(0));",
                "using namespace std;",
                "this_thread::sleep_for(duration<double>(0));",
                "using namespace std::this_thread;",
                "sleep_for(duration<double>(0));",
            ]
        ),
        "{main}"
    );
    runs(&generated, &["-std=c++17", "-std=c++20"], "1\n");
}

/// A block another source covers writes nothing, its comment kept: a
/// second block in a region of the same namespace, and one under a file
/// block (`B2C-I0523`, 06 §6.14.3 rule 5).
#[test]
fn a_covered_block_writes_nothing() {
    let mut covered = here("b_again", "::std");
    covered["comment"] = json!({"text": "already in use"});
    let blocks = json!([
        main_block(vec![
            here("b_here", "::std::chrono"),
            covered,
            here("b_again2", "::std::chrono"),
            print("p", vec![tokens(json!([{"num": "1"}]))]),
        ]),
        uses("b_file", "::std"),
    ]);
    let generated = generate(&analyse(
        &project(blocks, "c++17", false),
        &["B2C-I0523", "B2C-I0523"],
    ));
    let main = main_cpp(&generated);
    assert_eq!(main.matches("using namespace std;").count(), 1, "{main}");
    assert_eq!(main.matches("using namespace std::chrono;").count(), 1, "{main}");
    assert!(
        in_order(
            main,
            &[
                "using namespace std;",
                "int main() {",
                "using namespace std::chrono;",
                "// already in use",
                "cout << 1"
            ]
        ),
        "{main}"
    );
    assert!(!main.contains("\n\n    cout"), "{main}");
    runs(&generated, &["-std=c++17"], "1\n");
}

/// A file block naming a sub-namespace: its header, its directive after
/// `std`'s, and its names short in the whole file.
#[test]
fn a_file_block_names_a_sub_namespace() {
    let blocks = json!([
        main_block(vec![wait("w"), print("p", vec![tokens(json!([{"num": "2"}]))])]),
        uses("b_chrono", "::std::chrono"),
        uses("b_std", "::std"),
    ]);
    let generated = generate(&analyse(&project(blocks, "c++17", false), &[]));
    insta::assert_snapshot!("r9a_file_sub_namespace", render(&generated));
    let main = main_cpp(&generated);
    assert!(main.contains("#include <chrono>"), "{main}");
    assert!(
        in_order(
            main,
            &[
                "using namespace std;",
                "using namespace std::chrono;",
                "this_thread::sleep_for(duration<double>(0));",
                "cout << 2"
            ]
        ),
        "{main}"
    );
    runs(&generated, &["-std=c++17", "-std=c++20"], "2\n");
}

/// The C++20 namespaces: `sort` and `find` of `std::ranges` short in a
/// region of it.
#[test]
fn a_ranges_region_in_cpp20() {
    let list = json!({"id": "b_list", "type": "var.declare", "v": 1,
        "fields": {"CONST": false, "TYPE": {"std::vector": "int"}, "NAME": {"sym": "s_xs", "name": "xs"}}});
    let add = |id: &str, n: &str| {
        json!({"id": id, "type": "coll.add", "v": 1, "fields": {"LIST": {"ref": "s_xs"}},
               "inputs": {"VALUE": tokens(json!([{"num": n}]))}})
    };
    let item = |id: &str, n: &str| {
        json!({"block": {"id": id, "type": "coll.item", "v": 1, "fields": {"LIST": {"ref": "s_xs"}},
                         "inputs": {"INDEX": tokens(json!([{"num": n}]))}}})
    };
    let blocks = json!([main_block(vec![
        list,
        add("a1", "3"),
        add("a2", "1"),
        here("b_ranges", "::std::ranges"),
        json!({"id": "b_sort", "type": "coll.sort", "v": 1,
               "fields": {"LIST": {"ref": "s_xs"}, "ORDER": "ascending"}}),
        print("p", vec![item("i0", "0"), item("i1", "1")]),
    ])]);
    let generated = generate(&analyse(&project(blocks, "c++20", false), &[]));
    let main = main_cpp(&generated);
    assert!(main.contains("#include <ranges>"), "{main}");
    assert!(
        in_order(main, &["using namespace std::ranges;", "sort(xs);"]),
        "{main}"
    );
    assert!(!main.contains("ranges::sort"), "{main}");
    runs(&generated, &["-std=c++20"], "1 3\n");
}

/// A user namespace: declared empty first, `area()` plain after the block
/// and `geo::area()` before it; in a function of `outer`, which has a
/// namespace `geo` of its own, the directive is `using namespace ::geo;`.
#[test]
fn a_user_namespace_region() {
    let define = |sym: &str, name: &str, body: Vec<Value>, value: &str| {
        let mut body = body;
        body.push(json!({"id": format!("ret_{sym}"), "type": "func.return", "v": 1,
                         "inputs": {"VALUE": tokens(json!([{"num": value}]))}}));
        json!({"id": format!("fn_{sym}"), "type": "func.define", "v": 1,
               "fields": {"NAME": {"sym": sym, "name": name}, "RETURNS": "int"},
               "extra": {"params": []}, "statements": {"BODY": body}})
    };
    let call = |sym: &str| tokens(json!([{"ref": sym}, {"op": "("}, {"op": ")"}]));
    let namespace = |id: &str, sym: &str, name: &str, definitions: Vec<Value>| {
        json!({"id": id, "type": "program.namespace", "v": 1,
               "fields": {"NAME": {"sym": sym, "name": name}},
               "statements": {"DEFINITIONS": definitions}})
    };
    let blocks = json!([
        main_block(vec![
            print("p_before", vec![call("f_area")]),
            here("b_geo", "ns_geo"),
            print("p_after", vec![call("f_area"), call("f_twice")]),
        ]),
        namespace(
            "b_geo_ns",
            "ns_geo",
            "geo",
            vec![define("f_area", "area", vec![], "6")]
        ),
        namespace(
            "b_outer",
            "ns_outer",
            "outer",
            vec![
                namespace(
                    "b_inner_geo",
                    "ns_outer_geo",
                    "geo",
                    vec![define("f_side", "side", vec![], "1")]
                ),
                define(
                    "f_twice",
                    "twice",
                    vec![
                        here("b_geo_in_outer", "ns_geo"),
                        print("p_in_outer", vec![call("f_area")]),
                    ],
                    "12",
                ),
            ],
        ),
    ]);
    let generated = generate(&analyse(&project(blocks, "c++17", false), &[]));
    insta::assert_snapshot!("r9a_user_namespace", render(&generated));
    let main = main_cpp(&generated);
    assert!(
        in_order(
            main,
            &[
                "namespace geo {}",
                "using namespace ::geo;",
                "int main() {",
                "geo::area()",
                "using namespace geo;",
                "area()",
            ]
        ),
        "{main}"
    );
    runs(&generated, &["-std=c++17", "-std=c++20"], "6\n6 6\n12\n");
}

/// Textbook style and a region: with Textbook style on, a `std` region in
/// a file that includes a standard header writes nothing, and a
/// `std::chrono` one writes its directive; the code is the same with
/// Textbook style off but for the directives, and runs the same.
#[test]
fn a_region_under_textbook_style() {
    let blocks = || {
        json!([main_block(vec![
            here("b_std", "::std"),
            here("b_chrono", "::std::chrono"),
            wait("w"),
            print("p", vec![tokens(json!([{"num": "3"}]))]),
        ])])
    };
    let on = generate(&analyse(&project(blocks(), "c++17", true), &["B2C-I0523"]));
    let off = generate(&analyse(&project(blocks(), "c++17", false), &[]));
    let on_main = main_cpp(&on);
    let off_main = main_cpp(&off);
    assert_eq!(on_main.matches("using namespace std;").count(), 1, "{on_main}");
    assert!(in_order(
        on_main,
        &[
            "using namespace std;",
            "int main() {",
            "using namespace std::chrono;"
        ]
    ));
    assert!(in_order(
        off_main,
        &[
            "int main() {",
            "using namespace std;",
            "using namespace std::chrono;"
        ]
    ));
    for main in [on_main, off_main] {
        assert!(
            main.contains("this_thread::sleep_for(duration<double>(0));"),
            "{main}"
        );
        assert!(main.contains("cout << 3"), "{main}");
    }
    runs(&on, &["-std=c++17"], "3\n");
    runs(&off, &["-std=c++17"], "3\n");
}

/// A program of two modules: a sub-namespace file block's directive opens
/// the anonymous namespace with `std`'s, and a statement block in a shared
/// function of the other module writes its own.
#[test]
fn regions_in_a_program_of_two_modules() {
    let shared = json!({"id": "fn_pause", "type": "func.define", "v": 1,
        "fields": {"NAME": {"sym": "f_pause", "name": "nap"}, "RETURNS": "void", "SHARED": true},
        "extra": {"params": []},
        "statements": {"BODY": [here("b_thread", "::std::this_thread"), wait("w_pause")]}});
    let value = json!({
        "format": "blocks2cpp/project",
        "formatVersion": 2,
        "generator": {"app": "0.1.0", "catalog": "1.3.0"},
        "project": {"id": "prj_regions", "name": "Regions", "language": {"standard": "c++17"}},
        "modules": [
            {"id": "mod_main", "name": "main", "workspace": {"blocks": [
                main_block(vec![
                    json!({"id": "b_call", "type": "func.call_stmt", "v": 1, "fields": {"FUNC": {"ref": "f_pause"}},
                           "extra": {"argCount": 0}}),
                    wait("w_main"),
                    print("p", vec![tokens(json!([{"num": "5"}]))]),
                ]),
                uses("b_chrono", "::std::chrono"),
            ]}},
            {"id": "mod_pause", "name": "pause", "workspace": {"blocks": [shared]}},
        ]
    });
    let generated = generate(&analyse(&value, &[]));
    insta::assert_snapshot!("r9a_two_modules", render(&generated));
    let main = main_cpp(&generated);
    assert!(
        in_order(
            main,
            &[
                "namespace {",
                "using namespace std::chrono;",
                "std::this_thread::sleep_for(duration<double>(0));"
            ]
        ),
        "{main}"
    );
    let pause = &generated
        .files
        .iter()
        .find(|file| file.path == "pause.cpp")
        .unwrap()
        .contents;
    assert!(
        in_order(
            pause,
            &[
                "#include <thread>",
                "using namespace std::this_thread;",
                "sleep_for(std::chrono::duration<double>(0));"
            ]
        ),
        "{pause}"
    );
    runs(&generated, &["-std=c++17", "-std=c++20"], "5\n");
}
