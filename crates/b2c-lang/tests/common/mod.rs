//! Builders for test documents.
//!
//! Statement helpers return a block as JSON; reporter helpers and [`e`]
//! return an *input* (`{"block": …}` or `{"expr": …}`), ready to plug into
//! another block. Symbols are named `sym_<name>`, so the slot tokenizer can
//! refer to a variable `x` as `sym_x`.

#![allow(dead_code, clippy::needless_pass_by_value)] // shared by several test crates

pub(crate) mod gxx;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use b2c_ir::diag::{Diagnostic, Part, Severity};
use b2c_ir::sig::{BlockSig, InputSig, PartName, SigTable, TypePattern, TypeVar};
use b2c_ir::types::TypeClass;
use b2c_lang::{Analysis, analyze_checked_with, analyze_with};
use b2c_model::{Block, Document, Input};
use serde_json::{Value, json};

thread_local! {
    static NEXT_ID: Cell<usize> = const { Cell::new(0) };
}

/// A fresh block ID (unique within a test thread).
pub(crate) fn id() -> String {
    NEXT_ID.with(|n| {
        n.set(n.get() + 1);
        format!("b{:04}", n.get())
    })
}

/// Restarts block IDs (for snapshot tests that need stable IDs).
pub(crate) fn reset_ids() {
    NEXT_ID.with(|n| n.set(0));
}

pub(crate) fn sym(name: &str) -> String {
    format!("sym_{name}")
}

fn decl(name: &str) -> Value {
    json!({"sym": sym(name), "name": name})
}

fn reference(name: &str) -> Value {
    json!({"ref": sym(name)})
}

fn numbered(prefix: &str, items: Vec<Value>) -> serde_json::Map<String, Value> {
    items
        .into_iter()
        .enumerate()
        .map(|(i, v)| (format!("{prefix}{i}"), v))
        .collect()
}

// --- Documents -----------------------------------------------------------------

/// A document with one module holding these top-level blocks.
pub(crate) fn doc(blocks: Vec<Value>) -> Document {
    doc_modules(vec![("main", blocks)])
}

/// A document with several modules.
pub(crate) fn doc_modules(modules: Vec<(&str, Vec<Value>)>) -> Document {
    let modules: Vec<Value> = modules
        .into_iter()
        .enumerate()
        .map(|(i, (name, blocks))| json!({"id": format!("mod_{i}"), "name": name, "workspace": {"blocks": blocks}}))
        .collect();
    serde_json::from_value(json!({
        "format": "blocks2cpp/project",
        "formatVersion": 1,
        "generator": {"app": "0.1.0", "catalog": "1.0.0"},
        "project": {"id": "prj_test", "name": "Test", "language": {"standard": "c++20"}},
        "modules": modules
    }))
    .expect("test document")
}

// --- Project files ---------------------------------------------------------------

