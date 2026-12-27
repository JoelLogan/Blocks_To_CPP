//! The lookup model, M3 subset (06 §6.14.2, §6.14.6; w3-modules.md §2.12,
//! package N2): how each reference to a namespace-scope entity is written,
//! the `using namespace` directives of each module's `.cpp`, and the
//! problems they cause.
//!
//! * **Directives.** A *use namespace … in this file* block nominates `std`,
//!   a standard sub-namespace (`std::chrono`, which adds its header) or a
//!   top-level user namespace for its module's `.cpp`; *Textbook
//!   style* nominates `std` in each `.cpp` that includes a standard header,
//!   itself, through `b2c_support.hpp` or through a project header (06
//!   §6.14.3 rule 2), which is where it writes its directive
//!   (`b2c_ir::standard_headers`, recorded as `Directives::standard_header`
//!   for code generation). A block
//!   that another source already covers is `B2C-I0523`; a namespace that is
//!   gone `B2C-E0201`, a nested one or something else `B2C-E0207`, one the
//!   file cannot see `B2C-E0203`, a C++20 sub-namespace in C++17
//!   `B2C-E0703`. Naming a namespace whose members only another module's
//!   header declares adds that header.
//! * **Regions.** A *use namespace … here* block nominates its namespace
//!   from its place to the end of its statement list (06 §6.14.1, §6.14.3
//!   rule 3): the references there are spelled with it nominated too, and
//!   the standard names it covers written short there. It is redundant
//!   (`B2C-I0523`, writes nothing) inside its own namespace, or where
//!   Textbook style, a file block or an earlier, outer statement block
//!   already nominates the namespace, counted in that order (rule 5).
//! * **Lookup.** At a reference, C++ looks in the enclosing user namespaces
//!   from the innermost out, then in the global namespace together with
//!   the module's anonymous namespace and the nominated namespaces, and
//!   stops at the first scope that declares the name. A reference is
//!   written plainly only when that finds exactly the intended entity (for
//!   a function, exactly its overload set); otherwise `::name` for an
//!   entity of the global or the anonymous namespace and `geo::name` for a
//!   member of a user namespace (`::geo::name` when a namespace or type of
//!   an enclosing user namespace is called `geo` too, 06 §6.14.2: `geo` is
//!   contested). A user function is qualified also when a
//!   nominated namespace declares its name, and for argument-dependent
//!   lookup when the namespace of an argument's struct or enum (also inside
//!   a collection) other than its own declares a function of its name.
//!   `std` as an associated namespace qualifies nothing in M3 (w3-modules.md
//!   §7.1): a user function's parameters match its arguments exactly, so it
//!   wins over `std`'s templates, and the functions of `std` that are no
//!   templates and take text are `B2C-E0220`. What a shared item's header
//!   prints is looked up as a header sees it: with no directive, and with
//!   every module's shared definitions, since a `.cpp` may include any other
//!   header before it; what its `.cpp` prints too is written plainly only
//!   when it is plain in both. Blocks and functions are scopes too: a
//!   reference to a global or function that a local, parameter, loop
//!   variable, caught error or opened file of its name hides where it is
//!   (recorded by the lowering in `Lowerer::hidden`) is never plain, so it
//!   is `::name` or `geo::name`; a hidden local or parameter, which C++
//!   cannot qualify, stays `B2C-E0205` (`resolve.rs`). M3 has no classes,
//!   library packs or Raw C++, so their rules wait for M4: a struct field's
//!   default value naming a global called like a field stays `B2C-E0205`.
//! * **Standard names** are written short where a directive nominates
//!   their namespace only when no declaration of the program is spelled
//!   like them, no other namespace nominated there declares them and, for a
//!   sub-namespace's name, the standard headers do not declare it in the
//!   global namespace too (06 §6.14.5): `Spellings::short_standard`,
//!   `short_sub` and each region's `short`.
//! * **`B2C-E0215`**: a struct or enum referred to in a module whose
//!   nominated namespaces declare a type or namespace of its name, and a
//!   top-level user namespace named like a namespace or type that a
//!   namespace nominated where it is named declares; only the names of the
//!   project's standard count. A region counts for what is referred to in
//!   it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use b2c_ir::CollectBTree;
use b2c_ir::diag::{DiagSource, Diagnostic, Location};
use b2c_ir::ids::{BlockId, ModuleId, SymbolId};
use b2c_ir::layout::Layout;
use b2c_ir::sast::{
    self, CppStandard, Expr, ExprKind, Item, ItemKind, Module, StmtKind, SymbolKind, UsedNamespace,
};
use b2c_ir::spelling::{DirectiveSource, Directives, Region, ShortNames, Spelling, Spellings};
use b2c_ir::standard_headers::StandardHeaders;
use b2c_ir::std_names::StdNameKind;
use b2c_ir::std_namespaces::{StdNamespace, declared_globally};
use b2c_ir::types::Type;
use b2c_model::{Block, FieldValue};

use super::{Lowerer, field};
use crate::codes;
use crate::layout::{body_stmts, stmt_symbols, user_types};
use crate::messages::quoted;
use crate::order::item_symbol;

/// A checked *use namespace … in this file* block and what it names: a
/// standard namespace, or a top-level user namespace by the symbol that
/// stands for it.
#[derive(Debug, Clone)]
pub(super) struct UseBlock {
    block: BlockId,
    nominee: UsedNamespace,
}

/// A name typed in a slot that no local declares, reported `B2C-E0441` at
/// its `text` token while lowering: [`Lowerer::spell`] makes it
/// `B2C-E0216` when several entities share it (06 §6.14.11).
#[derive(Debug, Clone)]
pub(super) struct TypedName {
    /// Where the token is (the `B2C-E0441`'s location).
    pub(super) location: Location,
    /// The block whose slot holds it.
    pub(super) block: BlockId,
    /// The name.
    pub(super) name: String,
    /// The module's index.
    pub(super) module: usize,
    /// The namespace of the item it is in (the symbol that stands for it).
    pub(super) namespace: Option<SymbolId>,
}

/// What a definition is, for lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DefKind {
    Function,
    Type,
    Global,
}

/// A namespace-scope definition of the program.
#[derive(Debug, Clone, Copy)]
struct Def<'p> {
    sym: &'p SymbolId,
    name: &'p str,
    /// Its innermost namespace (the symbol that stands for it).
    ns: Option<&'p SymbolId>,
    module: usize,
    shared: bool,
    kind: DefKind,
}

impl Def<'_> {
    /// Whether `self` is `target` or, for a function, one of its overloads.
    fn same_entity(&self, target: &Def<'_>) -> bool {
        self.sym == target.sym
            || (self.kind == DefKind::Function
                && target.kind == DefKind::Function
                && self.ns == target.ns
                && self.name == target.name)
    }
}

/// A reference found in an item: the block that holds it, what it names,
/// for a call the arguments' types, and where it is printed.
struct Reference<'p> {
    block: &'p BlockId,
    target: &'p SymbolId,
    args: Vec<&'p Type>,
    printed: Printed,
}

/// Where a part of an item is printed, which decides the lookups that
/// spell its references.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Printed {
    /// In its module's `.cpp`, after the directives.
    Source,
    /// In its module's header only (a shared function's default values, a
    /// shared struct's fields, a shared `constexpr` global's value).
    Header,
    /// In both (a shared function's result and parameter types, a shared
    /// global's type): the spelling must be right in each.
    Both,
}

/// Where lookup at a reference happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// In module `.0`'s `.cpp`, which sees its own definitions and those
    /// other modules share in a header it includes.
    Source(usize),
    /// In a header, where no directive is. A `.cpp` may include it after
    /// any other module's header, so it may see every shared definition.
    Header,
}

/// *Textbook style* for [`Lowerer::directives`]: whether it is on, and
/// which `.cpp` files include a standard header, where it writes its
/// directive.
struct Textbook<'h> {
    on: bool,
    headers: &'h StandardHeaders,
}

