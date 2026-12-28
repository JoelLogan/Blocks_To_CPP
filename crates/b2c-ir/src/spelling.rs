//! How references to namespace-scope entities are written (06 §6.14.2,
//! `docs/plans/m3-contracts/w3-modules.md` §2.12).
//!
//! One lookup model in the analyser decides, at the place where a reference
//! is printed, whether it is written plainly (`area`), from the global
//! namespace (`::area`), qualified (`geo::area`), or, for a standard name, in
//! full (`std::max`). Code generation prints what the analyser recorded and
//! never decides a spelling itself.
//!
//! The spellings live in a table beside the Semantic AST, [`Spellings`],
//! rather than in its nodes: a reference's spelling depends on the includes
//! of its file, which the analyser knows only once every module is lowered
//! and the layout is computed, so it is filled in by a pass after the
//! layout. A reference is identified by the block that holds it and the
//! symbol it names; within one block every reference to one symbol is at the
//! same place for lookup, so it has one spelling. Anything not in the table
//! has the default spelling: [`Spelling::Plain`] for the program's own
//! entities and [`Spelling::Full`] for standard names, which is exactly what
//! code generation printed before namespaces existed, so an empty table
//! changes no output.
//!
//! A *use namespace … here* block opens a region from its place to the end
//! of its statement list (06 §6.14.1): the references inside it are spelled
//! with its namespace nominated too, and [`Spellings::regions`] says whether
//! its directive is written and which standard names are written short in
//! it.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::ids::{BlockId, ModuleId, SymbolId};
use crate::std_namespaces::StdNamespace;

/// How one reference is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Spelling {
    /// The name alone (`area`, `cout`): lookup at that place finds exactly
    /// the intended entity. The default for the program's own entities.
    #[default]
    Plain,
    /// `::area`: an entity of the global namespace or of the module's
    /// anonymous namespace that plain lookup would not find alone.
    Global,
    /// `geo::area`: a member of a user namespace, named with its enclosing
    /// namespaces.
    Qualified,
    /// `::geo::area`: as [`Spelling::Qualified`], from the global
    /// namespace, where a namespace or type nearer the reference has the
    /// name of its outermost namespace (06 §6.14.2: `geo` itself is
    /// contested).
    GlobalQualified,
    /// A standard name in full (`std::max`). The default for standard
    /// names.
    Full,
}

/// The spellings of a program that differ from the defaults.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Spellings {
    /// The program's own entities written other than plainly, by the block
    /// that holds the reference and the symbol it names.
    pub references: BTreeMap<(BlockId, SymbolId), Spelling>,
    /// For each module, the standard names its `.cpp` writes short
    /// (`cout` for `std::cout`), under a directive (06 §6.14.5).
    pub short_standard: BTreeMap<ModuleId, BTreeSet<String>>,
    /// For each module whose file directives nominate standard
    /// sub-namespaces, the names of each that its `.cpp` writes without
    /// their namespace (`seconds` for `std::chrono::seconds`) after the
    /// directives (06 §6.14.5).
    pub short_sub: BTreeMap<ModuleId, BTreeMap<StdNamespace, BTreeSet<String>>>,
    /// The directives of each module's `.cpp` (06 §6.14.3); a module
    /// without directives is not listed.
    pub directives: BTreeMap<ModuleId, Directives>,
    /// The *use namespace … here* blocks, by block: whether each writes its
    /// directive and how standard names are written in its region (06
    /// §6.14.3 rules 3 and 5, §6.14.5).
    pub regions: BTreeMap<BlockId, Region>,
}

/// What a *use namespace … here* block writes (06 §6.14.3 rule 3).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Region {
    /// Whether it writes `using namespace N;` at its place: false when
    /// another source already nominates the namespace there, or the block
    /// is inside it (`B2C-I0523`, rule 5).
    pub written: bool,
    /// For a user namespace whose name an enclosing user namespace also
    /// declares as a namespace: the directive names it from the global
    /// namespace (`using namespace ::geo;`).
    pub global: bool,
    /// The standard names written short from its place to the end of its
    /// statement list, for every standard namespace nominated there; `None`
    /// when it writes nothing, so the names are written as before it.
    pub short: Option<ShortNames>,
}