/// The repository root.
pub(crate) fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The `.b2c` files of a folder of the repository, sorted by name.
pub(crate) fn project_files(folder: &str) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(repo_root().join(folder))
        .unwrap_or_else(|e| panic!("{folder}: {e}"))
        .map(|entry| entry.expect("folder entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "b2c"))
        .collect();
    paths.sort();
    paths
}

/// A file's name, for messages.
pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A document as the build analyses it: loaded by the real loader and
/// completed by the resolve stage, which must accept it.
pub(crate) fn resolved(bytes: &[u8], what: &str) -> Document {
    let loaded = b2c_model::load(bytes).unwrap_or_else(|e| panic!("{what} does not load: {e:?}"));
    let (document, diagnostics) = b2c_catalog::resolve(&loaded, b2c_catalog::core_catalog());
    assert!(diagnostics.is_empty(), "{what} does not resolve: {diagnostics:?}");
    document
}

/// Every example project (`examples/*.b2c`): its file name and the resolved document.
pub(crate) fn resolved_examples() -> Vec<(String, Document)> {
    let examples: Vec<(String, Document)> = project_files("examples")
        .into_iter()
        .map(|path| {
            let name = file_name(&path);
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
            let document = resolved(&bytes, &name);
            (name, document)
        })
        .collect();
    assert!(
        examples.len() >= 15,
        "expected the M1 examples, found {}",
        examples.len()
    );
    examples
}

/// One example, resolved.
pub(crate) fn resolved_example(name: &str) -> Document {
    let path = repo_root().join("examples").join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    resolved(&bytes, name)
}

/// Every block of a document with the index of its module and whether it
/// is a top-level block, parents before children.
pub(crate) fn all_blocks(document: &Document) -> Vec<(usize, bool, &Block)> {
    let mut found = Vec::new();
    for (index, module) in document.modules.iter().enumerate() {
        let mut stack: Vec<(&Block, bool)> =
            module.workspace.blocks.iter().rev().map(|b| (b, true)).collect();
        while let Some((block, top)) = stack.pop() {
            found.push((index, top, block));
            let mut children: Vec<&Block> = Vec::new();
            for list in block.statements.values() {
                children.extend(list);
            }
            for input in block.inputs.values() {
                if let Input::Block(nested) = input {
                    children.push(&nested.block);
                }
            }
            stack.extend(children.into_iter().rev().map(|b| (b, false)));
        }
    }
    found
}

/// Analyses a document with the catalog's signatures
/// (`b2c_catalog::Catalog::sigs`), as the build and the editor's preview
/// do, but without the catalog's findings.
pub(crate) fn analyze(document: &Document) -> Analysis {
    analyze_with(document, b2c_catalog::core_catalog().sigs())
}

/// `b2c_lang::analyze_checked_with` with the catalog's signatures, as the
/// build and the editor's preview run it.
pub(crate) fn analyze_checked(
    document: &Document,
    catalog: &[Diagnostic],
    unchecked: &BTreeSet<b2c_ir::BlockId>,
) -> Analysis {
    analyze_checked_with(document, catalog, unchecked, b2c_catalog::core_catalog().sigs())
}

/// Analyses a program whose `main` holds these statements (see
/// [`analyse`]).
pub(crate) fn run_main(body: Vec<Value>) -> Analysis {
    analyse(&doc(vec![main(body)]))
}

/// Analyses a program with these top-level blocks (see [`analyse`]).
pub(crate) fn run(blocks: Vec<Value>) -> Analysis {
    analyse(&doc(blocks))
}

// --- Signatures --------------------------------------------------------------------

fn pattern(text: &str) -> TypePattern {
    TypePattern::parse(text).expect("pattern")
}

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

/// A value input of class `any` with this pattern.
fn any_input(text: &str, assign: bool) -> InputSig {
    InputSig {
        check: TypeClass::Any,
        pattern: Some(pattern(text)),
        assign,
    }
}

/// The patterns slots.md §5 gives M2's blocks, as `b2c-catalog` builds them
/// into its signature table, without headers (which change no
/// diagnostic): `create` and `set` bind `T` of class `value`, call
/// arguments expect their parameters (`param:FUNC`) and `return` the
/// result (`result`).
pub(crate) fn m2_sigs() -> SigTable {
    let t = TypeVar::new("T").expect("variable");
    let mut table = SigTable::empty();
    table.insert(
        "var.declare",
        BlockSig {
            vars: BTreeMap::from([(t.clone(), TypeClass::Value)]),
            fields: BTreeMap::from([("TYPE".into(), pattern("T")), ("NAME".into(), pattern("T"))]),
            inputs: BTreeMap::from([("VALUE".into(), any_input("T", false))]),
            order: vec![
                PartName::Field("TYPE".into()),
                PartName::Field("NAME".into()),
                PartName::Input("VALUE".into()),
            ],
            symbol_decls: names(&["NAME"]),
            ..BlockSig::default()
        },
    );
    table.insert(
        "var.set",
        BlockSig {
            vars: BTreeMap::from([(t, TypeClass::Value)]),
            fields: BTreeMap::from([("VAR".into(), pattern("T"))]),
            inputs: BTreeMap::from([("VALUE".into(), any_input("T", true))]),
            order: vec![PartName::Field("VAR".into()), PartName::Input("VALUE".into())],
            symbol_refs: names(&["VAR"]),
            ..BlockSig::default()
        },
    );
    let call = BlockSig {
        inputs: BTreeMap::from([("ARG".into(), any_input("param:FUNC", false))]),
        order: vec![PartName::Input("ARG".into())],
        repeated: names(&["ARG"]),
        ..BlockSig::default()
    };
    table.insert(
        "func.call",
        BlockSig {
            output: Some(pattern("symbol:FUNC")),
            ..call.clone()
        },
    );
    table.insert("func.call_stmt", call);
    table.insert(
        "func.return",
        BlockSig {
            inputs: BTreeMap::from([("VALUE".into(), any_input("result", false))]),
            order: vec![PartName::Input("VALUE".into())],
            ..BlockSig::default()
        },
    );
    table
}

/// The blocks that came after M2 (w2.md §1), which slots.md §5 gives no
/// pattern. An entry ending in `.` is a family that is all W2's; any other
/// is one block ID, for the families M2 already had blocks in (`text.`,
/// `math.`, `io.`): a prefix there would take M2's own blocks out of the
/// comparison and the record. Each W2 package adds its blocks here, at the
/// end of the list (C1 and D after B), and then regenerates the record of
/// M2's rules (`props__m2_documents…snap`), which leaves out every document
/// with one of them.
pub(crate) const AFTER_M2: &[&str] = &[
    // Package A: collections.
    "coll.",
    // Package B: text, input and output, math and errors.
    "error.message",
    "error.rethrow",
    "error.throw",
    "error.try",
    "io.decimals",
    "math.abs",
    "math.clamp",
    "math.fn",
    "math.fn_two",
    "math.minmax",
    "math.random_real",
    "text.as_text",
    "text.case",
    "text.find",
    "text.length",
    "text.letter",
    "text.part",
    "text.replace",
    "text.split",
    "text.to_number",
    "text.trim",
    // Package C1: structs and enums.
    "type.",
    // Package D: control, program and files.
    "control.do_while",
    "control.fallthrough",
    "control.switch",
    "control.wait",
    "file.",
    // Package C2: functions and globals.
    "var.global",
    "var.flip",
    // Package S: the if-time sweep (package D's rows; its file blocks are
    // under `file.` above).
    "program.check",
    "program.use_header",
    // W3's package N1: the namespace blocks (w3-modules.md §5.1).
    "program.namespace",
    "program.use_namespace",
    // R9a, the namespace part of W3's package S (w3-modules.md §5.2).
    "program.use_namespace_here",
    // R9b, the rest of W3's package S (modules.md §7.3).
    "program.use_module",
];

/// Whether `block_type` came after M2 ([`AFTER_M2`]).
pub(crate) fn after_m2(block_type: &str) -> bool {
    AFTER_M2.iter().any(|entry| {
        if entry.ends_with('.') {
            block_type.starts_with(entry)
        } else {
            block_type == *entry
        }
    })
}

/// Analyses a document with the catalog's signatures ([`analyze`]) and
/// again with the patterns slots.md §5 gives M2's blocks ([`m2_sigs`]),
/// checks that both give the same diagnostics, program (but for the items'
/// catalog headers, which change no diagnostic and which slots.md §5's
/// patterns do not give), block types and slot types, and returns the
/// analysis with the catalog's signatures. W2's blocks ([`AFTER_M2`], w2.md
/// §1) have no slots.md §5 pattern, so both analyses take the catalog's
/// signatures for them, headers and all: the headers are taken off both
/// programs before they are compared.
///
/// M2's own rules for these blocks went in M3's first wave (types.md §8.3);
/// `props.rs` holds the catalog's table to a record of what they gave.
#[track_caller]
pub(crate) fn analyse(document: &Document) -> Analysis {
    let catalog = analyze(document);
    let mut contract_sigs = m2_sigs();
    for (block_type, sig) in b2c_catalog::core_catalog().sigs().iter() {
        if after_m2(block_type) {
            contract_sigs.insert(block_type, sig.clone());
        }
    }
    let contract = analyze_with(document, &contract_sigs);
    assert_eq!(
        render_all(&contract),
        render_all(&catalog),
        "the catalog's signatures and slots.md §5's give different diagnostics"
    );
    assert!(
        without_headers(&catalog) == without_headers(&contract),
        "the catalog's signatures and slots.md §5's give different programs"
    );
    assert_eq!(catalog.block_types(), contract.block_types());
    assert_eq!(catalog.slot_types(), contract.slot_types());
    catalog
}

/// The analysis's program without the items' catalog headers, which only the
/// catalog's table fills.
pub(crate) fn without_headers(a: &Analysis) -> b2c_ir::sast::Program {
    let mut program = a.program.clone();
    for item in program.modules.iter_mut().flat_map(|module| &mut module.items) {
        item.headers = b2c_ir::headers::ItemHeaders::default();
    }
    program
}

// --- Assertions ----------------------------------------------------------------

/// Renders a diagnostic on one line, for failure messages and snapshots.
pub(crate) fn render(d: &Diagnostic) -> String {
    let part = match &d.primary.part {
        Part::Whole => String::new(),
        Part::Field { name } => format!(" field {name}"),
        Part::Input { name } => format!(" input {name}"),
        Part::Tokens { input, start, end } => format!(" {input}[{start}..{end}]"),
    };
    let block = d.primary.block.as_ref().map_or("project", |b| b.as_str());
    let severity = match d.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    };
    format!("{severity} {} at {block}{part}: {}", d.code.0, d.message)
}