/// What already nominates the namespace of a redundant *use namespace*
/// block (06 §6.14.3 rule 5).
#[derive(Debug, Clone)]
enum InUse {
    /// Textbook style, in a `.cpp` that includes a standard header.
    Setting,
    /// The file block with the smallest ID.
    FileBlock(BlockId),
    /// The outermost earlier statement block whose region holds the block.
    StatementBlock(BlockId),
    /// The function it is in is inside the namespace.
    Inside,
}

impl From<DirectiveSource> for InUse {
    fn from(source: DirectiveSource) -> Self {
        match source {
            DirectiveSource::Setting => Self::Setting,
            DirectiveSource::Block(block) => Self::FileBlock(block),
        }
    }
}

/// The places where lookup happens, as contexts of nominated namespaces:
/// first each module's file context (index = module), then each region's.
struct Places<'p> {
    /// The namespaces nominated in each context.
    contexts: Vec<Nominated<'p>>,
    /// The module of each context.
    module: Vec<usize>,
    /// The number of modules, whose file contexts come first.
    files: usize,
    /// The context of each block in a region; any other block is in its
    /// module's file context.
    at: BTreeMap<&'p BlockId, usize>,
    /// The context each *use namespace … here* block that writes its
    /// directive opens.
    opens: BTreeMap<&'p BlockId, usize>,
}

impl<'p> Places<'p> {
    /// The file contexts, one for each module.
    fn files(files: Vec<Nominated<'p>>) -> Self {
        Places {
            module: (0..files.len()).collect(),
            files: files.len(),
            contexts: files,
            at: BTreeMap::new(),
            opens: BTreeMap::new(),
        }
    }

    /// The context of `block`, in module `m`.
    fn of(&self, block: &BlockId, m: usize) -> usize {
        self.at.get(block).copied().unwrap_or(m)
    }

    /// Whether `context` is a module's file context.
    fn is_file(&self, context: usize) -> bool {
        context < self.files
    }
}

/// The walk of one module's bodies for its *use namespace … here* blocks
/// (06 §6.14.1, §6.14.3 rules 3 and 5): which write their directive, the
/// context of each block in a region, and `B2C-I0523` for the others.
struct RegionWalk<'a, 'p> {
    lowerer: &'p Lowerer<'p>,
    model: &'a Model<'p>,
    m: usize,
    /// The user namespaces of the function walked, outermost first.
    ctx: Vec<&'p SymbolId>,
    /// The module's file directives.
    file: &'a Directives,
    /// The statement blocks that write their directive whose regions hold
    /// the place walked, outermost first.
    active: Vec<(&'p UsedNamespace, &'p BlockId)>,
    places: &'a mut Places<'p>,
    regions: &'a mut BTreeMap<BlockId, Region>,
    reports: &'a mut Vec<Diagnostic>,
    /// Whether a *use namespace std here* block writes its directive.
    std_here: bool,
}

impl<'p> RegionWalk<'_, 'p> {
    /// Walks every body of `module`.
    fn module(&mut self, module: &'p Module) {
        for item in &module.items {
            let body = match &item.kind {
                ItemKind::Main(def) => &def.body,
                ItemKind::Function(def) => &def.body,
                _ => continue,
            };
            self.ctx = self.lowerer.symbols.namespace_path(item.namespace.as_ref());
            self.active.clear();
            self.list(body, self.m);
        }
    }

    /// Walks a statement list whose first statement is in `context`.
    fn list(&mut self, list: &'p sast::Block, mut context: usize) {
        let depth = self.active.len();
        for stmt in &list.stmts {
            self.place(&stmt.origin.block, context);
            if let StmtKind::UsingNamespace { namespace } = &stmt.kind {
                context = self.directive(&stmt.origin.block, namespace, context);
                continue;
            }
            let (exprs, lists) = crate::nesting::parts(stmt);
            let mut stack = exprs;
            while let Some(expr) = stack.pop() {
                self.place(&expr.origin.block, context);
                stack.extend(crate::flow::children(expr));
            }
            for inner in lists {
                self.list(inner, context);
            }
        }
        self.active.truncate(depth);
    }

    /// Records that `block` is in `context`.
    fn place(&mut self, block: &'p BlockId, context: usize) {
        if context != self.m {
            self.places.at.insert(block, context);
        }
    }

    /// A *use namespace … here* block in `context`: the context after it.
    fn directive(&mut self, block: &'p BlockId, nominee: &'p UsedNamespace, context: usize) -> usize {
        if let Some(source) = self.source(nominee) {
            self.reports
                .push(self.lowerer.in_use(self.m, block, nominee, &source, true));
            self.regions.insert(block.clone(), Region::default());
            return context;
        }
        let symbols = &self.lowerer.symbols;
        let standing = match nominee {
            UsedNamespace::User(standing) => symbols.symbols.get_key_value(standing).map(|(key, _)| key),
            UsedNamespace::Standard(_) => None,
        };
        // Only namespaces count for the name of a using-directive.
        let global = standing
            .and_then(|standing| symbols.get(standing))
            .is_some_and(|symbol| {
                self.ctx.iter().any(|scope| {
                    self.model
                        .children
                        .contains_key(&(Some(*scope), symbol.name.as_str()))
                })
            });
        self.std_here |= *nominee == UsedNamespace::Standard(StdNamespace::Std);
        let next = self.places.contexts.len();
        let nominated = self.places.contexts[context].with(nominee, standing);
        self.places.contexts.push(nominated);
        self.places.module.push(self.m);
        self.places.opens.insert(block, next);
        self.active.push((nominee, block));
        self.regions.insert(
            block.clone(),
            Region {
                written: true,
                global,
                short: None,
            },
        );
        next
    }

    /// What already nominates `nominee` at the place walked, counted in
    /// the order of 06 §6.14.3 rule 5.
    fn source(&self, nominee: &UsedNamespace) -> Option<InUse> {
        let file = self.file;
        let from_file = match nominee {
            UsedNamespace::User(standing) if self.ctx.contains(&standing) => return Some(InUse::Inside),
            UsedNamespace::Standard(StdNamespace::Std) => file.std.clone().map(InUse::from),
            UsedNamespace::Standard(ns) => file
                .sub
                .iter()
                .find(|(sub, _)| sub == ns)
                .map(|(_, block)| InUse::FileBlock(block.clone())),
            UsedNamespace::User(standing) => file
                .user
                .iter()
                .find(|(user, _)| user == standing)
                .map(|(_, block)| InUse::FileBlock(block.clone())),
        };
        from_file.or_else(|| {
            self.active
                .iter()
                .find(|(active, _)| *active == nominee)
                .map(|(_, block)| InUse::StatementBlock((*block).clone()))
        })
    }
}

/// The namespaces nominated at a place: those a module's `.cpp`
/// nominates, with, in a region, those of the statement blocks in effect.
#[derive(Debug, Default, Clone)]
struct Nominated<'p> {
    std: bool,
    /// The standard sub-namespaces, in the list's order.
    subs: Vec<StdNamespace>,
    user: Vec<&'p SymbolId>,
}

impl<'p> Nominated<'p> {
    /// The standard namespaces nominated, `std` first.
    fn standard(&self) -> impl Iterator<Item = StdNamespace> + '_ {
        self.std
            .then_some(StdNamespace::Std)
            .into_iter()
            .chain(self.subs.iter().copied())
    }

    /// These and `nominee`, which `standing` stands for when it is a user
    /// namespace.
    fn with(&self, nominee: &UsedNamespace, standing: Option<&'p SymbolId>) -> Self {
        let mut out = self.clone();
        match nominee {
            UsedNamespace::Standard(StdNamespace::Std) => out.std = true,
            UsedNamespace::Standard(sub) => {
                if !out.subs.contains(sub) {
                    out.subs.push(*sub);
                    // Pushed only when absent, so the namespaces are unique:
                    // the unstable sort gives the stable sort's order.
                    out.subs.sort_unstable();
                }
            }
            UsedNamespace::User(_) => {
                if let Some(standing) = standing
                    && !out.user.contains(&standing)
                {
                    out.user.push(standing);
                }
            }
        }
        out
    }
}

