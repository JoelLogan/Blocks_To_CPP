//! Which generated `.cpp` files include a standard header (06 §6.14.3 rule
//! 2; w3-modules.md §1.4, §2.12).
//!
//! *Textbook style* writes `using namespace std;` only in a `.cpp` that
//! includes a standard header: itself, through `b2c_support.hpp` or
//! through a project header, directly or not, not counting the `<cstddef>`
//! that a *use namespace std* block adds to a file with none. The analyser
//! counts `std` as nominated by Textbook style in exactly those files, for
//! the spellings, `B2C-E0215` and `B2C-I0523`, and records the answer with
//! each `.cpp`'s directives (`Directives::standard_header`); code
//! generation writes the directives the analysis recorded, so the two never
//! disagree.
//!
//! [`StandardHeaders`] reads the answer from the Semantic AST by the rules
//! code generation records its headers by (`b2c-codegen`'s `lower` module;
//! types.md §5): an item's code needs a standard header when it prints a
//! standard type (`std::string`, a library type, `std::size_t`), uses a
//! standard function, operator or object (`std::cout`, `std::exit`, a
//! string's `+`, `std::max`, `std::sort`, …) or calls a support helper
//! (each includes one), and when the catalog lists a header for one of its
//! blocks (`Item::headers`). The code printed with an item's declaration (a
//! function's signature with its default values, a type's definition, a
//! global) counts apart from the code printed only with its definition (a
//! function's body), since a header prints only the declarations of the
//! items its module shares. The tests of `b2c-codegen` and `b2c-build`
//! check the answer against the files code generation writes.
//!
//! A *use namespace* block that names a standard sub-namespace
//! (`std::chrono`, `std::filesystem`, …) adds that namespace's header,
//! whether or not its directive is written (06 §6.14.3 rule 6), and that
//! header counts as a standard header the `.cpp` includes.

use std::collections::BTreeSet;

use crate::ids::{ModuleId, SymbolId};
use crate::layout::Layout;
use crate::sast::{
    AskMode, Block, CollectionChange, CppStandard, Expr, ExprKind, Item, ItemKind, Module, Stmt, StmtKind,
    Symbol, SymbolKind, SymbolTable, TextOp, UsedNamespace,
};
use crate::types::{LibType, Type};

/// How deep code generation descends into statements and expressions before
/// it writes error placeholders (`b2c-codegen`'s `scan::MAX_DEPTH`); valid
/// projects stay far below it.
const MAX_DEPTH: usize = 256;

/// For each module of a program, whether the code of its `.cpp` and of its
/// header needs a standard header; [`StandardHeaders::source`] adds the
/// headers a `.cpp` includes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StandardHeaders {
    /// By module, in the layout's order: whether the code its `.cpp`
    /// prints (every item, both parts) needs a standard header or a
    /// support helper.
    source: Vec<bool>,
    /// By module: whether its header exists and the declarations it prints
    /// need one.
    header: Vec<bool>,
}

impl StandardHeaders {
    /// The facts of every module of `layout` (each matched to its module in
    /// `modules` by ID), for a program generated for `standard`. They do
    /// not depend on which headers a `.cpp` includes, which
    /// [`StandardHeaders::source`] reads from the layout it is given.
    pub fn of(modules: &[Module], symbols: &SymbolTable, layout: &Layout, standard: CppStandard) -> Self {
        let walk = Walk {
            symbols,
            standard,
            enums: EnumUses::of(modules, symbols),
        };
        let mut facts = StandardHeaders::default();
        for files in &layout.modules {
            let module = modules.iter().find(|module| module.id == files.module);
            let source = module.is_some_and(|module| {
                module
                    .items
                    .iter()
                    .any(|item| walk.declaration(item) || walk.definition(item))
            });
            let header = files.header
                && module.is_some_and(|module| {
                    files
                        .header_order
                        .iter()
                        .filter_map(|index| module.items.get(*index))
                        .any(|item| walk.declaration(item))
                });
            facts.source.push(source);
            facts.header.push(header);
        }
        facts
    }