pub(crate) fn render_all(a: &Analysis) -> String {
    a.diagnostics.iter().map(render).collect::<Vec<_>>().join("\n")
}

/// The diagnostic codes, in order.
pub(crate) fn codes(a: &Analysis) -> Vec<String> {
    a.diagnostics.iter().map(|d| d.code.0.clone()).collect()
}

/// Asserts that there are no diagnostics at all.
#[track_caller]
pub(crate) fn assert_clean(a: &Analysis) {
    assert!(
        a.diagnostics.is_empty(),
        "unexpected diagnostics:\n{}",
        render_all(a)
    );
}

/// Asserts the exact list of codes (in order).
#[track_caller]
pub(crate) fn assert_codes(a: &Analysis, expected: &[&str]) {
    let actual = codes(a);
    assert_eq!(actual, expected, "diagnostics:\n{}", render_all(a));
}

/// The only diagnostic with this code.
#[track_caller]
pub(crate) fn only<'a>(a: &'a Analysis, code: &str) -> &'a Diagnostic {
    let found: Vec<&Diagnostic> = a.diagnostics.iter().filter(|d| d.code.0 == code).collect();
    assert_eq!(found.len(), 1, "expected one {code}:\n{}", render_all(a));
    found[0]
}

/// The statements of `main` (first item named main) as JSON, for structural checks.
pub(crate) fn main_json(a: &Analysis) -> Value {
    let program = serde_json::to_value(&a.program).expect("serialise");
    for item in program["modules"][0]["items"].as_array().expect("items") {
        if let Some(main) = item["kind"].get("main") {
            return main["body"]["stmts"].clone();
        }
    }
    panic!("no main in program")
}

