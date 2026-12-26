//! Pass 1: find every declaration in the document, including those in
//! disabled or unattached blocks.
//!
//! The lowering pass declares symbols as it walks, so it only knows what is
//! visible at each point. This table lets it explain *why* a reference does
//! not resolve: the symbol is declared later, out of scope, in a disabled
//! block, in another module, or nowhere at all.

use std::collections::BTreeMap;

use b2c_ir::diag::{Location, Part};
use b2c_ir::ids::{ModuleId, SymbolId};
use b2c_model::{Block, Document, Input};

use crate::access::{
    NAMESPACE_MEMBERS, NAMESPACE_MOUTH, catch_count, decl_field, is_statement_type, namespace_members,
    param_rows, rows, statement_lists,
};
use crate::scope::{COUNTER_LIST, ITEM_LIST, ListKey, PARAMS_LIST};

/// Deepest block nesting the analyser follows (statement and value nesting
/// combined). A loaded project file cannot get close: its JSON nesting limit
/// allows about 40 levels of blocks.
pub(crate) const MAX_BLOCK_DEPTH: usize = 64;

/// What a declaration declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeclKind {
    /// A local variable (`var.declare`, and `file.open`'s `FILE`).
    Variable,
    /// A function parameter.
    Parameter,
    /// A `for` loop counter.
    Counter,
    /// A function.
    Function,
    /// A variable a loop over items declares for its body: a *for each*
    /// item, a map's key and value, a file's line (w2.md §2.13).
    LoopItem,
    /// The error of a catch part, visible in that part only.
    CatchVariable,
    /// A global variable or constant (`var.global`).
    Global,
    /// A struct (`type.struct`).
    Struct,
    /// An enum (`type.enum`).
    Enum,
    /// A field of a struct (a row of `extra.fields`).
    Field,
    /// A value of an enum (a row of `extra.values`).
    Enumerator,
    /// A user namespace (`program.namespace`, w3-modules.md §2.12).
    Namespace,
}

/// Whether a declaration is part of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeclStatus {
    /// Part of the program.
    Active,
    /// Inside a disabled block.
    Disabled,
    /// In a block that is not attached to `main` or a function.
    Detached,
}

/// A declaration found anywhere in the document.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DeclInfo {
    /// The user's name (not validated).
    pub(crate) name: String,
    /// What it declares.
    pub(crate) kind: DeclKind,
    /// Whether it is part of the program.
    pub(crate) status: DeclStatus,
    /// Index of its module in the document.
    pub(crate) module: usize,
    /// Where it is declared (the declaring field).
    pub(crate) location: Location,
    /// The statement lists enclosing it, outermost first (empty for functions).
    pub(crate) path: Vec<ListKey>,
    /// For parameters: the function's name; for fields and enum values: the
    /// struct's or enum's name.
    pub(crate) owner: Option<String>,
}

/// Every declaration in a document, by symbol ID (the first one wins when a
/// damaged file declares an ID twice).
pub(crate) fn collect(document: &Document) -> BTreeMap<SymbolId, DeclInfo> {
    let mut collector = Collector {
        decls: BTreeMap::new(),
        module: 0,
        module_id: None,
    };
    for (index, module) in document.modules.iter().enumerate() {
        collector.module = index;
        collector.module_id = Some(module.id.clone());
        let mut blocks: Vec<&Block> = module.workspace.blocks.iter().collect();
        Block::sort_by_id(&mut blocks);
        for block in blocks {
            collector.top_level(block);
        }
    }
    collector.decls
}

struct Collector {
    decls: BTreeMap<SymbolId, DeclInfo>,
    module: usize,
    module_id: Option<ModuleId>,
}

impl Collector {
    fn record(&mut self, block: &Block, field: &str, kind: DeclKind, status: DeclStatus, path: &[ListKey]) {
        if let Ok(decl) = decl_field(block, field) {
            self.record_symbol(&decl.sym, &decl.name, block, field, kind, status, path, None);
        }
    }