/// The standard names a region writes short (06 §6.14.5).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShortNames {
    /// The names of `std` written without `std::` (`cout`).
    pub std: BTreeSet<String>,
    /// For each nominated standard sub-namespace, its names written without
    /// it (`seconds` for `std::chrono::seconds`).
    pub sub: BTreeMap<StdNamespace, BTreeSet<String>>,
}

impl ShortNames {
    /// Whether no name is written short.
    pub fn is_empty(&self) -> bool {
        self.std.is_empty() && self.sub.values().all(BTreeSet::is_empty)
    }
}

/// The `using namespace` directives of one module's `.cpp`, which code
/// generation writes after the includes and the helpers (06 §6.14.3).
/// Never in a header.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Directives {
    /// Where `using namespace std;` comes from, if it is written.
    pub std: Option<DirectiveSource>,
    /// Whether the `.cpp` includes a standard header, itself, through
    /// `b2c_support.hpp` or through a project header (06 §6.14.3 rule 2,
    /// [`crate::standard_headers`]): only then does Textbook style write
    /// its directive ([`DirectiveSource::Setting`]), and without one a
    /// block's `using namespace std;` comes with `#include <cstddef>`.
    pub standard_header: bool,
    /// The top-level user namespaces nominated, by the symbol that stands
    /// for each (`Item::namespace`), sorted by name, each with the block
    /// whose directive is in effect.
    pub user: Vec<(SymbolId, BlockId)>,
    /// The standard sub-namespaces nominated for the whole file by *use
    /// namespace … in this file* blocks, in the list's order (06 §6.14.3
    /// rule 2), each with the block whose directive is in effect. Each adds
    /// its header (rule 6), which counts as a standard header the `.cpp`
    /// includes ([`Directives::standard_header`]).
    pub sub: Vec<(StdNamespace, BlockId)>,
    /// The user namespaces that only *use namespace … here* blocks name, by
    /// the symbol that stands for each, sorted by name, each with the one
    /// of those blocks with the smallest ID that writes its directive: they
    /// are declared as `user`'s are (rule 2).
    pub here: Vec<(SymbolId, BlockId)>,
    /// Whether a *use namespace std here* block writes `using namespace
    /// std;` in a function of the `.cpp`; with no standard header, the file
    /// then includes `<cstddef>`, as for a file block (rule 2).
    pub std_here: bool,
    /// The user namespaces in `user` and `here` that no header the `.cpp`
    /// includes declares: each is first declared empty (`namespace geo
    /// {}`), sorted by name.
    pub declare_empty: Vec<SymbolId>,
}

/// What a directive comes from, for the source map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirectiveSource {
    /// *Textbook style* (`options.usingNamespaceStd`). The analyser
    /// records it only for a `.cpp` that includes a standard header
    /// ([`Directives::standard_header`]), where Textbook style writes its
    /// directive and so nominates `std`; elsewhere it writes nothing.
    Setting,
    /// A *use namespace … in this file* block: written in any case (with
    /// `#include <cstddef>` when the file has no standard header).
    Block(BlockId),
}

impl Directives {
    /// Whether the `.cpp` has no file directive.
    pub fn is_empty(&self) -> bool {
        self.std.is_none() && self.user.is_empty() && self.sub.is_empty()
    }

    /// Whether the `.cpp` writes nothing for the directives, at file scope
    /// or in a function: no file directive, no namespace declared empty and
    /// no `<cstddef>` for a statement directive.
    pub fn writes_nothing(&self) -> bool {
        self.is_empty() && self.declare_empty.is_empty() && !self.std_here
    }
}

