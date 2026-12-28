//! The grammar and number forms of expression slots (expr-slots.md §2.5,
//! package R13e), built and run as a golden example is: each case is a
//! project whose slots use the forms, built as a C++17 and as a C++20
//! project with the debug configuration at the *strict* warning level,
//! warnings as errors and the run-time checks (`address`, `undefined`), then
//! run, its output compared with what C++ gives. `b2c-lang`'s
//! `slot_forms.rs` checks each form's analysis and messages.
//!
//! Without g++ the cases are skipped, unless `B2C_REQUIRE_GXX` is set.

// Test helpers fail the test by panicking.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![allow(clippy::needless_pass_by_value, reason = "helpers take json! values")]

mod common;

use std::cell::Cell;

use b2c_build::{ProgramExit, ProgramInput, RunRequest, run_program_captured};
use common::run_data::{RUN_TIMEOUT, build_project, output_text};
use serde_json::{Value, json};

thread_local! {
    static NEXT_ID: Cell<usize> = const { Cell::new(0) };
}

/// A fresh block ID.
fn id() -> String {
    NEXT_ID.with(|n| {
        n.set(n.get() + 1);
        format!("b{:04}", n.get())
    })
}

/// The symbol of the name `name`.
fn sym(name: &str) -> String {
    format!("sym_{name}")
}

/// Slot tokens from C++ as the editor's lexer stores them: a name is a
/// `ref` to `sym_<name>` (a field after `.` too), `std::name`, the cast
/// keyword and the type names are `kw`, and a library member after `.` is
/// a `kw`.
fn lexed(src: &str) -> Vec<Value> {
    const KEYWORDS: &[&str] = &["true", "false", "static_cast", "int", "double", "char", "bool"];
    const MEMBERS: &[&str] = &[
        "size", "length", "empty", "at", "front", "top", "contains", "substr",
    ];
    let chars: Vec<char> = src.chars().collect();
    let mut out: Vec<Value> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let after_dot = out.last() == Some(&json!({"op": "."}));
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '\'')
            {
                i += 1;
            }
            out.push(json!({"num": chars[start..i].iter().collect::<String>()}));
        } else if c.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric()
                    || chars[i] == '_'
                    || (chars[i] == ':' && chars.get(i + 1) == Some(&':')))
            {
                i += if chars[i] == ':' { 2 } else { 1 };
            }
            let word: String = chars[start..i].iter().collect();
            out.push(
                if word.starts_with("std::")
                    || KEYWORDS.contains(&word.as_str())
                    || (after_dot && MEMBERS.contains(&word.as_str()))
                {
                    json!({"kw": word})
                } else {
                    json!({"ref": sym(&word)})
                },
            );
        } else if c == '"' || c == '\'' {
            let start = i + 1;
            i = start;
            while chars[i] != c {
                i += 1;
            }
            let value: String = chars[start..i].iter().collect();
            out.push(if c == '"' {
                json!({"str": value})
            } else {
                json!({"chr": value})
            });
            i += 1;
        } else {
            let op = ["<<", ">>", "==", "!=", "<=", ">=", "&&", "||"]
                .into_iter()
                .find(|op| chars[i..].starts_with(&op.chars().collect::<Vec<_>>()))
                .map_or_else(|| c.to_string(), str::to_owned);
            i += op.chars().count();
            out.push(json!({"op": op}));
        }
    }
    out
}

/// A slot holding `src`.
fn slot(src: &str) -> Value {
    json!({"expr": lexed(src)})
}

/// *create* `name` of the type term `ty` with a value.
fn create(ty: Value, name: &str, value: &str) -> Value {
    json!({"id": id(), "type": "var.declare", "v": 1,
           "fields": {"TYPE": ty, "NAME": {"sym": sym(name), "name": name}},
           "inputs": {"VALUE": slot(value)}})
}

/// *print* these slots, separated by spaces, with a new line.
fn print(items: &[&str]) -> Value {
    let inputs: serde_json::Map<String, Value> = items
        .iter()
        .enumerate()
        .map(|(index, item)| (format!("ITEM{index}"), slot(item)))
        .collect();
    json!({"id": id(), "type": "io.print", "v": 1, "fields": {"SEP": "space"},
           "extra": {"itemCount": items.len()}, "inputs": inputs})
}