    #[allow(clippy::too_many_arguments)] // a private helper; a struct would only rename the arguments
    fn record_symbol(
        &mut self,
        sym: &SymbolId,
        name: &str,
        block: &Block,
        part: &str,
        kind: DeclKind,
        status: DeclStatus,
        path: &[ListKey],
        owner: Option<&str>,
    ) {
        if self.decls.contains_key(sym) {
            return;
        }
        let location = Location {
            module: self.module_id.clone(),
            block: Some(block.id.clone()),
            part: Part::Field {
                name: part.to_owned(),
            },
        };
        self.decls.insert(
            sym.clone(),
            DeclInfo {
                name: name.to_owned(),
                kind,
                status,
                module: self.module,
                location,
                path: path.to_vec(),
                owner: owner.map(str::to_owned),
            },
        );
    }

    fn top_level(&mut self, block: &Block) {
        let status = if block.disabled {
            DeclStatus::Disabled
        } else {
            DeclStatus::Active
        };
        match block.block_type.as_str() {
            "program.main" => {
                // With arguments (w2.md §1.9), `ARGV` encloses the body as a
                // function's parameters do.
                let mut path = Vec::new();
                if main_has_args(block) {
                    path.push(ListKey::new(&block.id, PARAMS_LIST));
                    self.record(block, "ARGV", DeclKind::Variable, status, &path);
                }
                path.push(ListKey::new(&block.id, "BODY"));
                self.list(block, "BODY", &mut path, status, 1);
                self.other_statements(block, &["BODY"], 1, status);
            }
            "func.define" | "type.struct" | "type.enum" | "var.global" | "program.namespace" => {
                self.member(block, status, 0);
            }
            _ => self.anywhere(block, Self::off_program(status), 0),
        }
        // A loose stack (05 §5.4) is outside the program, like its head. The
        // head's own disabled flag does not carry over: a disabled statement
        // never disables the statements after it, only what is nested in it.
        // `anywhere` still marks a stacked block that is itself disabled.
        for stacked in &block.stack {
            self.anywhere(stacked, DeclStatus::Detached, 0);
        }
    }

    /// A definition that may also sit in a namespace's mouth: a function, a
    /// struct, an enum, a global or a namespace (w3-modules.md §2.12), at
    /// namespace nesting `depth` (0 at the top level).
    fn member(&mut self, block: &Block, status: DeclStatus, depth: usize) {
        match block.block_type.as_str() {
            "func.define" => self.function(block, status),
            "program.namespace" => self.namespace(block, status, depth),
            _ => {
                self.definition(block, status);
                self.other_statements(block, &[], 1, status);
                self.inputs(block, 0, status);
            }
        }
    }

    /// A namespace and the definitions in its mouth, which are part of the
    /// program like top-level ones (their paths are empty): a disabled
    /// namespace disables them all. A block of another kind in the mouth is
    /// not part of the program (the catalog reports it, `B2C-E0604`).
    fn namespace(&mut self, block: &Block, status: DeclStatus, depth: usize) {
        self.record(block, "NAME", DeclKind::Namespace, status, &[]);
        if depth >= MAX_BLOCK_DEPTH {
            return;
        }
        for nested in crate::access::statements(block, NAMESPACE_MOUTH) {
            if !NAMESPACE_MEMBERS.contains(&nested.block_type.as_str()) {
                self.anywhere(nested, Self::off_program(status), depth + 1);
            }
        }
        for member in namespace_members(block) {
            let status = if member.disabled && status == DeclStatus::Active {
                DeclStatus::Disabled
            } else {
                status
            };
            self.member(member, status, depth + 1);
        }
        self.other_statements(block, &[NAMESPACE_MOUTH], 1, status);
        self.inputs(block, 0, status);
    }

    fn function(&mut self, block: &Block, status: DeclStatus) {
        self.record(block, "NAME", DeclKind::Function, status, &[]);
        let name = decl_field(block, "NAME").map(|d| d.name.clone()).ok();
        let params = [ListKey::new(&block.id, PARAMS_LIST)];
        for (i, row) in param_rows(block).into_iter().enumerate() {
            if let Ok(row) = row {
                let part = format!("params[{i}]");
                let kind = DeclKind::Parameter;
                self.record_symbol(
                    &row.sym,
                    &row.name,
                    block,
                    &part,
                    kind,
                    status,
                    &params,
                    name.as_deref(),
                );
            }
        }
        let [params] = params;
        let mut body = vec![params, ListKey::new(&block.id, "BODY")];
        self.list(block, "BODY", &mut body, status, 1);
        self.other_statements(block, &["BODY"], 1, status);
    }