/// The program as lookup sees it.
struct Model<'p> {
    defs: BTreeMap<&'p SymbolId, Def<'p>>,
    by_name: BTreeMap<(Option<&'p SymbolId>, &'p str), Vec<&'p SymbolId>>,
    /// The namespaces by their enclosing namespace and name (the symbols
    /// that stand for them).
    children: BTreeMap<(Option<&'p SymbolId>, &'p str), &'p SymbolId>,
    /// By namespace (the symbol that stands for it): the name of its
    /// outermost namespace, which a qualified name starts with.
    outermost: BTreeMap<&'p SymbolId, &'p str>,
    /// By module: the modules whose headers its `.cpp` includes, directly or
    /// through other headers (its own among them when it has one).
    reach: Vec<BTreeSet<usize>>,
    /// The project's standard, as a year (17, 20, 23, 26).
    year: u8,
}

impl<'p> Model<'p> {
    /// The definitions called `name` in namespace `ns` that lookup at
    /// `reach` may see: in module `m`'s `.cpp`, its own and those other
    /// modules share in a header it includes; in a header, every shared one.
    fn visible(&self, reach: Reach, ns: Option<&'p SymbolId>, name: &str) -> Vec<Def<'p>> {
        self.by_name
            .get(&(ns, name))
            .into_iter()
            .flatten()
            .filter_map(|sym| self.defs.get(sym))
            .filter(|def| match reach {
                Reach::Source(m) => def.module == m || (def.shared && self.reach[m].contains(&def.module)),
                Reach::Header => def.shared,
            })
            .copied()
            .collect()
    }

    /// The first standard namespace of `nominated` that declares `name` in
    /// the project's standard, with what it declares.
    fn standard_has(&self, nominated: &Nominated<'_>, name: &str) -> Option<(StdNamespace, StdNameKind)> {
        nominated
            .standard()
            .find_map(|ns| ns.declares(name, self.year).map(|kind| (ns, kind)))
    }

    /// Whether plain lookup of `target`'s name at a place in namespace
    /// `ctx`, seeing `reach`, with the namespaces `nominated`, finds exactly
    /// it (for a function, exactly its overload set). When it finds nothing
    /// (a header the file lacks, reported elsewhere), a definition of the
    /// global namespace keeps its plain spelling.
    fn plain_finds(
        &self,
        reach: Reach,
        ctx: &[&'p SymbolId],
        nominated: &Nominated<'p>,
        target: &Def<'p>,
    ) -> bool {
        let name = target.name;
        let mut scopes: Vec<Option<&'p SymbolId>> = ctx.iter().rev().map(|ns| Some(*ns)).collect();
        scopes.push(None);
        for scope in scopes {
            let mut found = self.visible(reach, scope, name);
            let mut other = self.children.contains_key(&(scope, name));
            if scope.is_none() {
                other |= self.standard_has(nominated, name).is_some();
                for user in &nominated.user {
                    found.extend(self.visible(reach, Some(*user), name));
                    other |= self.children.contains_key(&(Some(*user), name));
                }
            }
            if found.is_empty() && !other {
                continue;
            }
            return !other && found.iter().all(|def| def.same_entity(target));
        }
        target.ns.is_none()
    }

    /// The namespaces of the entities a name typed at a place may mean
    /// (06 §6.14.11), each once (a function with its overloads), when there
    /// are several, else none: plain lookup's in module `m` at a place in
    /// the namespaces `ctx`, with the namespaces `nominated` (which also
    /// holds `std` when the library table, `std`, has the name), where
    /// the definitions visible are the scope query's (the module's own,
    /// and those other modules share that no own definition of the same
    /// namespaces and name hides). When lookup finds nothing, every
    /// visible definition of the name counts: the lexer binds one alone,
    /// as a block's menu lists it, but nothing tells several apart.
    fn typed_candidates(
        &self,
        m: usize,
        ctx: &[&'p SymbolId],
        nominated: &Nominated<'p>,
        name: &str,
        std: bool,
    ) -> (Vec<Option<&'p SymbolId>>, bool) {
        let own = |ns: Option<&'p SymbolId>| {
            self.by_name
                .get(&(ns, name))
                .into_iter()
                .flatten()
                .filter_map(|sym| self.defs.get(sym))
                .any(|def| def.module == m)
        };
        let mut visible: BTreeSet<Option<&'p SymbolId>> = BTreeSet::new();
        for def in self.defs.values() {
            if def.name == name && (def.module == m || (def.shared && !own(def.ns))) {
                visible.insert(def.ns);
            }
        }
        let mut scopes: Vec<Option<&'p SymbolId>> = ctx.iter().rev().map(|ns| Some(*ns)).collect();
        scopes.push(None);
        for scope in scopes {
            let mut found: Vec<Option<&'p SymbolId>> =
                visible.iter().copied().filter(|ns| *ns == scope).collect();
            let mut standard = false;
            if scope.is_none() {
                found.extend(
                    nominated
                        .user
                        .iter()
                        .map(|user| Some(*user))
                        .filter(|ns| visible.contains(ns)),
                );
                standard = std;
            }
            if found.len() + usize::from(standard) >= 2 {
                return (found, standard);
            }
            if !found.is_empty() || standard {
                return (Vec::new(), false);
            }
        }
        if visible.len() >= 2 {
            return (visible.into_iter().collect(), false);
        }
        (Vec::new(), false)
    }

    /// Whether a nominated namespace declares `target`'s name as something
    /// other than `target` (06 §6.14.2: a user function whose name is a
    /// nominated name is always qualified).
    fn nominated_name(&self, reach: Reach, nominated: &Nominated<'p>, target: &Def<'p>) -> bool {
        self.standard_has(nominated, target.name).is_some()
            || nominated.user.iter().any(|user| {
                self.children.contains_key(&(Some(*user), target.name))
                    || self
                        .visible(reach, Some(*user), target.name)
                        .iter()
                        .any(|def| !def.same_entity(target))
            })
    }

    /// Whether the outermost namespace of `target`, which a qualified
    /// reference to it starts with, is contested at a place in the
    /// namespaces `ctx` (06 §6.14.2): one of those declares a namespace or
    /// type of its name, which lookup of the name before `::` finds first.
    fn contested(&self, ctx: &[&'p SymbolId], target: &Def<'p>) -> bool {
        let Some(first) = target.ns.and_then(|ns| self.outermost.get(ns)) else {
            return false;
        };
        ctx.iter().any(|scope| {
            self.children.contains_key(&(Some(*scope), *first))
                || self
                    .by_name
                    .get(&(Some(*scope), *first))
                    .into_iter()
                    .flatten()
                    .filter_map(|sym| self.defs.get(sym))
                    .any(|def| def.kind == DefKind::Type)
        })
    }

    /// The user namespaces associated with a value of type `ty` (06
    /// §6.14.6): those of its structs and enums, also inside collections
    /// (`None` for the global namespace).
    fn associated(&self, ty: &'p Type, out: &mut BTreeSet<Option<&'p SymbolId>>) {
        for sym in user_types(ty) {
            if let Some(def) = self.defs.get(sym) {
                out.insert(def.ns);
            }
        }
    }

    /// Whether argument-dependent lookup of a call to `target` with
    /// arguments of `args` could find another function: a user namespace
    /// associated with an argument, other than the function's own,
    /// declares one of its name.
    fn adl_finds_another(&self, target: &Def<'p>, args: &[&'p Type]) -> bool {
        let mut associated = BTreeSet::new();
        for ty in args {
            self.associated(ty, &mut associated);
        }
        associated.into_iter().any(|ns| {
            ns != target.ns
                && self
                    .by_name
                    .get(&(ns, target.name))
                    .into_iter()
                    .flatten()
                    .filter_map(|sym| self.defs.get(sym))
                    .any(|def| def.kind == DefKind::Function)
        })
    }
}

/// A standard's name, for messages.
fn standard_name(standard: CppStandard) -> &'static str {
    match standard {
        CppStandard::Cpp17 => "C++17",
        CppStandard::Cpp20 => "C++20",
        CppStandard::Cpp23 => "C++23",
        CppStandard::Cpp26 => "C++26",
    }
}

/// The year of a standard, as the standard-name table counts it.
fn year(standard: CppStandard) -> u8 {
    match standard {
        CppStandard::Cpp17 => 17,
        CppStandard::Cpp20 => 20,
        CppStandard::Cpp23 => 23,
        CppStandard::Cpp26 => 26,
    }
}

/// The references an expression tree makes: calls, globals read, each
/// enum value's enum, each struct value's struct, and the user types of its
/// values.
///
/// `stack` is scratch space, empty before and after, which the caller
/// keeps for all its trees.
fn expr_references<'p>(
    root: &'p Expr,
    printed: Printed,
    out: &mut Vec<Reference<'p>>,
    stack: &mut Vec<&'p Expr>,
) {
    stack.push(root);
    while let Some(expr) = stack.pop() {
        let block = &expr.origin.block;
        match &expr.kind {
            ExprKind::Call { function, args } => out.push(Reference {
                block,
                target: function,
                args: args.iter().map(|arg| &arg.ty).collect(),
                printed,
            }),
            ExprKind::Var(sym) | ExprKind::Enumerator(sym) | ExprKind::New { ty: sym, .. } => {
                out.push(Reference {
                    block,
                    target: sym,
                    args: Vec::new(),
                    printed,
                });
            }
            _ => {}
        }
        for id in user_types(&expr.ty) {
            out.push(Reference {
                block,
                target: id,
                args: Vec::new(),
                printed,
            });
        }
        stack.extend(crate::flow::children(expr));
    }
}

