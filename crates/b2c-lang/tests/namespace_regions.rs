//! *use namespace … here* and the standard sub-namespaces, package R9a of
//! the M3 rework (W3's package S, `docs/plans/m3-contracts/w3-modules.md`
//! §1.4, §5.2 S; 06 §6.14.1, §6.14.3, §6.14.5): a statement block opens a
//! region from its place to the end of its statement list, where its
//! namespace is nominated; `B2C-I0523` on a block that another region, a
//! file block or Textbook style already covers, or that is inside its own
//! namespace; `B2C-E0703` for `std::numbers`, `std::ranges` and
//! `std::views` before C++20; names written plainly or short only inside
//! the region; regions inside regions; and how a region combines with *use
//! namespace … in this file* and Textbook style.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::needless_pass_by_value,
    clippy::print_stderr
)]

mod common;

use b2c_ir::Severity;
use b2c_ir::ids::{BlockId, ModuleId, SymbolId};
use b2c_ir::sast::{CppStandard, StmtKind, UsedNamespace};
use b2c_ir::spelling::{Region, Spelling};
use b2c_ir::std_namespaces::StdNamespace;
use b2c_model::Document;
use common::{analyse, analyze, assert_clean, assert_codes, codes, doc, if_then, main, only, print};
use serde_json::{Value, json};

/// `use namespace <value> here` (block `id`).
fn here(id: &str, value: &str) -> Value {
    json!({"id": id, "type": "program.use_namespace_here", "v": 1, "fields": {"NS": value}})
}

/// `use namespace <value> in this file` (block `id`).
fn uses(id: &str, value: &str) -> Value {
    json!({"id": id, "type": "program.use_namespace", "v": 1, "fields": {"NS": value}})
}

/// A global `int` variable (block `gl_<sym>`) starting at 0.
fn int_global(sym: &str, name: &str) -> Value {
    json!({"id": format!("gl_{sym}"), "type": "var.global", "v": 1,
           "fields": {"KIND": "variable", "TYPE": "int", "NAME": {"sym": sym, "name": name}},
           "inputs": {"VALUE": common::num("0")}})
}

/// Reads the variable or global `sym` (block `id`).
fn read_at(id: &str, sym: &str) -> Value {
    json!({"block": {"id": id, "type": "var.get", "v": 1, "fields": {"VAR": {"ref": sym}}}})
}

/// `print` (block `id`) of `items`.
fn print_at(id: &str, items: Vec<Value>) -> Value {
    let mut block = print(items);
    block["id"] = json!(id);
    block
}

/// A call (block `id`) of the function `sym`, without arguments, as a value.
fn call_at(id: &str, sym: &str) -> Value {
    json!({"block": {"id": id, "type": "func.call", "v": 1, "fields": {"FUNC": {"ref": sym}},
                     "extra": {"argCount": 0}}})
}

/// `define <name>` (block `fn_<sym>`) giving `int`, its body `body` then
/// `return 1`.
fn define(sym: &str, name: &str, mut body: Vec<Value>) -> Value {
    body.push(common::ret(Some(common::num("1"))));
    json!({"id": format!("fn_{sym}"), "type": "func.define", "v": 1,
           "fields": {"NAME": {"sym": sym, "name": name}, "RETURNS": "int"},
           "extra": {"params": []}, "statements": {"BODY": body}})
}

/// A *namespace* block `name` (symbol `ns_<name>`) holding `definitions`.
fn namespace(name: &str, definitions: Vec<Value>) -> Value {
    json!({"id": format!("b_{name}"), "type": "program.namespace", "v": 1,
           "fields": {"NAME": {"sym": format!("ns_{name}"), "name": name}},
           "statements": {"DEFINITIONS": definitions}})
}

fn block(id: &str) -> BlockId {
    BlockId::new(id).unwrap()
}

fn spelled(a: &b2c_lang::Analysis, block_id: &str, sym: &str) -> Spelling {
    a.program
        .spellings
        .reference(&block(block_id), &SymbolId::new(sym).unwrap())
}

fn region<'a>(a: &'a b2c_lang::Analysis, id: &str) -> &'a Region {
    a.program
        .spellings
        .regions
        .get(&block(id))
        .unwrap_or_else(|| panic!("no region for {id}: {:?}", a.program.spellings.regions))
}

