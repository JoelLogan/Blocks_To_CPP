//! Regression tests for the resolve stage (spec §6.3): one or more per rule,
//! plus default filling and the example projects.

// Helper functions outside `#[test]`s fail the test by panicking.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::needless_pass_by_value,
    reason = "test helpers fail the test by panicking and take json! values"
)]

mod common;

use std::collections::BTreeMap;

use b2c_catalog::{Catalog, core_catalog, resolve};
use b2c_ir::{BlockId, DiagSource, Location, ModuleId, Part, Severity};
use b2c_model::{ExprInput, FieldValue, Input, Token};
use common::{codes, messages, project};
use serde_json::{Value, json};

fn print(id: &str, inputs: Value) -> Value {
    json!({"id": id, "type": "io.print", "v": 1, "extra": {"itemCount": 1}, "inputs": inputs})
}

fn location(block: &str, part: Part) -> Location {
    Location {
        module: Some(ModuleId::new("mod_main").unwrap()),
        block: Some(BlockId::new(block).unwrap()),
        part,
    }
}

#[test]
fn every_example_resolves_without_problems() {
    let dir = common::repo_root().join("examples");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "b2c") {
            let document = b2c_model::load(&std::fs::read(&path).unwrap()).unwrap();
            let (completed, diagnostics) = resolve(&document, core_catalog());
            assert_eq!(diagnostics, [], "{}", path.display());
            // Resolving is idempotent.
            let (again, more) = resolve(&completed, core_catalog());
            assert_eq!(again, completed);
            assert_eq!(more, []);
            count += 1;
        }
    }
    assert!(count >= 15);
}

/// A file saved by the 1.0.0 catalog, before W1's label and help changes raised
/// the catalog to 1.1.0 (03 §3.11.3), still resolves without problems, with the
/// blocks whose labels changed (print to a stream, a constant, a character), and
/// its generator is kept.
#[test]
fn a_file_from_the_1_0_0_catalog_still_resolves() {
    assert_ne!(b2c_catalog::CATALOG_VERSION, "1.0.0");
    let value = project(
        json!([
            {"id": "b1", "type": "var.declare", "v": 1,
             "fields": {"CONST": true, "NAME": {"sym": "s_c", "name": "c"}, "TYPE": "char"},
             "inputs": {"VALUE": {"block": {"id": "b2", "type": "text.char", "v": 1,
                                            "fields": {"VALUE": "z"}}}}},
            {"id": "b3", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
             "fields": {"NEWLINE": true, "SEP": "none", "STREAM": "err"},
             "inputs": {"ITEM0": {"expr": [{"ref": "s_c"}]}}}
        ]),
        json!([]),
    );
    assert_eq!(value["generator"]["catalog"], "1.0.0");
    let (document, diagnostics) = common::resolve(&value);
    assert_eq!(diagnostics, []);
    assert_eq!(document.generator.catalog, "1.0.0");
    // Saved again, it still names the catalog that wrote it.
    let saved = b2c_model::to_canonical_json(&document);
    assert!(saved.contains(r#""catalog": "1.0.0""#), "{saved}");
}

#[test]
fn diagnostics_come_from_the_catalog_stage() {
    let value = project(json!([{"id": "b1", "type": "nope.nope", "v": 1}]), json!([]));
    let (_, diagnostics) = common::resolve(&value);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].source, DiagSource::Catalog);
    assert_eq!(diagnostics[0].severity, Severity::Error);
}

// --- Defaults ---------------------------------------------------------------

#[test]
fn defaults_are_filled_in() {
    let value = project(json!([{"id": "b1", "type": "control.if", "v": 1}]), json!([]));
    let (document, diagnostics) = common::resolve(&value);
    assert_eq!(diagnostics, []);
    let block = &document.modules[0].workspace.blocks[0].statements["BODY"][0];
    assert_eq!(block.extra["elseIfCount"], json!(0));
    assert_eq!(block.extra["hasElse"], json!(false));
    assert_eq!(
        block.inputs["COND0"],
        Input::Expr(ExprInput {
            expr: vec![Token::Kw("true".into())],
            draft: false
        })
    );
    assert_eq!(block.inputs.len(), 1);
    // Statement inputs are not filled: absent means empty.
    assert!(block.statements.is_empty());

    let value = project(json!([print("b1", json!({}))]), json!([]));
    let (document, _) = common::resolve(&value);
    let block = &document.modules[0].workspace.blocks[0].statements["BODY"][0];
    assert_eq!(block.fields["SEP"], FieldValue::Text("none".into()));
    assert_eq!(block.fields["NEWLINE"], FieldValue::Bool(true));
    assert_eq!(block.fields["STREAM"], FieldValue::Text("out".into()));
    assert_eq!(
        block.inputs["ITEM0"],
        Input::Expr(ExprInput {
            expr: vec![Token::Str("Hello, world!".into())],
            draft: false
        })
    );
}

