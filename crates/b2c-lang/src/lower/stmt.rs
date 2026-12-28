//! Lowering statement blocks (spec §3.7).

use b2c_ir::diag::{Location, Part};
use b2c_ir::ids::SymbolId;
use b2c_ir::sast::{
    self, AskMode, CompoundOp, Expr, IfBranch, OutputStream, PrintSeparator, RangeDirection, Stmt, StmtKind,
    Symbol, SymbolKind, VarDecl,
};
use b2c_ir::sig::PartType;
use b2c_ir::types::Type;
use b2c_model::Block;

use super::convert::{Subject, constant_int};
use super::expr::is_number_or_bool;
use super::user_types::Output;
use super::{Breakable, ItemCtx, Lowerer, PendingKind, TypeUse, field};
use crate::access;
use crate::codes;
use crate::messages::{a_type, quoted};
use crate::query::Point;
use crate::scope::{COUNTER_LIST, ListKey};
use crate::typing::is_integral;

impl Lowerer<'_> {
    /// Lowers the statement list `list` of `owner` in a new scope (`joined`
    /// when C++ treats it as the same scope as the enclosing frame).
    ///
    /// A disabled statement is skipped, but its position is still recorded
    /// for the scope query (spec §6.5): the editor asks there for the
    /// block's own dropdowns and for pastes directly after it. What is
    /// visible at it is also what is visible after it, because a disabled
    /// declaration declares nothing. The blocks inside it are never lowered
    /// and answer like it.
    pub(super) fn body(&mut self, owner: &Block, list: &str, joined: bool) -> sast::Block {
        self.body_and_end(owner, list, joined).0
    }

    /// [`Self::body`], and what is visible at the end of the list.
    pub(super) fn body_and_end(&mut self, owner: &Block, list: &str, joined: bool) -> (sast::Block, Point) {
        self.scopes.push(ListKey::new(&owner.id, list), joined);
        self.record_input(&owner.id, list);
        let mut stmts = Vec::new();
        for block in access::statements(owner, list) {
            if block.disabled {
                // Recorded only where an enabled block would be lowered (not
                // nested too deeply), so the two never answer differently.
                self.record_skipped(block);
                continue;
            }
            if let Some(stmt) = self.statement(block) {
                stmts.push(stmt);
            }
        }
        let end = self.point();
        self.scopes.pop();
        (sast::Block { stmts }, end)
    }

    /// A loop body: like [`Self::body`], inside a loop.
    pub(super) fn loop_body(&mut self, owner: &Block, joined: bool) -> sast::Block {
        self.within(Breakable::Loop, |lowerer| lowerer.body(owner, "BODY", joined))
    }

    pub(super) fn statement(&mut self, block: &Block) -> Option<Stmt> {
        if !self.enter(block) {
            return None;
        }
        self.record_block(&block.id);
        self.begin_block(block);
        let kind = self.statement_kind(block);
        self.end_block();
        self.leave();
        let kind = kind?;
        let origin = self.origin(&block.id, Part::Whole);
        Some(Stmt {
            kind,
            origin,
            comment: self.comment(block),
        })
    }

    /// Lowers one statement; `None` for blocks that are not statements (the
    /// catalog check reports those) or that lack what they need (reported).
    fn statement_kind(&mut self, block: &Block) -> Option<StmtKind> {
        Some(match block.block_type.as_str() {
            "var.declare" => return self.declare(block),
            "var.set" => return self.set(block),
            "var.change" => {
                // *by*, *down by*, *times*, *divided by* and *mod*, *add to
                // the end* and the bitwise forms (w2.md §1.9); a block saved
                // before catalog 1.2.0 has no `OP` and adds.
                let options = [
                    ("add", CompoundOp::Add),
                    ("sub", CompoundOp::Sub),
                    ("mul", CompoundOp::Mul),
                    ("div", CompoundOp::Div),
                    ("mod", CompoundOp::Mod),
                    ("append", CompoundOp::Append),
                    ("and", CompoundOp::BitAnd),
                    ("or", CompoundOp::BitOr),
                    ("xor", CompoundOp::BitXor),
                    ("shl", CompoundOp::Shl),
                    ("shr", CompoundOp::Shr),
                ];
                let op = self.choice(block, "OP", CompoundOp::Add, &options);
                return self.compound(block, op, "BY");
            }
            "control.if" => self.if_else(block),
            "control.while" => self.while_loop(block),
            "control.repeat" => {
                let count = self.required_input(block, "TIMES");
                let count = self.integer(count, &Subject::RepeatCount);
                StmtKind::Repeat {
                    count,
                    body: self.loop_body(block, false),
                }
            }
            "control.for_range" => return self.for_range(block),
            "control.forever" => StmtKind::Forever {
                body: self.loop_body(block, false),
            },
            "control.break" => self.jump(block, StmtKind::Break, "'leave loop'"),
            "control.continue" => self.jump(block, StmtKind::Continue, "'skip to next round'"),
            "io.print" => self.print(block),
            "io.ask" => return self.ask(block),
            "func.call_stmt" => StmtKind::Eval {
                expr: self.call_block(block, true)?,
            },
            "func.return" => self.return_value(block),
            "program.exit" => {
                let code = self
                    .optional_input(block, "CODE")
                    .map(|code| self.integer(code, &Subject::ExitCode));
                StmtKind::Exit {
                    code,
                    in_main: matches!(self.item, ItemCtx::Main),
                }
            }
            // W2's statements, each lowered by its family's module (w2.md
            // §3.2), which the packages fill in.
            "coll.add" | "coll.set_item" | "coll.for_each" | "coll.for_each_pair" | "coll.clear"
            | "coll.remove_at" | "coll.remove_value" | "coll.remove_next" | "coll.sort" => {
                return self.collection_statement(block);
            }
            "io.decimals" => return self.text_statement(block),
            "error.try" | "error.throw" | "error.rethrow" => return self.error_statement(block),
            "type.set_field" => return self.type_statement(block),
            "control.switch" | "control.do_while" | "control.wait" | "control.fallthrough" => {
                return self.control_statement(block);
            }
            "file.for_each_line" | "file.open" | "file.write" | "program.check" => {
                return self.file_statement(block);
            }
            "var.flip" => return self.global_statement(block),
            "program.use_namespace_here" => return self.use_namespace_here(block),
            _ => return None,
        })
    }

    fn declare(&mut self, block: &Block) -> Option<StmtKind> {
        let name_loc = self.loc(&block.id, field("NAME"));
        let decl = access::decl_field(block, "NAME");
        let type_text = access::text_field(block, "TYPE", Some("int")).ok();
        let written_auto = type_text == Some("auto");
        let declared = if written_auto {
            None
        } else {
            Some(self.type_setting(block, "TYPE", "int", TypeUse::Variable))
        };
        // The ⚙ popover (w4-editor-tools.md §7): `constexpr` is a constant
        // too, so *set* and *change* refuse it (`B2C-E0308`).
        let is_constexpr = self.checkbox(block, "CONSTEXPR", false);
        let is_static = self.checkbox(block, "STATIC", false);
        let is_const = self.checkbox(block, "CONST", false) || is_constexpr;
        let Ok(decl) = decl else {
            self.incomplete(name_loc, "This 'create variable' block needs a name.");
            let _ = self.optional_input(block, "VALUE");
            return None;
        };
        let ident = self.ident(&decl.name, &name_loc, false);
        self.check_new_name(&decl.name, &name_loc);
        let kind = PendingKind::Initialiser(declared.clone());
        self.push_pending(&decl.name, &decl.sym, kind);
        self.record_input(&block.id, "VALUE");
        let subject = Subject::Variable(decl.name.clone());
        // `where = { T = "value" }`, and `T` on `TYPE`, `NAME` and `VALUE`
        // (slots.md §5): the type or the value binds `T`.
        let mut typed = self.typed(self.block_sig(&block.block_type));
        typed.field("TYPE", declared.clone().map_or(PartType::Auto, PartType::Known));
        self.typed_input(block, &mut typed, "VALUE", false);
        let typing = self.type_parts(block, &mut typed, None);
        let init = typed.take("VALUE");
        self.pop_pending();
        self.report_field_fit(block, &typed, &typing, "TYPE");
        if let Some(value) = &init {
            self.report_fit(&typed, &typing, "VALUE", value, &subject);
        }
        let typed_ty = typing.declares.get("NAME").cloned();
        let ty = match (declared, &init) {
            (Some(ty), _) => typed_ty.unwrap_or(ty),
            (None, Some(value)) => typed_ty.unwrap_or_else(|| value.ty.clone()),
            (None, None) => {
                let message = format!(
                    "{} has the type 'auto', so it needs a starting value to take its type from. Give it a \
                     value, or choose a type.",
                    quoted(&decl.name)
                );
                self.diags
                    .error(codes::AUTO_WITHOUT_VALUE, name_loc.clone(), message);
                Type::Error
            }
        };
        let origin = self.origin(&block.id, field("NAME"));
        let symbol = Symbol {
            name: ident,
            kind: SymbolKind::Variable { is_const },
            ty,
            origin,
        };
        if !self.declare_local(&decl.sym, &decl.name, symbol, name_loc) {
            // A damaged file declares this symbol twice; the first one stays.
            return None;
        }
        Some(StmtKind::VarDecl(VarDecl {
            symbol: decl.sym.clone(),
            init,
            is_const,
            written_auto,
            is_constexpr,
            is_static,
        }))
    }

    /// Adds a local symbol to the table and the innermost scope; `false`
    /// (after reporting) when another declaration already has its ID.
    fn declare_local(
        &mut self,
        sym: &SymbolId,
        name: &str,
        symbol: Symbol,
        location: b2c_ir::diag::Location,
    ) -> bool {
        let inserted = self.insert_symbol(sym, name, symbol, location);
        if inserted {
            self.scopes.declare(name, sym);
        }
        inserted
    }

    /// The variable a statement changes (field `VAR`): its symbol and, when
    /// it resolves, its type.
    pub(super) fn target(&mut self, block: &Block) -> Option<(SymbolId, Option<Type>)> {
        let location = self.loc(&block.id, field("VAR"));
        if let Ok(sym) = access::ref_field(block, "VAR") {
            let ty = self.write_target(sym, &location);
            Some((sym.clone(), ty))
        } else {
            self.incomplete(location, "Choose a variable in this block.");
            None
        }
    }

    fn set(&mut self, block: &Block) -> Option<StmtKind> {
        let target = self.target(block);
        // `where = { T = "value" }`, `T` on `VAR` and `VALUE`, and `assign`
        // on `VALUE` (slots.md §5): the variable binds `T`, the value is
        // assigned, so a `char` also fits a `std::string` (`s = 'a';`
        // compiles although `std::string s = 'a';` does not).
        let mut typed = self.typed(self.block_sig(&block.block_type));
        let var = match &target {
            None => PartType::Empty,
            Some((_, ty)) => PartType::Known(ty.clone().unwrap_or(Type::Error)),
        };
        typed.field("VAR", var);
        self.typed_input(block, &mut typed, "VALUE", true);
        let typing = self.type_parts(block, &mut typed, None);
        let value = typed.take("VALUE").unwrap_or_else(|| {
            super::expr::error_expr(self.origin(
                &block.id,
                Part::Input {
                    name: String::from("VALUE"),
                },
            ))
        });
        let (sym, _) = target?;
        self.report_field_fit(block, &typed, &typing, "VAR");
        let subject = Subject::Variable(self.raw_name(&sym));
        self.report_fit(&typed, &typing, "VALUE", &value, &subject);
        Some(StmtKind::Assign { target: sym, value })
    }

    fn compound(&mut self, block: &Block, op: CompoundOp, input: &str) -> Option<StmtKind> {
        let target = self.target(block);
        let value = self.required_input(block, input);
        let (sym, ty) = target?;
        if let Some(ty) = ty.filter(|_| self.checking()) {
            self.check_compound(block, &sym, &ty, op, &value);
        }
        Some(StmtKind::CompoundAssign {
            target: sym,
            op,
            value,
        })
    }

    /// Type rules of `change by` and the compound operators.
    fn check_compound(&mut self, block: &Block, sym: &SymbolId, target: &Type, op: CompoundOp, value: &Expr) {
        if *target == Type::Error || value.ty == Type::Error {
            return;
        }
        // The name and the locations are built only for a report.
        let location = || Location {
            module: Some(self.module.clone()),
            block: Some(block.id.clone()),
            part: Part::Whole,
        };
        match op {
            CompoundOp::Append => return self.check_append(sym, target, value, location()),
            CompoundOp::BitAnd
            | CompoundOp::BitOr
            | CompoundOp::BitXor
            | CompoundOp::Shl
            | CompoundOp::Shr => {
                return self.check_bitwise(sym, target, value, location());
            }
            _ => {}
        }
        match target {
            Type::String => {
                let message = format!(
                    "{} holds text, so it can't be changed by a number. To add to the end of the text, \
                     choose 'add to the end' in this block's menu.",
                    self.name_of(sym)
                );
                let location = location();
                self.diags.error(codes::BAD_OPERANDS, location, message);
                return;
            }
            _ if is_number_or_bool(target, &self.symbols) != Some(true) => {
                // A list, a struct, …: C++ has no `+=` for it.
                if is_number_or_bool(target, &self.symbols) == Some(false) {
                    let message = format!(
                        "{} holds {}, so it can't be changed by a number.",
                        self.name_of(sym),
                        a_type(target, &self.symbols)
                    );
                    let location = location();
                    self.diags.error(codes::BAD_OPERANDS, location, message);
                }
                return;
            }
            Type::Bool => {
                let message = format!(
                    "{} is a true/false value; changing it by a number treats it as 1 or 0.",
                    self.name_of(sym)
                );
                let location = location();
                self.diags.warning(codes::BOOL_NUMBER, location, message);
            }
            _ => {}
        }
        match value.ty {
            Type::String => {
                self.diags.error(
                    codes::CONVERSION,
                    value.origin.location(),
                    "The amount must be a number, but this is text.",
                );
                return;
            }
            _ if is_number_or_bool(&value.ty, &self.symbols) != Some(true) => {
                if is_number_or_bool(&value.ty, &self.symbols) == Some(false) {
                    let message = format!(
                        "The amount must be a number, but this is {}.",
                        a_type(&value.ty, &self.symbols)
                    );
                    self.diags
                        .error(codes::CONVERSION, value.origin.location(), message);
                }
                return;
            }
            Type::Bool => {
                let message = "This is a true/false value, used as a number (1 or 0).";
                self.diags
                    .warning(codes::BOOL_NUMBER, value.origin.location(), message);
            }
            _ => {}
        }
        if op == CompoundOp::Mod && (*target == Type::Double || value.ty == Type::Double) {
            let message = "'mod' only works with whole numbers, but this uses a decimal number. Use the \
                           'convert' block to make it a whole number first.";
            let location = location();
            self.diags.error(codes::MOD_DECIMAL, location, message);
        } else if is_integral(target) && value.ty == Type::Double {
            let message = format!(
                "{} is {}, so the part after the decimal point of the result will be dropped. Use the \
                 'convert' block to show that this is intended.",
                self.name_of(sym),
                a_type(target, &self.symbols)
            );
            self.diags
                .warning(codes::NARROWING, value.origin.location(), message);
        } else if *target == Type::Double {
            self.warn_integer_division(value);
        }
    }

    /// *add to the end* (`s += x;`, w2.md §1.9): text or a character added
    /// to the end of a text variable.
    fn check_append(&mut self, sym: &SymbolId, target: &Type, value: &Expr, location: Location) {
        let name = self.name_of(sym);
        if *target != Type::String {
            let message = format!(
                "{name} holds {}, and 'add to the end' only works on text. Choose another operation in this \
                 block's menu.",
                a_type(target, &self.symbols)
            );
            self.diags.error(codes::BAD_OPERANDS, location, message);
            return;
        }
        if !matches!(value.ty, Type::String | Type::Char) {
            let message = format!(
                "Only text or a character can be added to the end of {name}, but this is {}. Use the 'as text' \
                 block to add it as text.",
                a_type(&value.ty, &self.symbols)
            );
            self.diags
                .error(codes::CONVERSION, value.origin.location(), message);
        }
    }

    /// The bitwise forms (`&=`, `|=`, `^=`, `<<=`, `>>=`; w2.md §1.9): an
    /// `int` variable changed by a whole number.
    fn check_bitwise(&mut self, sym: &SymbolId, target: &Type, value: &Expr, location: Location) {
        let name = self.name_of(sym);
        if *target != Type::Int {
            let message = format!(
                "{name} holds {}, and the bitwise operations only work on whole numbers (int). Choose another \
                 operation in this block's menu.",
                a_type(target, &self.symbols)
            );
            self.diags.error(codes::BAD_OPERANDS, location, message);
            return;
        }
        if !matches!(value.ty, Type::Int | Type::Char) {
            let message = format!(
                "The amount must be a whole number, but this is {}.",
                a_type(&value.ty, &self.symbols)
            );
            self.diags
                .error(codes::CONVERSION, value.origin.location(), message);
        }
    }

    fn if_else(&mut self, block: &Block) -> StmtKind {
        let count = access::else_if_count(block);
        let mut branches = Vec::with_capacity(count + 1);
        for i in 0..=count {
            let cond = self.required_input(block, &format!("COND{i}"));
            let cond = self.condition(cond);
            let body = self.body(block, &format!("DO{i}"), false);
            branches.push(IfBranch { cond, body });
        }
        let else_body = access::extra_flag(block, "hasElse").then(|| self.body(block, "ELSE", false));
        StmtKind::If { branches, else_body }
    }

    fn while_loop(&mut self, block: &Block) -> StmtKind {
        let until = self.choice(block, "MODE", false, &[("while", false), ("until", true)]);
        let cond = self.required_input(block, "COND");
        let cond = self.condition(cond);
        StmtKind::While {
            cond,
            until,
            body: self.loop_body(block, false),
        }
    }

    fn for_range(&mut self, block: &Block) -> Option<StmtKind> {
        let name_loc = self.loc(&block.id, field("VAR"));
        let options = [
            ("to", RangeDirection::UpExclusive),
            ("through", RangeDirection::UpInclusive),
            ("down_to", RangeDirection::DownInclusive),
        ];
        let direction = self.choice(block, "DIRECTION", RangeDirection::UpExclusive, &options);
        let decl = access::decl_field(block, "VAR").ok();
        if let Some(decl) = decl {
            self.push_pending(&decl.name, &decl.sym, PendingKind::Counter);
            for input in ["FROM", "TO", "STEP"] {
                self.record_input(&block.id, input);
            }
        }
        let from = self.required_input(block, "FROM");
        let from = self.integer(from, &Subject::LoopStart);
        let to = self.required_input(block, "TO");
        let to = self.integer(to, &Subject::LoopEnd);
        let step = self
            .optional_input(block, "STEP")
            .map(|step| self.loop_step(step));
        if decl.is_some() {
            self.pop_pending();
        }
        let Some(decl) = decl else {
            self.incomplete(name_loc, "This 'for' loop needs a name for its counter.");
            return None;
        };
        let ident = self.ident(&decl.name, &name_loc, false);
        self.scopes.push(ListKey::new(&block.id, COUNTER_LIST), false);
        self.check_new_name(&decl.name, &name_loc);
        let origin = self.origin(&block.id, field("VAR"));
        let symbol = Symbol {
            name: ident,
            kind: SymbolKind::LoopVariable,
            ty: Type::Int,
            origin,
        };
        let _ = self.declare_local(&decl.sym, &decl.name, symbol, name_loc);
        let body = self.loop_body(block, true);
        self.scopes.pop();
        Some(StmtKind::ForRange {
            var: decl.sym.clone(),
            from,
            to,
            step,
            direction,
            body,
        })
    }

    fn loop_step(&mut self, step: Expr) -> Expr {
        let step = self.integer(step, &Subject::LoopStep);
        if constant_int(&step).is_some_and(|value| value <= 0) {
            self.diags.warning(
                codes::BAD_STEP,
                step.origin.location(),
                "The step must be more than 0: the direction ('to', 'through' or 'down to') decides whether the \
                 loop counts up or down. With this step the loop would never finish or never start.",
            );
        }
        step
    }

    /// *leave loop* and *skip to next round*: `B2C-E0401` outside a loop,
    /// and for *leave loop* whose nearest loop or switch is a switch, at
    /// any depth of other blocks between (w2.md §2.9). *skip to next round*
    /// in a switch inside a loop reaches the loop, as C++'s `continue` does.
    pub(super) fn jump(&mut self, block: &Block, kind: StmtKind, label: &str) -> StmtKind {
        let location = self.loc(&block.id, Part::Whole);
        let in_loop = self.breakable.contains(&Breakable::Loop);
        let message = match (&kind, self.breakable.last()) {
            _ if !in_loop => Some(format!("{label} can only be used inside a loop.")),
            (StmtKind::Break, Some(Breakable::Switch)) => Some(format!(
                "In C++ {label} here would only leave the switch, not the loop around it. To leave the loop, \
                 set a variable that the loop checks, or use 'return' in a function."
            )),
            _ => None,
        };
        if let Some(message) = message {
            self.diags.error(codes::OUTSIDE_LOOP, location, message);
        }
        kind
    }

    fn print(&mut self, block: &Block) -> StmtKind {
        let separators = [
            ("none", PrintSeparator::None),
            ("space", PrintSeparator::Space),
            ("comma", PrintSeparator::Comma),
        ];
        let separator = self.choice(block, "SEP", PrintSeparator::None, &separators);
        let newline = self.checkbox(block, "NEWLINE", true);
        let stream = self.choice(
            block,
            "STREAM",
            OutputStream::Out,
            &[("out", OutputStream::Out), ("err", OutputStream::Err)],
        );
        let count = access::extra_count(block, "itemCount", 1, 1);
        let items: Vec<Expr> = (0..count)
            .map(|i| self.required_input(block, &format!("ITEM{i}")))
            .collect();
        for item in &items {
            self.check_printable(item, Output::Printed);
        }
        StmtKind::Print {
            items,
            separator,
            newline,
            stream,
        }
    }

    fn ask(&mut self, block: &Block) -> Option<StmtKind> {
        let target = self.target(block);
        let modes = [("keep_asking", AskMode::KeepAsking), ("simple", AskMode::Simple)];
        let mode = self.choice(block, "MODE", AskMode::KeepAsking, &modes);
        let prompt = self.optional_input(block, "PROMPT");
        if let Some(prompt) = &prompt
            && self.checking()
            && !matches!(prompt.ty, Type::String | Type::Char | Type::Error)
        {
            let message = format!(
                "The question to ask must be text, but this is {}. Use the 'join' block to turn it into text.",
                a_type(&prompt.ty, &self.symbols)
            );
            self.diags
                .error(codes::CONVERSION, prompt.origin.location(), message);
        }
        let (target, ty) = target?;
        // What `std::cin >>` can read into: a number, a `bool`, a character
        // or text, never a container, a stream or a struct.
        if let Some(ty) = ty
            && self.checking()
            && ty != Type::String
            && is_number_or_bool(&ty, &self.symbols) == Some(false)
        {
            let message = format!(
                "{} holds {}, but 'ask' can only fill in a number, a character, text or a true/false value.",
                self.name_of(&target),
                a_type(&ty, &self.symbols)
            );
            let location = self.loc(&block.id, field("VAR"));
            self.diags.error(codes::CONVERSION, location, message);
        }
        Some(StmtKind::Ask { prompt, target, mode })
    }

    fn return_value(&mut self, block: &Block) -> StmtKind {
        // `VALUE` is `result` (slots.md §5): it expects what the function
        // gives back, `int` in `main`, and anything for a `void` function.
        let mut typed = self.typed(self.block_sig(&block.block_type));
        self.typed_input(block, &mut typed, "VALUE", false);
        let typing = self.type_parts(block, &mut typed, None);
        let value = typed.take("VALUE");
        let location = self.loc(&block.id, Part::Whole);
        match (self.item.clone(), &value) {
            (ItemCtx::Main, None) => self.diags.error(
                codes::RETURN_NEEDS_VALUE,
                location,
                "In 'when program starts', 'return' needs an exit code (0 means success). You can also use \
                 'stop program with exit code'.",
            ),
            (ItemCtx::Main, Some(value)) => {
                self.report_fit(&typed, &typing, "VALUE", value, &Subject::ExitCode);
            }
            (
                ItemCtx::Function {
                    name,
                    ret: Type::Void,
                },
                Some(_),
            ) => {
                let message = format!(
                    "{} gives back nothing, so this 'return' can't have a value. Remove the value, or change \
                     what the function gives back.",
                    quoted(&name)
                );
                self.diags.error(codes::RETURN_HAS_VALUE, location, message);
            }
            (
                ItemCtx::Function {
                    ret: Type::Void | Type::Error,
                    ..
                },
                None,
            )
            | (ItemCtx::Function { ret: Type::Error, .. }, Some(_))
            // Where a parked stack will be attached is not known.
            | (ItemCtx::Parked, _) => {}
            (ItemCtx::Function { name, ret }, None) => {
                let message = format!(
                    "{} must give back {}, so this 'return' needs a value.",
                    quoted(&name),
                    a_type(&ret, &self.symbols)
                );
                self.diags.error(codes::RETURN_NEEDS_VALUE, location, message);
            }
            (ItemCtx::Function { name, .. }, Some(value)) => {
                self.report_fit(&typed, &typing, "VALUE", value, &Subject::Result(name));
            }
        }
        StmtKind::Return { value }
    }
}