/// A project of `standard` with these top-level blocks before `main`, and
/// `main` with this body, whose debug configuration has the strict warnings
/// as errors and the run-time checks.
fn project(standard: &str, definitions: &[Value], body: &[Value]) -> Value {
    let mut blocks = definitions.to_vec();
    blocks.push(json!({"id": "main", "type": "program.main", "v": 1, "statements": {"BODY": body}}));
    json!({
        "format": "blocks2cpp/project",
        "formatVersion": 2,
        "generator": {"app": "0.1.0", "catalog": "1.3.0"},
        "project": {
            "id": "prj_slots", "name": "Slots", "language": {"standard": standard},
            "build": {"configurations": {
                "debug": {"optimization": "none", "debugInfo": true, "sanitizers": ["address", "undefined"],
                          "warnings": "strict", "warningsAsErrors": true, "hardening": true},
                "release": {"optimization": "speed", "debugInfo": false, "sanitizers": [],
                            "warnings": "helpful", "hardening": true}
            }}
        },
        "modules": [{"id": "mod_main", "name": "main", "workspace": {"blocks": blocks}}]
    })
}

/// Builds the case as a C++17 and a C++20 project, runs it, and compares
/// its output with `expected`.
#[track_caller]
fn runs(name: &str, definitions: &[Value], body: &[Value], expected: &str) {
    if common::gxx().is_none() {
        return;
    }
    let root = tempfile::Builder::new().prefix("b2c-slots-").tempdir().unwrap();
    for standard in ["c++17", "c++20"] {
        let path = root.path().join(format!("{name}-{standard}.b2c"));
        let bytes = serde_json::to_vec_pretty(&project(standard, definitions, body)).unwrap();
        std::fs::write(&path, bytes).unwrap();
        let executable = build_project(&path, &root.path().join("cache"))
            .unwrap_or_else(|problem| panic!("{name} as a {standard} project: {problem}"));
        let run = run_program_captured(&RunRequest {
            executable,
            args: Vec::new(),
            input: ProgramInput::Bytes(Vec::new()),
            timeout: Some(RUN_TIMEOUT),
            working_directory: root.path().to_path_buf(),
        })
        .unwrap();
        assert_eq!(
            run.exit,
            ProgramExit::Code(0),
            "{name} ({standard}): {}",
            output_text(&run.stderr)
        );
        assert_eq!(output_text(&run.stdout), expected, "{name} ({standard})");
    }
}

#[test]
fn bitwise_operators_and_shifts() {
    runs(
        "bitwise",
        &[],
        &[
            create(json!("int"), "a", "12"),
            create(json!("int"), "n", "3"),
            create(json!("char"), "c", "'A'"),
            print(&["a & 10", "a | 3", "a ^ 5", "~a", "a << n", "a >> 2", "-16 >> 2"]),
            print(&[
                "c | 32",
                "(a + 1) << 2",
                "a & 1 << 2",
                "1 << 31 >> 31",
                "a ^ a ^ n",
            ]),
        ],
        "8 15 9 -13 96 3 -4\n97 52 4 -1 3\n",
    );
}

/// *create* `name` of the type term `ty`, without a value.
fn empty(ty: Value, name: &str) -> Value {
    json!({"id": id(), "type": "var.declare", "v": 1,
           "fields": {"TYPE": ty, "NAME": {"sym": sym(name), "name": name}}})
}

/// A block that names a collection in `LIST`, with these inputs.
fn on(kind: &str, list: &str, inputs: Value) -> Value {
    json!({"id": id(), "type": kind, "v": 1, "fields": {"LIST": {"ref": sym(list)}}, "inputs": inputs})
}

/// *add (value) to [list]*.
fn add(list: &str, value: &str) -> Value {
    on("coll.add", list, json!({"VALUE": slot(value)}))
}

/// *struct* `name` with these `(field, type term)` rows, each field's
/// symbol `sym_<field>`, as [`lexed`] names it.
fn structure(name: &str, fields: &[(&str, Value)]) -> Value {
    let rows: Vec<Value> = fields
        .iter()
        .map(|(field, ty)| json!({"sym": sym(field), "name": field, "type": ty}))
        .collect();
    json!({"id": format!("st_{name}"), "type": "type.struct", "v": 1,
           "fields": {"NAME": {"sym": sym(name), "name": name}, "COMPARABLE": false, "PRINTABLE": false},
           "extra": {"fields": rows}})
}

/// *set [field] of [var] to (value)*.
fn set_field(var: &str, field: &str, value: &str) -> Value {
    json!({"id": id(), "type": "type.set_field", "v": 1,
           "fields": {"VAR": {"ref": sym(var)}, "MEMBER": {"ref": sym(field)}},
           "inputs": {"VALUE": slot(value)}})
}