#[test]
fn present_values_are_kept_and_optional_inputs_stay_empty() {
    let value = project(
        json!([
            {"id": "b1", "type": "io.print", "v": 1, "extra": {"itemCount": 2},
             "fields": {"SEP": "comma"}, "inputs": {"ITEM1": {"expr": [{"num": "7"}]}}},
            {"id": "b2", "type": "func.return", "v": 1},
            {"id": "b3", "type": "var.declare", "v": 1, "fields": {"NAME": {"sym": "s1", "name": "a"}}}
        ]),
        json!([]),
    );
    let (document, diagnostics) = common::resolve(&value);
    assert_eq!(diagnostics, []);
    let body = &document.modules[0].workspace.blocks[0].statements["BODY"];
    assert_eq!(body[0].fields["SEP"], FieldValue::Text("comma".into()));
    assert_eq!(
        body[0].inputs["ITEM1"],
        Input::Expr(ExprInput {
            expr: vec![Token::Num("7".into())],
            draft: false
        })
    );
    assert!(body[0].inputs.contains_key("ITEM0"));
    assert!(body[1].inputs.is_empty(), "return VALUE is optional");
    assert!(!body[2].inputs.contains_key("VALUE"), "declare VALUE is optional");
    assert_eq!(body[2].fields["TYPE"], FieldValue::Text("int".into()));
    assert_eq!(body[2].fields["CONST"], FieldValue::Bool(false));
}

/// *define*'s *share with other modules* (w3-modules.md §1.2): a file
/// without it (every M2 file, and what the editor writes while it is not
/// ticked) reads as not shared; a tick is kept; anything else is refused.
#[test]
fn define_reads_with_and_without_shared() {
    let define = |id: &str, fields: Value| json!({"id": id, "type": "func.define", "v": 1, "x": 0, "y": 0, "fields": fields, "extra": {"params": []}});
    let value = project(
        json!([]),
        json!([
            define("b1", json!({"NAME": {"sym": "s1", "name": "f"}})),
            define("b2", json!({"NAME": {"sym": "s2", "name": "g"}, "SHARED": true})),
            define("b3", json!({"NAME": {"sym": "s3", "name": "h"}, "SHARED": false})),
        ]),
    );
    let (document, diagnostics) = common::resolve(&value);
    assert_eq!(diagnostics, []);
    let shared: Vec<&FieldValue> = document.modules[0].workspace.blocks[1..]
        .iter()
        .map(|block| &block.fields["SHARED"])
        .collect();
    assert_eq!(
        shared,
        [
            &FieldValue::Bool(false),
            &FieldValue::Bool(true),
            &FieldValue::Bool(false)
        ]
    );
    let value = project(
        json!([]),
        json!([define(
            "b1",
            json!({"NAME": {"sym": "s1", "name": "f"}, "SHARED": "yes"})
        )]),
    );
    assert_eq!(codes(&value), ["B2C-E0607"]);
    let (_, diagnostics) = common::resolve(&value);
    assert_eq!(
        diagnostics[0].primary,
        location(
            "b1",
            Part::Field {
                name: "SHARED".into()
            }
        )
    );
}

// --- E0600–E0603: catalog and versions --------------------------------------

#[test]
fn e0600_empty_catalog() {
    let empty = Catalog::new("1.0.0", BTreeMap::new());
    assert!(empty.sigs().is_empty());
    let document = common::load(&project(json!([]), json!([])));
    let (same, diagnostics) = resolve(&document, &empty);
    assert_eq!(same, document);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code.0, "B2C-E0600");
}

#[test]
fn e0601_unknown_types_keep_their_children_checked() {
    let value = project(
        json!([{"id": "b1", "type": "sfml.window", "v": 1, "fields": {"X": 1.to_string()},
                "statements": {"BODY": [{"id": "b2", "type": "io.print", "v": 1, "extra": {"itemCount": 40}}]}}]),
        json!([]),
    );
    let (document, diagnostics) = common::resolve(&value);
    let found: Vec<&str> = diagnostics.iter().map(|d| d.code.0.as_str()).collect();
    assert_eq!(found, ["B2C-E0601", "B2C-E0613"]);
    assert_eq!(
        diagnostics[0].message,
        "This block has the type \"sfml.window\", which this version of Blocks2Cpp does not know. Missing pack: \"sfml\". Install that library pack, or update Blocks2Cpp if the block comes from a newer version."
    );
    assert_eq!(diagnostics[0].primary, location("b1", Part::Whole));
    // The unknown block is preserved unchanged.
    let block = &document.modules[0].workspace.blocks[0].statements["BODY"][0];
    assert_eq!(block.fields["X"], FieldValue::Text("1".into()));

    // A type that is not even shaped like a block ID names no pack.
    let value = project(json!([{"id": "b1", "type": "Not A Type<b>", "v": 1}]), json!([]));
    assert_eq!(codes(&value), ["B2C-E0601"]);
    assert_eq!(
        messages(&value)[0],
        "This block has the type \"Not A Type<b>\", which is not a valid block type. Block types look like \"io.print\"."
    );
}

