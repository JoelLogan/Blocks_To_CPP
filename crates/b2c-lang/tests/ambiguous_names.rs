//! `B2C-E0216`, a name typed in a slot that several visible entities share
//! (06 §6.14.11; docs/plans/m3-contracts/expr-slots.md §2.1, §12 R13g).
//!
//! The editor's lexer stores a typed name that C++'s unqualified lookup
//! would find more than one entity for as a `text` token, so the slot is a
//! draft; the analysis then says why with `B2C-E0216` at that token, naming
//! each candidate by the qualified spelling that picks it. The lookup is 06
//! §6.14.2's: a local hides every definition of its name, an enclosing user
//! namespace hides the global namespace, and the global namespace is looked
//! at together with the nominated namespaces (`std` by Textbook style or a
//! *use namespace std* block, a user namespace by a *use namespace* block),
//! so a user definition and a nominated one of the same name are ambiguous
//! there. Any other `text` token stays `B2C-E0441`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::needless_pass_by_value,
    clippy::print_stderr
)]

mod common;

use b2c_ir::Diagnostic;
use b2c_ir::diag::Part;
use b2c_model::Document;
use common::{analyse, declare, doc, doc_modules, draft, main, render_all};
use serde_json::{Value, json};

/// `define <name>` (block `fn_<sym>`, symbol `<sym>`) giving `int`, with
/// two `int` inputs, returning its first input; `shared` when asked.
fn define(sym: &str, name: &str, shared: bool) -> Value {
    json!({"id": format!("fn_{sym}"), "type": "func.define", "v": 1,
           "fields": {"NAME": {"sym": sym, "name": name}, "RETURNS": "int", "SHARED": shared},
           "extra": {"params": [
               {"sym": format!("{sym}_a"), "name": "a", "type": "int", "mode": "copy"},
               {"sym": format!("{sym}_b"), "name": "b", "type": "int", "mode": "copy"}]},
           "statements": {"BODY": [common::ret(Some(json!({"block": {
               "id": format!("get_{sym}_a"), "type": "var.get", "v": 1,
               "fields": {"VAR": {"ref": format!("{sym}_a")}}}})))]}})
}

/// A global `int` variable `name` (symbol `sym`, block `gl_<sym>`).
fn int_global(sym: &str, name: &str) -> Value {
    json!({"id": format!("gl_{sym}"), "type": "var.global", "v": 1,
           "fields": {"KIND": "variable", "TYPE": "int", "NAME": {"sym": sym, "name": name}},
           "inputs": {"VALUE": common::num("0")}})
}

/// A *namespace* block `name` (symbol `ns_<name>`) holding `definitions`.
fn namespace(name: &str, definitions: Vec<Value>) -> Value {
    json!({"id": format!("b_{name}"), "type": "program.namespace", "v": 1,
           "fields": {"NAME": {"sym": format!("ns_{name}"), "name": name}},
           "statements": {"DEFINITIONS": definitions}})
}

/// `use namespace <value> in this file`.
fn uses(id: &str, value: &str) -> Value {
    json!({"id": id, "type": "program.use_namespace", "v": 1, "fields": {"NS": value}})
}

/// `use namespace <value> here`.
fn here(id: &str, value: &str) -> Value {
    json!({"id": id, "type": "program.use_namespace_here", "v": 1, "fields": {"NS": value}})
}

/// `create int <name> = <value>` (block `id`).
fn create(id: &str, name: &str, value: Value) -> Value {
    let mut block = declare("int", name, Some(value));
    block["id"] = json!(id);
    block
}

fn textbook(mut document: Document) -> Document {
    document.project.options.using_namespace_std = true;
    document
}

/// The diagnostics of `code` at block `block`.
fn at<'a>(a: &'a b2c_lang::Analysis, code: &str, block: &str) -> Vec<&'a Diagnostic> {
    a.diagnostics
        .iter()
        .filter(|d| d.code.0 == code && d.primary.block.as_ref().map(b2c_ir::BlockId::as_str) == Some(block))
        .collect()
}