/// The references an item makes, each with where it is printed, and the
/// blocks it holds. A shared item's header prints its declaration part (a
/// function's result type and default values, a struct's fields, a
/// global's type, and a `constexpr` global's starting value); its `.cpp`
/// prints the rest, and a function's result type and a global's type again.
fn item_references<'p>(item: &'p Item, blocks: &mut BTreeSet<&'p BlockId>) -> Vec<Reference<'p>> {
    let (head, value) = if item.shared {
        (Printed::Both, Printed::Header)
    } else {
        (Printed::Source, Printed::Source)
    };
    let mut out = Vec::new();
    let mut exprs: Vec<(&'p Expr, Printed)> = Vec::new();
    let mut bodies = Vec::new();
    match &item.kind {
        ItemKind::Main(main) => bodies.push(&main.body),
        ItemKind::Function(def) => {
            for id in user_types(&def.ret) {
                out.push(Reference {
                    block: &item.origin.block,
                    target: id,
                    args: Vec::new(),
                    printed: head,
                });
            }
            let defaults = def.params.iter().filter_map(|param| param.default.as_ref());
            exprs.extend(defaults.map(|expr| (expr, value)));
            bodies.push(&def.body);
        }
        ItemKind::Struct(def) => exprs.extend(def.defaults.values().map(|expr| (expr, value))),
        // A shared global that is not `constexpr` gets its starting value
        // in its `.cpp`, after the directives.
        ItemKind::Global(def) => {
            let printed = if def.constexpr { value } else { Printed::Source };
            exprs.extend(def.init.iter().map(|expr| (expr, printed)));
        }
        ItemKind::Enum(_) | ItemKind::UseHeader { .. } | ItemKind::UseModule { .. } => {}
    }
    blocks.insert(&item.origin.block);
    let mut stack = Vec::new();
    for (expr, printed) in exprs {
        expr_references(expr, printed, &mut out, &mut stack);
    }
    for body in bodies {
        let mut body_exprs = Vec::new();
        for stmt in body_stmts(body) {
            blocks.insert(&stmt.origin.block);
            for target in stmt_symbols(stmt) {
                out.push(Reference {
                    block: &stmt.origin.block,
                    target,
                    args: Vec::new(),
                    printed: Printed::Source,
                });
            }
            body_exprs.extend(crate::nesting::parts(stmt).0);
        }
        for expr in body_exprs {
            expr_references(expr, Printed::Source, &mut out, &mut stack);
        }
    }
    out
}

impl Lowerer<'_> {
    /// Checks a *use namespace … in this file* block and records it for its
    /// module (w3-modules.md §1.4, 06 §6.14.3 rule 6).
    pub(super) fn use_namespace(&mut self, block: &Block) {
        let Some(nominee) = self.nominee(block, "in a file") else {
            return;
        };
        self.use_blocks
            .entry(self.module_index)
            .or_default()
            .push(UseBlock {
                block: block.id.clone(),
                nominee,
            });
    }

    /// Checks a *use namespace … here* block (w3-modules.md §1.4, 06
    /// §6.14.3 rules 3 and 6): the statement that opens a region. Whether
    /// it writes its directive is decided with the module's file directives
    /// ([`Self::spell`]).
    pub(super) fn use_namespace_here(&mut self, block: &Block) -> Option<StmtKind> {
        let namespace = self.nominee(block, "here")?;
        self.statement_directives = true;
        Some(StmtKind::UsingNamespace { namespace })
    }

    /// What a *use namespace* block's field names (06 §6.14.3 rule 6): a
    /// standard namespace of the closed list (`B2C-E0703` for one newer
    /// than the project's standard) or a top-level user namespace, by the
    /// symbol that stands for it; `None` after reporting why it cannot be
    /// used. `place` says where the block uses it (`in a file`, `here`).
    fn nominee(&mut self, block: &Block, place: &str) -> Option<UsedNamespace> {
        let location = self.loc(&block.id, field("NS"));
        let value = match block.fields.get("NS") {
            Some(FieldValue::Text(value)) if !value.is_empty() => value.as_str(),
            _ => {
                self.incomplete(location, "This block needs a namespace to use.");
                return None;
            }
        };
        if let Some(ns) = StdNamespace::from_value(value) {
            let standard = self.document.project.language.standard;
            if ns.since() > standard {
                let message = format!(
                    "{} needs {needed} or newer, and this project is for {project}. Choose {needed} or newer \
                     in the project settings, or another namespace.",
                    quoted(ns.path()),
                    needed = standard_name(ns.since()),
                    project = standard_name(standard),
                );
                self.diags.error(codes::NEWER_STANDARD, location, message);
                return None;
            }
            return Some(UsedNamespace::Standard(ns));
        }
        self.user_nominee(value, &location, place)
            .map(UsedNamespace::User)
    }

    /// The top-level user namespace a *use namespace* block's value names,
    /// by the symbol that stands for it, or `None` after reporting why it
    /// cannot be used `place`.
    fn user_nominee(&mut self, value: &str, location: &Location, place: &str) -> Option<SymbolId> {
        let gone =
            "This block uses a namespace that no longer exists. Choose another one, or remove the block.";
        let Ok(sym) = SymbolId::new(value) else {
            self.diags.error(codes::NOT_DECLARED, location.clone(), gone);
            return None;
        };
        let Some(symbol) = self.symbols.get(&sym) else {
            self.diags.error(codes::NOT_DECLARED, location.clone(), gone);
            return None;
        };
        match &symbol.kind {
            SymbolKind::Namespace { parent: None } => {}
            SymbolKind::Namespace { parent: Some(_) } => {
                let path = self.symbols.namespace_path(Some(&sym));
                let outer = path
                    .first()
                    .and_then(|id| self.symbols.get(id))
                    .map(|symbol| quoted(symbol.name.as_str()))
                    .unwrap_or_default();
                let message = format!(
                    "{} is inside the namespace {outer}, and only a namespace that is not inside another one can \
                     be used {place}. Use {outer} instead.",
                    quoted(symbol.name.as_str())
                );
                self.error_with_decl(
                    codes::WRONG_KIND,
                    location.clone(),
                    message,
                    &sym,
                    "the namespace",
                );
                return None;
            }
            _ => {
                let message = format!(
                    "{} is not a namespace. Choose a namespace to use.",
                    quoted(symbol.name.as_str())
                );
                self.error_with_decl(
                    codes::WRONG_KIND,
                    location.clone(),
                    message,
                    &sym,
                    "what it names",
                );
                return None;
            }
        }
        let standing = self.namespaces.standing.get(&sym).cloned().unwrap_or(sym);
        let opened_here = self
            .namespaces
            .blocks
            .get(&standing)
            .is_some_and(|blocks| blocks.iter().any(|(module, _)| *module == self.module_index));
        let shared_somewhere = self.shared_blocks.iter().any(|block| {
            self.namespaces
                .member_of
                .get(block)
                .is_some_and(|ns| self.symbols.namespace_path(Some(ns)).contains(&&standing))
        });
        if !opened_here && !shared_somewhere {
            let name = self
                .symbols
                .get(&standing)
                .map(|symbol| quoted(symbol.name.as_str()))
                .unwrap_or_default();
            let message = format!(
                "{name} can't be used in this module: its definitions are in other modules, which share none of \
                 them. Share one of them, or use {name} in a module that has it."
            );
            self.error_with_decl(
                codes::OUT_OF_SCOPE,
                location.clone(),
                message,
                &standing,
                "the namespace",
            );
            return None;
        }
        Some(standing)
    }

    /// Fills the program's spellings and directives once the layout is
    /// known, reports `B2C-I0523` and `B2C-E0215`, and adds to `layout` the
    /// headers that directives need.
    pub(super) fn spell(&mut self, modules: &[Module], layout: &mut Layout) -> Spellings {
        let uses = std::mem::take(&mut self.use_blocks);
        let (spellings, reports, ambiguous) = self.spell_with(modules, layout, &uses);
        for diagnostic in reports {
            self.diags.push(diagnostic);
        }
        // `B2C-E0216` in place of each typed name's `B2C-E0441` (not those
        // of the parked stacks' sandbox, whose problems are not kept).
        for (location, message) in ambiguous {
            for diagnostic in &mut self.diags.list {
                if diagnostic.code.0 == codes::SLOT_DRAFT && diagnostic.primary == location {
                    *diagnostic = Diagnostic::error(
                        codes::AMBIGUOUS_NAME,
                        DiagSource::Analyser,
                        location.clone(),
                        message.clone(),
                    );
                }
            }
        }
        spellings
    }

    /// The typed names that several entities share, with their
    /// `B2C-E0216` messages, looked up where `places` says.
    fn ambiguous_names<'p>(&'p self, model: &Model<'p>, places: &Places<'p>) -> Vec<(Location, String)> {
        let textbook = self.document.project.options.using_namespace_std;
        let mut out = Vec::new();
        for typed in &self.typed_names {
            let Some(nominated) = places.contexts.get(places.of(&typed.block, typed.module)) else {
                continue;
            };
            let ctx = self.symbols.namespace_path(typed.namespace.as_ref());
            // Textbook style counts in every file, as the editor's lexer
            // sees it: which files include a standard header is not known
            // while a name is typed.
            let std = (nominated.std || textbook) && crate::library::is_std_name(&typed.name);
            let (found, standard) = model.typed_candidates(typed.module, &ctx, nominated, &typed.name, std);
            if found.len() + usize::from(standard) < 2 {
                continue;
            }
            let mut spellings: Vec<String> = found
                .into_iter()
                .map(|ns| {
                    let mut spelled = String::new();
                    for id in self.symbols.namespace_path(ns) {
                        if let Some(symbol) = self.symbols.get(id) {
                            spelled.push_str(symbol.name.as_str());
                        }
                        spelled.push_str("::");
                    }
                    if ns.is_none() {
                        spelled.push_str("::");
                    }
                    spelled.push_str(&typed.name);
                    spelled
                })
                .collect();
            spellings.sort();
            if standard {
                spellings.push(format!("std::{}", typed.name));
            }
            out.push((
                typed.location.clone(),
                crate::slot_messages::ambiguous_name_message(&typed.name, &spellings),
            ));
        }
        out
    }

    /// [`Self::spell`], with the problems it finds returned.
    fn spell_with<'p>(
        &'p self,
        modules: &'p [Module],
        layout: &mut Layout,
        uses: &BTreeMap<usize, Vec<UseBlock>>,
    ) -> (Spellings, Vec<Diagnostic>, Vec<(Location, String)>) {
        let mut spellings = Spellings::default();
        let mut reports = Vec::new();
        let mut model = self.model(modules, layout);
        let textbook = self.document.project.options.using_namespace_std;
        if self.namespaces.blocks.is_empty() && uses.is_empty() && !textbook && !self.statement_directives {
            // The global namespace is the only scope: only argument-dependent
            // lookup may qualify a call.
            let places = Places::files(vec![Nominated::default(); modules.len()]);
            self.spell_references(&model, modules, &places, &mut spellings);
            let ambiguous = self.ambiguous_names(&model, &places);
            return (spellings, reports, ambiguous);
        }
        // Which code needs a standard header does not depend on the headers
        // a directive adds to a `.cpp`; which headers it includes does.
        let headers = StandardHeaders::of(
            modules,
            &self.symbols,
            layout,
            self.document.project.language.standard,
        );
        let mut directives: Vec<Directives> = Vec::with_capacity(modules.len());
        for (m, module) in modules.iter().enumerate() {
            let blocks = uses.get(&m).cloned().unwrap_or_default();
            let textbook = Textbook {
                on: textbook,
                headers: &headers,
            };
            directives.push(self.directives(&model, layout, (m, module), blocks, &textbook, &mut reports));
        }
        // A directive may have added a header.
        model.reach = reach(layout);
        let files = directives
            .iter()
            .map(|found| Nominated {
                std: found.std.is_some(),
                subs: found.sub.iter().map(|(ns, _)| *ns).collect(),
                user: found
                    .user
                    .iter()
                    .filter_map(|(sym, _)| self.symbols.symbols.get_key_value(sym).map(|(key, _)| key))
                    .collect(),
            })
            .collect();
        let mut places = Places::files(files);
        for (m, (module, found)) in modules.iter().zip(&mut directives).enumerate() {
            let mut walk = RegionWalk {
                lowerer: self,
                model: &model,
                m,
                ctx: Vec::new(),
                file: found,
                active: Vec::new(),
                places: &mut places,
                regions: &mut spellings.regions,
                reports: &mut reports,
                std_here: false,
            };
            walk.module(module);
            found.std_here = walk.std_here;
        }
        for (module, found) in modules.iter().zip(directives) {
            if !found.writes_nothing() || !found.here.is_empty() {
                spellings.directives.insert(module.id.clone(), found);
            }
        }
        let referred = self.spell_references(&model, modules, &places, &mut spellings);
        self.nominated_type_names(&model, &places, &referred, &mut reports);
        for (module, nominated) in modules.iter().zip(&places.contexts) {
            let short = self.short_names(model.year, nominated);
            if nominated.std {
                spellings.short_standard.insert(module.id.clone(), short.std);
            }
            if !nominated.subs.is_empty() {
                spellings.short_sub.insert(module.id.clone(), short.sub);
            }
        }
        for (block, context) in &places.opens {
            if let Some(region) = spellings.regions.get_mut(*block) {
                region.short = Some(self.short_names(model.year, &places.contexts[*context]));
            }
        }
        let ambiguous = self.ambiguous_names(&model, &places);
        (spellings, reports, ambiguous)
    }

    /// The program's definitions and what each `.cpp` includes.
    fn model<'p>(&'p self, modules: &'p [Module], layout: &Layout) -> Model<'p> {
        let mut defs = BTreeMap::new();
        let mut by_name: BTreeMap<(Option<&SymbolId>, &str), Vec<&SymbolId>> = BTreeMap::new();
        for (m, module) in modules.iter().enumerate() {
            for item in &module.items {
                let Some(sym) = item_symbol(item) else {
                    continue;
                };
                let Some(symbol) = self.symbols.get(sym) else {
                    continue;
                };
                let kind = match item.kind {
                    ItemKind::Function(_) => DefKind::Function,
                    ItemKind::Struct(_) | ItemKind::Enum(_) => DefKind::Type,
                    _ => DefKind::Global,
                };
                let def = Def {
                    sym,
                    name: symbol.name.as_str(),
                    ns: item.namespace.as_ref(),
                    module: m,
                    shared: item.shared,
                    kind,
                };
                defs.insert(sym, def);
                by_name.entry((def.ns, def.name)).or_default().push(sym);
            }
        }
        let mut children = BTreeMap::new();
        let mut outermost = BTreeMap::new();
        for standing in self.namespaces.blocks.keys() {
            if let Some(symbol) = self.symbols.get(standing)
                && let SymbolKind::Namespace { parent } = &symbol.kind
            {
                children.insert((parent.as_ref(), symbol.name.as_str()), standing);
            }
            if let Some(first) = self
                .symbols
                .namespace_path(Some(standing))
                .first()
                .and_then(|id| self.symbols.get(id))
            {
                outermost.insert(standing, first.name.as_str());
            }
        }
        Model {
            defs,
            by_name,
            children,
            outermost,
            reach: reach(layout),
            year: year(self.document.project.language.standard),
        }
    }

    /// The directives of module `m`'s `.cpp`: the header a user namespace
    /// needs, Textbook style's `using namespace std;` when the `.cpp` then
    /// includes a standard header (06 §6.14.3 rule 2), and `B2C-I0523` for
    /// each file block another source covers. The user namespaces that only
    /// its *use namespace … here* blocks name are declared as the file
    /// blocks' are (`Directives::here`).
    fn directives(
        &self,
        model: &Model<'_>,
        layout: &mut Layout,
        (m, module): (usize, &Module),
        mut blocks: Vec<UseBlock>,
        textbook: &Textbook<'_>,
        reports: &mut Vec<Diagnostic>,
    ) -> Directives {
        let mut found = Directives::default();
        blocks.sort_by(|a, b| a.block.cmp(&b.block));
        // The first block for each user namespace and each standard
        // sub-namespace writes its directive.
        let mut user: BTreeMap<SymbolId, BlockId> = BTreeMap::new();
        let mut sub: BTreeMap<StdNamespace, BlockId> = BTreeMap::new();
        for UseBlock { block, nominee } in &blocks {
            match nominee {
                UsedNamespace::User(standing) => {
                    user.entry(standing.clone()).or_insert_with(|| block.clone());
                }
                UsedNamespace::Standard(StdNamespace::Std) => {}
                UsedNamespace::Standard(ns) => {
                    sub.entry(*ns).or_insert_with(|| block.clone());
                }
            }
        }
        // `StdNamespace` sorts in the list's order.
        found.sub = sub.into_iter().collect();
        let mut named = self.statement_users(module, &user);
        let from_statements: BTreeSet<SymbolId> = named.keys().cloned().collect_set();
        named.extend(user);
        for (standing, block) in self.user_directives(model, layout, m, named, &mut found.declare_empty) {
            if from_statements.contains(&standing) {
                found.here.push((standing, block));
            } else {
                found.user.push((standing, block));
            }
        }
        // A user namespace's header may bring a standard header, and a
        // sub-namespace adds its own.
        found.standard_header = textbook.headers.source(layout, m) || !found.sub.is_empty();
        found.std = (textbook.on && found.standard_header).then_some(DirectiveSource::Setting);
        for UseBlock { block, nominee } in blocks {
            let source = match &nominee {
                UsedNamespace::Standard(StdNamespace::Std) => {
                    let source = found.std.clone();
                    if source.is_none() {
                        found.std = Some(DirectiveSource::Block(block.clone()));
                    }
                    source.map(InUse::from)
                }
                UsedNamespace::Standard(ns) => found
                    .sub
                    .iter()
                    .find(|(sub, first)| sub == ns && *first != block)
                    .map(|(_, first)| InUse::FileBlock(first.clone())),
                UsedNamespace::User(standing) => found
                    .user
                    .iter()
                    .find(|(user, first)| user == standing && *first != block)
                    .map(|(_, first)| InUse::FileBlock(first.clone())),
            };
            if let Some(source) = source {
                reports.push(self.in_use(m, &block, &nominee, &source, false));
            }
        }
        found
    }

    /// The top-level user namespaces that *use namespace … here* blocks of
    /// `module` name and that no file block (`file`) names, each with the
    /// block with the smallest ID that writes its directive: not in a
    /// function inside the namespace (06 §6.14.3 rule 5).
    fn statement_users(
        &self,
        module: &Module,
        file: &BTreeMap<SymbolId, BlockId>,
    ) -> BTreeMap<SymbolId, BlockId> {
        let mut out: BTreeMap<SymbolId, BlockId> = BTreeMap::new();
        for item in &module.items {
            let body = match &item.kind {
                ItemKind::Main(def) => &def.body,
                ItemKind::Function(def) => &def.body,
                _ => continue,
            };
            let ctx = self.symbols.namespace_path(item.namespace.as_ref());
            for stmt in body_stmts(body) {
                if let StmtKind::UsingNamespace {
                    namespace: UsedNamespace::User(standing),
                } = &stmt.kind
                    && !file.contains_key(standing)
                    && !ctx.contains(&standing)
                {
                    let block = &stmt.origin.block;
                    out.entry(standing.clone())
                        .and_modify(|first| {
                            if block < first {
                                block.clone_into(first);
                            }
                        })
                        .or_insert_with(|| block.clone());
                }
            }
        }
        out
    }

    /// The user namespaces nominated in module `m`'s `.cpp`, each with its
    /// first block, sorted by name: a namespace whose members only another
    /// module's header declares adds that header to `layout`, and one that
    /// no included header declares joins `declare_empty`.
    fn user_directives(
        &self,
        model: &Model<'_>,
        layout: &mut Layout,
        m: usize,
        user: BTreeMap<SymbolId, BlockId>,
        declare_empty: &mut Vec<SymbolId>,
    ) -> Vec<(SymbolId, BlockId)> {
        let mut named: Vec<(String, SymbolId, BlockId)> = user
            .into_iter()
            .map(|(standing, block)| {
                let name = self
                    .symbols
                    .get(&standing)
                    .map(|symbol| symbol.name.as_str().to_owned())
                    .unwrap_or_default();
                (name, standing, block)
            })
            .collect();
        // One entry per key of `user`, so the symbol IDs are unique: the
        // unstable sort gives the stable sort's order.
        named.sort_unstable();
        for (_, standing, _) in &named {
            // The modules whose headers declare the namespace: those that
            // share one of its members, at any depth.
            let declaring: BTreeSet<usize> = model
                .defs
                .values()
                .filter(|def| def.shared && self.symbols.namespace_path(def.ns).contains(&standing))
                .map(|def| def.module)
                .collect_set();
            let reached = &model.reach[m];
            let opened_here = self
                .namespaces
                .blocks
                .get(standing)
                .is_some_and(|blocks| blocks.iter().any(|(module, _)| *module == m));
            let mut declared = declaring.iter().any(|n| reached.contains(n));
            if !declared
                && !opened_here
                && let Some(first) = declaring.first()
            {
                add_include(layout, m, *first);
                declared = true;
            }
            if !declared {
                declare_empty.push(standing.clone());
            }
        }
        named
            .into_iter()
            .map(|(_, standing, block)| (standing, block))
            .collect()
    }

    /// `B2C-I0523` on a block whose namespace `source` already nominates,
    /// a statement block (`here`) or a file block.
    fn in_use(
        &self,
        m: usize,
        block: &BlockId,
        nominee: &UsedNamespace,
        source: &InUse,
        here: bool,
    ) -> Diagnostic {
        let name = self.nominee_name(nominee);
        let module = self.document.modules[m].id.clone();
        let location = Location {
            module: Some(module.clone()),
            block: Some(block.clone()),
            part: field("NS"),
        };
        let message = match source {
            InUse::Setting => format!(
                "{name} is already in use in this file: Textbook style is on in the project settings, and this \
                 file includes a standard header. This block changes nothing."
            ),
            InUse::FileBlock(_) if here => format!(
                "{name} is already in use in this file through a 'use namespace … in this file' block. This \
                 block changes nothing."
            ),
            InUse::FileBlock(_) => format!(
                "{name} is already in use in this file through another 'use namespace' block. This block \
                 changes nothing."
            ),
            InUse::StatementBlock(_) => format!(
                "{name} is already in use here through another 'use namespace' block. This block changes \
                 nothing."
            ),
            InUse::Inside => format!(
                "This block is inside the namespace {name}, whose names are already in use here. This block \
                 changes nothing."
            ),
        };
        let diagnostic = Diagnostic::info(codes::NAMESPACE_IN_USE, DiagSource::Analyser, location, message);
        match source {
            InUse::FileBlock(other) | InUse::StatementBlock(other) => diagnostic.with_related(
                Location {
                    module: Some(module),
                    block: Some(other.clone()),
                    part: field("NS"),
                },
                "the other block",
            ),
            InUse::Setting | InUse::Inside => diagnostic,
        }
    }

    /// A namespace a *use namespace* block names, for messages (`` `std` ``,
    /// `` `std::chrono` ``, `` `geo` ``).
    fn nominee_name(&self, nominee: &UsedNamespace) -> String {
        match nominee {
            UsedNamespace::Standard(ns) => quoted(ns.path()),
            UsedNamespace::User(standing) => self
                .symbols
                .get(standing)
                .map(|symbol| quoted(symbol.name.as_str()))
                .unwrap_or_default(),
        }
    }

    /// Records the spelling of every reference that is not written plainly,
    /// and returns, by context of `places`, the definitions referred to
    /// there: for a module's file context everything its code refers to
    /// (its own definitions among them), for a region what the code in it
    /// refers to.
    fn spell_references<'p>(
        &'p self,
        model: &Model<'p>,
        modules: &'p [Module],
        places: &Places<'p>,
        spellings: &mut Spellings,
    ) -> Vec<BTreeSet<&'p SymbolId>> {
        let mut referred = vec![BTreeSet::new(); places.contexts.len()];
        let mut place: BTreeMap<&BlockId, (usize, Option<&SymbolId>)> = BTreeMap::new();
        // The blocks of the shared items, whose parameters', fields' and
        // globals' types their headers print.
        let mut header_blocks: BTreeSet<&BlockId> = BTreeSet::new();
        let mut record = |block: &BlockId, target: &Def<'p>, spelling: Spelling| {
            if spelling != Spelling::Plain {
                spellings
                    .references
                    .insert((block.clone(), target.sym.clone()), spelling);
            }
        };
        for (m, module) in modules.iter().enumerate() {
            for item in &module.items {
                if let Some(sym) = item_symbol(item) {
                    referred[m].insert(sym);
                }
                let mut blocks = BTreeSet::new();
                let references = item_references(item, &mut blocks);
                for block in blocks {
                    place.insert(block, (m, item.namespace.as_ref()));
                }
                if item.shared {
                    header_blocks.insert(&item.origin.block);
                }
                let ctx = self.symbols.namespace_path(item.namespace.as_ref());
                for reference in references {
                    let Some(target) = model.defs.get(reference.target) else {
                        continue;
                    };
                    let context = places.of(reference.block, m);
                    referred[m].insert(target.sym);
                    referred[context].insert(target.sym);
                    let at = (m, ctx.as_slice(), &places.contexts[context]);
                    let mut spelling = spelling_where(model, reference.printed, at, target, &reference.args);
                    // A local name hides it there (block and function
                    // scopes): never plain.
                    if spelling == Spelling::Plain
                        && self
                            .hidden
                            .contains(&(reference.block.clone(), target.sym.clone()))
                    {
                        spelling = qualified(model, ctx.as_slice(), target);
                    }
                    record(reference.block, target, spelling);
                }
            }
        }
        // The types of locals, parameters, fields and globals, written where
        // they are declared.
        for symbol in self.symbols.symbols.values() {
            let local = matches!(
                symbol.kind,
                SymbolKind::Variable { .. }
                    | SymbolKind::Parameter { .. }
                    | SymbolKind::LoopVariable
                    | SymbolKind::Field { .. }
                    | SymbolKind::Global { .. }
            );
            let Some(&(m, ns)) = place.get(&symbol.origin.block).filter(|_| local) else {
                continue;
            };
            let ctx = self.symbols.namespace_path(ns);
            // A shared struct's fields are printed in its header only; a
            // shared function's parameters and a shared global in both.
            let printed = match symbol.kind {
                _ if !header_blocks.contains(&symbol.origin.block) => Printed::Source,
                SymbolKind::Field { .. } => Printed::Header,
                _ => Printed::Both,
            };
            let context = places.of(&symbol.origin.block, m);
            let at = (m, ctx.as_slice(), &places.contexts[context]);
            for id in user_types(&symbol.ty) {
                let Some(target) = model.defs.get(id) else {
                    continue;
                };
                referred[m].insert(target.sym);
                referred[context].insert(target.sym);
                let spelling = spelling_where(model, printed, at, target, &[]);
                record(&symbol.origin.block, target, spelling);
            }
        }
        referred
    }

    /// `B2C-E0215` (06 §6.14.7): each struct or enum referred to in a
    /// module, or in a region, whose nominated namespaces declare a type or
    /// namespace of its name, and each top-level user namespace named there
    /// (by a qualified reference or a directive) whose name they declare so.
    fn nominated_type_names<'p>(
        &'p self,
        model: &Model<'p>,
        places: &Places<'p>,
        referred: &[BTreeSet<&'p SymbolId>],
        reports: &mut Vec<Diagnostic>,
    ) {
        let mut types: BTreeMap<&SymbolId, String> = BTreeMap::new();
        let mut namespaces: BTreeMap<&SymbolId, String> = BTreeMap::new();
        for (context, nominated) in places.contexts.iter().enumerate() {
            if !nominated.std && nominated.subs.is_empty() && nominated.user.is_empty() {
                continue;
            }
            let m = places.module[context];
            let clash = |name: &str, own: Option<&SymbolId>| -> Option<String> {
                let standard = nominated.standard().find(|ns| {
                    ns.declares(name, model.year)
                        .is_some_and(StdNameKind::is_type_or_namespace)
                });
                if let Some(ns) = standard {
                    return Some(format!("the standard library ({})", quoted(ns.path())));
                }
                nominated.user.iter().find_map(|user| {
                    let declares = model.children.contains_key(&(Some(*user), name))
                        || model
                            .visible(Reach::Source(m), Some(*user), name)
                            .iter()
                            .any(|def| def.kind == DefKind::Type);
                    (declares && own != Some(*user)).then(|| {
                        let name = self
                            .symbols
                            .get(user)
                            .map(|s| s.name.as_str())
                            .unwrap_or_default();
                        format!("the namespace {}", quoted(name))
                    })
                })
            };
            for sym in &referred[context] {
                let Some(def) = model.defs.get(sym).filter(|def| def.kind == DefKind::Type) else {
                    continue;
                };
                if let Some(by) = clash(def.name, def.ns) {
                    types.entry(def.sym).or_insert(by);
                }
            }
            // The top-level namespaces this module names: those it opens,
            // nominates, or holds a definition of that it refers to; in a
            // region, those nominated there or referred to in it.
            let mut named: BTreeSet<&SymbolId> = nominated.user.iter().copied().collect_set();
            if places.is_file(context) {
                for (standing, blocks) in &self.namespaces.blocks {
                    if blocks.iter().any(|(module, _)| *module == m) {
                        named.insert(standing);
                    }
                }
            }
            for sym in &referred[context] {
                if let Some(first) = model
                    .defs
                    .get(sym)
                    .and_then(|def| self.symbols.namespace_path(def.ns).first().copied())
                {
                    named.insert(first);
                }
            }
            for standing in named {
                let Some(symbol) = self.symbols.get(standing) else {
                    continue;
                };
                if !matches!(symbol.kind, SymbolKind::Namespace { parent: None }) {
                    continue;
                }
                if let Some(by) = clash(symbol.name.as_str(), Some(standing)) {
                    namespaces.entry(standing).or_insert(by);
                }
            }
        }
        self.report_nominated(model, types, namespaces, reports);
    }

    /// `B2C-E0215` on each type and namespace `nominated_type_names` found,
    /// with the namespace that declares its name.
    fn report_nominated(
        &self,
        model: &Model<'_>,
        types: BTreeMap<&SymbolId, String>,
        namespaces: BTreeMap<&SymbolId, String>,
        reports: &mut Vec<Diagnostic>,
    ) {
        for (sym, by) in types {
            let Some(def) = model.defs.get(sym) else {
                continue;
            };
            let Some(decl) = self.decls.get(sym) else {
                continue;
            };
            let what = match self.symbols.get(sym).map(|symbol| &symbol.kind) {
                Some(SymbolKind::Enum { .. }) => "enum",
                _ => "struct",
            };
            let message = format!(
                "{name} is also the name of a type in {by}, which 'use namespace' or Textbook style makes \
                 visible where this {what} is used, so C++ would not know which one {name} means. Rename the \
                 {what}, for example to {capital}.",
                name = quoted(def.name),
                capital = quoted(&capitalised(def.name)),
            );
            reports.push(Diagnostic::error(
                codes::NOMINATED_NAME,
                DiagSource::Analyser,
                decl.location.clone(),
                message,
            ));
        }
        for (standing, by) in namespaces {
            let Some(symbol) = self.symbols.get(standing) else {
                continue;
            };
            let name = symbol.name.as_str();
            let message = format!(
                "{} is also the name of a namespace or type in {by}, which 'use namespace' or Textbook style \
                 makes visible where this namespace is named, so C++ would not know which one it means. Rename \
                 the namespace, for example to {}.",
                quoted(name),
                quoted(&capitalised(name))
            );
            for (module, block) in self.namespaces.blocks.get(standing).into_iter().flatten() {
                let location = Location {
                    module: self.document.modules.get(*module).map(|m| m.id.clone()),
                    block: Some(block.clone()),
                    part: field("NAME"),
                };
                reports.push(Diagnostic::error(
                    codes::NOMINATED_NAME,
                    DiagSource::Analyser,
                    location,
                    message.clone(),
                ));
            }
        }
    }

    /// The standard names written short where `nominated` are nominated
    /// (06 §6.14.5), for each standard namespace among them: those of the
    /// project's standard that no declaration of the program is spelled
    /// like (rule 1), except `move` and `forward` (rule 5); that, for a
    /// sub-namespace, the standard headers do not declare in the global
    /// namespace too (rule 2); and that no other standard namespace
    /// nominated there declares (rule 3; a user namespace's names are the
    /// program's, rule 1).
    fn short_names(&self, year: u8, nominated: &Nominated<'_>) -> ShortNames {
        let taken: BTreeSet<&str> = self
            .symbols
            .symbols
            .values()
            .map(|symbol| symbol.name.as_str())
            .collect_set();
        let standard: Vec<StdNamespace> = nominated.standard().collect();
        let mut short = ShortNames::default();
        for &ns in &standard {
            let names: BTreeSet<String> = ns
                .names(year)
                .filter(|name| !matches!(*name, "move" | "forward"))
                .filter(|name| !taken.contains(name))
                .filter(|name| ns == StdNamespace::Std || !declared_globally(name))
                .filter(|name| {
                    standard
                        .iter()
                        .all(|other| *other == ns || other.declares(name, year).is_none())
                })
                .map(str::to_owned)
                .collect_set();
            match ns.sub() {
                None => short.std = names,
                Some(_) => {
                    short.sub.insert(ns, names);
                }
            }
        }
        short
    }
}