    /// A struct, an enum or a global (w2.md §2.2, §2.7): module-level names,
    /// with the struct's fields and the enum's values (their rows).
    fn definition(&mut self, block: &Block, status: DeclStatus) {
        let (kind, key, row_kind) = match block.block_type.as_str() {
            "type.struct" => (DeclKind::Struct, "fields", DeclKind::Field),
            "type.enum" => (DeclKind::Enum, "values", DeclKind::Enumerator),
            _ => {
                self.record(block, "NAME", DeclKind::Global, status, &[]);
                return;
            }
        };
        self.record(block, "NAME", kind, status, &[]);
        let owner = decl_field(block, "NAME").map(|d| d.name.clone()).ok();
        for (i, row) in rows(block, key).into_iter().enumerate() {
            if let Ok(row) = row {
                let part = format!("{key}[{i}]");
                self.record_symbol(
                    &row.sym,
                    &row.name,
                    block,
                    &part,
                    row_kind,
                    status,
                    &[],
                    owner.as_deref(),
                );
            }
        }
    }

    /// The statements of one list of `owner`, at `path`. The path is one
    /// stack for the whole walk: each block pushes its keys onto it and
    /// pops them again, so that no statement copies its path.
    fn list(&mut self, owner: &Block, name: &str, path: &mut Vec<ListKey>, status: DeclStatus, depth: usize) {
        for block in crate::access::statements(owner, name) {
            self.statement(block, path, status, depth);
        }
    }

    fn statement(&mut self, block: &Block, path: &mut Vec<ListKey>, status: DeclStatus, depth: usize) {
        if depth > MAX_BLOCK_DEPTH {
            return;
        }
        let status = if block.disabled && status == DeclStatus::Active {
            DeclStatus::Disabled
        } else {
            status
        };
        if !is_statement_type(&block.block_type) {
            self.anywhere(block, Self::off_program(status), depth);
            return;
        }
        // The length of the block's own path, to which its lists' keys are
        // added (and a `for` loop's counter, which encloses them all).
        let outer = path.len();
        // The pseudo-list around a loop's `BODY` that holds what the loop
        // declares for it (W2's loops over items, w2.md §2.13).
        let mut body_prefix = None;
        match block.block_type.as_str() {
            "var.declare" | "file.open" => {
                let field = if block.block_type == "file.open" {
                    "FILE"
                } else {
                    "NAME"
                };
                self.record(block, field, DeclKind::Variable, status, path);
            }
            "control.for_range" => {
                path.push(ListKey::new(&block.id, COUNTER_LIST));
                self.record(block, "VAR", DeclKind::Counter, status, path);
            }
            "coll.for_each" | "coll.for_each_pair" | "file.for_each_line" => {
                let item = ListKey::new(&block.id, ITEM_LIST);
                path.push(item.clone());
                for field in loop_item_fields(&block.block_type) {
                    self.record(block, field, DeclKind::LoopItem, status, path);
                }
                path.truncate(outer);
                body_prefix = Some(item);
            }
            "error.try" => {
                for i in 0..catch_count(block) {
                    path.push(ListKey::new(&block.id, &format!("CATCH{i}")));
                    self.record(block, &format!("NAME{i}"), DeclKind::CatchVariable, status, path);
                    path.truncate(outer);
                }
            }
            _ => {}
        }
        let inner = path.len();
        let lists = statement_lists(block);
        let names: Vec<&str> = lists.iter().map(|(name, _)| name.as_str()).collect();
        for (name, _) in &lists {
            if name == "BODY"
                && let Some(prefix) = &body_prefix
            {
                path.push(prefix.clone());
            }
            path.push(ListKey::new(&block.id, name));
            self.list(block, name, path, status, depth + 1);
            path.truncate(inner);
        }
        path.truncate(outer);
        self.other_statements(block, &names, depth, status);
        self.inputs(block, depth, status);
    }

    /// Statement inputs that the lowering ignores: their declarations are detached.
    fn other_statements(&mut self, block: &Block, lowered: &[&str], depth: usize, status: DeclStatus) {
        for (name, list) in &block.statements {
            if !lowered.contains(&name.as_str()) {
                for nested in list {
                    self.anywhere(nested, Self::off_program(status), depth + 1);
                }
            }
        }
    }

    /// Nested reporter blocks (they declare nothing in M1, but a misplaced
    /// statement block may hide there).
    fn inputs(&mut self, block: &Block, depth: usize, status: DeclStatus) {
        for input in block.inputs.values() {
            if let Input::Block(nested) = input {
                self.anywhere(&nested.block, Self::off_program(status), depth + 1);
            }
        }
    }