#[test]
fn items_fields_and_member_functions() {
    let point = json!({"ref": sym("Point")});
    runs(
        "members",
        &[
            structure("Point", &[("x", json!("int")), ("y", json!("int"))]),
            structure("Line", &[("from", point.clone()), ("to", point.clone())]),
        ],
        &[
            empty(json!({"std::vector": "int"}), "v"),
            add("v", "10"),
            add("v", "20"),
            add("v", "30"),
            empty(json!({"std::map": ["std::string", "int"]}), "m"),
            on(
                "coll.set_item",
                "m",
                json!({"INDEX": slot("\"ann\""), "VALUE": slot("7")}),
            ),
            empty(json!({"std::set": "char"}), "t"),
            add("t", "'q'"),
            empty(json!({"std::queue": "int"}), "waiting"),
            add("waiting", "4"),
            add("waiting", "5"),
            empty(json!({"std::stack": "int"}), "undo"),
            add("undo", "8"),
            add("undo", "9"),
            empty(json!({"ref": sym("Point")}), "p"),
            set_field("p", "x", "3"),
            set_field("p", "y", "v[1] / 10"),
            empty(json!({"ref": sym("Line")}), "line"),
            create(json!("std::string"), "s", "\"blocks\""),
            print(&[
                "v[0]",
                "v.at(2)",
                "v.size()",
                "v.empty()",
                "m.at(\"ann\")",
                "m[\"ann\"]",
            ]),
            print(&[
                "s[0]",
                "s.at(5)",
                "s.length()",
                "s.substr(1, 3)",
                "s.substr(2, 2).size()",
            ]),
            print(&[
                "p.x * p.y",
                "line.from.x + line.to.y",
                "waiting.front()",
                "undo.top()",
            ]),
            print(&[
                "v.contains(20)",
                "v.contains(25)",
                "m.contains(\"bo\")",
                "t.contains('q')",
            ]),
        ],
        "10 30 3 false 7 7\nb s 6 loc 2\n6 0 4 9\ntrue false false true\n",
    );
}

#[test]
fn library_calls_and_casts() {
    runs(
        "library",
        &[],
        &[
            create(json!("int"), "i", "7"),
            create(json!("double"), "d", "2.25"),
            create(json!("std::string"), "s", "\"40\""),
            print(&[
                "std::sqrt(d)",
                "std::pow(2, i)",
                "std::floor(d)",
                "std::ceil(d)",
                "std::abs(-i)",
            ]),
            print(&[
                "std::max(i, 9)",
                "std::min(d, 1.5)",
                "std::clamp(i, 0, 5)",
                "std::hypot(3, 4)",
            ]),
            print(&[
                "std::stoi(s) + 2",
                "std::stod(\"0.5\") * 4",
                "std::to_string(i) + \"!\"",
            ]),
            print(&[
                "static_cast<int>(d * 10)",
                "static_cast<char>(i + 65)",
                "static_cast<double>(i) / 2",
            ]),
            print(&["static_cast<bool>(i)", "static_cast<int>('a')"]),
        ],
        "1.5 128 2 3 7\n9 1.5 5 5\n42 2 7!\n22 H 3.5\ntrue 97\n",
    );
}

#[test]
fn brace_lists() {
    let list = json!({"std::vector": "int"});
    runs(
        "lists",
        &[json!({"id": "fn_total", "type": "func.define", "v": 1,
                 "fields": {"NAME": {"sym": sym("total"), "name": "total"}, "RETURNS": "int"},
                 "extra": {"params": [{"sym": sym("items"), "name": "items", "type": list.clone(),
                                       "mode": "read_only"}]},
                 "statements": {"BODY": [{"id": id(), "type": "func.return", "v": 1,
                                          "inputs": {"VALUE": slot("items[0] + items.size()")}}]}})],
        &[
            create(list.clone(), "v", "{4, 5, 6}"),
            create(
                json!({"std::vector": {"std::vector": "int"}}),
                "g",
                "{{1, 2}, {}, {3}}",
            ),
            create(json!({"std::set": "char"}), "t", "{'b', 'a', 'b'}"),
            create(json!({"std::deque": "double"}), "q", "{1, 2.5}"),
            add("g", "{7, 8, 9}"),
            print(&[
                "v.size()",
                "g.size()",
                "g[0][1]",
                "g[3].size()",
                "t.size()",
                "q[0] + q[1]",
            ]),
            print(&["total({10, 20})", "total(v)"]),
        ],
        "3 4 2 3 2 3.5\n12 7\n",
    );
}