#[test]
fn e0602_and_e0603_versions() {
    let value = project(
        json!([{"id": "b1", "type": "control.break", "v": 2}, {"id": "b2", "type": "control.break", "v": 0}]),
        json!([]),
    );
    assert_eq!(codes(&value), ["B2C-E0602", "B2C-E0603"]);
    // The block is named by its label, never by its catalog ID (03 §3.11.1).
    assert_eq!(
        messages(&value),
        [
            "This \"leave loop\" block was made with a newer version of Blocks2Cpp: it is version 2, and this version knows only up to version 1. Update Blocks2Cpp to use it.",
            "This \"leave loop\" block is version 0, which this version of Blocks2Cpp cannot upgrade to version 1.",
        ]
    );
}

// --- E0604: shapes and places -----------------------------------------------

#[test]
fn e0604_blocks_in_the_wrong_place() {
    let value = project(
        json!([
            {"id": "b1", "type": "math.number", "v": 1, "fields": {"VALUE": "1"}},
            {"id": "b2", "type": "program.main", "v": 1},
            {"id": "b3", "type": "var.set", "v": 1, "fields": {"VAR": {"ref": "s"}},
             "inputs": {"VALUE": {"block": {"id": "b4", "type": "control.break", "v": 1}}}}
        ]),
        json!([
            // Blocks stacked below a block that is not a statement.
            {"id": "b5", "type": "logic.boolean", "v": 1,
             "stack": [{"id": "b6", "type": "control.break", "v": 1}]},
            {"id": "b7", "type": "func.define", "v": 1, "fields": {"NAME": {"sym": "s_f", "name": "f"}},
             "extra": {"params": []},
             "stack": [{"id": "b8", "type": "control.break", "v": 1}, {"id": "b9", "type": "control.break", "v": 1}]}
        ]),
    );
    let (_, diagnostics) = common::resolve(&value);
    let found: Vec<(&str, &str)> = diagnostics
        .iter()
        .map(|d| (d.code.0.as_str(), d.primary.block.as_ref().unwrap().as_str()))
        .collect();
    assert_eq!(
        found,
        [
            ("B2C-E0604", "b1"),
            ("B2C-E0604", "b2"),
            ("B2C-E0604", "b4"),
            ("B2C-E0604", "b5"),
            ("B2C-E0604", "b7"),
        ]
    );
    // Blocks are named by their label, never by their catalog ID (03 §3.11.1).
    let text: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        text,
        [
            "This block gives a value and cannot be a step on its own. Put it into an input of another block.",
            "A \"when program starts\" block must sit directly on the canvas, not inside another block.",
            "This \"leave loop\" block is a step, not a value, so it cannot be plugged into an input.",
            "1 block is stacked below this block, but nothing can be attached below it, so the stacked block would never run. Move it inside a block, or delete it.",
            "2 blocks are stacked below this \"define\" block, but nothing can be attached below it, so the stacked blocks would never run. Move them inside a block, or delete them.",
        ]
    );
}