    /// Records declarations of any block that is not part of the program.
    fn anywhere(&mut self, block: &Block, status: DeclStatus, depth: usize) {
        if depth > MAX_BLOCK_DEPTH {
            return;
        }
        let status = if block.disabled {
            DeclStatus::Disabled
        } else {
            status
        };
        match block.block_type.as_str() {
            "var.declare" | "func.define" => self.record(block, "NAME", Self::kind_of(block), status, &[]),
            "control.for_range" => self.record(block, "VAR", DeclKind::Counter, status, &[]),
            "file.open" => self.record(block, "FILE", DeclKind::Variable, status, &[]),
            "coll.for_each" | "coll.for_each_pair" | "file.for_each_line" => {
                for field in loop_item_fields(&block.block_type) {
                    self.record(block, field, DeclKind::LoopItem, status, &[]);
                }
            }
            "error.try" => {
                for i in 0..catch_count(block) {
                    self.record(block, &format!("NAME{i}"), DeclKind::CatchVariable, status, &[]);
                }
            }
            "type.struct" | "type.enum" | "var.global" => self.definition(block, status),
            "program.namespace" => self.record(block, "NAME", DeclKind::Namespace, status, &[]),
            _ => {}
        }
        for list in block.statements.values() {
            for nested in list {
                self.anywhere(nested, status, depth + 1);
            }
        }
        for input in block.inputs.values() {
            if let Input::Block(nested) = input {
                self.anywhere(&nested.block, status, depth + 1);
            }
        }
    }

    fn kind_of(block: &Block) -> DeclKind {
        if block.block_type == "func.define" {
            DeclKind::Function
        } else {
            DeclKind::Variable
        }
    }

    /// The status of declarations in blocks the lowering does not reach.
    fn off_program(status: DeclStatus) -> DeclStatus {
        if status == DeclStatus::Disabled {
            DeclStatus::Disabled
        } else {
            DeclStatus::Detached
        }
    }
}

/// The `symbol_decl` fields of a loop over items, which its body sees
/// (w2.md §1.2, §1.8).
fn loop_item_fields(block_type: &str) -> &'static [&'static str] {
    match block_type {
        "coll.for_each" => &["ITEM"],
        "coll.for_each_pair" => &["KEY", "VALUE"],
        "file.for_each_line" => &["LINE"],
        _ => &[],
    }
}

