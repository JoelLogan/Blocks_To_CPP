//! Binding references to symbols (spec §3.6, §6.5).
//!
//! Blocks store symbol IDs, but the generated C++ refers to names. A reference
//! is therefore checked twice: the ID must be visible here, and C++ name
//! lookup of its name must find the same symbol (not a newer one that hides
//! it). When a reference does not resolve, the declaration table from pass 1
//! explains why.

use b2c_ir::diag::{Location, Part};
use b2c_ir::ids::SymbolId;
use b2c_ir::sast::{PassMode, SymbolKind};
use b2c_ir::types::Type;

use super::{FuncSig, Lowerer, PendingKind};
use crate::codes;
use crate::collect::{DeclKind, DeclStatus};
use crate::messages::quoted;

impl Lowerer<'_> {
    /// The user's name of a symbol (raw; quote it for messages).
    pub(super) fn raw_name(&self, sym: &SymbolId) -> String {
        self.decls.get(sym).map(|d| d.name.clone()).unwrap_or_default()
    }

    /// The symbol's name for messages, in backticks.
    pub(super) fn name_of(&self, sym: &SymbolId) -> String {
        self.decls
            .get(sym)
            .map_or_else(|| String::from("an unknown name"), |d| quoted(&d.name))
    }

    /// A module's name for messages, in backticks.
    pub(super) fn module_name(&self, module: usize) -> String {
        self.document
            .modules
            .get(module)
            .map(|m| quoted(&m.name))
            .unwrap_or_default()
    }

    /// The symbol that C++ name lookup finds for `name` here.
    fn binding(&self, name: &str) -> Option<&SymbolId> {
        self.pending
            .iter()
            .rev()
            .find(|p| p.name == name)
            .map(|p| &p.sym)
            .or_else(|| self.scopes.lookup(name))
    }

    /// The function declared with this ID if the current module may call
    /// it (w3-modules.md §2.1): one of its own, or one that another module
    /// shares. Blocks name functions by ID, so another module's shared
    /// function is found even where the module has a definition of its
    /// name; such a definition is reported where it is defined
    /// (`B2C-E0211`, `B2C-E0213`).
    fn visible_function(&self, sym: &SymbolId) -> Option<&FuncSig> {
        self.functions
            .get(sym)
            .filter(|f| f.module == self.module_index || f.shared)
    }

    /// Reads a variable, parameter or counter: its type, or `None` after
    /// reporting why it cannot be used here.
    pub(super) fn read_variable(&mut self, sym: &SymbolId, location: &Location) -> Option<Type> {
        if let Some(pending) = self.pending.iter().rev().find(|p| &p.sym == sym) {
            let name = quoted(&pending.name);
            return match &pending.kind {
                PendingKind::Initialiser(Some(ty)) => Some(ty.clone()),
                PendingKind::Initialiser(None) => {
                    let message = format!(
                        "{name} can't be used in its own starting value: its type ('auto') comes from that value."
                    );
                    self.diags
                        .error(codes::USED_BEFORE_DECLARATION, location.clone(), message);
                    None
                }
                PendingKind::Counter => {
                    let message = format!(
                        "{name} only exists inside its 'for' loop, so it can't be used for the loop's own start, \
                         end or step."
                    );
                    self.diags.error(codes::OUT_OF_SCOPE, location.clone(), message);
                    None
                }
                PendingKind::OpenedFile => {
                    let message = format!(
                        "{name} is the file this block opens, so its path can't use it: C++ would read the new \
                         file there. Rename the file or the variable."
                    );
                    self.diags
                        .error(codes::USED_BEFORE_DECLARATION, location.clone(), message);
                    None
                }
            };
        }
        if self.scopes.contains(sym) {
            if !self.check_not_hidden(sym, location) {
                return None;
            }
            return Some(self.symbols.get(sym).map_or(Type::Error, |s| s.ty.clone()));
        }
        if self.visible_function(sym).is_some() {
            let message = format!(
                "{} is a function, not a value. To run it and use its result, call it: use its call block or \
                 write {}() in an expression.",
                self.name_of(sym),
                crate::messages::shown(&self.raw_name(sym))
            );
            self.diags.error(codes::WRONG_KIND, location.clone(), message);
            return None;
        }
        self.report_unavailable(sym, location);
        None
    }

    /// Resolves the variable a statement changes (`set`, `change`, `ask`):
    /// its type, or `None` after reporting. A variable that may not be changed
    /// is reported but still gives its type, so the value is checked too.
    pub(super) fn write_target(&mut self, sym: &SymbolId, location: &Location) -> Option<Type> {
        if self.scopes.contains(sym) {
            if !self.check_not_hidden(sym, location) {
                return None;
            }
            if let Some(reason) = self.not_changeable(sym) {
                self.diags.error(codes::NOT_ASSIGNABLE, location.clone(), reason);
            }
            return Some(self.symbols.get(sym).map_or(Type::Error, |s| s.ty.clone()));
        }
        if self.visible_function(sym).is_some() {
            let message = format!(
                "{} is a function; only variables can be changed.",
                self.name_of(sym)
            );
            self.diags.error(codes::WRONG_KIND, location.clone(), message);
            return None;
        }
        self.read_variable(sym, location)
    }

    /// Why a visible symbol may not be changed, as a full message.
    pub(super) fn not_changeable(&self, sym: &SymbolId) -> Option<String> {
        // The message, with the name only once there is one.
        let message = |rest: &str| Some(format!("{}{rest}", self.name_of(sym)));
        if self
            .decls
            .get(sym)
            .is_some_and(|decl| decl.kind == DeclKind::CatchVariable)
        {
            return message(
                " is the error caught by a 'catch' part, so it can't be changed. Create a variable \
                 for a value that changes.",
            );
        }
        // `main`'s arguments (w2.md §1.9).
        if self.decls.get(sym).is_some_and(|decl| {
            decl.kind == DeclKind::Variable
                && matches!(&decl.location.part, Part::Field { name } if name == "ARGV")
        }) {
            return message(
                " holds the program's arguments and is read-only. Create a variable set to it to change \
                 a copy.",
            );
        }
        // The line of *for each line in file* (w2.md §1.8), the loop item
        // that its block's `LINE` field declares.
        if self.decls.get(sym).is_some_and(|decl| {
            decl.kind == DeclKind::LoopItem
                && matches!(&decl.location.part, Part::Field { name } if name == "LINE")
        }) {
            return message(
                " is read-only: it holds the line just read from the file, and the blocks inside the \
                 loop can't change it. Create a variable set to it to change a copy.",
            );
        }
        match self.symbols.get(sym).map(|s| &s.kind)? {
            SymbolKind::Global { is_const: true } => message(
                " is a global constant, so it can't be changed. Choose 'variable' in its 'global' block \
                 if it needs to change.",
            ),
            SymbolKind::Variable { is_const: true } => message(
                " was created as a constant, so it can't be changed. Untick 'const' in its 'create' block \
                 if it needs to change.",
            ),
            // What a loop over items declares for its body (w2.md §1.2):
            // a read-only *for each* item, a map's key and value.
            SymbolKind::LoopVariable
                if self
                    .decls
                    .get(sym)
                    .is_some_and(|decl| decl.kind == DeclKind::LoopItem) =>
            {
                message(
                    " is read-only: the loop that creates it gives it each item in turn, and the blocks \
                     inside can't change it. In a 'for each' loop over a list, choose 'copy' to change a copy \
                     of each item, or 'editable' to change the items themselves.",
                )
            }
            SymbolKind::LoopVariable => message(
                " is the counter of a 'for' loop: the loop changes it, so the blocks inside can't. \
                 Use another variable.",
            ),
            SymbolKind::Parameter {
                mode: PassMode::ReadOnly,
            } => message(
                " is a read-only input of this function, so it can't be changed. Change its mode to \
                 'copy' or 'editable'.",
            ),
            _ => None,
        }
    }

    /// Resolves the function of a call, or reports why it cannot be called.
    pub(super) fn resolve_function(&mut self, sym: &SymbolId, location: &Location) -> Option<FuncSig> {
        if self.pending.iter().any(|p| &p.sym == sym) || self.scopes.contains(sym) {
            let message = format!(
                "{} is a variable, not a function, so it can't be called.",
                self.name_of(sym)
            );
            self.diags.error(codes::WRONG_KIND, location.clone(), message);
            return None;
        }
        if let Some(sig) = self.visible_function(sym).cloned() {
            // A global hides no function of a user namespace: the call is
            // then written `geo::f(…)` (w3-modules.md §2.12). A local,
            // parameter or other name of a block or function scope hides
            // none either: the call is then written `::f(…)` or `geo::f(…)`
            // (06 §6.14.2).
            let in_namespace = self.in_namespace(self.decls.get(sym).and_then(|d| d.location.block.as_ref()));
            let hiding = self.binding(&sig.name).cloned();
            if hiding
                .as_ref()
                .is_some_and(|hiding| !self.scopes.is_global(hiding))
            {
                self.hide_definition(sym, location);
                return Some(sig);
            }
            if let Some(hiding) = hiding.filter(|hiding| !(in_namespace && self.scopes.is_global(hiding))) {
                let message = format!(
                    "This calls the function {name}, but a variable called {name} hides it here, so C++ would \
                     use the variable. Rename the variable.",
                    name = quoted(&sig.name)
                );
                self.error_with_decl(
                    codes::NAME_HIDDEN,
                    location.clone(),
                    message,
                    &hiding,
                    "the variable",
                );
                return None;
            }
            return Some(sig);
        }
        self.report_unavailable(sym, location);
        None
    }

    /// Records that a local name hides the definition `sym` (a global or a
    /// function) for the reference at `location`, which the lookup model
    /// then writes `::name` or `geo::name` (06 §6.14.2).
    pub(super) fn hide_definition(&mut self, sym: &SymbolId, location: &Location) {
        if let Some(block) = &location.block {
            self.hidden.insert((block.clone(), sym.clone()));
        }
    }

    /// Checks that C++ name lookup finds `sym` itself here, or, for a
    /// global that a local name hides, that it can be written `::name` or
    /// `geo::name`; reports otherwise.
    fn check_not_hidden(&mut self, sym: &SymbolId, location: &Location) -> bool {
        let name = self.raw_name(sym);
        match self.binding(&name).cloned() {
            // Globals of different namespaces hide each other only for
            // lookup, which the spellings settle (`::count`, `geo::count`).
            Some(found) if &found != sym && self.scopes.is_global(sym) && self.scopes.is_global(&found) => {
                true
            }
            // A local name hides a global only for plain lookup: the
            // reference is written `::count` or `geo::count` (06 §6.14.2).
            Some(found) if &found != sym && self.scopes.is_global(sym) => {
                self.hide_definition(sym, location);
                true
            }
            // A hidden local or parameter has no name C++ could qualify.
            Some(found) if &found != sym => {
                let message = format!(
                    "This refers to an outer {name}, but a newer variable also called {name} hides it here, so \
                     C++ would use the newer one. Rename one of them.",
                    name = quoted(&name)
                );
                self.error_with_decl(
                    codes::NAME_HIDDEN,
                    location.clone(),
                    message,
                    &found,
                    "the newer variable",
                );
                false
            }
            _ => true,
        }
    }

    /// Explains why a symbol is not available at this point.
    fn report_unavailable(&mut self, sym: &SymbolId, location: &Location) {
        let Some(decl) = self.decls.get(sym).cloned() else {
            self.diags.error(
                codes::NOT_DECLARED,
                location.clone(),
                "This refers to a variable or function that doesn't exist (any more). Choose another one, or \
                 create it again.",
            );
            return;
        };
        let name = quoted(&decl.name);
        let (code, message) = match (decl.status, decl.kind) {
            (DeclStatus::Disabled, _) => (
                codes::UNAVAILABLE,
                format!(
                    "{name} is created in a disabled block. Enable that block, or choose something else."
                ),
            ),
            (DeclStatus::Detached, _) => (
                codes::UNAVAILABLE,
                format!(
                    "{name} is created in a block that isn't attached to 'when program starts' or a function, \
                     so it doesn't exist when the program runs."
                ),
            ),
            // Another module's function that it does not share
            // (w3-modules.md §2.1, §1.9).
            (DeclStatus::Active, DeclKind::Function) if decl.module != self.module_index => (
                codes::OTHER_MODULE,
                format!(
                    "{name} belongs to module {}, which does not share it. To use it here, tick 'share \
                     with other modules' on its 'define' block.",
                    self.module_name(decl.module)
                ),
            ),
            // Another module's global that it does not share (a shared one
            // is among the module's globals, `Lowerer::see_shared_globals`).
            (DeclStatus::Active, DeclKind::Global) if decl.module != self.module_index => (
                codes::OTHER_MODULE,
                format!(
                    "{name} belongs to module {}, which does not share it. To use it here, tick 'share \
                     with other modules' on its 'global' block.",
                    self.module_name(decl.module)
                ),
            ),
            (DeclStatus::Active, DeclKind::Variable) if self.scopes.encloses(&decl.path) => (
                codes::USED_BEFORE_DECLARATION,
                format!(
                    "{name} is used before it is created. Move this block below the block that creates {name}."
                ),
            ),
            (DeclStatus::Active, DeclKind::Variable | DeclKind::Function | DeclKind::Global) => (
                codes::OUT_OF_SCOPE,
                format!(
                    "{name} can't be used here: it only exists from the block that creates it to the end of \
                     that group of blocks (including the blocks nested inside them)."
                ),
            ),
            (DeclStatus::Active, DeclKind::Parameter) => (
                codes::OUT_OF_SCOPE,
                self.parameter_out_of_scope(&name, decl.owner.as_deref().unwrap_or_default()),
            ),
            (DeclStatus::Active, DeclKind::Counter) => (
                codes::OUT_OF_SCOPE,
                format!("{name} is the counter of a 'for' loop and only exists inside that loop."),
            ),
            (DeclStatus::Active, DeclKind::LoopItem) => (
                codes::OUT_OF_SCOPE,
                format!("{name} belongs to the loop that creates it and only exists inside that loop."),
            ),
            (DeclStatus::Active, DeclKind::CatchVariable) => (
                codes::OUT_OF_SCOPE,
                format!("{name} is the error caught by a 'catch' part and only exists inside that part."),
            ),
            (DeclStatus::Active, DeclKind::Struct | DeclKind::Enum) => (
                codes::WRONG_KIND,
                format!("{name} is a type, not a variable: create a variable of this type and use that."),
            ),
            (DeclStatus::Active, DeclKind::Field | DeclKind::Enumerator) => {
                let (what, owner) = match decl.kind {
                    DeclKind::Field => ("a field of the struct", "'of'"),
                    _ => ("a value of the enum", "the enum value block"),
                };
                (
                    codes::WRONG_KIND,
                    format!(
                        "{name} is {what} {}, not a variable: use {owner} to get it.",
                        quoted(decl.owner.as_deref().unwrap_or_default())
                    ),
                )
            }
            (DeclStatus::Active, DeclKind::Namespace) => (
                codes::WRONG_KIND,
                format!("{name} is a namespace, not a variable: choose one of the definitions it holds."),
            ),
        };
        let diagnostic =
            b2c_ir::Diagnostic::error(code, b2c_ir::DiagSource::Analyser, location.clone(), message)
                .with_related(decl.location, format!("{name} is created here"));
        self.diags.push(diagnostic);
    }

    /// Why the parameter `name` of `function` can't be used here: outside its
    /// function, or in one of its default values (w2.md §2.8).
    fn parameter_out_of_scope(&self, name: &str, function: &str) -> String {
        if self.in_defaults {
            format!(
                "{name} is an input of the function {}, and a default value can't use the inputs: C++ works \
                 it out before the function runs. Use a value, or a constant, instead.",
                quoted(function)
            )
        } else {
            format!(
                "{name} is an input of the function {} and can only be used inside that function.",
                quoted(function)
            )
        }
    }

    /// Checks a new local name (variable or counter) against the names
    /// visible here: a redeclaration in the same scope or the name of a
    /// struct or an enum is an error, hiding an outer variable, a function
    /// or a global is a warning.
    pub(super) fn check_new_name(&mut self, name: &str, location: &Location) {
        self.error_if_names_type(name, location);
        if let Some(other) = self.scopes.in_same_scope(name).cloned() {
            let message = format!(
                "There is already a variable called {} here. Choose another name.",
                quoted(name)
            );
            self.error_with_decl(
                codes::DUPLICATE_NAME,
                location.clone(),
                message,
                &other,
                "the other one",
            );
        } else if let Some(other) = self
            .scopes
            .lookup(name)
            .filter(|other| !self.scopes.is_global(other))
            .cloned()
        {
            let message = format!(
                "{name} hides another variable called {name} from an enclosing block. This works, but it is easy \
                 to mix them up, so consider another name.",
                name = quoted(name)
            );
            self.warning_with_decl(
                codes::SHADOWING,
                location.clone(),
                message,
                &other,
                "the hidden variable",
            );
        }
        self.warn_if_hides_definition(name, location);
    }
}