/// `document` for the C++ standard `standard`.
fn for_standard(mut document: Document, standard: CppStandard) -> Document {
    document.project.language.standard = standard;
    document
}

fn with_textbook_style(mut document: Document) -> Document {
    document.project.options.using_namespace_std = true;
    document
}

/// The *use namespace … here* statements of `main`'s body, in order, at
/// any depth.
fn statement_directives(a: &b2c_lang::Analysis) -> Vec<UsedNamespace> {
    fn walk(list: &b2c_ir::sast::Block, out: &mut Vec<UsedNamespace>) {
        for stmt in &list.stmts {
            if let StmtKind::UsingNamespace { namespace } = &stmt.kind {
                out.push(namespace.clone());
            }
            if let StmtKind::If { branches, else_body } = &stmt.kind {
                for branch in branches {
                    walk(&branch.body, out);
                }
                if let Some(body) = else_body {
                    walk(body, out);
                }
            }
        }
    }
    let mut out = Vec::new();
    for item in &a.program.modules[0].items {
        if let b2c_ir::sast::ItemKind::Main(def) = &item.kind {
            walk(&def.body, &mut out);
        }
    }
    out
}

/// The program of the region cases: a global `count` and a function `max`
/// that `std` declares too, read and called before a *use namespace std
/// here* block in `main`, after it, and in an `if` after it.
fn count_and_max(main_body: Vec<Value>) -> Document {
    doc(vec![
        main(main_body),
        int_global("t_count", "count"),
        define("t_max", "max", vec![]),
    ])
}

/// 06 §6.14.1, §6.14.3 rule 3: a statement block nominates its namespace
/// from its place to the end of its statement list, nested lists included.
/// Before it, `count` and `max` are plain; in the region they are `::count`
/// and `::max()`, also inside the `if` after it. The statement is in the
/// program, its directive written, and `cout` is short in its region.
#[test]
fn a_region_runs_from_the_block_to_the_end_of_its_list() {
    let a = analyse(&count_and_max(vec![
        print_at(
            "p_before",
            vec![read_at("r_before", "t_count"), call_at("c_before", "t_max")],
        ),
        here("b_here", "::std"),
        print_at(
            "p_after",
            vec![read_at("r_after", "t_count"), call_at("c_after", "t_max")],
        ),
        if_then(
            json!({"block": {"id": "b_true", "type": "logic.boolean", "v": 1, "fields": {"VALUE": "true"}}}),
            vec![print_at("p_nested", vec![read_at("r_nested", "t_count")])],
        ),
    ]));
    assert_clean(&a);
    assert_eq!(spelled(&a, "r_before", "t_count"), Spelling::Plain);
    assert_eq!(spelled(&a, "c_before", "t_max"), Spelling::Plain);
    assert_eq!(spelled(&a, "r_after", "t_count"), Spelling::Global);
    assert_eq!(spelled(&a, "c_after", "t_max"), Spelling::Global);
    assert_eq!(spelled(&a, "r_nested", "t_count"), Spelling::Global);
    assert_eq!(
        statement_directives(&a),
        [UsedNamespace::Standard(StdNamespace::Std)]
    );
    let region = region(&a, "b_here");
    assert!(region.written);
    let short = region.short.as_ref().unwrap();
    assert!(short.std.contains("cout") && short.std.contains("string"));
    assert!(!short.std.contains("count") && !short.std.contains("max"));
    // No file directive: the file writes nothing short.
    let module = ModuleId::new("mod_0").unwrap();
    assert!(!a.program.spellings.short_standard.contains_key(&module));
}

/// A region ends with its statement list: a block inside the `if` covers
/// only the rest of the `if`'s list, not what follows the `if`.
#[test]
fn a_region_inside_a_nested_list_ends_with_it() {
    let a = analyse(&count_and_max(vec![
        if_then(
            json!({"block": {"id": "b_true", "type": "logic.boolean", "v": 1, "fields": {"VALUE": "true"}}}),
            vec![
                here("b_here", "::std"),
                print_at("p_inside", vec![read_at("r_inside", "t_count")]),
            ],
        ),
        print_at("p_after", vec![read_at("r_after", "t_count")]),
    ]));
    assert_clean(&a);
    assert_eq!(spelled(&a, "r_inside", "t_count"), Spelling::Global);
    assert_eq!(spelled(&a, "r_after", "t_count"), Spelling::Plain);
}