/// A namespace's mouth (w3-modules.md §2.10, §2.12): the five namespace
/// members sit at the top level or in a mouth, nested namespaces too, and a
/// mouth holds nothing else. Each placement a hand-edited file can make and
/// the editor cannot is `B2C-E0604`, on the misplaced block.
#[test]
fn e0604_namespaces_in_hand_edited_files() {
    let define = |id: &str, sym: &str| {
        json!({"id": id, "type": "func.define", "v": 1,
               "fields": {"NAME": {"sym": sym, "name": sym}}, "extra": {"params": []}})
    };
    let namespace = |id: &str, sym: &str, definitions: Value| {
        json!({"id": id, "type": "program.namespace", "v": 1,
               "fields": {"NAME": {"sym": sym, "name": sym}},
               "statements": {"DEFINITIONS": definitions}})
    };
    // Every member fits a mouth, and a namespace fits another's.
    let members = json!([
        define("m1", "s_area"),
        {"id": "m2", "type": "type.struct", "v": 1, "fields": {"NAME": {"sym": "s_box", "name": "Box"}},
         "extra": {"fields": []}},
        {"id": "m3", "type": "type.enum", "v": 1, "fields": {"NAME": {"sym": "s_col", "name": "Colour"}},
         "extra": {"values": []}},
        {"id": "m4", "type": "var.global", "v": 1, "fields": {"NAME": {"sym": "s_g", "name": "g"}},
         "inputs": {"VALUE": {"expr": [{"num": "1"}]}}},
        namespace("m5", "s_inner", json!([define("m6", "s_half")])),
    ]);
    let clean = project(
        json!([]),
        json!([
            namespace("n1", "s_geo", members),
            {"id": "u1", "type": "program.use_namespace", "v": 1, "fields": {"NS": "::std"}},
            {"id": "u2", "type": "program.use_namespace", "v": 1, "fields": {"NS": "s_geo"}},
        ]),
    );
    let (document, diagnostics) = common::resolve(&clean);
    assert_eq!(diagnostics, []);
    // The mouth is the block's statement list (05 §5.4), kept in order.
    let mouth = &document.modules[0].workspace.blocks[1].statements["DEFINITIONS"];
    let ids: Vec<&str> = mouth.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ids, ["m1", "m2", "m3", "m4", "m5"]);

    let misplaced = project(
        // A namespace in a function body (here, the program's).
        json!([namespace("w1", "s_a", json!([]))]),
        json!([
            namespace("n1", "s_geo", json!([
                // A statement, a value, the program's start and the two
                // definitions that are no members, in a mouth.
                {"id": "w2", "type": "control.break", "v": 1},
                {"id": "w3", "type": "math.number", "v": 1, "fields": {"VALUE": "1"}},
                {"id": "w4", "type": "program.main", "v": 1},
                {"id": "w5", "type": "program.use_namespace", "v": 1},
                {"id": "w6", "type": "program.use_header", "v": 1},
            ])),
            // A definition stacked below a top-level definition: never a
            // loose stack, also of definitions.
            {"id": "w7", "type": "func.define", "v": 1,
             "fields": {"NAME": {"sym": "s_f", "name": "f"}}, "extra": {"params": []},
             "stack": [{"id": "w8", "type": "type.enum", "v": 1,
                        "fields": {"NAME": {"sym": "s_e", "name": "E"}}, "extra": {"values": []}}]},
            // A namespace stacked below a top-level namespace.
            {"id": "w9", "type": "program.namespace", "v": 1,
             "fields": {"NAME": {"sym": "s_b", "name": "b"}},
             "stack": [namespace("w10", "s_c", json!([]))]},
        ]),
    );
    let (_, diagnostics) = common::resolve(&misplaced);
    let found: Vec<(&str, &str)> = diagnostics
        .iter()
        .map(|d| (d.code.0.as_str(), d.primary.block.as_ref().unwrap().as_str()))
        .collect();
    assert_eq!(
        found,
        [
            ("B2C-E0604", "w1"),
            ("B2C-E0604", "w2"),
            ("B2C-E0604", "w3"),
            ("B2C-E0604", "w4"),
            ("B2C-E0604", "w5"),
            ("B2C-E0604", "w6"),
            ("B2C-E0604", "w7"),
            ("B2C-E0604", "w8"),
            ("B2C-E0604", "w9"),
            ("B2C-E0604", "w10"),
        ]
    );
    let text: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        text,
        [
            "A \"namespace\" block must sit directly on the canvas or inside a namespace, not inside another block.",
            "A namespace holds only definitions: functions, structs, enums, global variables and other namespaces. Move this \"leave loop\" block into a function or into when program starts.",
            "A namespace holds only definitions: functions, structs, enums, global variables and other namespaces. Move this block into a function or into when program starts.",
            "A \"when program starts\" block must sit directly on the canvas, not inside a namespace.",
            "A \"use namespace\" block must sit directly on the canvas, not inside a namespace.",
            "A \"use header\" block must sit directly on the canvas, not inside a namespace.",
            "1 block is stacked below this \"define\" block, but nothing can be attached below it, so the stacked block would never run. Move it inside a block, or delete it.",
            "A \"enum\" block must sit directly on the canvas or inside a namespace, not inside another block.",
            "1 block is stacked below this \"namespace\" block, but nothing can be attached below it, so the stacked block would never run. Move it inside a block, or delete it.",
            "A \"namespace\" block must sit directly on the canvas or inside a namespace, not inside another block.",
        ]
    );
}

/// *use namespace*'s field (w3-modules.md §2.9) holds a standard namespace
/// as `::` and its name, or a namespace's symbol ID: `::std` and a symbol ID
/// `std` never meet. Anything else is `B2C-E0607`; which namespaces exist is
/// the analyser's to check.
#[test]
fn a_namespace_field_holds_a_standard_name_or_a_symbol_id() {
    let uses = |values: &[Value]| {
        let blocks: Vec<Value> = values
            .iter()
            .enumerate()
            .map(|(i, value)| {
                json!({"id": format!("u{i}"), "type": "program.use_namespace", "v": 1,
                       "fields": {"NS": value}})
            })
            .collect();
        common::resolve(&project(json!([]), Value::Array(blocks))).1
    };
    let fine = [
        json!("::std"),
        json!("std"),
        json!("::std::chrono"),
        json!("sym_Ab12"),
    ];
    assert_eq!(uses(&fine), []);
    let wrong = [
        json!(""),
        json!("::"),
        json!("::std::"),
        json!("::1x"),
        json!("std::chrono"),
        json!(":std"),
        json!(true),
        json!({"ref": "s_geo"}),
    ];
    let diagnostics = uses(&wrong);
    assert_eq!(diagnostics.len(), wrong.len(), "{diagnostics:?}");
    assert!(diagnostics.iter().all(|d| d.code.0 == "B2C-E0607"));
    assert_eq!(
        diagnostics[4].message,
        "The field NS is \"std::chrono\", but it must name a namespace: \"::std\", or the symbol ID of a namespace block."
    );
    // An absent field takes the catalog's default.
    let (document, diagnostics) = common::resolve(&project(
        json!([]),
        json!([{"id": "u1", "type": "program.use_namespace", "v": 1}]),
    ));
    assert_eq!(diagnostics, []);
    assert_eq!(
        document.modules[0].workspace.blocks[1].fields["NS"],
        FieldValue::Text("::std".into())
    );
}