/// The one `B2C-E0216` at block `block`, at token `token`.
#[track_caller]
fn ambiguous<'a>(a: &'a b2c_lang::Analysis, block: &str, token: u32) -> &'a Diagnostic {
    let found = at(a, "B2C-E0216", block);
    assert_eq!(
        found.len(),
        1,
        "expected one B2C-E0216 at {block}:\n{}",
        render_all(a)
    );
    let diagnostic = found[0];
    assert_eq!(
        diagnostic.primary.part,
        Part::Tokens {
            input: String::from("VALUE"),
            start: token,
            end: token + 1
        }
    );
    assert!(at(a, "B2C-E0441", block).is_empty(), "{}", render_all(a));
    diagnostic
}

/// No `B2C-E0216` at block `block`, and one `B2C-E0441`.
#[track_caller]
fn not_ambiguous(a: &b2c_lang::Analysis, block: &str) {
    assert!(
        at(a, "B2C-E0216", block).is_empty(),
        "unexpected B2C-E0216:\n{}",
        render_all(a)
    );
    assert_eq!(at(a, "B2C-E0441", block).len(), 1, "{}", render_all(a));
}

/// With Textbook style, a user function `max` and `std::max` are both
/// found in the global namespace: `max` typed in `main` is ambiguous, and
/// the message names `::max` and `std::max`.
#[test]
fn a_user_function_and_a_standard_one_are_ambiguous_with_textbook_style() {
    let a = analyse(&textbook(doc(vec![
        main(vec![create("b_x", "x", draft("$max(1, 2)"))]),
        define("s_max", "max", false),
    ])));
    let diagnostic = ambiguous(&a, "b_x", 0);
    assert_eq!(
        diagnostic.message,
        "`max` could mean `::max` or `std::max`: both are visible here, so C++ can't tell which one you \
         mean. Write the one you mean."
    );
}

/// Without `std` nominated, only the user's `max` is found: a stored
/// `text` token is not understood, as before (the lexer would have made
/// it a reference).
#[test]
fn without_a_directive_the_user_function_is_the_only_candidate() {
    let a = analyse(&doc(vec![
        main(vec![create("b_x", "x", draft("$max(1, 2)"))]),
        define("s_max", "max", false),
    ]));
    not_ambiguous(&a, "b_x");
}

/// A *use namespace std here* block nominates `std` from its place on:
/// before it `max` is the user's, after it ambiguous.
#[test]
fn a_statement_region_makes_the_name_ambiguous_after_its_block() {
    let a = analyse(&doc(vec![
        main(vec![
            create("b_before", "x", draft("$max(1, 2)")),
            here("b_here", "::std"),
            create("b_after", "y", draft("1 + $max(1, 2)")),
        ]),
        define("s_max", "max", false),
    ]));
    not_ambiguous(&a, "b_before");
    let diagnostic = ambiguous(&a, "b_after", 2);
    assert!(
        diagnostic
            .message
            .starts_with("`max` could mean `::max` or `std::max`")
    );
}

/// A local hides every definition of its name, nominated or not.
#[test]
fn a_local_hides_every_definition() {
    let a = analyse(&textbook(doc(vec![
        main(vec![
            create("b_max", "max", common::e("1")),
            create("b_x", "x", draft("$max + 1")),
        ]),
        define("s_max", "max", false),
    ])));
    not_ambiguous(&a, "b_x");
}

/// A nominated user namespace's members are found with the global
/// namespace's: `::area` and `geo::area` are ambiguous; without the block
/// C++ finds `::area` alone.
#[test]
fn a_nominated_user_namespace_meets_the_global_namespace() {
    let program = |nominate: bool| {
        let mut blocks = vec![
            main(vec![create("b_x", "x", draft("$area(1, 2)"))]),
            define("s_area", "area", false),
            namespace("geo", vec![define("s_geo_area", "area", false)]),
        ];
        if nominate {
            blocks.push(uses("b_use", "ns_geo"));
        }
        doc(blocks)
    };
    let a = analyse(&program(true));
    let diagnostic = ambiguous(&a, "b_x", 0);
    assert_eq!(
        diagnostic.message,
        "`area` could mean `::area` or `geo::area`: both are visible here, so C++ can't tell which one \
         you mean. Write the one you mean."
    );
    not_ambiguous(&analyse(&program(false)), "b_x");
}