/// 06 §6.14.3 rule 5: a statement block inside the region of an earlier
/// one for the same namespace, a second one in the same list, one under a
/// file block and one under Textbook style write nothing and are
/// `B2C-I0523`, naming the source in effect (the outermost region's
/// block).
#[test]
fn i0523_inside_another_region() {
    let a = analyze(&count_and_max(vec![
        here("b_outer", "::std"),
        here("b_again", "::std"),
        if_then(
            json!({"block": {"id": "b_true", "type": "logic.boolean", "v": 1, "fields": {"VALUE": "true"}}}),
            vec![here("b_inner", "::std")],
        ),
        print(vec![common::num("1")]),
    ]));
    assert_codes(&a, &["B2C-I0523", "B2C-I0523"]);
    let flagged: Vec<&str> = a
        .diagnostics
        .iter()
        .map(|d| d.primary.block.as_ref().unwrap().as_str())
        .collect();
    assert!(
        flagged.contains(&"b_again") && flagged.contains(&"b_inner"),
        "{flagged:?}"
    );
    for diagnostic in &a.diagnostics {
        assert_eq!(diagnostic.severity, Severity::Info);
        assert_eq!(
            diagnostic.message,
            "`std` is already in use here through another 'use namespace' block. This block changes nothing."
        );
        assert_eq!(
            diagnostic.related[0].location.block,
            Some(block("b_outer")),
            "{diagnostic:?}"
        );
    }
    assert!(region(&a, "b_outer").written);
    assert!(!region(&a, "b_again").written);
    assert!(!region(&a, "b_inner").written);
    assert!(region(&a, "b_inner").short.is_none());

    // Under a file block.
    let a = analyze(&doc(vec![
        main(vec![here("b_here", "::std"), print(vec![common::num("1")])]),
        uses("b_file", "::std"),
    ]));
    assert_codes(&a, &["B2C-I0523"]);
    assert_eq!(
        only(&a, "B2C-I0523").message,
        "`std` is already in use in this file through a 'use namespace … in this file' block. This block changes nothing."
    );
    assert!(!region(&a, "b_here").written);

    // Under Textbook style, in a file that includes a standard header.
    let a = analyze(&with_textbook_style(doc(vec![main(vec![
        here("b_here", "::std"),
        print(vec![common::num("1")]),
    ])])));
    assert_codes(&a, &["B2C-I0523"]);
    assert!(only(&a, "B2C-I0523").message.contains("Textbook style"));
    assert!(!region(&a, "b_here").written);
}

/// `use namespace [geo] here` in a function inside `geo` writes nothing:
/// `geo`'s names are already in use there (06 §6.14.3 rule 5).
#[test]
fn i0523_inside_its_own_namespace() {
    let a = analyze(&doc(vec![
        main(vec![]),
        namespace(
            "geo",
            vec![define("t_area", "area", vec![here("b_here", "ns_geo")])],
        ),
    ]));
    assert_codes(&a, &["B2C-I0523"]);
    assert_eq!(
        only(&a, "B2C-I0523").message,
        "This block is inside the namespace `geo`, whose names are already in use here. This block changes nothing."
    );
    assert!(!region(&a, "b_here").written);
}

/// 06 §6.14.3 rule 6: `std::numbers`, `std::ranges` and `std::views` need
/// C++20 (`B2C-E0703`), in a statement block and in a file block; the
/// other sub-namespaces are fine in C++17.
#[test]
fn e0703_for_cpp20_namespaces_in_cpp17() {
    for value in ["::std::ranges", "::std::views", "::std::numbers"] {
        let blocks = || {
            vec![
                main(vec![here("b_here", value), print(vec![common::num("1")])]),
                uses("b_file", value),
            ]
        };
        let a = analyze(&for_standard(doc(blocks()), CppStandard::Cpp17));
        assert_codes(&a, &["B2C-E0703", "B2C-E0703"]);
        let name = value.trim_start_matches("::");
        assert!(
            a.diagnostics.iter().all(|d| d.message
                == format!(
                    "`{name}` needs C++20 or newer, and this project is for C++17. Choose C++20 or newer in the \
                     project settings, or another namespace."
                )),
            "{:#?}",
            a.diagnostics
        );
        // C++20 has them (the file block covers the statement block).
        let a = analyze(&for_standard(doc(blocks()), CppStandard::Cpp20));
        assert_codes(&a, &["B2C-I0523"]);
    }
    for value in ["::std::chrono", "::std::this_thread", "::std::filesystem"] {
        let a = analyze(&for_standard(
            doc(vec![main(vec![
                here("b_here", value),
                print(vec![common::num("1")]),
            ])]),
            CppStandard::Cpp17,
        ));
        assert_clean(&a);
    }
    // A closed name that is not on the list is a namespace that does not
    // exist.
    let a = analyze(&doc(vec![main(vec![here("b_here", "::std::literals")])]));
    assert_codes(&a, &["B2C-E0201"]);
}

