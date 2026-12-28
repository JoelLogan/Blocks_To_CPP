//! Names hidden by block and function scopes, in the M3 lookup model
//! (06 §6.14.2, w3-modules.md §2.12): a local, parameter, loop variable,
//! caught error or opened file named like a global or function of the
//! program hides it for C++'s plain lookup, so a reference to that
//! definition there is written `::name` (or `geo::name` for a member of a
//! user namespace) and the analyser only warns where the hiding name is
//! declared (`B2C-W0501`). `B2C-E0205` stays for a hidden local or
//! parameter, which C++ cannot qualify, and for a struct field's default
//! value naming a global called like a field (class scopes wait for M4).
//! The scope query still leaves the hidden definition out of its menus
//! (06 §6.5: a local name hides a global).
//!
//! The C++ generated for each accepted case is checked with the g++ on
//! `PATH` (without g++ these checks do nothing, unless `B2C_REQUIRE_GXX` is
//! set); `crates/b2c-build/tests/textbook_style.rs` builds and runs such a
//! program.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::needless_pass_by_value,
    clippy::print_stderr
)]

mod common;

use b2c_codegen::{CodegenOptions, generate};
use b2c_ir::Severity;
use b2c_ir::ids::{BlockId, SymbolId};
use b2c_ir::source_map::FileKind;
use b2c_ir::spelling::Spelling;
use b2c_lang::Analysis;
use common::{analyze, assert_codes, doc, doc_modules, gxx, render_all};
use serde_json::{Value, json};

// --- Blocks, with the IDs the checks name ----------------------------------------

/// A value input of expression tokens.
fn tokens(tokens: Value) -> Value {
    json!({"expr": tokens})
}

/// A reference to `sym` as a value input of one token.
fn reads(sym: &str) -> Value {
    tokens(json!([{"ref": sym}]))
}

/// A number as a value input.
fn number(n: i64) -> Value {
    tokens(json!([{"num": n.to_string()}]))
}

/// `sym + n` as a value input.
fn plus(sym: &str, n: i64) -> Value {
    tokens(json!([{"ref": sym}, {"op": "+"}, {"num": n.to_string()}]))
}

/// A global `int` variable (block `gl_<sym>`).
fn global(sym: &str, name: &str, value: i64) -> Value {
    json!({"id": format!("gl_{sym}"), "type": "var.global", "v": 1,
           "fields": {"KIND": "variable", "TYPE": "int", "NAME": {"sym": sym, "name": name}},
           "inputs": {"VALUE": number(value)}})
}

/// `block` with *share with other modules* ticked.
fn shared(mut block: Value) -> Value {
    block["fields"]["SHARED"] = json!(true);
    block
}

/// `define name(int params…) -> int` (block `fn_<sym>`) with `body`; each
/// parameter `(sym, name)` is a copy, and `defaults` gives the value of
/// `DEFAULT<i>` for the rows that have one.
fn define(
    sym: &str,
    name: &str,
    params: &[(&str, &str)],
    defaults: Vec<(usize, Value)>,
    body: Vec<Value>,
) -> Value {
    let params: Vec<Value> = params
        .iter()
        .map(|(sym, name)| json!({"sym": sym, "name": name, "type": "int", "mode": "copy"}))
        .collect();
    let mut block = json!({"id": format!("fn_{sym}"), "type": "func.define", "v": 1,
                           "fields": {"NAME": {"sym": sym, "name": name}, "RETURNS": "int"},
                           "extra": {"params": params}, "statements": {"BODY": body}});
    if !defaults.is_empty() {
        let inputs: serde_json::Map<String, Value> = defaults
            .into_iter()
            .map(|(row, value)| (format!("DEFAULT{row}"), value))
            .collect();
        block["inputs"] = Value::Object(inputs);
    }
    block
}

/// `return value` (block `id`).
fn ret(id: &str, value: Value) -> Value {
    json!({"id": id, "type": "func.return", "v": 1, "inputs": {"VALUE": value}})
}