// --- Expression slots ----------------------------------------------------------

/// Tokenises a compact notation into slot tokens: identifiers are refs to
/// `sym_<name>`, `$word` is a text token, `true`/`false`/other keywords in
/// `KEYWORDS` are keyword tokens, `and`/`or`/`not` are operators, `"…"` is a
/// string, `'c'` a character.
pub(crate) fn tokens(src: &str) -> Vec<Value> {
    const KEYWORDS: &[&str] = &["true", "false", "nullptr", "this"];
    const TWO_CHAR: &[&str] = &[
        "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "++", "--", "+=", "->", "::",
    ];
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric()
                    || chars[i] == '.'
                    || chars[i] == '\''
                    || ((chars[i] == '-' || chars[i] == '+') && matches!(chars[i - 1], 'e' | 'E')))
            {
                i += 1;
            }
            out.push(json!({"num": chars[start..i].iter().collect::<String>()}));
        } else if c.is_ascii_alphabetic() || c == '$' || c == '_' {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            out.push(if KEYWORDS.contains(&word.as_str()) {
                json!({"kw": word})
            } else if ["and", "or", "not"].contains(&word.as_str()) {
                json!({"op": word})
            } else if let Some(text) = word.strip_prefix('$') {
                json!({"text": text})
            } else {
                json!({"ref": sym(&word)})
            });
        } else if c == '"' {
            let start = i + 1;
            i = start;
            while chars[i] != '"' {
                i += 1;
            }
            out.push(json!({"str": chars[start..i].iter().collect::<String>()}));
            i += 1;
        } else if c == '\'' {
            let start = i + 1;
            i = start;
            while chars[i] != '\'' {
                i += 1;
            }
            out.push(json!({"chr": chars[start..i].iter().collect::<String>()}));
            i += 1;
        } else {
            let two: String = chars[i..(i + 2).min(chars.len())].iter().collect();
            if TWO_CHAR.contains(&two.as_str()) {
                out.push(json!({"op": two}));
                i += 2;
            } else {
                out.push(json!({"op": c.to_string()}));
                i += 1;
            }
        }
    }
    out
}