/// Names a standard sub-namespace declares (the standard-name table):
/// in a `std::chrono` region, a global `seconds` is `::seconds`, plain
/// outside it; a struct named `duration` used there is `B2C-E0215`, and
/// not when it is used only outside.
#[test]
fn a_sub_namespace_region_qualifies_the_names_it_declares() {
    let a = analyse(&doc(vec![
        main(vec![
            print_at("p_before", vec![read_at("r_before", "t_seconds")]),
            here("b_chrono", "::std::chrono"),
            print_at("p_after", vec![read_at("r_after", "t_seconds")]),
        ]),
        int_global("t_seconds", "seconds"),
    ]));
    assert_clean(&a);
    assert_eq!(spelled(&a, "r_before", "t_seconds"), Spelling::Plain);
    assert_eq!(spelled(&a, "r_after", "t_seconds"), Spelling::Global);
    let short = region(&a, "b_chrono").short.clone().unwrap();
    assert!(short.std.is_empty(), "{:?}", short.std);
    let chrono = &short.sub[&StdNamespace::Chrono];
    assert!(chrono.contains("duration") && chrono.contains("steady_clock"));
    // The program's `seconds` (rule 1) and C's `abs` (rule 2).
    assert!(!chrono.contains("seconds") && !chrono.contains("abs"));

    let duration = json!({"id": "b_struct", "type": "type.struct", "v": 1,
        "fields": {"NAME": {"sym": "t_duration", "name": "duration"}, "COMPARABLE": false,
                   "PRINTABLE": false, "SHARED": false},
        "extra": {"fields": [{"sym": "t_duration_x", "name": "x", "type": "int"}]}});
    let local = |id: &str| {
        json!({"id": id, "type": "var.declare", "v": 1,
               "fields": {"CONST": false, "TYPE": {"ref": "t_duration"}, "NAME": {"sym": format!("l_{id}"), "name": id}}})
    };
    let a = analyze(&doc(vec![
        main(vec![
            local("before"),
            here("b_chrono", "::std::chrono"),
            local("after"),
        ]),
        duration.clone(),
    ]));
    assert_codes(&a, &["B2C-E0215"]);
    let a = analyze(&doc(vec![main(vec![local("before")]), duration]));
    assert_clean(&a);
}

/// Regions inside regions: an outer `std::filesystem` region and an inner
/// `std` one; the inner region writes both namespaces' names short, the
/// outer only `std::filesystem`'s. 06 §6.14.5 rule 3: a name both declare
/// (`copy`, `begin`) is short in neither in the inner region; rule 2: a
/// name the standard headers declare in the global namespace too
/// (`remove`) is never short for `std::filesystem`.
#[test]
fn nested_regions_add_up() {
    let a = analyse(&doc(vec![main(vec![
        here("b_fs", "::std::filesystem"),
        if_then(
            json!({"block": {"id": "b_true", "type": "logic.boolean", "v": 1, "fields": {"VALUE": "true"}}}),
            vec![here("b_std", "::std"), print(vec![common::num("1")])],
        ),
    ])]));
    assert_clean(&a);
    let outer = region(&a, "b_fs").short.clone().unwrap();
    assert!(outer.std.is_empty());
    let fs = &outer.sub[&StdNamespace::Filesystem];
    assert!(fs.contains("copy") && fs.contains("exists"));
    assert!(!fs.contains("remove") && !fs.contains("rename"));
    let inner = region(&a, "b_std").short.clone().unwrap();
    assert!(inner.std.contains("cout"));
    assert!(inner.sub[&StdNamespace::Filesystem].contains("exists"));
    for both in ["copy", "begin", "swap", "remove"] {
        assert!(!inner.std.contains(both), "{both}");
        assert!(!inner.sub[&StdNamespace::Filesystem].contains(both), "{both}");
    }
}