/// `create int name = value` (block `id`).
fn create(id: &str, sym: &str, name: &str, value: Value) -> Value {
    json!({"id": id, "type": "var.declare", "v": 1,
           "fields": {"TYPE": "int", "NAME": {"sym": sym, "name": name}},
           "inputs": {"VALUE": value}})
}

/// `set sym to value` (block `id`).
fn set(id: &str, sym: &str, value: Value) -> Value {
    json!({"id": id, "type": "var.set", "v": 1, "fields": {"VAR": {"ref": sym}}, "inputs": {"VALUE": value}})
}

/// `print` (block `id`) of `items`.
fn print(id: &str, items: Vec<Value>) -> Value {
    let count = items.len();
    let inputs: serde_json::Map<String, Value> = items
        .into_iter()
        .enumerate()
        .map(|(index, item)| (format!("ITEM{index}"), item))
        .collect();
    json!({"id": id, "type": "io.print", "v": 1, "extra": {"itemCount": count}, "inputs": inputs})
}

/// A `var.get` block (`id`) reading `sym`, as a value input.
fn get(id: &str, sym: &str) -> Value {
    json!({"block": {"id": id, "type": "var.get", "v": 1, "fields": {"VAR": {"ref": sym}}}})
}

/// A call block (`id`) of `sym` with no arguments, as a value input.
fn call(id: &str, sym: &str) -> Value {
    json!({"block": {"id": id, "type": "func.call", "v": 1, "fields": {"FUNC": {"ref": sym}},
                     "extra": {"argCount": 0}}})
}

/// `if true then body`.
fn if_true(id: &str, body: Vec<Value>) -> Value {
    json!({"id": id, "type": "control.if", "v": 1, "extra": {"elseIfCount": 0, "hasElse": false},
           "inputs": {"COND0": tokens(json!([{"kw": "true"}]))}, "statements": {"DO0": body}})
}

fn main_block(body: Vec<Value>) -> Value {
    json!({"id": "main", "type": "program.main", "v": 1, "statements": {"BODY": body}})
}

/// A *namespace* block (`b_<sym>`).
fn namespace(sym: &str, name: &str, definitions: Vec<Value>) -> Value {
    json!({"id": format!("b_{sym}"), "type": "program.namespace", "v": 1,
           "fields": {"NAME": {"sym": sym, "name": name}},
           "statements": {"DEFINITIONS": definitions}})
}

// --- Checks ------------------------------------------------------------------------

fn spelled(a: &Analysis, block: &str, sym: &str) -> Spelling {
    a.program
        .spellings
        .reference(&BlockId::new(block).unwrap(), &SymbolId::new(sym).unwrap())
}