/// An expression-slot input.
pub(crate) fn e(src: &str) -> Value {
    json!({"expr": tokens(src)})
}

/// An expression-slot input holding one `num` token exactly as typed, the
/// way the editor saves an edited number (`{"num": "-1"}`, spec §3.4).
pub(crate) fn typed_num(text: &str) -> Value {
    json!({"expr": [{"num": text}]})
}

/// A draft expression-slot input.
pub(crate) fn draft(src: &str) -> Value {
    json!({"expr": tokens(src), "draft": true})
}

/// An input holding a nested block.
pub(crate) fn input(block: Value) -> Value {
    json!({"block": block})
}

// --- Top-level blocks ----------------------------------------------------------

/// `when program starts` with ID `main`.
pub(crate) fn main(body: Vec<Value>) -> Value {
    json!({"id": "main", "type": "program.main", "v": 1, "statements": {"BODY": body}})
}

/// `define <name>(params) returns <ret>`; params are `(name, type, mode)`.
pub(crate) fn func(name: &str, ret: &str, params: &[(&str, &str, &str)], body: Vec<Value>) -> Value {
    let params: Vec<Value> = params
        .iter()
        .map(|(p, ty, mode)| json!({"sym": sym(p), "name": p, "type": ty, "mode": mode}))
        .collect();
    json!({
        "id": format!("fn_{name}"), "type": "func.define", "v": 1,
        "fields": {"NAME": decl(name), "RETURNS": ret},
        "extra": {"params": params},
        "statements": {"BODY": body}
    })
}

// --- Statements ----------------------------------------------------------------

pub(crate) fn declare(ty: &str, name: &str, value: Option<Value>) -> Value {
    let mut block =
        json!({"id": id(), "type": "var.declare", "v": 1, "fields": {"TYPE": ty, "NAME": decl(name)}});
    if let Some(value) = value {
        block["inputs"] = json!({"VALUE": value});
    }
    block
}