/// Whether a `when program starts` block has *with arguments* ticked
/// (`ARGS`, w2.md §1.9); a damaged tick counts as not ticked.
pub(crate) fn main_has_args(block: &Block) -> bool {
    crate::access::bool_field(block, "ARGS", false).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use b2c_ir::ids::BlockId;
    use serde_json::json;

    fn doc(blocks: &serde_json::Value) -> Document {
        serde_json::from_value(json!({
            "format": "blocks2cpp/project", "formatVersion": 1,
            "generator": {"app": "0.1.0", "catalog": "1.0.0"},
            "project": {"id": "p", "name": "T", "language": {"standard": "c++20"}},
            "modules": [{"id": "m", "name": "main", "workspace": {"blocks": blocks}}]
        }))
        .expect("document")
    }

    fn declare(id: &str, sym: &str, disabled: bool) -> serde_json::Value {
        json!({"id": id, "type": "var.declare", "v": 1, "disabled": disabled,
               "fields": {"TYPE": "int", "NAME": {"sym": sym, "name": sym}}})
    }

    fn get(decls: &BTreeMap<SymbolId, DeclInfo>, s: &str) -> DeclInfo {
        decls
            .get(&SymbolId::new(s).expect("id"))
            .cloned()
            .unwrap_or_else(|| panic!("{s} not collected"))
    }

    #[test]
    fn statuses_and_paths() {
        let d = doc(&json!([
            {"id": "main", "type": "program.main", "v": 1, "statements": {"BODY": [
                declare("d1", "a", false),
                declare("d2", "b", true),
                {"id": "if", "type": "control.if", "v": 1, "disabled": true, "statements": {"DO0": [declare("d3", "c", false)]}},
                {"id": "for", "type": "control.for_range", "v": 1,
                 "fields": {"VAR": {"sym": "i", "name": "i"}},
                 "statements": {"BODY": [declare("d4", "d", false)], "JUNK": [declare("d5", "e", false)]}},
                {"id": "num", "type": "math.number", "v": 1, "statements": {"X": [declare("d6", "f6", false)]}}
            ]}},
            declare("loose", "g", false),
            {"id": "fn", "type": "func.define", "v": 1,
             "fields": {"NAME": {"sym": "f", "name": "f"}},
             "extra": {"params": [{"sym": "p", "name": "p", "type": "int", "mode": "copy"}]},
             "statements": {"BODY": [declare("d7", "h", false)]}},
            {"id": "off", "type": "func.define", "v": 1, "disabled": true,
             "fields": {"NAME": {"sym": "g2", "name": "g2"}},
             "statements": {"BODY": [declare("d8", "k", false)]}}
        ]));
        let decls = collect(&d);
        let main = ListKey::new(&BlockId::new("main").expect("id"), "BODY");
        let a = get(&decls, "a");
        assert_eq!((a.kind, a.status), (DeclKind::Variable, DeclStatus::Active));
        assert_eq!(a.path, vec![main.clone()]);
        assert_eq!(get(&decls, "b").status, DeclStatus::Disabled);
        assert_eq!(get(&decls, "c").status, DeclStatus::Disabled);
        let i = get(&decls, "i");
        assert_eq!((i.kind, i.status), (DeclKind::Counter, DeclStatus::Active));
        assert_eq!(i.path.len(), 2);
        assert_eq!(get(&decls, "d").path.len(), 3);
        assert_eq!(get(&decls, "e").status, DeclStatus::Detached);
        assert_eq!(get(&decls, "f6").status, DeclStatus::Detached);
        assert_eq!(get(&decls, "g").status, DeclStatus::Detached);
        let func = get(&decls, "f");
        assert_eq!((func.kind, func.status), (DeclKind::Function, DeclStatus::Active));
        assert!(func.path.is_empty());
        let p = get(&decls, "p");
        assert_eq!((p.kind, p.owner.as_deref()), (DeclKind::Parameter, Some("f")));
        assert_eq!(
            p.location.part,
            Part::Field {
                name: String::from("params[0]")
            }
        );
        assert_eq!(get(&decls, "h").path.len(), 2);
        assert_eq!(get(&decls, "g2").status, DeclStatus::Disabled);
        assert_eq!(get(&decls, "k").status, DeclStatus::Disabled);
    }

    #[test]
    fn declarations_in_a_loose_stack_are_detached() {
        let mut head = declare("head", "h", false);
        head["x"] = json!(0);
        head["y"] = json!(0);
        head["stack"] = json!([
            declare("s1", "s", false),
            {"id": "w", "type": "control.while", "v": 1,
             "statements": {"BODY": [declare("s2", "t", false)]}},
            declare("s3", "u", true)
        ]);
        let decls = collect(&doc(&json!([head])));
        assert_eq!(get(&decls, "h").status, DeclStatus::Detached);
        assert_eq!(get(&decls, "s").status, DeclStatus::Detached);
        assert_eq!(get(&decls, "t").status, DeclStatus::Detached);
        assert_eq!(get(&decls, "u").status, DeclStatus::Disabled);

        // A disabled head does not disable the enabled blocks stacked below it,
        // so a reference to them gets the "detached" advice, not "enable it".
        let mut off = declare("off", "o", true);
        off["x"] = json!(0);
        off["y"] = json!(0);
        off["stack"] = json!([
            declare("dx", "x", false),
            {"id": "w2", "type": "control.while", "v": 1,
             "statements": {"BODY": [declare("dy", "y", false)]}},
            declare("dz", "z", true)
        ]);
        let decls = collect(&doc(&json!([off])));
        assert_eq!(get(&decls, "o").status, DeclStatus::Disabled);
        assert_eq!(get(&decls, "x").status, DeclStatus::Detached);
        assert_eq!(get(&decls, "y").status, DeclStatus::Detached);
        assert_eq!(get(&decls, "z").status, DeclStatus::Disabled);
    }

    /// W2's declaring blocks (w2.md §2.13), before the blocks exist: their
    /// packages test how the names are used.
    #[test]
    fn w2_declarations_are_collected_with_their_scopes() {
        let decl = |sym: &str| json!({"sym": sym, "name": sym});
        let d = doc(&json!([
            {"id": "st", "type": "type.struct", "v": 1, "x": 0, "y": 0,
             "fields": {"NAME": decl("Student")},
             "extra": {"fields": [{"sym": "mark", "name": "mark", "type": "int"}]}},
            {"id": "en", "type": "type.enum", "v": 1, "x": 0, "y": 200,
             "fields": {"NAME": decl("Action")},
             "extra": {"values": [{"sym": "Quit", "name": "Quit"}, {"sym": "Go", "name": "Go"}]}},
            {"id": "gl", "type": "var.global", "v": 1, "x": 0, "y": 400, "fields": {"NAME": decl("count")}},
            {"id": "main", "type": "program.main", "v": 1, "x": 0, "y": 600, "statements": {"BODY": [
                {"id": "each", "type": "coll.for_each", "v": 1, "fields": {"ITEM": decl("item")},
                 "statements": {"BODY": [declare("d1", "inner", false)]}},
                {"id": "pair", "type": "coll.for_each_pair", "v": 1,
                 "fields": {"KEY": decl("key"), "VALUE": decl("value")}},
                {"id": "lines", "type": "file.for_each_line", "v": 1, "fields": {"LINE": decl("line")}},
                {"id": "open", "type": "file.open", "v": 1, "fields": {"FILE": decl("file")}},
                {"id": "try", "type": "error.try", "v": 1, "extra": {"catchCount": 2},
                 "fields": {"NAME0": decl("e0"), "NAME1": decl("e1")},
                 "statements": {"CATCH1": [declare("d2", "in_catch", false)]}}
            ]}}
        ]));
        let decls = collect(&d);
        let key = |block: &str, list: &str| ListKey::new(&BlockId::new(block).expect("id"), list);
        let main = key("main", "BODY");

        let student = get(&decls, "Student");
        assert_eq!(
            (student.kind, student.status),
            (DeclKind::Struct, DeclStatus::Active)
        );
        assert!(student.path.is_empty());
        let mark = get(&decls, "mark");
        assert_eq!(
            (mark.kind, mark.owner.as_deref()),
            (DeclKind::Field, Some("Student"))
        );
        assert_eq!(
            mark.location.part,
            Part::Field {
                name: String::from("fields[0]")
            }
        );
        assert_eq!(get(&decls, "Action").kind, DeclKind::Enum);
        let go = get(&decls, "Go");
        assert_eq!(
            (go.kind, go.owner.as_deref()),
            (DeclKind::Enumerator, Some("Action"))
        );
        assert_eq!(
            go.location.part,
            Part::Field {
                name: String::from("values[1]")
            }
        );
        let count = get(&decls, "count");
        assert_eq!((count.kind, count.status), (DeclKind::Global, DeclStatus::Active));

        // A loop's item is in the pseudo-list around its body, which the
        // body's own declarations are inside.
        let item = get(&decls, "item");
        assert_eq!(item.kind, DeclKind::LoopItem);
        assert_eq!(item.path, vec![main.clone(), key("each", ITEM_LIST)]);
        assert_eq!(
            get(&decls, "inner").path,
            vec![main.clone(), key("each", ITEM_LIST), key("each", "BODY")]
        );
        for name in ["key", "value", "line"] {
            assert_eq!(get(&decls, name).kind, DeclKind::LoopItem, "{name}");
        }
        let file = get(&decls, "file");
        assert_eq!((file.kind, file.path), (DeclKind::Variable, vec![main.clone()]));

        // A caught error is in its catch part only.
        let e1 = get(&decls, "e1");
        assert_eq!(e1.kind, DeclKind::CatchVariable);
        assert_eq!(e1.path, vec![main.clone(), key("try", "CATCH1")]);
        assert_eq!(get(&decls, "e0").path, vec![main.clone(), key("try", "CATCH0")]);
        assert_eq!(get(&decls, "in_catch").path, vec![main, key("try", "CATCH1")]);
    }

    #[test]
    fn deep_trees_are_cut_off() {
        let mut block = declare("leaf", "deep", false);
        for i in 0..(MAX_BLOCK_DEPTH + 10) {
            block = json!({"id": format!("w{i}"), "type": "control.forever", "v": 1, "statements": {"BODY": [block]}});
        }
        let d =
            doc(&json!([{"id": "main", "type": "program.main", "v": 1, "statements": {"BODY": [block]}}]));
        let decls = collect(&d);
        assert!(decls.is_empty());
    }
}