/// The analysis has no error, and g++ accepts every generated `.cpp`; the
/// generated files, by path.
#[track_caller]
fn compiles(a: &Analysis) -> Vec<(String, String)> {
    assert!(
        !a.diagnostics.iter().any(|d| d.severity == Severity::Error),
        "unexpected errors:\n{}",
        render_all(a)
    );
    let project = generate(&a.program, &CodegenOptions::default());
    let files: Vec<(String, String)> = project
        .files
        .iter()
        .map(|file| (file.path.clone(), file.contents.clone()))
        .collect();
    if !gxx::available() {
        return files;
    }
    // The generated files side by side, where a `.cpp` finds the headers
    // it includes; one folder per test thread.
    let thread = format!("{:?}", std::thread::current().id());
    let thread: String = thread.chars().filter(char::is_ascii_digit).collect();
    let folder = std::env::temp_dir().join(format!("b2c-lang-hidden-{}-{thread}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for file in &project.files {
        std::fs::write(folder.join(&file.path), &file.contents).unwrap();
    }
    for file in project.files.iter().filter(|file| file.kind == FileKind::Source) {
        assert!(!file.contents.contains("/* error */"), "{}", file.contents);
        if let Err(messages) = gxx::syntax_check_in(&file.contents, true, &folder) {
            panic!(
                "g++ rejected {}:\n{messages}\n--- source ---\n{}",
                file.path, file.contents
            );
        }
    }
    std::fs::remove_dir_all(&folder).unwrap();
    files
}

/// The generated file `path` holds `text`.
#[track_caller]
fn holds(files: &[(String, String)], path: &str, text: &str) {
    let (_, contents) = files
        .iter()
        .find(|(file, _)| file == path)
        .unwrap_or_else(|| panic!("no {path}"));
    assert!(contents.contains(text), "{path} lacks `{text}`:\n{contents}");
}

/// The IDs the scope query lists at `block`.
fn listed(a: &Analysis, block: &str) -> Vec<String> {
    a.symbols_in_scope(&BlockId::new(block).unwrap(), None)
        .into_iter()
        .map(|info| info.id.as_str().to_owned())
        .collect()
}

// --- Block scopes ------------------------------------------------------------------

/// A local hiding a global: its own starting value, a read and a *set* of
/// the global in its scope are `::count`; before the local, plain.
#[test]
fn a_local_hiding_a_global_writes_the_global_from_the_global_namespace() {
    let a = analyze(&doc(vec![
        global("s_gcount", "count", 5),
        main_block(vec![
            print("p_before", vec![get("r_before", "s_gcount")]),
            create("c_local", "s_count", "count", plus("s_gcount", 1)),
            set("s_global", "s_gcount", plus("s_count", 1)),
            print(
                "p_both",
                vec![get("r_local", "s_count"), get("r_global", "s_gcount")],
            ),
        ]),
    ]));
    assert_codes(&a, &["B2C-W0501"]);
    assert_eq!(spelled(&a, "r_before", "s_gcount"), Spelling::Plain);
    assert_eq!(spelled(&a, "c_local", "s_gcount"), Spelling::Global);
    assert_eq!(spelled(&a, "s_global", "s_gcount"), Spelling::Global);
    assert_eq!(spelled(&a, "r_global", "s_gcount"), Spelling::Global);
    let files = compiles(&a);
    holds(&files, "main.cpp", "int count = ::count + 1;");
    holds(&files, "main.cpp", "::count = count + 1;");
    // The menus still list only the local there (06 §6.5).
    let seen = listed(&a, "r_global");
    assert!(seen.contains(&String::from("s_count")), "{seen:?}");
    assert!(!seen.contains(&String::from("s_gcount")), "{seen:?}");
}

/// A local hiding a global in a nested block: only the inner block writes
/// `::count`; after it, the global is plain again.
#[test]
fn a_local_in_a_nested_block_hides_a_global_only_there() {
    let a = analyze(&doc(vec![
        global("s_gcount", "count", 5),
        main_block(vec![
            if_true(
                "b_if",
                vec![
                    create("c_local", "s_count", "count", number(1)),
                    print("p_inner", vec![get("r_inner", "s_gcount"), reads("s_count")]),
                ],
            ),
            print("p_after", vec![get("r_after", "s_gcount")]),
        ]),
    ]));
    assert_codes(&a, &["B2C-W0501"]);
    assert_eq!(spelled(&a, "r_inner", "s_gcount"), Spelling::Global);
    assert_eq!(spelled(&a, "r_after", "s_gcount"), Spelling::Plain);
    compiles(&a);
}

/// An outer local hidden by an inner one is still `B2C-E0205`: C++ has no
/// way to name it.
#[test]
fn a_hidden_local_is_still_e0205() {
    let a = analyze(&doc(vec![main_block(vec![
        create("c_outer", "s_outer", "x", number(1)),
        if_true(
            "b_if",
            vec![
                create("c_inner", "s_inner", "x", number(2)),
                print("p_outer", vec![get("r_outer", "s_outer")]),
            ],
        ),
    ])]));
    assert_codes(&a, &["B2C-W0501", "B2C-E0205"]);
}

// --- Function scopes ---------------------------------------------------------------

/// A parameter hiding a global: the body reads the global as `::total`.
#[test]
fn a_parameter_hiding_a_global_writes_the_global_from_the_global_namespace() {
    let a = analyze(&doc(vec![
        global("s_gtotal", "total", 10),
        define(
            "s_add",
            "add",
            &[("s_total", "total")],
            vec![],
            vec![ret(
                "r_add",
                tokens(json!([{"ref": "s_total"}, {"op": "+"}, {"ref": "s_gtotal"}])),
            )],
        ),
        main_block(vec![print(
            "p_add",
            vec![tokens(
                json!([{"ref": "s_add"}, {"op": "("}, {"num": "1"}, {"op": ")"}]),
            )],
        )]),
    ]));
    assert_codes(&a, &["B2C-W0501"]);
    assert_eq!(spelled(&a, "r_add", "s_gtotal"), Spelling::Global);
    let files = compiles(&a);
    holds(&files, "main.cpp", "return total + ::total;");
}

/// A parameter hidden by a local of a nested block is still `B2C-E0205`.
#[test]
fn a_parameter_hidden_in_a_nested_block_is_still_e0205() {
    let a = analyze(&doc(vec![
        define(
            "s_f",
            "f",
            &[("s_x", "x")],
            vec![],
            vec![
                if_true(
                    "b_if",
                    vec![
                        create("c_inner", "s_inner", "x", number(2)),
                        print("p_param", vec![get("r_param", "s_x")]),
                    ],
                ),
                ret("r_f", number(0)),
            ],
        ),
        main_block(vec![]),
    ]));
    assert_codes(&a, &["B2C-W0501", "B2C-E0205"]);
}

/// A default value naming a global, or calling a function, called like an
/// input up to its own: C++ finds the input there, so the default writes
/// `::count` and `::next_id()`.
#[test]
fn a_default_value_names_a_hidden_global_from_the_global_namespace() {
    let a = analyze(&doc(vec![
        global("s_gcount", "count", 2),
        define("s_next", "next_id", &[], vec![], vec![ret("r_next", number(7))]),
        define(
            "s_f",
            "f",
            &[("s_count", "count"), ("s_n", "n"), ("s_next_id", "next_id")],
            vec![
                (1, reads("s_gcount")),
                (2, tokens(json!([{"ref": "s_next"}, {"op": "("}, {"op": ")"}]))),
            ],
            vec![ret(
                "r_f",
                tokens(
                    json!([{"ref": "s_count"}, {"op": "+"}, {"ref": "s_n"}, {"op": "+"}, {"ref": "s_next_id"}]),
                ),
            )],
        ),
        main_block(vec![print(
            "p_f",
            vec![tokens(
                json!([{"ref": "s_f"}, {"op": "("}, {"num": "1"}, {"op": ")"}]),
            )],
        )]),
    ]));
    assert_codes(&a, &["B2C-W0501", "B2C-W0501"]);
    assert_eq!(spelled(&a, "fn_s_f", "s_gcount"), Spelling::Global);
    assert_eq!(spelled(&a, "fn_s_f", "s_next"), Spelling::Global);
    let files = compiles(&a);
    holds(&files, "main.cpp", "int n = ::count");
    holds(&files, "main.cpp", "int next_id = ::next_id()");
}

/// The statements that change a hidden global: *change* and a collection
/// block write `::count += 2;` and `::scores.push_back(…)`, and an item
/// read `::scores.at(0)`.
#[test]
fn statements_changing_a_hidden_global_write_it_from_the_global_namespace() {
    let a = analyze(&doc(vec![
        global("s_gcount", "count", 1),
        json!({"id": "gl_scores", "type": "var.global", "v": 1,
               "fields": {"KIND": "variable", "TYPE": {"std::vector": "int"},
                          "NAME": {"sym": "s_gscores", "name": "scores"}}}),
        main_block(vec![
            create("c_count", "s_count", "count", number(0)),
            create("c_scores", "s_scores", "scores", number(0)),
            json!({"id": "k_change", "type": "var.change", "v": 1,
                   "fields": {"VAR": {"ref": "s_gcount"}, "OP": "add"}, "inputs": {"BY": number(2)}}),
            json!({"id": "k_add", "type": "coll.add", "v": 1, "fields": {"LIST": {"ref": "s_gscores"}},
                   "inputs": {"VALUE": plus("s_count", 1)}}),
            print(
                "p_all",
                vec![
                    reads("s_scores"),
                    json!({"block": {"id": "k_item", "type": "coll.item", "v": 1,
                                     "fields": {"LIST": {"ref": "s_gscores"}}, "inputs": {"INDEX": number(0)}}}),
                ],
            ),
        ]),
    ]));
    assert_codes(&a, &["B2C-W0501", "B2C-W0501"]);
    assert_eq!(spelled(&a, "k_change", "s_gcount"), Spelling::Global);
    assert_eq!(spelled(&a, "k_add", "s_gscores"), Spelling::Global);
    assert_eq!(spelled(&a, "k_item", "s_gscores"), Spelling::Global);
    let files = compiles(&a);
    holds(&files, "main.cpp", "::count += 2;");
    holds(&files, "main.cpp", "::scores.push_back(count + 1);");
    holds(&files, "main.cpp", "::scores.at(0)");
}

// --- Loop variables, caught errors, opened files -----------------------------------

/// A `for` counter, a *for each* item and a caught error named like globals
/// hide them in their loop or part: the loop's end and the bodies write
/// `::i`, `::item` and `::e`.
#[test]
fn loop_variables_and_caught_errors_hide_globals() {
    let a = analyze(&doc(vec![
        global("s_gi", "i", 3),
        global("s_gitem", "item", 4),
        global("s_ge", "e", 5),
        main_block(vec![
            json!({"id": "b_for", "type": "control.for_range", "v": 1,
                   "fields": {"VAR": {"sym": "s_i", "name": "i"}, "DIRECTION": "to"},
                   "inputs": {"FROM": number(0), "TO": reads("s_gi")},
                   "statements": {"BODY": [print("p_for", vec![get("r_for", "s_gi"), reads("s_i")])]}}),
            json!({"id": "b_each", "type": "coll.for_each", "v": 1,
                   "fields": {"ITEM": {"sym": "s_item", "name": "item"}, "MODE": "read_only"},
                   "inputs": {"LIST": tokens(json!([{"str": "ab"}]))},
                   "statements": {"BODY": [print("p_each", vec![get("r_each", "s_gitem"), reads("s_item")])]}}),
            json!({"id": "b_try", "type": "error.try", "v": 1, "extra": {"catchCount": 1},
            "fields": {"ERROR0": "std::exception", "NAME0": {"sym": "s_e", "name": "e"}},
            "statements": {
                "TRY": [print("p_try", vec![get("r_try", "s_ge")])],
                "CATCH0": [print("p_catch", vec![get("r_catch", "s_ge")])]
            }}),
        ]),
    ]));
    assert_codes(&a, &["B2C-W0501", "B2C-W0501", "B2C-W0501"]);
    assert_eq!(spelled(&a, "b_for", "s_gi"), Spelling::Global);
    assert_eq!(spelled(&a, "r_for", "s_gi"), Spelling::Global);
    assert_eq!(spelled(&a, "r_each", "s_gitem"), Spelling::Global);
    assert_eq!(spelled(&a, "r_try", "s_ge"), Spelling::Plain);
    assert_eq!(spelled(&a, "r_catch", "s_ge"), Spelling::Global);
    let files = compiles(&a);
    holds(&files, "main.cpp", "::i");
    holds(&files, "main.cpp", "::item");
    holds(&files, "main.cpp", "::e");
}

/// The path of *open file* naming a global called like the file it opens:
/// C++ declares the stream from its name on, so the path is `::data`.
#[test]
fn an_opened_file_hides_a_global_in_its_own_path() {
    let a = analyze(&doc(vec![
        json!({"id": "gl_data", "type": "var.global", "v": 1,
               "fields": {"KIND": "variable", "TYPE": "std::string",
                          "NAME": {"sym": "s_gdata", "name": "data"}},
               "inputs": {"VALUE": tokens(json!([{"str": "in.txt"}]))}}),
        main_block(vec![json!({"id": "b_open", "type": "file.open", "v": 1,
                               "extra": {"hasFailed": false},
                               "fields": {"FILE": {"sym": "s_data", "name": "data"}, "MODE": "read"},
                               "inputs": {"PATH": get("r_path", "s_gdata")}})]),
    ]));
    assert_codes(&a, &["B2C-W0501"]);
    assert_eq!(spelled(&a, "r_path", "s_gdata"), Spelling::Global);
    let files = compiles(&a);
    holds(&files, "main.cpp", "::data");
}

// --- Functions ---------------------------------------------------------------------

/// A call of a function that a local hides is `::f()`.
#[test]
fn a_function_hidden_by_a_local_is_called_from_the_global_namespace() {
    let a = analyze(&doc(vec![
        define("s_f", "f", &[], vec![], vec![ret("r_f", number(1))]),
        main_block(vec![
            create("c_f", "s_local_f", "f", number(3)),
            print("p_f", vec![call("k_f", "s_f"), reads("s_local_f")]),
        ]),
    ]));
    assert_codes(&a, &["B2C-W0501"]);
    assert_eq!(spelled(&a, "k_f", "s_f"), Spelling::Global);
    let files = compiles(&a);
    holds(&files, "main.cpp", "::f()");
}

/// Inside a function of `geo`, a parameter `area` hides `geo::area` and a
/// local `count` hides `geo::count`: both are written with `geo::`.
#[test]
fn members_of_a_namespace_hidden_by_locals_are_qualified() {
    let a = analyze(&doc(vec![
        namespace(
            "s_geo",
            "geo",
            vec![
                global("s_gcount", "count", 2),
                define("s_area", "area", &[], vec![], vec![ret("r_area", number(10))]),
                define(
                    "s_size",
                    "size",
                    &[("s_parea", "area")],
                    vec![],
                    vec![
                        create("c_count", "s_count", "count", number(1)),
                        ret(
                            "r_size",
                            tokens(json!([
                                {"ref": "s_parea"}, {"op": "+"}, {"ref": "s_count"}, {"op": "+"},
                                {"ref": "s_gcount"}, {"op": "+"}, {"ref": "s_area"}, {"op": "("}, {"op": ")"}
                            ])),
                        ),
                    ],
                ),
            ],
        ),
        main_block(vec![print(
            "p_size",
            vec![tokens(
                json!([{"ref": "s_size"}, {"op": "("}, {"num": "3"}, {"op": ")"}]),
            )],
        )]),
    ]));
    assert!(
        !a.diagnostics.iter().any(|d| d.severity == Severity::Error),
        "{}",
        render_all(&a)
    );
    assert_eq!(spelled(&a, "r_size", "s_gcount"), Spelling::Qualified);
    assert_eq!(spelled(&a, "r_size", "s_area"), Spelling::Qualified);
    let files = compiles(&a);
    holds(
        &files,
        "main.cpp",
        "return area + count + geo::count + geo::area();",
    );
}

// --- Across modules ----------------------------------------------------------------

/// Another module's shared global and function, hidden by locals of
/// `main`: `::limit` and `::twice(…)`, declared by the header `main.cpp`
/// includes.
#[test]
fn another_modules_shared_definitions_hidden_by_locals() {
    let a = analyze(&doc_modules(vec![
        (
            "main",
            vec![main_block(vec![
                create("c_limit", "s_limit", "limit", number(1)),
                create("c_twice", "s_twice", "twice", number(2)),
                print(
                    "p_all",
                    vec![
                        reads("s_limit"),
                        get("r_glimit", "s_glimit"),
                        tokens(json!([{"ref": "s_gtwice"}, {"op": "("}, {"ref": "s_twice"}, {"op": ")"}])),
                    ],
                ),
            ])],
        ),
        (
            "utils",
            vec![
                shared(global("s_glimit", "limit", 9)),
                shared(define(
                    "s_gtwice",
                    "twice",
                    &[("s_n", "n")],
                    vec![],
                    vec![ret(
                        "r_twice",
                        tokens(json!([{"ref": "s_n"}, {"op": "*"}, {"num": "2"}])),
                    )],
                )),
            ],
        ),
    ]));
    assert!(
        !a.diagnostics.iter().any(|d| d.severity == Severity::Error),
        "{}",
        render_all(&a)
    );
    assert_eq!(spelled(&a, "r_glimit", "s_glimit"), Spelling::Global);
    assert_eq!(spelled(&a, "p_all", "s_gtwice"), Spelling::Global);
    let files = compiles(&a);
    holds(&files, "main.cpp", "::limit");
    holds(&files, "main.cpp", "::twice(twice)");
}

/// In a project of several modules, a global that the module does not
/// share is in its `.cpp`'s anonymous namespace: hidden by a local, it is
/// `::count` too, which finds it there.
#[test]
fn a_global_of_the_anonymous_namespace_hidden_by_a_local() {
    let a = analyze(&doc_modules(vec![
        (
            "main",
            vec![
                global("s_gcount", "count", 4),
                main_block(vec![
                    create("c_count", "s_count", "count", plus("s_gcount", 1)),
                    print("p_count", vec![reads("s_count"), get("r_gcount", "s_gcount")]),
                ]),
            ],
        ),
        (
            "utils",
            vec![define(
                "s_unused",
                "unused",
                &[],
                vec![],
                vec![ret("r_unused", number(0))],
            )],
        ),
    ]));
    assert_codes(&a, &["B2C-W0501"]);
    assert_eq!(spelled(&a, "c_count", "s_gcount"), Spelling::Global);
    assert_eq!(spelled(&a, "r_gcount", "s_gcount"), Spelling::Global);
    let files = compiles(&a);
    holds(&files, "main.cpp", "int count = ::count + 1;");
}

/// A shared function whose default value names a shared global called like
/// an input before it: its header and its `.cpp` both write `::limit`, which
/// the header declares before the function.
#[test]
fn a_shared_functions_default_names_a_hidden_global_in_its_header() {
    let a = analyze(&doc_modules(vec![
        (
            "main",
            vec![main_block(vec![print(
                "p_clamp",
                vec![tokens(
                    json!([{"ref": "s_clamp"}, {"op": "("}, {"num": "12"}, {"op": ")"}]),
                )],
            )])],
        ),
        (
            "utils",
            vec![
                shared(global("s_glimit", "limit", 10)),
                shared(define(
                    "s_clamp",
                    "clamp_to",
                    &[("s_value", "value"), ("s_limit", "limit"), ("s_floor", "floor")],
                    vec![(1, reads("s_glimit")), (2, number(0))],
                    vec![ret(
                        "r_clamp",
                        tokens(
                            json!([{"ref": "s_value"}, {"op": "+"}, {"ref": "s_limit"}, {"op": "+"}, {"ref": "s_floor"}]),
                        ),
                    )],
                )),
            ],
        ),
    ]));
    assert_codes(&a, &["B2C-W0501"]);
    assert_eq!(spelled(&a, "fn_s_clamp", "s_glimit"), Spelling::Global);
    let files = compiles(&a);
    holds(&files, "utils.hpp", "int limit = ::limit");
}

// --- What stays an error -----------------------------------------------------------

/// A struct field's default value naming a global called like a field:
/// class scopes are not in the M3 model, so it stays `B2C-E0205`.
#[test]
fn a_field_default_naming_a_global_called_like_a_field_is_still_e0205() {
    let a = analyze(&doc(vec![
        global("s_glimit", "limit", 3),
        json!({"id": "st_Config", "type": "type.struct", "v": 1,
               "fields": {"NAME": {"sym": "s_Config", "name": "Config"}},
               "extra": {"fields": [{"sym": "s_limit", "name": "limit", "type": "int"}]},
               "inputs": {"DEFAULT0": reads("s_glimit")}}),
        main_block(vec![]),
    ]));
    assert_codes(&a, &["B2C-E0205"]);
}