impl Spellings {
    /// How the reference to `symbol` in `block` is written:
    /// [`Spelling::Plain`] unless the table says otherwise.
    pub fn reference(&self, block: &BlockId, symbol: &SymbolId) -> Spelling {
        self.references
            .get(&(block.clone(), symbol.clone()))
            .copied()
            .unwrap_or_default()
    }

    /// How the standard name `name` (without `std::`) is written in the
    /// `.cpp` of `module`: [`Spelling::Full`] unless the table lists it as
    /// short, then [`Spelling::Plain`].
    pub fn standard(&self, module: &ModuleId, name: &str) -> Spelling {
        if self
            .short_standard
            .get(module)
            .is_some_and(|names| names.contains(name))
        {
            Spelling::Plain
        } else {
            Spelling::Full
        }
    }

    /// Whether every reference has its default spelling.
    pub fn is_empty(&self) -> bool {
        self.references.is_empty()
            && self.short_standard.values().all(BTreeSet::is_empty)
            && self
                .short_sub
                .values()
                .flat_map(BTreeMap::values)
                .all(BTreeSet::is_empty)
            && self.directives.values().all(Directives::writes_nothing)
            && self.regions.values().all(|region| !region.written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(id: &str) -> BlockId {
        BlockId::new(id).unwrap()
    }

    fn sym(id: &str) -> SymbolId {
        SymbolId::new(id).unwrap()
    }

    #[test]
    fn an_empty_table_gives_the_default_spellings() {
        let spellings = Spellings::default();
        assert!(spellings.is_empty());
        assert_eq!(spellings.reference(&block("b1"), &sym("f_area")), Spelling::Plain);
        let main = ModuleId::new("mod_main").unwrap();
        assert_eq!(spellings.standard(&main, "cout"), Spelling::Full);
        assert_eq!(Spelling::default(), Spelling::Plain);
    }

    #[test]
    fn recorded_spellings_are_found_by_block_and_symbol() {
        let mut spellings = Spellings::default();
        spellings
            .references
            .insert((block("b1"), sym("f_area")), Spelling::Qualified);
        spellings
            .references
            .insert((block("b2"), sym("f_max")), Spelling::Global);
        let main = ModuleId::new("mod_main").unwrap();
        spellings
            .short_standard
            .entry(main.clone())
            .or_default()
            .insert(String::from("cout"));
        assert!(!spellings.is_empty());
        assert_eq!(
            spellings.reference(&block("b1"), &sym("f_area")),
            Spelling::Qualified
        );
        assert_eq!(spellings.reference(&block("b2"), &sym("f_max")), Spelling::Global);
        // The same symbol in another block, and another symbol in the block.
        assert_eq!(spellings.reference(&block("b2"), &sym("f_area")), Spelling::Plain);
        assert_eq!(spellings.reference(&block("b1"), &sym("f_max")), Spelling::Plain);
        assert_eq!(spellings.standard(&main, "cout"), Spelling::Plain);
        assert_eq!(spellings.standard(&main, "endl"), Spelling::Full);
        let other = ModuleId::new("mod_utils").unwrap();
        assert_eq!(spellings.standard(&other, "cout"), Spelling::Full);
    }

    #[test]
    fn a_module_with_directives_makes_the_table_non_empty() {
        let mut spellings = Spellings::default();
        let main = ModuleId::new("mod_main").unwrap();
        spellings.directives.insert(main.clone(), Directives::default());
        assert!(spellings.is_empty());
        spellings.directives.get_mut(&main).unwrap().std = Some(DirectiveSource::Setting);
        assert!(!spellings.is_empty());
    }

    #[test]
    fn spellings_serialise_as_snake_case_words() {
        let words: Vec<String> = [
            Spelling::Plain,
            Spelling::Global,
            Spelling::Qualified,
            Spelling::Full,
        ]
        .iter()
        .map(|spelling| serde_json::to_string(spelling).unwrap())
        .collect();
        assert_eq!(words, ["\"plain\"", "\"global\"", "\"qualified\"", "\"full\""]);
    }
}
