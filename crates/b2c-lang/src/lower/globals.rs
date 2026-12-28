//! Lowering the globals and *flip* of W2 (`docs/plans/m3-contracts/w2.md`
//! §1.9, §2.7): package C2.
//!
//! A global (`var.global`) is declared before any function, so that every
//! parameter, default value and body of its module sees it whatever its
//! canvas position, and a local or a parameter with its name is
//! `B2C-W0501`. Its starting value is lowered once every function is
//! declared, before any body, and checked by L10 (`consts.rs`) in an order
//! where a constant's value is known before another global's starting value
//! reads it: a constant's value then folds wherever it is used, a `case`
//! label included. A constant of type `bool`, `char`, `int` or `double`
//! whose value is a constant expression is printed `constexpr`, any other
//! one `const`. A constant needs a value (`B2C-E0430`) and can't be changed
//! (`B2C-E0308`). A global of type `auto` takes the type of its starting
//! value, as *create*'s does: that value is lowered before the default
//! values, so everything that reads the global sees the type (`B2C-E0309`
//! without a value). The declaration graph (`order.rs`) puts the globals in
//! order, and reports a circle of them (`B2C-E0421`).
//!
//! In a project of several modules (w3-modules.md §1.3, §2.1) a global
//! ticked *share with other modules* is seen by every module that has no
//! global of its name, and its module's header declares it: `extern` for a
//! variable or a `const` constant, `inline constexpr` with its value for a
//! `constexpr` constant. A shared constant whose value names something its
//! module does not share is not `constexpr` (the header could not print
//! the value), so other modules see it only as `extern const`, which is no
//! constant expression there (`B2C-E0424` as a `case` label). Names are
//! unique among the module's own globals, structs, enums and functions; a
//! name shared by two modules is `B2C-E0210`, and one that is not shared
//! but is another's shared name `B2C-E0213` (`crate::layout`).
//!
//! *flip* turns a `bool` variable that may change to its other value.

use std::collections::{BTreeMap, BTreeSet};

use b2c_ir::CollectBTree;
use b2c_ir::diag::Part;
use b2c_ir::ids::{BlockId, SymbolId};
use b2c_ir::sast::{Expr, ExprKind, GlobalDef, Item, ItemKind, StmtKind, Symbol, SymbolKind};
use b2c_ir::sig::PartType;
use b2c_ir::types::Type;
use b2c_model::Block;

use super::convert::Subject;
use super::{ItemCtx, Lowerer, TypeUse, field, sorted_blocks};
use crate::messages::quoted;
use crate::{access, codes, consts, flow};

/// A global that [`Lowerer::declare_globals`] put in the table, for
/// [`Lowerer::lower_globals`].
pub(super) struct DeclaredGlobal<'d> {
    /// The defining module's index.
    module: usize,
    /// The `var.global` block.
    block: &'d Block,
    /// Its symbol.
    sym: SymbolId,
    /// Whether its type is `auto`: its symbol's type is then worked out from
    /// its starting value ([`Lowerer::type_auto_globals`]).
    auto: bool,
}