/// *use header of module*'s field (modules.md §7.3) holds a module's ID as
/// plain text, checked against the document's modules: a module that was
/// deleted, or one of another project (a paste), is `B2C-E0607`, and the
/// value is kept as it is. The field has no default, so an absent one is
/// `B2C-E0606`.
#[test]
fn a_module_field_names_a_module_of_the_document() {
    let use_module = |id: &str, value: Value| json!({"id": id, "type": "program.use_module", "v": 1, "fields": {"MODULE": value}});
    let two_modules = |blocks: Value| {
        let mut value = project(json!([]), blocks);
        value["modules"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id": "mod_utils", "name": "utils", "workspace": {"blocks": []}}));
        value
    };
    // Another module, and the block's own.
    let (document, diagnostics) = common::resolve(&two_modules(json!([
        use_module("u1", json!("mod_utils")),
        use_module("u2", json!("mod_main")),
    ])));
    assert_eq!(diagnostics, []);
    assert_eq!(
        document.modules[0].workspace.blocks[1].fields["MODULE"],
        FieldValue::Text("mod_utils".into())
    );
    // A deleted module, another project's, and values of the wrong shape.
    let (document, diagnostics) = common::resolve(&project(
        json!([]),
        json!([
            use_module("u1", json!("mod_utils")),
            use_module("u2", json!("")),
            use_module("u3", json!(true)),
            use_module("u4", json!({"ref": "mod_main"})),
        ]),
    ));
    assert_eq!(
        diagnostics
            .iter()
            .map(|d| (d.code.0.as_str(), d.primary.clone()))
            .collect::<Vec<_>>(),
        [
            (
                "B2C-E0607",
                location(
                    "u1",
                    Part::Field {
                        name: "MODULE".into()
                    }
                )
            ),
            (
                "B2C-E0607",
                location(
                    "u2",
                    Part::Field {
                        name: "MODULE".into()
                    }
                )
            ),
            (
                "B2C-E0607",
                location(
                    "u3",
                    Part::Field {
                        name: "MODULE".into()
                    }
                )
            ),
            (
                "B2C-E0607",
                location(
                    "u4",
                    Part::Field {
                        name: "MODULE".into()
                    }
                )
            ),
        ]
    );
    assert_eq!(
        diagnostics[0].message,
        "This \"use header of module\" block names a module this project doesn't have (its ID is \"mod_utils\"): the module was deleted, or the block was copied from another project. Choose one of the project's modules in the block's menu."
    );
    assert_eq!(
        diagnostics[2].message,
        "The field MODULE is true, but it must name a module of the project by its ID, such as \"mod_main\"."
    );
    // The value is kept, so the block names the module again once it is
    // back (Undo delete).
    assert_eq!(
        document.modules[0].workspace.blocks[1].fields["MODULE"],
        FieldValue::Text("mod_utils".into())
    );
    // No default: the editor always fills the field in.
    assert_eq!(
        codes(&project(
            json!([]),
            json!([{"id": "u1", "type": "program.use_module", "v": 1}]),
        )),
        ["B2C-E0606"]
    );
}

/// *use header of module* is a definition like *use header*: on the canvas
/// only, so inside a function or a namespace it is `B2C-E0604`.
#[test]
fn use_header_of_module_sits_on_the_canvas() {
    let use_module = |id: &str, value: Value| json!({"id": id, "type": "program.use_module", "v": 1, "fields": {"MODULE": value}});
    assert_eq!(
        messages(&project(
            json!([use_module("u1", json!("mod_main"))]),
            json!([{"id": "n1", "type": "program.namespace", "v": 1,
                    "fields": {"NAME": {"sym": "sym_geo", "name": "geo"}},
                    "statements": {"DEFINITIONS": [use_module("u2", json!("mod_main"))]}}]),
        )),
        [
            "A \"use header of module\" block must sit directly on the canvas, not inside another block.",
            "A \"use header of module\" block must sit directly on the canvas, not inside a namespace.",
        ]
    );
}

/// Statements, reporters and predicates left on the canvas are parked
/// (ADR-0012): the catalog reports nothing about their place, also for a
/// stack, a disabled head and the blocks nested in them, while every other
/// catalog check still applies to them.
#[test]
fn parked_blocks_are_not_misplaced() {
    let print = |id: &str| json!({"id": id, "type": "io.print", "v": 1, "extra": {"itemCount": 1}});
    let value = project(
        json!([]),
        json!([
            print("b1"),
            {"id": "b2", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
             "stack": [print("b3"), {"id": "b4", "type": "control.repeat", "v": 1,
                                     "statements": {"BODY": [print("b5")]}}]},
            {"id": "b6", "type": "io.print", "v": 1, "disabled": true, "extra": {"itemCount": 1}},
            {"id": "b7", "type": "logic.boolean", "v": 1},
            {"id": "b8", "type": "math.arithmetic", "v": 1,
             "inputs": {"A": {"block": {"id": "b9", "type": "math.number", "v": 1, "fields": {"VALUE": "2"}}}}},
        ]),
    );
    assert_eq!(codes(&value), Vec::<String>::new());

    // Catalog errors inside parked code stay errors (E0601–E0603, E0605–E0614).
    let value = project(
        json!([]),
        json!([
            {"id": "b1", "type": "raw.cpp", "v": 1},
            {"id": "b2", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
             "stack": [{"id": "b3", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
                        "fields": {"SEP": "tabs"}},
                       {"id": "b4", "type": "control.break", "v": 2}]},
            {"id": "b5", "type": "io.print", "v": 1, "disabled": true, "extra": {"itemCount": 33}},
            {"id": "b6", "type": "var.set", "v": 1, "fields": {"VAR": {"ref": "s"}},
             "inputs": {"VALUE": {"block": {"id": "b7", "type": "x.nope", "v": 1}}}},
        ]),
    );
    let (_, diagnostics) = common::resolve(&value);
    let found: Vec<(&str, &str)> = diagnostics
        .iter()
        .map(|d| (d.code.0.as_str(), d.primary.block.as_ref().unwrap().as_str()))
        .collect();
    assert_eq!(
        found,
        [
            ("B2C-E0601", "b1"),
            ("B2C-E0607", "b3"),
            ("B2C-E0602", "b4"),
            ("B2C-E0613", "b5"),
            ("B2C-E0601", "b7"),
        ]
    );
}

// --- E0605–E0607: fields ------------------------------------------------------

#[test]
fn e0605_to_e0607_fields() {
    let value = project(
        json!([
            {"id": "b1", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
             "fields": {"SEP": "\"); system(\"rm -rf ~\"); //", "NEWLINE": "yes", "COLOUR": "red"}},
            {"id": "b2", "type": "var.declare", "v": 1,
             "fields": {"TYPE": "int; system(\"x\"); int", "NAME": {"ref": "s1"}}},
            {"id": "b3", "type": "var.set", "v": 1, "inputs": {"VALUE": {"expr": [{"num": "1"}]}}},
            {"id": "b4", "type": "control.for_range", "v": 1},
            {"id": "b5", "type": "var.get", "v": 1, "fields": {"VAR": "x"}},
        ]),
        json!([]),
    );
    let (_, diagnostics) = common::resolve(&value);
    let found: Vec<(&str, &Location)> = diagnostics
        .iter()
        .map(|d| (d.code.0.as_str(), &d.primary))
        .collect();
    let field = |block: &str, name: &str| location(block, Part::Field { name: name.into() });
    assert_eq!(
        found,
        [
            ("B2C-E0605", &field("b1", "COLOUR")),
            ("B2C-E0607", &field("b1", "SEP")),
            ("B2C-E0607", &field("b1", "NEWLINE")),
            ("B2C-E0607", &field("b2", "TYPE")),
            ("B2C-E0607", &field("b2", "NAME")),
            ("B2C-E0604", &location("b5", Part::Whole)),
            ("B2C-E0607", &field("b5", "VAR")),
        ]
    );
    assert_eq!(
        diagnostics[1].message,
        "The field SEP is \"\\\"); system(\\\"rm -rf ~\\\"); //\", but it must be one of \"none\", \"space\" or \"comma\"."
    );
    assert_eq!(
        diagnostics[3].message,
        "The field TYPE is \"int; system(\\\"x\\\"); int\", but it must be one of the types \"int\", \"double\", \"bool\", \"char\", \"std::string\", \"auto\", \"std::vector<int>\", \"std::vector<double>\" or \"std::vector<std::string>\", or another type a variable can hold."
    );
    // The absent variable of b3 and the absent counter name of b4 are what
    // the editor saves while nothing is chosen yet: the analyser's to report
    // once the blocks are part of the program (ADR-0012), not the catalog's.
}

/// A field without a default that is not a name or reference is
/// `B2C-E0606` when it is absent (the core catalog has none yet, so the test
/// takes the default away from one).
#[test]
fn e0606_a_missing_field_without_a_default() {
    let mut catalog = b2c_catalog::core_catalog().clone();
    let print = catalog.blocks.get_mut("io.print").unwrap();
    print.field.iter_mut().find(|f| f.name == "SEP").unwrap().default = None;
    let value = project(json!([{"id": "b1", "type": "io.print", "v": 1}]), json!([]));
    let (_, diagnostics) = b2c_catalog::resolve(&common::load(&value), &catalog);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].code.0, "B2C-E0606");
    assert_eq!(
        diagnostics[0].primary,
        location("b1", Part::Field { name: "SEP".into() })
    );
    assert_eq!(diagnostics[0].message, "This block is missing its field SEP.");
}