    /// Whether the `.cpp` of module `m` (its place in `layout`) includes a
    /// standard header: its own code needs one, or a project header it
    /// includes, directly or through other headers, does (`layout`'s
    /// `source_includes` and `header_includes`). The `<cstddef>` a *use
    /// namespace std* block adds does not count.
    pub fn source(&self, layout: &Layout, m: usize) -> bool {
        if self.source.get(m).copied().unwrap_or(false) {
            return true;
        }
        let place = |id: &ModuleId| layout.modules.iter().position(|files| files.module == *id);
        let mut seen = BTreeSet::new();
        let mut queue: Vec<usize> = layout
            .modules
            .get(m)
            .map(|files| files.source_includes.iter().filter_map(place).collect())
            .unwrap_or_default();
        while let Some(n) = queue.pop() {
            if !seen.insert(n) {
                continue;
            }
            if self.header.get(n).copied().unwrap_or(false) {
                return true;
            }
            if let Some(files) = layout.modules.get(n) {
                queue.extend(files.header_includes.iter().filter_map(place));
            }
        }
        false
    }
}

/// The enums whose values a program prints or writes, and those whose
/// values it joins or turns into text: code generation gives such an enum
/// an `operator<<` (`<ostream>`) or a `b2c::to_text` (`<string>`), and a
/// shared one always gets both (`b2c-codegen`'s `scan::enum_uses`).
#[derive(Debug, Default)]
struct EnumUses {
    printed: BTreeSet<SymbolId>,
    joined: BTreeSet<SymbolId>,
}

impl EnumUses {
    fn of(modules: &[Module], symbols: &SymbolTable) -> Self {
        let mut visitor = Visitor {
            symbols,
            uses: EnumUses::default(),
        };
        for item in modules.iter().flat_map(|module| &module.items) {
            match &item.kind {
                ItemKind::Main(def) => visitor.block(&def.body, 0),
                ItemKind::Function(def) => {
                    visitor.exprs(def.params.iter().filter_map(|param| param.default.as_ref()), 0);
                    visitor.block(&def.body, 0);
                }
                ItemKind::Global(def) => visitor.exprs(&def.init, 0),
                ItemKind::Struct(def) => visitor.exprs(def.defaults.values(), 0),
                ItemKind::Enum(_) | ItemKind::UseHeader { .. } | ItemKind::UseModule { .. } => {}
            }
        }
        let mut uses = visitor.uses;
        // An enum held by a field of a printable struct is printed by the
        // struct's `operator<<`.
        for symbol in symbols.symbols.values() {
            let SymbolKind::Struct {
                fields,
                printable: true,
                ..
            } = &symbol.kind
            else {
                continue;
            };
            for field in fields.iter().filter_map(|field| symbols.get(field)) {
                uses.printed.extend(enum_of(symbols, &field.ty));
            }
        }
        uses
    }
}

/// The enum `ty` names, if it names one.
fn enum_of(symbols: &SymbolTable, ty: &Type) -> Option<SymbolId> {
    match ty {
        Type::Named(id) if matches!(symbols.get(id).map(|s| &s.kind), Some(SymbolKind::Enum { .. })) => {
            Some(id.clone())
        }
        _ => None,
    }
}

/// A walk over every statement and expression of some code that collects
/// [`EnumUses`], cut off below [`MAX_DEPTH`] as code generation's is.
struct Visitor<'a> {
    symbols: &'a SymbolTable,
    uses: EnumUses,
}