impl<'d> Lowerer<'d> {
    /// Declares every enabled global of the program, after the user types
    /// (a global may hold one) and before the functions. Its name is unique
    /// among its module's globals, structs, enums and functions
    /// (`B2C-E0210`): two definitions with one name in one file would be
    /// ambiguous. Globals of different modules may share a name unless one
    /// of them is shared (`crate::layout`: `B2C-E0210`, `B2C-E0213`).
    pub(super) fn declare_globals(&mut self) -> Vec<DeclaredGlobal<'d>> {
        let document = self.document;
        let mut declared = Vec::new();
        for (index, module) in document.modules.iter().enumerate() {
            self.enter_module(index, &module.id);
            let mut names: BTreeMap<String, SymbolId> = BTreeMap::new();
            for block in sorted_blocks(module, &self.namespaces.undeclared) {
                if block.disabled || block.block_type != "var.global" {
                    continue;
                }
                if let Some((sym, auto)) = self.declare_global(block, &mut names) {
                    declared.push(DeclaredGlobal {
                        module: index,
                        block,
                        sym,
                        auto,
                    });
                }
            }
        }
        declared
    }

    /// Declares one global's symbol. Returns it when it is in the table,
    /// with whether its type is `auto`. Such a global's type is unknown
    /// (`Type::Error`) until its starting value is lowered.
    ///
    /// A shared global is declared in its module's header with its type
    /// (`extern T name;`), which `auto` cannot be: C++ refuses `extern auto`,
    /// and a header that printed the type worked out from the value would
    /// change with the value, which modules.md §3.6 rules out. So a shared
    /// global's `auto` is still refused as no type of the block, until the
    /// owner decides (deviations-review.md, W2-15).
    fn declare_global(
        &mut self,
        block: &Block,
        names: &mut BTreeMap<String, SymbolId>,
    ) -> Option<(SymbolId, bool)> {
        let name_loc = self.loc(&block.id, field("NAME"));
        let is_const = self.choice(block, "KIND", false, &[("variable", false), ("constant", true)]);
        let shared = self.shared_tick(block);
        let auto = !shared && access::text_field(block, "TYPE", Some("int")).ok() == Some("auto");
        let ty = if auto {
            Type::Error
        } else {
            self.type_setting(block, "TYPE", "int", TypeUse::Variable)
        };
        let Ok(decl) = access::decl_field(block, "NAME") else {
            self.incomplete(name_loc, "This global needs a name.");
            return None;
        };
        let ident = self.ident(&decl.name, &name_loc, true);
        // Unique in its namespace (`geo::count` and `count` may both exist).
        let key = self.scoped(&block.id, &decl.name);
        self.check_definition_name(&key, &decl.name, &name_loc, names);
        let symbol = Symbol {
            name: ident,
            kind: SymbolKind::Global { is_const },
            ty,
            origin: self.origin(&block.id, field("NAME")),
        };
        if !self.insert_symbol(&decl.sym, &decl.name, symbol, name_loc) {
            return None;
        }
        names.entry(key.clone()).or_insert_with(|| decl.sym.clone());
        if shared {
            self.share(block, &decl.name, &decl.sym);
        }
        let module = self.module_index;
        if let Some(globals) = self.module_globals.get_mut(module) {
            globals.entry(key.clone()).or_insert_with(|| decl.sym.clone());
        }
        // The scopes hold this module's globals (`enter_module`): one more,
        // not a copy of them all. A namespace's global is there by its
        // qualified name, which no local name hides.
        self.scopes.add_global(&key, &decl.sym);
        Some((decl.sym.clone(), auto))
    }

    /// Reports a global named like another global, a struct, an enum or a
    /// function of its module in the same namespace (`B2C-E0210`); `key` is
    /// its name with its namespaces ([`Lowerer::scoped`]).
    fn check_definition_name(
        &mut self,
        key: &str,
        name: &str,
        location: &b2c_ir::diag::Location,
        names: &BTreeMap<String, SymbolId>,
    ) {
        if let Some(other) = names.get(key).cloned() {
            let message = format!(
                "There is already a global called {}. Rename one of them.",
                quoted(name)
            );
            self.error_with_decl(
                codes::DUPLICATE_NAME,
                location.clone(),
                message,
                &other,
                "the other global",
            );
            return;
        }
        let user_type = self.module_type(self.module_index, key).cloned();
        let function = self
            .module_functions
            .get(self.module_index)
            .and_then(|functions| functions.get(key))
            .cloned();
        let (other, what, note) = match (user_type, function) {
            (Some(other), _) => (other, "a struct or enum", "the type"),
            (None, Some(other)) => (other, "a function", "the function"),
            (None, None) => return,
        };
        let message = format!(
            "There is already {what} called {}, and C++ would not know which of the two the name means. Rename \
             the global or the other one.",
            quoted(name)
        );
        self.error_with_decl(codes::DUPLICATE_NAME, location.clone(), message, &other, note);
    }

    /// Lowers the starting values of the globals whose type is `auto`, once
    /// every function is declared and before any default value, so that
    /// whatever reads such a global (a default value, another global's
    /// value, a body) sees the type its value gives it, as *create*'s
    /// `auto` does (w2.md §1.9). A value that reads another `auto` global
    /// is lowered after that one, whatever the order of the blocks; in a
    /// circle (`B2C-E0421`, which the declaration graph reports) a global
    /// read before its value is lowered has no type yet (`Type::Error`, no
    /// further report). The items wait in `global_items`, which
    /// [`Lowerer::lower_globals`] checks with the others.
    pub(super) fn type_auto_globals(&mut self, globals: &[DeclaredGlobal<'d>]) {
        let auto: BTreeMap<&SymbolId, usize> = globals
            .iter()
            .enumerate()
            .filter(|(_, global)| global.auto)
            .map(|(index, global)| (&global.sym, index))
            .collect_map();
        if auto.is_empty() {
            return;
        }
        // The `auto` globals each one's value names, from its blocks: the
        // order must be known before any of them is lowered.
        let needs: Vec<Vec<usize>> = globals
            .iter()
            .map(|global| {
                if !global.auto {
                    return Vec::new();
                }
                b2c_model::outside_refs(std::slice::from_ref(global.block))
                    .iter()
                    .filter_map(|sym| auto.get(sym).copied())
                    .collect()
            })
            .collect();
        // Depth first, in block order: each global after those it needs.
        let mut state = vec![Visit::New; globals.len()];
        for start in (0..globals.len()).filter(|&index| globals[index].auto) {
            let mut stack = vec![(start, 0usize)];
            while let Some((index, next)) = stack.pop() {
                if next == 0 {
                    if state[index] != Visit::New {
                        continue;
                    }
                    state[index] = Visit::Open;
                }
                if let Some(&need) = needs[index].get(next) {
                    stack.push((index, next + 1));
                    if state[need] == Visit::New {
                        stack.push((need, 0));
                    }
                    continue;
                }
                state[index] = Visit::Done;
                self.lower_global(&globals[index]);
            }
        }
    }

    /// Lowers one global's starting value into `global_items`, in its
    /// module.
    fn lower_global(&mut self, global: &DeclaredGlobal<'d>) {
        let document = self.document;
        self.enter_module(global.module, &document.modules[global.module].id);
        if let Some(item) = self.global_item(global.block, &global.sym, global.auto) {
            self.global_items.insert(global.block.id.clone(), item);
        }
    }

    /// Lowers the globals' starting values (but those of the `auto` globals,
    /// lowered already), then checks them (L10) in an order where a constant
    /// is checked, and its value recorded, before a global whose starting
    /// value reads it; globals that read each other in a circle
    /// (`B2C-E0421`, reported by the declaration graph) are checked in block
    /// order. The items wait in `global_items` for their module.
    pub(super) fn lower_globals(&mut self, globals: &[DeclaredGlobal<'d>]) {
        let document = self.document;
        let mut modules: BTreeMap<BlockId, usize> = BTreeMap::new();
        for global in globals {
            if !global.auto {
                self.lower_global(global);
            }
            modules.insert(global.block.id.clone(), global.module);
        }
        // Each waiting global, in block order, with the constants of the
        // program it reads and that are not checked yet (itself left out).
        // Checking one makes ready each global that waits for it alone; a
        // circle (no global ready) goes on with the first in block order.
        let order: Vec<BlockId> = self.global_items.keys().cloned().collect();
        let constants: BTreeMap<&SymbolId, usize> = order
            .iter()
            .enumerate()
            .filter_map(
                |(index, id)| match self.global_items.get(id).map(|item| &item.kind) {
                    Some(ItemKind::Global(def))
                        if matches!(
                            self.symbols.get(&def.symbol).map(|symbol| &symbol.kind),
                            Some(SymbolKind::Global { is_const: true })
                        ) =>
                    {
                        Some((&def.symbol, index))
                    }
                    _ => None,
                },
            )
            .collect_map();
        let mut waits = vec![0usize; order.len()];
        let mut waiting_for: Vec<Vec<usize>> = vec![Vec::new(); order.len()];
        for (index, id) in order.iter().enumerate() {
            let Some(ItemKind::Global(def)) = self.global_items.get(id).map(|item| &item.kind) else {
                continue;
            };
            for sym in reads(def.init.as_ref()) {
                if let Some(&constant) = constants.get(sym)
                    && constant != index
                {
                    waits[index] += 1;
                    waiting_for[constant].push(index);
                }
            }
        }
        let mut ready: BTreeSet<usize> = (0..order.len()).filter(|&index| waits[index] == 0).collect_set();
        let mut left: BTreeSet<usize> = (0..order.len()).collect_set();
        while let Some(index) = ready.pop_first().or_else(|| left.first().copied()) {
            left.remove(&index);
            ready.remove(&index);
            for &other in &waiting_for[index] {
                waits[other] -= 1;
                if waits[other] == 0 && left.contains(&other) {
                    ready.insert(other);
                }
            }
            let id = &order[index];
            let module = modules.get(id).copied().unwrap_or(0);
            self.enter_module(module, &document.modules[module].id);
            self.check_global(id);
        }
    }

    /// Lowers one global's starting value into its item. A global of type
    /// `auto` takes the type of its value, as *create*'s does; without a
    /// value it has none (`B2C-E0309`).
    fn global_item(&mut self, block: &Block, sym: &SymbolId, auto: bool) -> Option<Item> {
        let symbol = self.symbols.get(sym)?.clone();
        let SymbolKind::Global { is_const } = symbol.kind else {
            return None;
        };
        let name = self.raw_name(sym);
        self.begin_item(ItemCtx::Main);
        self.item_at(&block.id);
        self.record_block(&block.id);
        self.add_headers(block, true);
        self.record_input(&block.id, "VALUE");
        // `where = { T = "value" }`, and `T` on `TYPE`, `NAME` and `VALUE`,
        // as on *create* (slots.md §5).
        let mut typed = self.typed(self.block_sig(&block.block_type));
        let declared = if auto {
            PartType::Auto
        } else {
            PartType::Known(symbol.ty.clone())
        };
        typed.field("TYPE", declared);
        self.typed_input(block, &mut typed, "VALUE", false);
        let typing = self.type_parts(block, &mut typed, None);
        let init = typed.take("VALUE");
        self.report_field_fit(block, &typed, &typing, "TYPE");
        if let Some(value) = &init {
            self.report_fit(&typed, &typing, "VALUE", value, &Subject::Variable(name.clone()));
        } else if is_const {
            let location = self.loc(
                &block.id,
                Part::Input {
                    name: String::from("VALUE"),
                },
            );
            self.incomplete(
                location,
                format!(
                    "{} is a constant, so it needs a value: give it one, or choose 'variable'.",
                    quoted(&name)
                ),
            );
        }
        if auto {
            let ty = if let Some(value) = &init {
                typing
                    .declares
                    .get("NAME")
                    .cloned()
                    .unwrap_or_else(|| value.ty.clone())
            } else {
                let message = format!(
                    "{} has the type 'auto', so it needs a starting value to take its type from. Give it a \
                     value, or choose a type.",
                    quoted(&name)
                );
                let location = self.loc(&block.id, field("NAME"));
                self.diags.error(codes::AUTO_WITHOUT_VALUE, location, message);
                Type::Error
            };
            if let Some(symbol) = self.symbols.symbols.get_mut(sym) {
                symbol.ty = ty;
            }
        }
        Some(Item {
            kind: ItemKind::Global(GlobalDef {
                symbol: sym.clone(),
                init,
                constexpr: false,
                written_auto: auto,
            }),
            origin: self.origin(&block.id, Part::Whole),
            comment: self.comment(block),
            headers: std::mem::take(&mut self.headers),
            shared: false,
            namespace: None,
        })
    }

    /// Checks a lowered global (nesting, flow, L10), recording a constant's
    /// value, and marks a constant `constexpr` when C++ allows it: a
    /// `bool`, `char`, `int` or `double` whose value is a constant
    /// expression (w2.md §2.7), and, for a shared one, whose value names
    /// nothing its module does not share, since its header prints the value
    /// (w3-modules.md §1.3, §2.4). A shared constant that is not `constexpr`
    /// is `extern const` in its header: no constant expression in another
    /// module.
    fn check_global(&mut self, id: &BlockId) {
        let Some(mut item) = self.global_items.remove(id) else {
            return;
        };
        if self.check_nesting(&item) {
            flow::check_item(&item, &self.symbols, &mut self.diags);
            let opaque = self.opaque_constants();
            consts::check_item(
                &item,
                &self.symbols,
                consts::Seen {
                    unchecked: self.unchecked,
                    opaque: &opaque,
                    standard: self.document.project.language.standard,
                },
                &mut self.diags,
                &mut self.constants,
                &mut self.constexprs,
            );
        }
        let shared = self.shared_blocks.contains(id);
        if let ItemKind::Global(def) = &item.kind {
            let symbol = self.symbols.get(&def.symbol);
            let scalar = symbol.is_some_and(|symbol| {
                matches!(symbol.ty, Type::Bool | Type::Char | Type::Int | Type::Double)
            });
            let constexpr = scalar
                && self
                    .constants
                    .get(&def.symbol)
                    .is_some_and(|constant| constant.constant_expression)
                && !(shared && def.init.as_ref().is_some_and(|value| self.names_private(value)));
            let constant =
                symbol.is_some_and(|symbol| matches!(symbol.kind, SymbolKind::Global { is_const: true }));
            if shared && constant && !constexpr {
                self.extern_constants
                    .insert(def.symbol.clone(), self.module_index);
            }
            if constexpr {
                // Printed `constexpr`, so a constant expression may read it,
                // a decimal number too.
                self.constexprs.insert(def.symbol.clone());
            }
            if let ItemKind::Global(def) = &mut item.kind {
                def.constexpr = constexpr;
            }
        }
        self.global_items.insert(id.clone(), item);
    }

    /// Whether a value names a definition of the module being lowered that
    /// the module does not share: a function it calls, a global it reads, an
    /// enum value's enum, or a struct or enum its values have.
    fn names_private(&self, value: &Expr) -> bool {
        let mut stack = vec![value];
        while let Some(expr) = stack.pop() {
            let mut named: Vec<&SymbolId> = Vec::new();
            match &expr.kind {
                ExprKind::Call { function, .. } => named.push(function),
                ExprKind::Var(sym) => named.push(sym),
                ExprKind::Enumerator(value) => {
                    if let Some(SymbolKind::Enumerator { owner }) = self.symbols.get(value).map(|s| &s.kind) {
                        named.push(owner);
                    }
                }
                _ => {}
            }
            let mut types = vec![&expr.ty];
            while let Some(ty) = types.pop() {
                match ty {
                    Type::Named(id) => named.push(id),
                    Type::Lib(app) => types.extend(app.args()),
                    _ => {}
                }
            }
            if named.into_iter().any(|sym| self.is_private_definition(sym)) {
                return true;
            }
            stack.extend(flow::children(expr));
        }
        false
    }

    /// Whether a symbol is a definition (a function, struct, enum or global)
    /// of the module being lowered that the module does not share.
    fn is_private_definition(&self, sym: &SymbolId) -> bool {
        let Some(decl) = self.decls.get(sym) else {
            return false;
        };
        let definition = matches!(
            self.symbols.get(sym).map(|symbol| &symbol.kind),
            Some(
                SymbolKind::Function { .. }
                    | SymbolKind::Struct { .. }
                    | SymbolKind::Enum { .. }
                    | SymbolKind::Global { .. }
            )
        );
        definition && decl.module == self.module_index && !self.shared_symbols.contains(sym)
    }

    /// *flip* (`done = !done;`): a `bool` variable that may change.
    pub(super) fn global_statement(&mut self, block: &Block) -> Option<StmtKind> {
        let (target, ty) = self.target(block)?;
        if let Some(ty) = ty.filter(|ty| *ty != Type::Bool && *ty != Type::Error)
            && self.checking()
        {
            let message = format!(
                "Only a true/false variable can be flipped, but {} holds {}.",
                self.name_of(&target),
                crate::messages::a_type(&ty, &self.symbols)
            );
            let location = self.loc(&block.id, field("VAR"));
            self.diags.error(codes::CONVERSION, location, message);
        }
        Some(StmtKind::Flip { target })
    }
}

/// Where [`Lowerer::type_auto_globals`]' walk is with a global.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Visit {
    /// Not reached yet.
    New,
    /// Reached; its needs are being lowered.
    Open,
    /// Lowered.
    Done,
}

/// The symbols an expression reads, at any depth.
fn reads(expr: Option<&Expr>) -> BTreeSet<&SymbolId> {
    let mut found = BTreeSet::new();
    let mut stack: Vec<&Expr> = expr.into_iter().collect();
    while let Some(expr) = stack.pop() {
        if let ExprKind::Var(sym) = &expr.kind {
            found.insert(sym);
        }
        stack.extend(flow::children(expr));
    }
    found
}