#[test]
fn e0607_number_and_text_fields() {
    let value = project(
        json!([{"id": "b1", "type": "var.set", "v": 1, "fields": {"VAR": {"ref": "s"}}, "inputs": {"VALUE": {"block":
        {"id": "b2", "type": "logic.ternary", "v": 1, "inputs": {
            "THEN": {"block": {"id": "b3", "type": "math.number", "v": 1, "fields": {"VALUE": "  "}}},
            "ELSE": {"block": {"id": "b4", "type": "text.literal", "v": 1, "fields": {"VALUE": false}}}
        }}}}}]),
        json!([]),
    );
    assert_eq!(codes(&value), ["B2C-E0607", "B2C-E0607"]);
    // Inputs are visited in name order: ELSE before THEN.
    let found = messages(&value);
    assert_eq!(found[0], "The field VALUE should be text, but it is false.");
    assert_eq!(
        found[1],
        "The field VALUE should be a number written as text, such as \"42\", but it is \"  \"."
    );
}

// --- E0608–E0610: inputs and statements ---------------------------------------

#[test]
fn e0608_and_e0609_inputs() {
    let value = project(
        json!([
            print("b1", json!({"ITEM0": {"expr": []}, "ITEM1": {"expr": []}, "ITEM01": {"expr": []}, "TEXT": {"expr": []}})),
            {"id": "b2", "type": "var.set", "v": 1, "fields": {"VAR": {"ref": "s"}}},
            {"id": "b3", "type": "func.call_stmt", "v": 1, "fields": {"FUNC": {"ref": "s"}}, "extra": {"argCount": 2},
             "inputs": {"ARG0": {"expr": [{"num": "1"}]}}},
        ]),
        json!([]),
    );
    let (_, diagnostics) = common::resolve(&value);
    let found: Vec<(&str, &Location)> = diagnostics
        .iter()
        .map(|d| (d.code.0.as_str(), &d.primary))
        .collect();
    let input = |block: &str, name: &str| location(block, Part::Input { name: name.into() });
    assert_eq!(
        found,
        [
            ("B2C-E0608", &input("b1", "ITEM01")),
            ("B2C-E0608", &input("b1", "ITEM1")),
            ("B2C-E0608", &input("b1", "TEXT")),
            ("B2C-E0609", &input("b2", "VALUE")),
            ("B2C-E0609", &input("b3", "ARG1")),
        ]
    );
    assert_eq!(
        diagnostics[1].message,
        "This block has no input \"ITEM1\": it has 1 ITEM input(s), set by \"extra.itemCount\"."
    );
    assert_eq!(
        diagnostics[3].message,
        "This block needs a value in its input VALUE."
    );
}