/// A region and a file block for different namespaces add up too: under
/// *use namespace std in this file*, a `std::chrono` region keeps `abs`
/// out of both tables, while the file's own table, outside any region,
/// still has it.
#[test]
fn a_region_under_a_file_directive() {
    let a = analyse(&doc(vec![
        main(vec![
            here("b_chrono", "::std::chrono"),
            print(vec![common::num("1")]),
        ]),
        uses("b_file", "::std"),
    ]));
    assert_clean(&a);
    let module = ModuleId::new("mod_0").unwrap();
    assert!(a.program.spellings.short_standard[&module].contains("abs"));
    let inner = region(&a, "b_chrono").short.clone().unwrap();
    assert!(!inner.std.contains("abs") && inner.std.contains("cout"));
    assert!(!inner.sub[&StdNamespace::Chrono].contains("abs"));
}

/// A file block may name a standard sub-namespace too: its directive is
/// written after `std`'s, it adds its header, which counts as a standard
/// header the `.cpp` includes, and its names are written short in the
/// file.
#[test]
fn a_file_block_names_a_sub_namespace() {
    let a = analyse(&doc(vec![
        main(vec![print(vec![common::num("1")])]),
        uses("b_file", "::std::this_thread"),
    ]));
    assert_clean(&a);
    let module = ModuleId::new("mod_0").unwrap();
    let directives = &a.program.spellings.directives[&module];
    assert_eq!(directives.sub, [(StdNamespace::ThisThread, block("b_file"))]);
    assert!(directives.standard_header);
    assert!(a.program.spellings.short_sub[&module][&StdNamespace::ThisThread].contains("sleep_for"));
}

/// A statement block naming a user namespace: `geo::area()` before it,
/// `area()` after it; `geo`, which no header declares, is declared empty
/// first, and the block is recorded with `Directives::here`.
#[test]
fn a_region_of_a_user_namespace() {
    let a = analyse(&doc(vec![
        main(vec![
            print_at("p_before", vec![call_at("c_before", "t_area")]),
            here("b_geo", "ns_geo"),
            print_at("p_after", vec![call_at("c_after", "t_area")]),
        ]),
        namespace("geo", vec![define("t_area", "area", vec![])]),
    ]));
    assert_clean(&a);
    assert_eq!(spelled(&a, "c_before", "t_area"), Spelling::Qualified);
    assert_eq!(spelled(&a, "c_after", "t_area"), Spelling::Plain);
    let module = ModuleId::new("mod_0").unwrap();
    let directives = &a.program.spellings.directives[&module];
    let geo = SymbolId::new("ns_geo").unwrap();
    assert_eq!(directives.here, [(geo.clone(), block("b_geo"))]);
    assert_eq!(directives.declare_empty, [geo]);
    assert!(directives.user.is_empty());
    assert!(region(&a, "b_geo").written);
}

/// Textbook style and a region: with Textbook style on, a `std` region in
/// a file that includes a standard header changes nothing, and a
/// `std::chrono` one is written as usual; the names in it are spelled for
/// both.
#[test]
fn a_region_under_textbook_style() {
    let a = analyze(&with_textbook_style(count_and_max(vec![
        print_at("p_before", vec![read_at("r_before", "t_count")]),
        here("b_chrono", "::std::chrono"),
        print_at("p_after", vec![read_at("r_after", "t_count")]),
    ])));
    assert_clean(&a);
    // `std` nominates `count` everywhere in the file.
    assert_eq!(spelled(&a, "r_before", "t_count"), Spelling::Global);
    assert_eq!(spelled(&a, "r_after", "t_count"), Spelling::Global);
    let short = region(&a, "b_chrono").short.clone().unwrap();
    assert!(short.std.contains("cout"));
    assert!(short.sub.contains_key(&StdNamespace::Chrono));
    assert!(codes(&a).is_empty());
}