impl Visitor<'_> {
    fn block(&mut self, block: &Block, depth: usize) {
        for stmt in &block.stmts {
            self.stmt(stmt, depth + 1);
        }
    }

    fn blocks<'b>(&mut self, blocks: impl IntoIterator<Item = &'b Block>, depth: usize) {
        for block in blocks {
            self.block(block, depth);
        }
    }

    fn exprs<'b>(&mut self, exprs: impl IntoIterator<Item = &'b Expr>, depth: usize) {
        for expr in exprs {
            self.expr(expr, depth);
        }
    }

    fn expr(&mut self, expr: &Expr, depth: usize) {
        let mut stack = vec![(expr, depth)];
        while let Some((expr, depth)) = stack.pop() {
            if depth > MAX_DEPTH {
                continue;
            }
            match &expr.kind {
                ExprKind::Join(items) => {
                    let found = items.iter().filter_map(|item| enum_of(self.symbols, &item.ty));
                    self.uses.joined.extend(found);
                }
                ExprKind::AsText(value) => self.uses.joined.extend(enum_of(self.symbols, &value.ty)),
                _ => {}
            }
            stack.extend(expr.kind.children().into_iter().map(|child| (child, depth + 1)));
        }
    }

    fn stmt(&mut self, stmt: &Stmt, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        let d = depth + 1;
        match &stmt.kind {
            StmtKind::VarDecl(decl) => self.exprs(&decl.init, d),
            StmtKind::Assign { value, .. }
            | StmtKind::CompoundAssign { value, .. }
            | StmtKind::Eval { expr: value }
            | StmtKind::Throw { message: value, .. }
            | StmtKind::SetField { value, .. }
            | StmtKind::Decimals { digits: value }
            | StmtKind::Wait { seconds: value }
            | StmtKind::StaticCheck { cond: value, .. } => self.expr(value, d),
            StmtKind::If { branches, else_body } => {
                for branch in branches {
                    self.expr(&branch.cond, d);
                    self.block(&branch.body, d);
                }
                self.blocks(else_body, d);
            }
            StmtKind::While { cond, body, .. } | StmtKind::DoWhile { body, cond, .. } => {
                self.expr(cond, d);
                self.block(body, d);
            }
            StmtKind::Repeat { count, body } => {
                self.expr(count, d);
                self.block(body, d);
            }
            StmtKind::ForRange {
                from, to, step, body, ..
            } => {
                self.exprs([from, to].into_iter().chain(step), d);
                self.block(body, d);
            }
            StmtKind::Forever { body } => self.block(body, d),
            StmtKind::Return { value } => self.exprs(value, d),
            StmtKind::Exit { code, .. } => self.exprs(code, d),
            StmtKind::Print { items, .. } | StmtKind::WriteFile { items, .. } => {
                // What is printed or written.
                let found = items.iter().filter_map(|item| enum_of(self.symbols, &item.ty));
                self.uses.printed.extend(found);
                self.exprs(items, d);
            }
            StmtKind::Ask { prompt, .. } => self.exprs(prompt, d),
            StmtKind::Switch {
                value,
                cases,
                default,
            } => {
                self.expr(value, d);
                for case in cases {
                    self.expr(&case.label, d);
                    self.block(&case.body, d);
                }
                self.blocks(default, d);
            }
            StmtKind::RangeFor { range, body, .. } => {
                self.expr(range, d);
                self.block(body, d);
            }
            StmtKind::Try { body, catches } => {
                self.block(body, d);
                self.blocks(catches.iter().map(|catch| &catch.body), d);
            }
            StmtKind::FileLines {
                path, body, failed, ..
            } => {
                self.expr(path, d);
                self.blocks(failed, d);
                self.block(body, d);
            }
            StmtKind::OpenFile { path, failed, .. } => {
                self.expr(path, d);
                self.blocks(failed, d);
            }
            StmtKind::CollectionOp { op, .. } => self.exprs(op.operands(), d),
            StmtKind::Break
            | StmtKind::Continue
            | StmtKind::Rethrow
            | StmtKind::FallThrough
            | StmtKind::Flip { .. }
            | StmtKind::UsingNamespace { .. } => {}
        }
    }
}

/// Whether code needs a standard header, by the rules code generation
/// records them by.
struct Walk<'a> {
    symbols: &'a SymbolTable,
    standard: CppStandard,
    enums: EnumUses,
}