#[test]
fn e0610_statements() {
    let break_block = |id: &str| json!({"id": id, "type": "control.break", "v": 1});
    let value = project(
        json!([{"id": "b1", "type": "control.if", "v": 1, "extra": {"elseIfCount": 1, "hasElse": false},
                "statements": {"DO0": [], "DO1": [break_block("b2")], "DO2": [], "ELSE": [break_block("b3")], "BODY": []}}]),
        json!([]),
    );
    let (_, diagnostics) = common::resolve(&value);
    let found: Vec<&str> = diagnostics.iter().map(|d| d.code.0.as_str()).collect();
    assert_eq!(found, ["B2C-E0610", "B2C-E0610", "B2C-E0610"]);
    let text: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        text,
        [
            "This block has no part \"BODY\" for other blocks. Remove it or check its spelling.",
            "This block has no part \"DO2\": it has 2 DO part(s), set by \"extra.elseIfCount\".",
            "This block has the part \"ELSE\", but \"extra.hasElse\" is false, so it has no such part. Set \"extra.hasElse\" to true or remove the part.",
        ]
    );
    // With hasElse, ELSE is fine.
    let value = project(
        json!([{"id": "b1", "type": "control.if", "v": 1, "extra": {"hasElse": true},
                "statements": {"ELSE": [break_block("b2")]}}]),
        json!([]),
    );
    assert_eq!(codes(&value), Vec::<String>::new());
}

// --- E0611–E0614: extras and parameters ---------------------------------------