pub(crate) fn declare_const(ty: &str, name: &str, value: Value) -> Value {
    let mut block = declare(ty, name, Some(value));
    block["fields"]["CONST"] = json!(true);
    block
}

pub(crate) fn set(name: &str, value: Value) -> Value {
    json!({"id": id(), "type": "var.set", "v": 1, "fields": {"VAR": reference(name)}, "inputs": {"VALUE": value}})
}

pub(crate) fn change(name: &str, by: Value) -> Value {
    json!({"id": id(), "type": "var.change", "v": 1, "fields": {"VAR": reference(name)}, "inputs": {"BY": by}})
}

/// `change` with a choice from its menu `OP` (`add` is *by*, `sub` *down by*,
/// `mul` *times*, `div` *divided by*, `mod` *mod*): the update operators,
/// which the retired `var.update` block had until catalog 1.2.0.
pub(crate) fn change_op(name: &str, op: &str, by: Value) -> Value {
    json!({"id": id(), "type": "var.change", "v": 1,
           "fields": {"VAR": reference(name), "OP": op}, "inputs": {"BY": by}})
}

/// `if` with `else if` branches and an optional `else`.
pub(crate) fn if_else(branches: Vec<(Value, Vec<Value>)>, else_body: Option<Vec<Value>>) -> Value {
    let count = branches.len().saturating_sub(1);
    let (conds, bodies): (Vec<Value>, Vec<Value>) =
        branches.into_iter().map(|(c, b)| (c, Value::Array(b))).unzip();
    let mut statements = numbered("DO", bodies);
    let has_else = else_body.is_some();
    if let Some(body) = else_body {
        statements.insert(String::from("ELSE"), Value::Array(body));
    }
    json!({"id": id(), "type": "control.if", "v": 1,
           "extra": {"elseIfCount": count, "hasElse": has_else},
           "inputs": numbered("COND", conds), "statements": statements})
}

pub(crate) fn if_then(cond: Value, body: Vec<Value>) -> Value {
    if_else(vec![(cond, body)], None)
}

pub(crate) fn while_loop(mode: &str, cond: Value, body: Vec<Value>) -> Value {
    json!({"id": id(), "type": "control.while", "v": 1, "fields": {"MODE": mode},
           "inputs": {"COND": cond}, "statements": {"BODY": body}})
}

pub(crate) fn repeat(times: Value, body: Vec<Value>) -> Value {
    json!({"id": id(), "type": "control.repeat", "v": 1, "inputs": {"TIMES": times}, "statements": {"BODY": body}})
}

pub(crate) fn for_range(
    var: &str,
    from: Value,
    direction: &str,
    to: Value,
    step: Option<Value>,
    body: Vec<Value>,
) -> Value {
    let mut block = json!({"id": id(), "type": "control.for_range", "v": 1,
           "fields": {"VAR": decl(var), "DIRECTION": direction},
           "inputs": {"FROM": from, "TO": to}, "statements": {"BODY": body}});
    if let Some(step) = step {
        block["inputs"]["STEP"] = step;
    }
    block
}

pub(crate) fn forever(body: Vec<Value>) -> Value {
    json!({"id": id(), "type": "control.forever", "v": 1, "statements": {"BODY": body}})
}

pub(crate) fn brk() -> Value {
    json!({"id": id(), "type": "control.break", "v": 1})
}

pub(crate) fn cont() -> Value {
    json!({"id": id(), "type": "control.continue", "v": 1})
}

pub(crate) fn print(items: Vec<Value>) -> Value {
    let count = items.len();
    json!({"id": id(), "type": "io.print", "v": 1, "extra": {"itemCount": count}, "inputs": numbered("ITEM", items)})
}

pub(crate) fn ask(name: &str, prompt: Option<Value>) -> Value {
    let mut block = json!({"id": id(), "type": "io.ask", "v": 1, "fields": {"VAR": reference(name)}});
    if let Some(prompt) = prompt {
        block["inputs"] = json!({"PROMPT": prompt});
    }
    block
}