/// Inside namespace `geo`, its own `area` hides the global one and the
/// standard names: C++ finds `geo::area` first and stops.
#[test]
fn an_enclosing_namespace_hides_the_global_namespace() {
    let inner = json!({"id": "fn_user", "type": "func.define", "v": 1,
        "fields": {"NAME": {"sym": "s_user", "name": "user"}, "RETURNS": "int"},
        "extra": {"params": []},
        "statements": {"BODY": [create("b_x", "x", draft("$max(1, 2)")),
                                common::ret(Some(common::e("1")))]}});
    let a = analyse(&textbook(doc(vec![
        main(vec![]),
        define("s_max", "max", false),
        namespace("geo", vec![define("s_geo_max", "max", false), inner]),
    ])));
    not_ambiguous(&a, "b_x");
}

/// Three candidates are listed in order, user ones by their spelling and
/// the standard one last.
#[test]
fn every_candidate_is_named() {
    let a = analyse(&textbook(doc(vec![
        main(vec![create("b_x", "x", draft("$max(1, 2)"))]),
        define("s_max", "max", false),
        namespace("geo", vec![define("s_geo_max", "max", false)]),
        uses("b_use", "ns_geo"),
    ])));
    let diagnostic = ambiguous(&a, "b_x", 0);
    assert_eq!(
        diagnostic.message,
        "`max` could mean `::max`, `geo::max` or `std::max`: all of them are visible here, so C++ can't \
         tell which one you mean. Write the one you mean."
    );
}

/// Another module's shared definition counts like the module's own: a
/// shared `geo::count` meets `main`'s own global `count` once `geo` is
/// nominated.
#[test]
fn another_modules_shared_definition_is_a_candidate() {
    let a = analyse(&doc_modules(vec![
        (
            "main",
            vec![
                main(vec![create("b_x", "x", draft("$count + 1"))]),
                int_global("s_count", "count"),
                uses("b_use", "ns_geo"),
                namespace("geo", vec![]),
            ],
        ),
        (
            "tally",
            vec![json!({"id": "b_geo2", "type": "program.namespace", "v": 1,
                "fields": {"NAME": {"sym": "ns_geo2", "name": "geo"}},
                "statements": {"DEFINITIONS": [{"id": "gl_s_geo_count", "type": "var.global", "v": 1,
                    "fields": {"KIND": "variable", "TYPE": "int", "SHARED": true,
                               "NAME": {"sym": "s_geo_count", "name": "count"}},
                    "inputs": {"VALUE": common::num("0")}}]}})],
        ),
    ]));
    let diagnostic = ambiguous(&a, "b_x", 0);
    assert!(
        diagnostic
            .message
            .starts_with("`count` could mean `::count` or `geo::count`"),
        "{}",
        diagnostic.message
    );
}

/// A name that C++ would find nowhere unqualified but that several
/// namespaces declare (the lexer would bind one alone, as a block's menu
/// lists it): ambiguous too, since nothing says which one is meant.
#[test]
fn several_namespaces_members_that_lookup_does_not_reach_are_ambiguous() {
    let a = analyse(&doc(vec![
        main(vec![create("b_x", "x", draft("$area(1, 2)"))]),
        namespace("geo", vec![define("s_geo_area", "area", false)]),
        namespace("shapes", vec![define("s_shapes_area", "area", false)]),
    ]));
    let diagnostic = ambiguous(&a, "b_x", 0);
    assert!(
        diagnostic
            .message
            .starts_with("`area` could mean `geo::area` or `shapes::area`"),
        "{}",
        diagnostic.message
    );
}

/// A keyword, a qualified name's part or a word no one declares is not a
/// typed name: those stay `B2C-E0441`.
#[test]
fn other_text_tokens_stay_unfinished() {
    let a = analyse(&textbook(doc(vec![
        main(vec![create("b_x", "x", draft("$nothing + 1"))]),
        define("s_max", "max", false),
    ])));
    not_ambiguous(&a, "b_x");
}