impl Walk<'_> {
    /// Whether the code printed with `item`'s declaration needs a standard
    /// header: a function's result and parameter types and default values,
    /// a type's definition with its generated functions, a global with its
    /// starting value; and the catalog headers of the blocks printed there.
    fn declaration(&self, item: &Item) -> bool {
        match &item.kind {
            ItemKind::Function(def) => {
                self.symbols.get(&def.symbol).is_some()
                    && (!item.headers.decl.is_empty()
                        || self.result(&def.ret)
                        || def.params.iter().any(|param| {
                            self.symbols.get(&param.symbol).is_some()
                                && (self.ty(&self.symbol_type(&param.symbol))
                                    || param.default.as_ref().is_some_and(|value| self.expr(value, 0)))
                        }))
            }
            ItemKind::Main(_) => !item.headers.decl.is_empty(),
            ItemKind::Global(def) => {
                matches!(
                    self.symbols.get(&def.symbol).map(|symbol| &symbol.kind),
                    Some(SymbolKind::Global { .. })
                ) && (!item.headers.decl.is_empty()
                    || self.ty(&self.symbol_type(&def.symbol))
                    || def.init.as_ref().is_some_and(|value| self.expr(value, 0)))
            }
            ItemKind::Struct(def) => !item.headers.decl.is_empty() || self.structure(&def.symbol, def),
            ItemKind::Enum(def) => {
                !item.headers.decl.is_empty()
                    || (matches!(
                        self.symbols.get(&def.symbol).map(|symbol| &symbol.kind),
                        Some(SymbolKind::Enum { .. })
                    ) && (item.shared
                        || self.enums.printed.contains(&def.symbol)
                        || self.enums.joined.contains(&def.symbol)))
            }
            ItemKind::UseHeader { .. } | ItemKind::UseModule { .. } => false,
        }
    }

    /// Whether the code printed only with `item`'s definition needs a
    /// standard header: a function's or `main`'s body (and `main`'s list of
    /// arguments), the catalog headers of the blocks printed there, and a
    /// header the user asked for (*use header*).
    fn definition(&self, item: &Item) -> bool {
        match &item.kind {
            ItemKind::Function(def) => {
                self.symbols.get(&def.symbol).is_some()
                    && (!item.headers.body.is_empty() || self.block(&def.body, 0, false))
            }
            ItemKind::Main(def) => {
                !item.headers.body.is_empty()
                    || def
                        .args
                        .as_ref()
                        .and_then(|args| self.variable(args))
                        .is_some_and(|symbol| self.ty(&symbol.ty))
                    || self.block(&def.body, 0, true)
            }
            ItemKind::Global(def) => {
                matches!(
                    self.symbols.get(&def.symbol).map(|symbol| &symbol.kind),
                    Some(SymbolKind::Global { .. })
                ) && !item.headers.body.is_empty()
            }
            ItemKind::Struct(_) | ItemKind::Enum(_) => !item.headers.body.is_empty(),
            ItemKind::UseHeader { .. } => true,
            // A module's header is a project header: what it includes
            // counts through the layout's `source_includes` ([`Self::source`]).
            ItemKind::UseModule { .. } => false,
        }
    }

    /// A struct's definition: its fields' types and default values, and
    /// the operators its ticks promise (a defaulted `<=>` from C++20, the
    /// `std::tie` comparisons of a struct with fields in C++17, a printable
    /// struct's `operator<<`).
    fn structure(&self, id: &SymbolId, def: &crate::sast::StructDef) -> bool {
        let Some(SymbolKind::Struct {
            fields,
            comparable,
            printable,
        }) = self.symbols.get(id).map(|symbol| &symbol.kind)
        else {
            return false;
        };
        let mut any_field = false;
        for (sym, field) in fields
            .iter()
            .filter_map(|sym| self.symbols.get(sym).map(|field| (sym, field)))
        {
            any_field = true;
            if self.ty(&field.ty) || def.defaults.get(sym).is_some_and(|value| self.expr(value, 0)) {
                return true;
            }
        }
        (*comparable && (self.standard >= CppStandard::Cpp20 || any_field)) || *printable
    }

    /// The type of the symbol `id` (`Type::Error` when it is missing).
    fn symbol_type(&self, id: &SymbolId) -> Type {
        self.symbols
            .get(id)
            .map_or(Type::Error, |symbol| symbol.ty.clone())
    }

    /// A symbol that holds a value (variable, parameter, loop counter or
    /// global).
    fn variable(&self, id: &SymbolId) -> Option<&Symbol> {
        self.symbols.get(id).filter(|symbol| {
            matches!(
                symbol.kind,
                SymbolKind::Variable { .. }
                    | SymbolKind::Parameter { .. }
                    | SymbolKind::LoopVariable
                    | SymbolKind::Global { .. }
            )
        })
    }

    /// Whether printing a value of type `ty` names a standard type: text
    /// and library types (whose arguments all have a C++ type).
    fn ty(&self, ty: &Type) -> bool {
        match ty {
            Type::String => true,
            Type::Lib(app) => app.args().iter().all(|arg| self.has_value_type(arg)),
            _ => false,
        }
    }

    /// [`Walk::ty`] for a function's result, which may be `void`.
    fn result(&self, ty: &Type) -> bool {
        *ty != Type::Void && self.ty(ty)
    }

    /// Whether `ty` has a C++ value type: not `void`, not an error, and a
    /// user type only when its symbol is a struct or enum.
    fn has_value_type(&self, ty: &Type) -> bool {
        match ty {
            Type::Bool | Type::Char | Type::Int | Type::Double | Type::String => true,
            Type::Lib(app) => app.args().iter().all(|arg| self.has_value_type(arg)),
            Type::Named(id) => matches!(
                self.symbols.get(id).map(|symbol| &symbol.kind),
                Some(SymbolKind::Struct { .. } | SymbolKind::Enum { .. })
            ),
            Type::Void | Type::Error => false,
        }
    }

    /// Whether the statements of `block` need a standard header; `in_main`
    /// when they are `main`'s.
    fn block(&self, block: &Block, depth: usize, in_main: bool) -> bool {
        block.stmts.iter().any(|stmt| self.stmt(stmt, depth, in_main))
    }

    fn opt(&self, expr: Option<&Expr>, depth: usize) -> bool {
        expr.is_some_and(|expr| self.expr(expr, depth))
    }

    /// Whether a statement needs a standard header.
    #[allow(clippy::too_many_lines)] // one arm per statement, as code generation has them
    fn stmt(&self, stmt: &Stmt, depth: usize, in_main: bool) -> bool {
        if depth >= MAX_DEPTH {
            return false;
        }
        let d = depth + 1;
        let block = |block: &Block| self.block(block, d, in_main);
        match &stmt.kind {
            // The variable's type is printed.
            StmtKind::VarDecl(decl) => self
                .variable(&decl.symbol)
                .is_some_and(|symbol| self.ty(&symbol.ty) || self.opt(decl.init.as_ref(), d)),
            StmtKind::Assign { target, value } | StmtKind::CompoundAssign { target, value, .. } => {
                self.variable(target).is_some() && self.expr(value, d)
            }
            StmtKind::If { branches, else_body } => {
                branches
                    .iter()
                    .any(|branch| self.expr(&branch.cond, d) || block(&branch.body))
                    || else_body.as_ref().is_some_and(block)
            }
            StmtKind::While { cond, body, .. } | StmtKind::DoWhile { body, cond, .. } => {
                self.expr(cond, d) || block(body)
            }
            StmtKind::Repeat { count, body } => self.expr(count, d) || block(body),
            StmtKind::ForRange {
                var,
                from,
                to,
                step,
                body,
                ..
            } => {
                self.variable(var).is_some()
                    && (self.expr(from, d) || self.expr(to, d) || self.opt(step.as_ref(), d) || block(body))
            }
            StmtKind::Forever { body } => block(body),
            StmtKind::Break
            | StmtKind::Continue
            | StmtKind::FallThrough
            | StmtKind::Rethrow
            | StmtKind::Flip { .. } => false,
            StmtKind::Return { value } => self.opt(value.as_ref(), d),
            // `return` in `main` itself, `std::exit` (`<cstdlib>`) elsewhere.
            StmtKind::Exit { code, in_main: flag } => self.opt(code.as_ref(), d) || !(*flag && in_main),
            StmtKind::Eval { expr } => self.expr(expr, d),
            // `std::cout` or `std::cerr` (`<iostream>`).
            StmtKind::Print { items, newline, .. } => !items.is_empty() || *newline,
            StmtKind::Ask { prompt, target, mode } => self.variable(target).is_some_and(|symbol| {
                let scalar = matches!(symbol.ty, Type::Int | Type::Double | Type::Char | Type::Bool);
                match mode {
                    // `b2c::ask<T>` or `b2c::ask_line`.
                    AskMode::KeepAsking => symbol.ty == Type::String || scalar,
                    // `std::cin` (`<iostream>`).
                    AskMode::Simple => self.opt(prompt.as_ref(), d) || symbol.ty == Type::String || scalar,
                }
            }),
            StmtKind::Switch {
                value,
                cases,
                default,
            } => {
                self.expr(value, d)
                    || cases
                        .iter()
                        .any(|case| self.expr(&case.label, d) || block(&case.body))
                    || default.as_ref().is_some_and(block)
            }
            // The range is used through its type.
            StmtKind::RangeFor {
                vars, range, body, ..
            } => {
                (1..=2).contains(&vars.len())
                    && vars.iter().all(|var| self.variable(var).is_some())
                    && (self.object(range, d) || block(body))
            }
            StmtKind::CollectionOp { collection, op } => self.collection_op(collection, op, d),
            // The error's type is printed.
            StmtKind::Try { body, catches } => {
                block(body)
                    || catches.iter().any(|catch| {
                        self.variable(&catch.var).is_some() && (self.ty(&catch.error) || block(&catch.body))
                    })
            }
            StmtKind::Throw { error, message } => {
                matches!(error, Type::Lib(_)) && (self.ty(error) || self.expr(message, d))
            }
            StmtKind::SetField { target, field, value } => {
                self.variable(target).is_some() && self.symbols.get(field).is_some() && self.expr(value, d)
            }
            // `std::fixed` and `std::setprecision`.
            StmtKind::Decimals { .. } => true,
            // `<chrono>` and `<thread>` are the block's catalog headers.
            StmtKind::Wait { seconds } => self.expr(seconds, d),
            // A file stream.
            StmtKind::FileLines { line: file, .. }
            | StmtKind::OpenFile { file, .. }
            | StmtKind::WriteFile { file, .. } => self.variable(file).is_some(),
            StmtKind::StaticCheck { cond, .. } => self.expr(cond, d),
            // A standard sub-namespace adds its header, whether or not its
            // directive is written (06 §6.14.3 rule 6); `std` adds none (a
            // file with no standard header gets `<cstddef>`, which does not
            // count), and a user namespace none either.
            StmtKind::UsingNamespace { namespace } => match namespace {
                UsedNamespace::Standard(ns) => ns.header().is_some(),
                UsedNamespace::User(_) => false,
            },
        }
    }

    /// A change to the collection `collection`, which is used through its
    /// type.
    fn collection_op(&self, collection: &SymbolId, op: &CollectionChange, d: usize) -> bool {
        let Some(symbol) = self.variable(collection) else {
            return false;
        };
        let Type::Lib(app) = &symbol.ty else {
            return false;
        };
        let lib = app.ty();
        // `std::size_t` for a position that is not a literal.
        let position = |index: &Expr| self.expr(index, d) || !matches!(index.kind, ExprKind::Int(_));
        self.ty(&symbol.ty)
            || match op {
                CollectionChange::Add(value) => {
                    matches!(
                        lib,
                        LibType::Vector
                            | LibType::Deque
                            | LibType::Set
                            | LibType::Queue
                            | LibType::Stack
                            | LibType::PriorityQueue
                    ) && self.expr(value, d)
                }
                CollectionChange::SetItem { index, value, .. } => {
                    (if lib == LibType::Map {
                        self.expr(index, d)
                    } else {
                        position(index)
                    }) || self.expr(value, d)
                }
                CollectionChange::RemoveValue(value) => self.expr(value, d),
                // `b2c::remove_at`; `std::sort` (`<algorithm>`).
                CollectionChange::RemoveAt(_) | CollectionChange::Sort { .. } => true,
                CollectionChange::Clear | CollectionChange::RemoveNext => false,
            }
    }

    /// The object of a library member call or a range-`for`: used through
    /// its type, and text made a `std::string` object.
    fn object(&self, value: &Expr, d: usize) -> bool {
        self.expr(value, d) || self.result(&value.ty) || value.ty == Type::String
    }

    /// Whether an expression needs a standard header.
    #[allow(clippy::too_many_lines)] // one arm per expression, as code generation has them
    fn expr(&self, expr: &Expr, depth: usize) -> bool {
        if depth >= MAX_DEPTH || expr.ty == Type::Error {
            return false;
        }
        let d = depth + 1;
        let any = |exprs: &[Expr]| exprs.iter().any(|expr| self.expr(expr, d));
        // `std::size_t` for a position that is not a literal.
        let position = |index: &Expr| !matches!(index.kind, ExprKind::Int(_));
        match &expr.kind {
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Str(_)
            | ExprKind::Char(_)
            | ExprKind::Var(_)
            | ExprKind::Enumerator(_)
            | ExprKind::ErrorMessage(_) => false,
            ExprKind::Unary { operand, .. } => self.expr(operand, d),
            ExprKind::Binary { op, lhs, rhs } => {
                // Text joined with `+` uses `std::string`'s operator, and
                // text joined or compared with neither side a `std::string`
                // object makes the left one.
                let joins = *op == crate::sast::BinaryOp::Add && expr.ty == Type::String;
                let compares = matches!(
                    op,
                    crate::sast::BinaryOp::Lt
                        | crate::sast::BinaryOp::Le
                        | crate::sast::BinaryOp::Gt
                        | crate::sast::BinaryOp::Ge
                        | crate::sast::BinaryOp::Eq
                        | crate::sast::BinaryOp::Ne
                ) && lhs.ty == Type::String
                    && rhs.ty == Type::String;
                self.expr(lhs, d)
                    || self.expr(rhs, d)
                    || joins
                    || (compares && !is_std_string(lhs, 0) && !is_std_string(rhs, 0))
            }
            ExprKind::Conditional {
                cond,
                then_value,
                else_value,
            } => self.expr(cond, d) || self.expr(then_value, d) || self.expr(else_value, d),
            ExprKind::Call { function, args } => {
                let Some(symbol) = self
                    .symbols
                    .get(function)
                    .filter(|symbol| matches!(symbol.kind, SymbolKind::Function { .. }))
                else {
                    return false;
                };
                let params: &[SymbolId] = match &symbol.kind {
                    SymbolKind::Function { params, .. } => params,
                    _ => &[],
                };
                // The returned value is used through its type; text passed
                // to a text parameter is made a `std::string` object.
                self.result(&symbol.ty)
                    || args.iter().enumerate().any(|(index, arg)| {
                        self.expr(arg, d)
                            || params
                                .get(index)
                                .and_then(|param| self.symbols.get(param))
                                .is_some_and(|param| param.ty == Type::String && arg.ty == Type::String)
                    })
            }
            // `std::string` concatenation; the helpers.
            ExprKind::Join(_)
            | ExprKind::RandomInt { .. }
            | ExprKind::RandomReal { .. }
            | ExprKind::ToNumber { .. }
            | ExprKind::AsText(_)
            | ExprKind::MathCall { .. } => true,
            ExprKind::Convert { to, value } => {
                matches!(to, Type::Int | Type::Double | Type::Char | Type::Bool) && self.expr(value, d)
            }
            ExprKind::Item {
                collection,
                index,
                checked,
            } => {
                let by_position = indexed_by_position(&collection.ty);
                let cast = if *checked || !by_position {
                    by_position && position(index)
                } else {
                    position(index)
                };
                self.object(collection, d) || self.expr(index, d) || cast
            }
            ExprKind::Size(collection) | ExprKind::IsEmpty(collection) | ExprKind::TextLength(collection) => {
                self.object(collection, d)
            }
            ExprKind::Next(collection) => {
                matches!(
                    lib_type(&collection.ty),
                    Some(LibType::Queue | LibType::Stack | LibType::PriorityQueue)
                ) && self.object(collection, d)
            }
            ExprKind::Contains { collection, value } => {
                self.object(collection, d)
                    || match lib_type(&collection.ty) {
                        Some(LibType::Set | LibType::Map) => self.expr(value, d),
                        // `std::find` (`<algorithm>`).
                        Some(LibType::Vector | LibType::Deque) => true,
                        _ => false,
                    }
            }
            ExprKind::ListOf(items) => self.result(&expr.ty) || any(items),
            ExprKind::Field { object, field } => self.symbols.get(field).is_some() && self.expr(object, d),
            ExprKind::New { ty, fields: parts } => {
                let Some(SymbolKind::Struct { fields, .. }) = self.symbols.get(ty).map(|symbol| &symbol.kind)
                else {
                    return false;
                };
                if self.ty(&expr.ty) {
                    return true;
                }
                for (part, field) in parts.iter().zip(fields) {
                    if self.symbols.get(field).is_none() {
                        return false;
                    }
                    if part.as_ref().is_some_and(|part| self.expr(part, d)) {
                        return true;
                    }
                }
                false
            }
            ExprKind::Letter { text, index } => {
                self.object(text, d)
                    || self.expr(index, d)
                    || (indexed_by_position(&text.ty) && position(index))
            }
            ExprKind::TextCall { op, args } => self.text_call(*op, args, d),
            ExprKind::ReadLine { file, line } => {
                self.variable(file).is_some() && self.variable(line).is_some()
            }
            // `<filesystem>` is the block's catalog header.
            ExprKind::FileExists(path) => self.expr(path, d),
        }
    }

    /// The text operations: helpers, `std::format`, and members of the
    /// `std::string` object the text is made.
    fn text_call(&self, op: TextOp, args: &[Expr], d: usize) -> bool {
        let size_argument = |value: &Expr| self.expr(value, d) || !matches!(value.kind, ExprKind::Int(_));
        match (op, args) {
            (
                TextOp::ToLower
                | TextOp::ToUpper
                | TextOp::Split
                | TextOp::Trim
                | TextOp::ReplaceAll
                | TextOp::Format,
                _,
            )
            | (TextOp::Contains, [_, _]) => true,
            (TextOp::StartsWith | TextOp::EndsWith, [text, part]) => {
                self.standard == CppStandard::Cpp17 || self.object(text, d) || self.expr(part, d)
            }
            (TextOp::Part, [text, start, length]) => {
                self.object(text, d) || size_argument(start) || size_argument(length)
            }
            _ => false,
        }
    }
}

/// The library type of `ty`, if it is one.
fn lib_type(ty: &Type) -> Option<LibType> {
    match ty {
        Type::Lib(app) => Some(app.ty()),
        _ => None,
    }
}

/// Whether a type's items are found by an `int` position: a vector, a
/// deque or text.
fn indexed_by_position(ty: &Type) -> bool {
    match ty {
        Type::String => true,
        Type::Lib(app) => matches!(app.ty(), LibType::Vector | LibType::Deque),
        _ => false,
    }
}

/// Whether the C++ of a text expression is a `std::string` object rather
/// than a literal (`b2c-codegen`'s `is_std_string`).
fn is_std_string(expr: &Expr, depth: usize) -> bool {
    if expr.ty != Type::String || depth > MAX_DEPTH {
        return false;
    }
    match &expr.kind {
        ExprKind::Var(_)
        | ExprKind::Call { .. }
        | ExprKind::Join(_)
        | ExprKind::Binary { .. }
        | ExprKind::Item { .. }
        | ExprKind::Next(_)
        | ExprKind::TextCall { .. } => true,
        ExprKind::Conditional {
            then_value,
            else_value,
            ..
        } => is_std_string(then_value, depth + 1) || is_std_string(else_value, depth + 1),
        _ => false,
    }
}