/// How a reference to `target` printed where `printed` says, from a place
/// in the namespaces `ctx` of module `m` whose `.cpp` nominates
/// `nominated`, is written: plainly only when it is plain wherever it is
/// printed.
fn spelling_where<'p>(
    model: &Model<'p>,
    printed: Printed,
    (m, ctx, nominated): (usize, &[&'p SymbolId], &Nominated<'p>),
    target: &Def<'p>,
    args: &[&'p Type],
) -> Spelling {
    let none = Nominated::default();
    let header = || spelling(model, Reach::Header, ctx, &none, target, args);
    let source = || spelling(model, Reach::Source(m), ctx, nominated, target, args);
    match printed {
        Printed::Source => source(),
        Printed::Header => header(),
        Printed::Both => match header() {
            Spelling::Plain => source(),
            other => other,
        },
    }
}

/// How a reference to `target` from a place in the namespaces `ctx`,
/// seeing `reach`, with the namespaces `nominated`, is written.
fn spelling<'p>(
    model: &Model<'p>,
    reach: Reach,
    ctx: &[&'p SymbolId],
    nominated: &Nominated<'p>,
    target: &Def<'p>,
    args: &[&'p Type],
) -> Spelling {
    let mut plain = model.plain_finds(reach, ctx, nominated, target);
    if plain && target.kind == DefKind::Function {
        plain = !model.nominated_name(reach, nominated, target) && !model.adl_finds_another(target, args);
    }
    if plain {
        Spelling::Plain
    } else {
        qualified(model, ctx, target)
    }
}

/// How a reference to `target` from a place in the namespaces `ctx` is
/// written when plain lookup does not find it: `::name` for a definition
/// of the global or the anonymous namespace, `geo::name` for a member of a
/// user namespace, `::geo::name` where `geo` is contested.
fn qualified<'p>(model: &Model<'p>, ctx: &[&'p SymbolId], target: &Def<'p>) -> Spelling {
    match target.ns {
        None => Spelling::Global,
        Some(_) if model.contested(ctx, target) => Spelling::GlobalQualified,
        Some(_) => Spelling::Qualified,
    }
}

/// By module: the modules whose headers its `.cpp` includes, directly or
/// through other headers.
fn reach(layout: &Layout) -> Vec<BTreeSet<usize>> {
    let index: BTreeMap<&ModuleId, usize> = layout
        .modules
        .iter()
        .enumerate()
        .map(|(n, files)| (&files.module, n))
        .collect_map();
    layout
        .modules
        .iter()
        .map(|files| {
            let mut seen: BTreeSet<usize> = BTreeSet::new();
            let mut queue: VecDeque<usize> = files
                .source_includes
                .iter()
                .filter_map(|id| index.get(id).copied())
                .collect();
            while let Some(n) = queue.pop_front() {
                if !seen.insert(n) {
                    continue;
                }
                if let Some(next) = layout.modules.get(n) {
                    queue.extend(
                        next.header_includes
                            .iter()
                            .filter_map(|id| index.get(id).copied()),
                    );
                }
            }
            seen
        })
        .collect()
}

/// Adds module `n`'s header to module `m`'s `.cpp`, which keeps its
/// includes sorted by file name.
fn add_include(layout: &mut Layout, m: usize, n: usize) {
    let Some(id) = layout.modules.get(n).map(|files| files.module.clone()) else {
        return;
    };
    let stems: BTreeMap<ModuleId, _> = layout
        .modules
        .iter()
        .map(|files| (files.module.clone(), files.stem.clone()))
        .collect_map();
    if let Some(files) = layout.modules.get_mut(m)
        && !files.source_includes.contains(&id)
    {
        files.source_includes.push(id);
        files
            .source_includes
            .sort_by(|a, b| stems.get(a).cmp(&stems.get(b)));
    }
}

/// `name` with a capital first letter, as `B2C-E0215`'s advice.
fn capitalised(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_ascii_uppercase().to_string() + chars.as_str()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_capitalised_for_the_advice() {
        assert_eq!(capitalised("list"), "List");
        assert_eq!(capitalised("Pair"), "Pair");
        assert_eq!(capitalised(""), "");
    }

    #[test]
    fn standards_count_as_years() {
        assert_eq!(year(CppStandard::Cpp17), 17);
        assert_eq!(year(CppStandard::Cpp26), 26);
    }
}