pub(crate) fn call_stmt(name: &str, args: Vec<Value>) -> Value {
    let count = args.len();
    json!({"id": id(), "type": "func.call_stmt", "v": 1, "fields": {"FUNC": reference(name)},
           "extra": {"argCount": count}, "inputs": numbered("ARG", args)})
}

pub(crate) fn ret(value: Option<Value>) -> Value {
    let mut block = json!({"id": id(), "type": "func.return", "v": 1});
    if let Some(value) = value {
        block["inputs"] = json!({"VALUE": value});
    }
    block
}

pub(crate) fn exit(code: Value) -> Value {
    json!({"id": id(), "type": "program.exit", "v": 1, "inputs": {"CODE": code}})
}

// --- Reporters (as inputs) ---------------------------------------------------------

pub(crate) fn get(name: &str) -> Value {
    input(json!({"id": id(), "type": "var.get", "v": 1, "fields": {"VAR": reference(name)}}))
}

pub(crate) fn num(text: &str) -> Value {
    input(json!({"id": id(), "type": "math.number", "v": 1, "fields": {"VALUE": text}}))
}

pub(crate) fn arith(op: &str, a: Value, b: Value) -> Value {
    input(
        json!({"id": id(), "type": "math.arithmetic", "v": 1, "fields": {"OP": op}, "inputs": {"A": a, "B": b}}),
    )
}

pub(crate) fn compare(op: &str, a: Value, b: Value) -> Value {
    input(
        json!({"id": id(), "type": "math.compare", "v": 1, "fields": {"OP": op}, "inputs": {"A": a, "B": b}}),
    )
}

pub(crate) fn random_int(low: Value, high: Value) -> Value {
    input(json!({"id": id(), "type": "math.random_int", "v": 1, "inputs": {"LOW": low, "HIGH": high}}))
}

pub(crate) fn convert(to: &str, value: Value) -> Value {
    input(
        json!({"id": id(), "type": "math.convert", "v": 1, "fields": {"TO": to}, "inputs": {"VALUE": value}}),
    )
}

pub(crate) fn boolean(value: bool) -> Value {
    input(json!({"id": id(), "type": "logic.boolean", "v": 1, "fields": {"VALUE": value.to_string()}}))
}

pub(crate) fn logic(op: &str, items: Vec<Value>) -> Value {
    let count = items.len();
    input(
        json!({"id": id(), "type": "logic.operation", "v": 1, "fields": {"OP": op},
                 "extra": {"itemCount": count}, "inputs": numbered("ITEM", items)}),
    )
}

pub(crate) fn not(a: Value) -> Value {
    input(json!({"id": id(), "type": "logic.not", "v": 1, "inputs": {"A": a}}))
}

pub(crate) fn ternary(cond: Value, then_value: Value, else_value: Value) -> Value {
    input(json!({"id": id(), "type": "logic.ternary", "v": 1,
                 "inputs": {"COND": cond, "THEN": then_value, "ELSE": else_value}}))
}

pub(crate) fn text(value: &str) -> Value {
    input(json!({"id": id(), "type": "text.literal", "v": 1, "fields": {"VALUE": value}}))
}

pub(crate) fn chr(value: &str) -> Value {
    input(json!({"id": id(), "type": "text.char", "v": 1, "fields": {"VALUE": value}}))
}

pub(crate) fn join(items: Vec<Value>) -> Value {
    let count = items.len();
    input(
        json!({"id": id(), "type": "text.join", "v": 1, "extra": {"itemCount": count},
                 "inputs": numbered("ITEM", items)}),
    )
}

pub(crate) fn call(name: &str, args: Vec<Value>) -> Value {
    let count = args.len();
    input(
        json!({"id": id(), "type": "func.call", "v": 1, "fields": {"FUNC": reference(name)},
                 "extra": {"argCount": count}, "inputs": numbered("ARG", args)}),
    )
}