#[test]
fn e0611_to_e0613_extras() {
    let value = project(
        json!([
            {"id": "b1", "type": "io.print", "v": 1, "extra": {"itemCount": 0, "colour": 1}},
            {"id": "b2", "type": "io.print", "v": 1, "extra": {"itemCount": 33}},
            {"id": "b3", "type": "io.print", "v": 1, "extra": {"itemCount": "2"}},
            {"id": "b4", "type": "control.if", "v": 1, "extra": {"elseIfCount": -1, "hasElse": "yes"}},
            {"id": "b5", "type": "control.forever", "v": 1, "extra": {"anything": true}},
        ]),
        json!([{"id": "b6", "type": "func.define", "v": 1, "fields": {"NAME": {"sym": "s_f", "name": "f"}}}]),
    );
    let (_, diagnostics) = common::resolve(&value);
    let found: Vec<(&str, &str)> = diagnostics
        .iter()
        .map(|d| (d.code.0.as_str(), d.primary.block.as_ref().unwrap().as_str()))
        .collect();
    assert_eq!(
        found,
        [
            ("B2C-E0611", "b1"),
            ("B2C-E0613", "b1"),
            ("B2C-E0613", "b2"),
            ("B2C-E0613", "b3"),
            ("B2C-E0613", "b4"),
            ("B2C-E0613", "b4"),
            ("B2C-E0611", "b5"),
            ("B2C-E0612", "b6"),
        ]
    );
    let text: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        text[7],
        "This block is missing its setting \"params\" in \"extra\"."
    );
    assert_eq!(
        text[1],
        "\"extra.itemCount\" of this block is 0, but it must be a whole number from 1 to 32."
    );
    assert_eq!(
        text[3],
        "\"extra.itemCount\" of this block is the text \"2\", but it must be a whole number from 1 to 32."
    );
}

#[test]
fn e0613_and_e0614_parameters() {
    let row = |sym: &str, ty: &str, mode: &str| json!({"sym": sym, "name": "p", "type": ty, "mode": mode});
    let rows: Vec<Value> = (0..17).map(|i| row(&format!("p{i}"), "int", "copy")).collect();
    let value = project(
        json!([]),
        json!([
            {"id": "b1", "type": "func.define", "v": 1, "fields": {"NAME": {"sym": "s1", "name": "f"}},
             "extra": {"params": rows}},
            {"id": "b2", "type": "func.define", "v": 1, "fields": {"NAME": {"sym": "s2", "name": "g"}},
             "extra": {"params": [
                row("q1", "float", "copy"),
                row("q2", "int", "rvalue"),
                {"sym": "bad id", "name": 3, "type": "int", "mode": "copy", "default": 1},
                "x",
             ]}},
        ]),
    );
    let (_, diagnostics) = common::resolve(&value);
    let text: Vec<(&str, &str)> = diagnostics
        .iter()
        .map(|d| (d.code.0.as_str(), d.message.as_str()))
        .collect();
    assert_eq!(
        text,
        [
            (
                "B2C-E0613",
                "This block has 17 parameters, but at most 16 are allowed."
            ),
            (
                "B2C-E0614",
                "Parameter 1 of this block has the type \"float\", but parameters can only be \"int\", \"double\", \"bool\", \"char\", \"std::string\", \"std::vector<int>\", \"std::vector<double>\" or \"std::vector<std::string>\", or another type a variable can hold."
            ),
            (
                "B2C-E0614",
                "Parameter 2 of this block has the mode \"rvalue\", but the mode must be \"copy\", \"editable\" or \"read_only\"."
            ),
            (
                "B2C-E0614",
                "Parameter 3 of this block has an unknown key \"default\"."
            ),
            (
                "B2C-E0614",
                "Parameter 3 of this block needs a valid symbol ID in \"sym\"."
            ),
            ("B2C-E0614", "Parameter 3 of this block needs a name in \"name\"."),
            (
                "B2C-E0614",
                "Parameter 4 of this block should be an object with \"sym\", \"name\", \"type\" and \"mode\", but it is the text \"x\"."
            ),
        ]
    );
}

// --- E0620: broken catalog definitions ----------------------------------------

#[test]
fn e0620_broken_definitions_are_reported_once() {
    let mut catalog = core_catalog().clone();
    let print = catalog.blocks.get_mut("io.print").unwrap();
    print.input[0].repeat.as_mut().unwrap().count = "missing".into();
    let value = project(
        json!([print_block_value("b1"), print_block_value("b2")]),
        json!([]),
    );
    let (_, diagnostics) = resolve(&common::load(&value), &catalog);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code.0, "B2C-E0620");
    assert!(diagnostics[0].message.contains("\"io.print\" is broken"));
}

fn print_block_value(id: &str) -> Value {
    print(id, json!({}))
}

#[test]
fn resolving_with_a_catalog_built_by_hand_never_panics() {
    // Strip every definition down in turn; resolve must report, not panic.
    let examples: Vec<_> = std::fs::read_dir(common::repo_root().join("examples"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "b2c"))
        .map(|p| b2c_model::load(&std::fs::read(p).unwrap()).unwrap())
        .collect();
    for id in core_catalog().blocks.keys() {
        let mut catalog = core_catalog().clone();
        let def = catalog.blocks.get_mut(id).unwrap();
        def.extra.clear();
        def.field.clear();
        for document in &examples {
            let _ = resolve(document, &catalog);
        }
    }
}
