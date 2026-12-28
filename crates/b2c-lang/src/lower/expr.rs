//! Lowering expressions: reporter blocks, expression slots, operators and
//! calls. Blocks and slots produce the same nodes through the same typing
//! functions, so later stages cannot tell them apart (spec §6.4).

use b2c_ir::diag::{Location, Part};
use b2c_ir::ids::{BlockId, SymbolId};
use b2c_ir::sast::{BinaryOp, Expr, ExprKind, Origin, PassMode, UnaryOp};
use b2c_ir::sig::PartType;
use b2c_ir::text::{CharLit, NumError, NumLit, NumType, StrLit};
use b2c_ir::types::{LibType, Type, TypeClass};
use b2c_model::{Block, ExprInput, Input, Token};

use super::convert::Subject;
use super::typed::Typed;
use super::user_types::Output;
use super::{FuncSig, Lowerer, ParamSig, field, lookup};
use crate::access;
use crate::codes;
use crate::messages::{a_type, quoted, shown};
use crate::parser::{self, ParseError, ParseErrorKind, Syntax, SyntaxKind};
use crate::slot_messages;
use crate::slots::BlockTyping;
use crate::typing::{
    OpClass, arithmetic_result, conditional_result, joins_text, op_class, op_symbol, op_verb,
};

/// A placeholder for an expression that has an error (already reported).
pub(super) fn error_expr(origin: Origin) -> Expr {
    Expr {
        kind: ExprKind::Int(NumLit::int(0)),
        ty: Type::Error,
        origin,
    }
}

/// `-2147483648`, the smallest `int`, when `magnitude` is the literal
/// `2147483648` (in any integer notation). C++ has no negative literals, and
/// `2147483648` alone does not fit in an `int`, so the value is written
/// `-2147483647 - 1`, as `INT_MIN` is.
fn int_min(magnitude: &str, origin: &Origin) -> Option<Expr> {
    let value = NumLit::parse(magnitude, NumType::LongLong).ok()?;
    if value.as_str() != "2147483648" {
        return None;
    }
    let literal = |value: i32| Expr {
        kind: ExprKind::Int(NumLit::int(value)),
        ty: Type::Int,
        origin: origin.clone(),
    };
    let negated = Expr {
        kind: ExprKind::Unary {
            op: UnaryOp::Neg,
            operand: Box::new(literal(i32::MAX)),
        },
        ty: Type::Int,
        origin: origin.clone(),
    };
    Some(Expr {
        kind: ExprKind::Binary {
            op: BinaryOp::Sub,
            lhs: Box::new(negated),
            rhs: Box::new(literal(1)),
        },
        ty: Type::Int,
        origin: origin.clone(),
    })
}

/// What an octal-looking whole number such as `010` or `0'100` means in
/// decimal: its digits without the leading zeros (`10`, `100`; `0` for
/// `00`). C++ would read the number as octal, so it is refused with this
/// suggestion. `None` for anything else.
fn without_octal_zeros(digits: &str) -> Option<&str> {
    let looks_octal = digits.len() > 1
        && digits.starts_with('0')
        && !digits.ends_with('\'')
        && !digits.contains("''")
        && digits.bytes().all(|b| b.is_ascii_digit() || b == b'\'');
    if !looks_octal {
        return None;
    }
    let decimal = digits.trim_start_matches(['0', '\'']);
    Some(if decimal.is_empty() { "0" } else { decimal })
}

/// The value of an input, before deciding whether it was required.
enum InputValue {
    Value(Expr),
    Absent,
    DisabledBlock,
}

/// A friendly name for a value input, for messages.
fn input_label(name: &str) -> String {
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let index: usize = name
        .get(base.len()..)
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(0);
    match base {
        "VALUE" => String::from("a value"),
        "COND" if index > 0 => format!("the condition of 'else if' number {index}"),
        "COND" => String::from("a condition"),
        "A" => String::from("its first value"),
        "B" => String::from("its second value"),
        "BY" => String::from("the amount to change by"),
        "TIMES" => String::from("the number of times"),
        "FROM" => String::from("the start of the loop"),
        "TO" => String::from("the end of the loop"),
        "STEP" => String::from("the step of the loop"),
        "LOW" => String::from("the lowest number"),
        "HIGH" => String::from("the highest number"),
        "THEN" => String::from("the value to use when the condition is true"),
        "ELSE" => String::from("the value to use when the condition is false"),
        "ITEM" => format!("item {}", index + 1),
        "INDEX" => String::from("a position or key"),
        "LIST" => String::from("a collection"),
        "ARG" => format!("input {}", index + 1),
        "CODE" => String::from("an exit code"),
        "PROMPT" => String::from("a question"),
        "CASE" => format!("the value of case {}", index + 1),
        "PATH" => String::from("the path of a file"),
        "TEXT" => String::from("the text"),
        "SEPARATOR" => String::from("the separator"),
        "DIGITS" => String::from("the number of decimal places"),
        "MESSAGE" => String::from("a message"),
        "START" => String::from("the start position"),
        "LENGTH" => String::from("the length"),
        "OLD" => String::from("the text to replace"),
        "NEW" => String::from("the text to put in its place"),
        "PART" => String::from("the text to look for"),
        "OBJ" => String::from("the struct value whose field is read"),
        "SECONDS" => String::from("the number of seconds"),
        "DEFAULT" => String::from("a default value"),
        "FIELD" => format!("the value of field {}", index + 1),
        _ => format!("a value for {}", quoted(name)),
    }
}

/// Where a slot is, for origins and messages.
struct Slot<'s> {
    block: &'s BlockId,
    input: &'s str,
    tokens: &'s [Token],
}

impl Lowerer<'_> {
    // --- Inputs ----------------------------------------------------------------

    /// The value of an input. A block in it is lowered without a place
    /// (blocks without a signature give their inputs none), or with
    /// `Error` when the catalog kept `block` unchecked, so that a
    /// place-typed value reports nothing there either.
    fn input_value(&mut self, block: &Block, name: &str) -> InputValue {
        let place = (!self.checking()).then_some(Type::Error);
        match access::input(block, name) {
            None => InputValue::Absent,
            Some(Input::Block(nested)) if nested.block.disabled => {
                // It answers the scope query where an enabled block would be.
                self.record_skipped(&nested.block);
                InputValue::DisabledBlock
            }
            Some(Input::Block(nested)) => InputValue::Value(self.value_block(&nested.block, place.as_ref())),
            Some(Input::Expr(slot)) if slot.expr.is_empty() => InputValue::Absent,
            Some(Input::Expr(slot)) => InputValue::Value(self.slot(&block.id, name, slot)),
        }
    }

    /// The value of a required input; reports and returns a placeholder when
    /// it is missing.
    pub(super) fn required_input(&mut self, block: &Block, name: &str) -> Expr {
        self.required_value(block, name).unwrap_or_else(|()| {
            error_expr(self.origin(
                &block.id,
                Part::Input {
                    name: name.to_owned(),
                },
            ))
        })
    }

    /// The value of a required input; `Err` after reporting when it is
    /// absent, empty or disabled.
    pub(super) fn required_value(&mut self, block: &Block, name: &str) -> Result<Expr, ()> {
        let message = match self.input_value(block, name) {
            InputValue::Value(value) => return Ok(value),
            InputValue::Absent => format!("This block needs {}.", input_label(name)),
            InputValue::DisabledBlock => {
                format!(
                    "The block in {} is disabled, but a value is needed there.",
                    input_label(name)
                )
            }
        };
        let location = self.loc(
            &block.id,
            Part::Input {
                name: name.to_owned(),
            },
        );
        self.incomplete(location, message);
        Err(())
    }

    /// The value of an optional input (`None` when absent or disabled).
    pub(super) fn optional_input(&mut self, block: &Block, name: &str) -> Option<Expr> {
        match self.input_value(block, name) {
            InputValue::Value(value) => Some(value),
            InputValue::Absent | InputValue::DisabledBlock => None,
        }
    }

    // --- Reporter blocks -----------------------------------------------------

    /// Lowers a reporter block. Unknown types and statement blocks in a value
    /// input give a placeholder: the catalog check reports them.
    ///
    /// `place` is the type its place expects, which only a place-typed block
    /// reads (slots.md §3): one without a place has type `Error` and is
    /// `B2C-E0315`, one whose place is outside its class has type `Error`
    /// and is `B2C-E0301`, and one whose place is `Error` has type `Error`.
    /// A block the catalog kept unchecked has type `Error`, so that nothing
    /// is checked against it.
    pub(super) fn value_block(&mut self, block: &Block, place: Option<&Type>) -> Expr {
        let origin = self.origin(&block.id, Part::Whole);
        if !self.enter(block) {
            return error_expr(origin);
        }
        self.record_block(&block.id);
        self.begin_block(block);
        let mut expr = self.value_kind(block, origin, place);
        if let Some(sig) = self.sigs.get(&block.block_type)
            && sig.place_var.is_some()
        {
            expr.ty = self.place_type(block, sig, place);
        }
        if !self.checking() {
            expr.ty = Type::Error;
        }
        self.end_block();
        self.leave();
        expr
    }

    /// The node of a reporter block; `place` is the type its place expects,
    /// which *list of* gives its items (slots.md §3).
    fn value_kind(&mut self, block: &Block, origin: Origin, place: Option<&Type>) -> Expr {
        match block.block_type.as_str() {
            "var.get" => self.var_get(block, origin),
            "math.number" => self.number_block(block, origin),
            "math.arithmetic" | "math.compare" => self.operator_block(block, origin),
            "math.random_int" => self.random_int(block, origin),
            "math.convert" => self.convert(block, origin),
            "logic.boolean" => {
                let value = self.choice(block, "VALUE", true, &[("true", true), ("false", false)]);
                Expr {
                    kind: ExprKind::Bool(value),
                    ty: Type::Bool,
                    origin,
                }
            }
            "logic.operation" => self.logic_chain(block, origin),
            "logic.not" => {
                let operand = self.required_input(block, "A");
                self.unary(UnaryOp::Not, operand, origin)
            }
            "logic.ternary" => {
                let cond = self.required_input(block, "COND");
                let then_value = self.required_input(block, "THEN");
                let else_value = self.required_input(block, "ELSE");
                self.conditional(cond, then_value, else_value, origin)
            }
            "text.literal" => self.text_block(block, origin, false),
            "text.char" => self.text_block(block, origin, true),
            "text.join" => {
                let count = access::extra_count(block, "itemCount", 2, 2);
                let items: Vec<Expr> = (0..count)
                    .map(|i| self.required_input(block, &format!("ITEM{i}")))
                    .collect();
                for item in &items {
                    self.check_printable(item, Output::Joined);
                }
                Expr {
                    kind: ExprKind::Join(items),
                    ty: Type::String,
                    origin,
                }
            }
            "func.call" => self
                .call_block(block, false)
                .unwrap_or_else(|| error_expr(origin)),
            // W2's values, each lowered by its family's module (w2.md §3.2),
            // which the packages fill in.
            "coll.item" | "coll.length" | "coll.is_empty" | "coll.list_of" | "coll.contains"
            | "coll.next" => self.collection_value(block, origin, place),
            "text.length" | "text.letter" | "text.case" | "text.split" | "text.to_number"
            | "text.as_text" | "text.find" | "text.part" | "text.trim" | "text.replace" | "text.format"
            | "math.fn" | "math.abs" | "math.minmax" | "math.fn_two" | "math.clamp" | "math.random_real" => {
                self.text_value(block, origin)
            }
            "type.new" | "type.field" | "type.enum_value" => self.type_value(block, origin),
            "error.message" => self.error_value(block, origin),
            "file.read_line" | "file.exists" => self.file_value(block, origin),
            _ => error_expr(origin),
        }
    }

    fn var_get(&mut self, block: &Block, origin: Origin) -> Expr {
        let location = self.loc(&block.id, field("VAR"));
        if let Ok(sym) = access::ref_field(block, "VAR") {
            self.variable(sym, origin, &location)
        } else {
            self.incomplete(location, "Choose a variable in this block.");
            error_expr(origin)
        }
    }

    /// A reference to a variable as a value.
    fn variable(&mut self, sym: &SymbolId, origin: Origin, location: &Location) -> Expr {
        match self.read_variable(sym, location) {
            Some(ty) => Expr {
                kind: ExprKind::Var(sym.clone()),
                ty,
                origin,
            },
            None => error_expr(origin),
        }
    }

    fn number_block(&mut self, block: &Block, origin: Origin) -> Expr {
        let location = self.loc(&block.id, field("VALUE"));
        let Ok(text) = access::text_field(block, "VALUE", Some("0")) else {
            self.incomplete(location, "The number in this block is damaged. Type it again.");
            return error_expr(origin);
        };
        self.signed_number(text.trim(), origin, location)
    }

    /// A number as typed in a number block or saved as one `num` token
    /// (`{"num": "-1"}`): an optional `-` or `+`, then a literal (spec §3.4).
    /// The literal itself never carries the sign, because C++ has no negative
    /// literals: `-` becomes unary minus, `+` changes nothing, and
    /// `-2147483648` becomes `-2147483647 - 1`, as `INT_MIN` is written.
    fn signed_number(&mut self, typed: &str, origin: Origin, location: Location) -> Expr {
        let (negative, digits) = match typed.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, typed.strip_prefix('+').unwrap_or(typed)),
        };
        if negative && let Some(min) = int_min(digits, &origin) {
            return min;
        }
        let literal = self.number_literal(digits, typed, origin.clone(), location);
        if negative && literal.ty != Type::Error {
            let ty = literal.ty.clone();
            Expr {
                kind: ExprKind::Unary {
                    op: UnaryOp::Neg,
                    operand: Box::new(literal),
                },
                ty,
                origin,
            }
        } else {
            literal
        }
    }

    /// A numeric literal without a sign: `int` unless it has a decimal point
    /// or exponent. `typed` is the whole text as the user typed it (with its
    /// sign), for messages.
    fn number_literal(&mut self, digits: &str, typed: &str, origin: Origin, location: Location) -> Expr {
        let hex = digits.starts_with("0x") || digits.starts_with("0X");
        let is_double = !hex && digits.contains(['.', 'e', 'E']);
        let num_type = if is_double { NumType::Double } else { NumType::Int };
        match NumLit::parse(digits, num_type) {
            Ok(literal) if is_double => Expr {
                kind: ExprKind::Float(literal),
                ty: Type::Double,
                origin,
            },
            Ok(literal) => Expr {
                kind: ExprKind::Int(literal),
                ty: Type::Int,
                origin,
            },
            Err(NumError::Syntax(_)) => {
                let message = if typed.is_empty() {
                    String::from("A number is needed here, such as 42 or 3.14.")
                } else if let Some(decimal) = without_octal_zeros(digits) {
                    let sign = typed.strip_suffix(digits).unwrap_or_default();
                    format!(
                        "Write {}, not {}: in C++ a number that starts with 0 is octal.",
                        quoted(&format!("{sign}{decimal}")),
                        quoted(typed)
                    )
                } else {
                    format!(
                        "{} is not a number. Write whole numbers like 42 and decimal numbers like 3.14.",
                        quoted(typed)
                    )
                };
                self.diags.error(codes::BAD_NUMBER, location, message);
                error_expr(origin)
            }
            Err(NumError::Suffix { plain, ty, .. }) => {
                // Read and checked, but no M3 type is unsigned, `long`,
                // `float` or `std::size_t` (decision EXP-6).
                let sign = typed.strip_suffix(digits).unwrap_or_default();
                let write = quoted(&format!("{sign}{plain}"));
                let message = if ty.starts_with("unsigned") || ty == "std::size_t" {
                    format!(
                        "{} is an unsigned number ({ty}), which Blocks2Cpp doesn't have yet: write {write}.",
                        quoted(typed)
                    )
                } else if is_double {
                    format!(
                        "{} is a {ty}, which Blocks2Cpp doesn't have yet: write {write} for a double.",
                        quoted(typed)
                    )
                } else {
                    format!(
                        "{} is a {ty}, which Blocks2Cpp doesn't have yet: write {write} for an int.",
                        quoted(typed)
                    )
                };
                self.diags.error(codes::BAD_NUMBER, location, message);
                error_expr(origin)
            }
            Err(NumError::OutOfRange { .. }) => {
                let negative = typed.starts_with('-');
                let message = if is_double {
                    format!("{} is too large for a decimal number.", quoted(typed))
                } else {
                    let limit = if negative {
                        "too small for a whole number (the smallest is -2147483648)"
                    } else {
                        "too large for a whole number (the largest is 2147483647)"
                    };
                    if digits.chars().all(|c| c.is_ascii_digit()) {
                        format!(
                            "{} is {limit}. Write it as a decimal number, such as {}.0, if you need it.",
                            quoted(typed),
                            shown(typed)
                        )
                    } else {
                        format!("{} is {limit}.", quoted(typed))
                    }
                };
                self.diags.error(codes::LITERAL_OVERFLOW, location, message);
                error_expr(origin)
            }
        }
    }

    fn text_block(&mut self, block: &Block, origin: Origin, is_char: bool) -> Expr {
        let location = self.loc(&block.id, field("VALUE"));
        let default = if is_char { "a" } else { "" };
        let Ok(text) = access::text_field(block, "VALUE", Some(default)) else {
            self.incomplete(location, "The text in this block is damaged. Type it again.");
            return error_expr(origin);
        };
        if is_char {
            self.char_literal(text, origin, location)
        } else {
            self.str_literal(text, origin, location)
        }
    }

    pub(super) fn str_literal(&mut self, text: &str, origin: Origin, location: Location) -> Expr {
        match StrLit::new(text) {
            Ok(literal) => Expr {
                kind: ExprKind::Str(literal),
                ty: Type::String,
                origin,
            },
            Err(error) => {
                self.diags.error(
                    codes::BAD_LITERAL,
                    location,
                    format!("This text can't be used: {error}."),
                );
                error_expr(origin)
            }
        }
    }

    fn char_literal(&mut self, text: &str, origin: Origin, location: Location) -> Expr {
        match CharLit::new(text) {
            Ok(literal) => Expr {
                kind: ExprKind::Char(literal),
                ty: Type::Char,
                origin,
            },
            Err(error) => {
                self.diags.error(
                    codes::BAD_LITERAL,
                    location,
                    format!("This character can't be used: {error}."),
                );
                error_expr(origin)
            }
        }
    }

    /// `math.arithmetic` and `math.compare`.
    fn operator_block(&mut self, block: &Block, origin: Origin) -> Expr {
        let op = if block.block_type == "math.arithmetic" {
            let options = [
                ("add", BinaryOp::Add),
                ("sub", BinaryOp::Sub),
                ("mul", BinaryOp::Mul),
                ("div", BinaryOp::Div),
                ("mod", BinaryOp::Mod),
            ];
            self.choice(block, "OP", BinaryOp::Add, &options)
        } else {
            let options = [
                ("lt", BinaryOp::Lt),
                ("le", BinaryOp::Le),
                ("gt", BinaryOp::Gt),
                ("ge", BinaryOp::Ge),
                ("eq", BinaryOp::Eq),
                ("ne", BinaryOp::Ne),
            ];
            self.choice(block, "OP", BinaryOp::Lt, &options)
        };
        let lhs = self.required_input(block, "A");
        let rhs = self.required_input(block, "B");
        self.binary(op, lhs, rhs, origin)
    }

    fn random_int(&mut self, block: &Block, origin: Origin) -> Expr {
        let low = self.required_input(block, "LOW");
        let low = self.integer(low, &Subject::RandomLow);
        let high = self.required_input(block, "HIGH");
        let high = self.integer(high, &Subject::RandomHigh);
        Expr {
            kind: ExprKind::RandomInt {
                low: Box::new(low),
                high: Box::new(high),
            },
            ty: Type::Int,
            origin,
        }
    }

    fn convert(&mut self, block: &Block, origin: Origin) -> Expr {
        let to = self.choice(
            block,
            "TO",
            Type::Int,
            &[("int", Type::Int), ("double", Type::Double)],
        );
        let value = self.required_input(block, "VALUE");
        self.convert_value(to, value, origin)
    }

    /// *convert* of a lowered value to `to` (`static_cast<to>(value)` in a
    /// slot too).
    pub(super) fn convert_value(&mut self, to: Type, value: Expr, origin: Origin) -> Expr {
        // Only numbers (and `bool`s) convert; a value already in error, or
        // one of an unchecked block, is not checked again.
        let checked = self.checking() && value.ty != Type::Error;
        if checked && is_number_or_bool(&value.ty, &self.symbols) == Some(false) {
            let message = format!(
                "Only numbers can be converted to {}, but this is {}.",
                a_type(&to, &self.symbols),
                a_type(&value.ty, &self.symbols)
            );
            self.diags
                .error(codes::CONVERSION, value.origin.location(), message);
        } else if checked && value.ty == Type::Bool {
            let message = format!(
                "This converts a true/false value to {}: true becomes 1 and false becomes 0. Is that what you \
                 meant?",
                a_type(&to, &self.symbols)
            );
            self.diags
                .warning(codes::BOOL_NUMBER, value.origin.location(), message);
        } else if checked && to == Type::Double {
            self.warn_integer_division(&value);
        }
        Expr {
            kind: ExprKind::Convert {
                to: to.clone(),
                value: Box::new(value),
            },
            ty: to,
            origin,
        }
    }

    /// `logic.operation`: a left-associative chain `a && b && c`.
    fn logic_chain(&mut self, block: &Block, origin: Origin) -> Expr {
        let op = self.choice(
            block,
            "OP",
            BinaryOp::And,
            &[("and", BinaryOp::And), ("or", BinaryOp::Or)],
        );
        let count = access::extra_count(block, "itemCount", 2, 2);
        let mut chain: Option<Expr> = None;
        for i in 0..count {
            let item = self.required_input(block, &format!("ITEM{i}"));
            chain = Some(match chain {
                None => item,
                Some(lhs) => self.binary(op, lhs, item, origin.clone()),
            });
        }
        chain.unwrap_or_else(|| error_expr(origin))
    }

    // --- Calls ---------------------------------------------------------------

    /// `func.call` / `func.call_stmt`; `None` when the block names no function.
    pub(super) fn call_block(&mut self, block: &Block, as_statement: bool) -> Option<Expr> {
        let location = self.loc(&block.id, field("FUNC"));
        let Ok(callee) = access::ref_field(block, "FUNC") else {
            self.incomplete(location, "Choose a function in this block.");
            return None;
        };
        let sig = self.resolve_function(callee, &location);
        let count = access::extra_count(block, "argCount", 0, 0);
        let origin = self.origin(&block.id, Part::Whole);
        // `ARG` is `param:FUNC` (slots.md §5): each argument expects its
        // parameter's type.
        let mut typed = self.typed(self.block_sig(&block.block_type));
        let ret = sig.as_ref().map_or(Type::Error, |sig| sig.ret.clone());
        typed.field("FUNC", PartType::Known(ret));
        if let Some(sig) = &sig {
            typed.params("FUNC", sig.params.iter().map(|param| param.ty.clone()).collect());
        }
        typed.count("ARG", count);
        for i in 0..count {
            self.typed_input(block, &mut typed, &format!("ARG{i}"), true);
        }
        let typing = self.type_parts(block, &mut typed, None);
        let args = (0..count)
            .map(|i| {
                let part = format!("ARG{i}");
                typed
                    .take(&part)
                    .unwrap_or_else(|| error_expr(self.origin(&block.id, Part::Input { name: part })))
            })
            .collect();
        Some(self.finish_call(callee, sig, args, origin, as_statement, Some((&typed, &typing))))
    }

    /// Checks a call's arguments against the signature and builds the node.
    /// An argument for a parameter that is not editable is checked by its fit
    /// in the call block's typing (ADR-0018), or, for a call in an expression
    /// slot (`typing` is `None`; slots get places with W4's slot editor), by
    /// its conversion to the parameter's type. An argument for an editable
    /// parameter keeps its own rule (slots.md §3).
    fn finish_call(
        &mut self,
        callee: &SymbolId,
        sig: Option<FuncSig>,
        args: Vec<Expr>,
        origin: Origin,
        as_statement: bool,
        typing: Option<(&Typed<'_>, &BlockTyping)>,
    ) -> Expr {
        let Some(sig) = sig else {
            return Expr {
                kind: ExprKind::Call {
                    function: callee.clone(),
                    args,
                },
                ty: Type::Error,
                origin,
            };
        };
        // A call may leave out the arguments of parameters with a default
        // value (w2.md §2.8).
        if args.len() < sig.required || args.len() > sig.params.len() {
            let expected = match (sig.required, sig.params.len()) {
                (_, 0) => String::from("no values"),
                (1, 1) => String::from("1 value"),
                (0, n) => format!("at most {n} {}", if n == 1 { "value" } else { "values" }),
                (required, n) if required == n => format!("{n} values"),
                (required, n) => format!("{required} to {n} values"),
            };
            let given = match args.len() {
                1 => String::from("1 is"),
                n => format!("{n} are"),
            };
            let message = format!("{} needs {expected}, but {given} given.", quoted(&sig.name));
            self.diags
                .error(codes::ARGUMENT_COUNT, origin.location(), message);
        }
        for (i, (arg, param)) in args.iter().zip(&sig.params).enumerate() {
            if param.mode == PassMode::Editable {
                self.check_editable_argument(arg, param, &sig.name);
                continue;
            }
            let subject = Subject::Argument {
                function: sig.name.clone(),
                param: param.name.clone(),
            };
            match typing {
                Some((typed, typing)) => self.report_fit(typed, typing, &format!("ARG{i}"), arg, &subject),
                None => self.check_conversion(arg, &param.ty, &subject),
            }
        }
        let ty = if !as_statement && sig.ret == Type::Void {
            let message = format!(
                "{} gives back nothing, so it can't be used as a value. Use the statement version of the block \
                 to just run it.",
                quoted(&sig.name)
            );
            self.diags.error(codes::NO_VALUE, origin.location(), message);
            Type::Error
        } else {
            sig.ret.clone()
        };
        Expr {
            kind: ExprKind::Call {
                function: callee.clone(),
                args,
            },
            ty,
            origin,
        }
    }

    /// An argument for an editable (`&`) parameter: a changeable variable of
    /// exactly the parameter's type (`B2C-E0307`).
    pub(super) fn check_editable_argument(&mut self, arg: &Expr, param: &ParamSig, function: &str) {
        if arg.ty == Type::Error || param.ty == Type::Error {
            return;
        }
        let subject = format!(
            "The {} input of {} is editable",
            quoted(&param.name),
            quoted(function)
        );
        let message = match &arg.kind {
            ExprKind::Var(sym) => {
                if self.not_changeable(sym).is_some() {
                    format!(
                        "{subject} (the function may change it), but {} can't be changed.",
                        self.name_of(sym)
                    )
                } else if arg.ty != param.ty {
                    format!(
                        "{subject}, so it needs a variable that holds {}, but {} holds {}.",
                        a_type(&param.ty, &self.symbols),
                        self.name_of(sym),
                        a_type(&arg.ty, &self.symbols)
                    )
                } else {
                    return;
                }
            }
            _ => format!(
                "{subject} (the function may change it), so it needs a variable, not a value or calculation."
            ),
        };
        self.diags
            .error(codes::EDITABLE_ARGUMENT, arg.origin.location(), message);
    }

    // --- Expression slots ------------------------------------------------------

    /// Parses and lowers an expression slot.
    fn slot(&mut self, block: &BlockId, input: &str, slot: &ExprInput) -> Expr {
        self.slot_in(block, input, slot, None)
    }

    /// [`Self::slot`] with the type its place expects, which a brace list
    /// in it reads (as *list of* reads its place; slots.md §3).
    pub(super) fn slot_in(
        &mut self,
        block: &BlockId,
        input: &str,
        slot: &ExprInput,
        place: Option<&Type>,
    ) -> Expr {
        let ctx = Slot {
            block,
            input,
            tokens: &slot.expr,
        };
        let expr = match parser::parse(&slot.expr, slot.draft) {
            Ok(tree) => self.syntax_in(&tree, &ctx, place),
            Err(error) => {
                self.report_parse_error(&error, &ctx);
                error_expr(self.slot_origin(&ctx, 0, ctx.tokens.len()))
            }
        };
        // For the editor (slots.md §3): the type of each slot lowered.
        self.slot_types
            .entry(block.clone())
            .or_default()
            .insert(input.to_owned(), expr.ty.clone());
        expr
    }

    fn slot_origin(&self, ctx: &Slot<'_>, start: usize, end: usize) -> Origin {
        let to_u32 = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let part = Part::Tokens {
            input: ctx.input.to_owned(),
            start: to_u32(start),
            end: to_u32(end),
        };
        self.origin(ctx.block, part)
    }

    fn syntax(&mut self, tree: &Syntax<'_>, ctx: &Slot<'_>) -> Expr {
        self.syntax_in(tree, ctx, None)
    }

    /// [`Self::syntax`] where the value's place expects `place`, which only
    /// a brace list reads.
    #[allow(clippy::too_many_lines, reason = "one arm per form of the grammar")]
    fn syntax_in(&mut self, tree: &Syntax<'_>, ctx: &Slot<'_>, place: Option<&Type>) -> Expr {
        let origin = self.slot_origin(ctx, tree.start, tree.end);
        match &tree.kind {
            SyntaxKind::Number(text) => {
                let location = origin.location();
                self.signed_number(text, origin, location)
            }
            SyntaxKind::Str(text) => {
                let location = origin.location();
                self.str_literal(text, origin, location)
            }
            SyntaxKind::Char(text) => {
                let location = origin.location();
                self.char_literal(text, origin, location)
            }
            SyntaxKind::Bool(value) => Expr {
                kind: ExprKind::Bool(*value),
                ty: Type::Bool,
                origin,
            },
            SyntaxKind::Ref(sym) => {
                let location = origin.location();
                self.variable(sym, origin, &location)
            }
            SyntaxKind::Call { callee, args } => {
                let location = self.slot_origin(ctx, tree.start, tree.start + 1).location();
                let sig = self.resolve_function(callee, &location);
                // Each argument's place is its parameter's type.
                let params: Vec<Type> = sig
                    .as_ref()
                    .map(|sig| sig.params.iter().map(|param| param.ty.clone()).collect())
                    .unwrap_or_default();
                let args = args
                    .iter()
                    .enumerate()
                    .map(|(index, arg)| self.syntax_in(arg, ctx, params.get(index)))
                    .collect();
                self.finish_call(callee, sig, args, origin, false, None)
            }
            SyntaxKind::Unary { op, operand } => {
                if let (UnaryOp::Neg, SyntaxKind::Number(text)) = (op, &operand.kind)
                    && let Some(min) = int_min(text, &origin)
                {
                    return min;
                }
                let operand = self.syntax(operand, ctx);
                self.unary(*op, operand, origin)
            }
            SyntaxKind::Binary { op, lhs, rhs } => {
                let lhs = self.syntax(lhs, ctx);
                let rhs = self.syntax(rhs, ctx);
                self.binary(*op, lhs, rhs, origin)
            }
            SyntaxKind::Conditional {
                cond,
                then_value,
                else_value,
            } => {
                let cond = self.syntax(cond, ctx);
                let then_value = self.syntax(then_value, ctx);
                let else_value = self.syntax(else_value, ctx);
                self.conditional(cond, then_value, else_value, origin)
            }
            SyntaxKind::Lib { name, function, args } => {
                let at = self.slot_origin(ctx, tree.start, tree.start + 1).location();
                let args = args.iter().map(|arg| self.syntax(arg, ctx)).collect();
                self.slot_library_call(name, *function, args, at, origin)
            }
            SyntaxKind::Cast { ty, value } => {
                let at = self.slot_origin(ctx, tree.start + 2, tree.start + 3).location();
                let value = self.syntax(value, ctx);
                self.slot_cast(ty, value, at, origin)
            }
            SyntaxKind::List { items } => {
                // Each item's place is the list's element type.
                let item = match place {
                    Some(Type::Lib(app))
                        if matches!(app.ty(), LibType::Vector | LibType::Deque | LibType::Set) =>
                    {
                        app.args().first().cloned()
                    }
                    _ => None,
                };
                let items = items
                    .iter()
                    .map(|entry| self.syntax_in(entry, ctx, item.as_ref()))
                    .collect();
                self.slot_list(items, item.as_ref(), place, origin)
            }
            SyntaxKind::Index { object, index } => {
                let object = self.syntax(object, ctx);
                let index = self.syntax(index, ctx);
                self.slot_item(object, index, false, origin)
            }
            SyntaxKind::Member { object, field } => {
                let at = self.slot_origin(ctx, tree.end - 1, tree.end).location();
                let object = self.syntax(object, ctx);
                self.slot_field(object, field, at, origin)
            }
            SyntaxKind::Method { object, name, args } => {
                let name_at = object.end + 1;
                let at = self.slot_origin(ctx, name_at, name_at + 1).location();
                let object = self.syntax(object, ctx);
                let args = args.iter().map(|arg| self.syntax(arg, ctx)).collect();
                self.slot_method(object, name, args, at, origin)
            }
        }
    }

    fn report_parse_error(&mut self, error: &ParseError, ctx: &Slot<'_>) {
        let (code, message) = slot_messages::parse_error_message(error, ctx.tokens, &|sym| self.name_of(sym));
        let location = self.slot_origin(ctx, error.start, error.end).location();
        // A name typed in the slot that no local declares (06 §6.14.11):
        // once the lookup model is known, `B2C-E0216` if several
        // definitions share it (`lookup.rs`).
        if error.kind == ParseErrorKind::TextToken
            && let Some(Token::Text(name)) = ctx.tokens.get(error.start)
            && !self.scopes.has_local(name)
            && !self.pending.iter().any(|pending| pending.name == *name)
        {
            self.typed_names.push(lookup::TypedName {
                location: location.clone(),
                block: ctx.block.clone(),
                name: name.clone(),
                module: self.module_index,
                namespace: self.item_namespace.clone(),
            });
        }
        self.diags.error(code, location, message);
    }

    // --- Operators -------------------------------------------------------------

    /// A unary operator with its type.
    fn unary(&mut self, op: UnaryOp, operand: Expr, origin: Origin) -> Expr {
        let location = origin.location();
        let ty = match (op, &operand.ty) {
            (_, Type::Error) => Type::Error,
            (UnaryOp::BitNot, ty) => self.bitwise_operand(ty, "~", location).unwrap_or(Type::Error),
            (_, other) if *other != Type::String && is_number_or_bool(other, &self.symbols) != Some(true) => {
                // A list, a stream, a struct, …: C++ has no such operator.
                // A user type the facts do not know is left alone.
                if is_number_or_bool(other, &self.symbols) == Some(false) {
                    let message = match op {
                        UnaryOp::Not => format!(
                            "'not' needs a true/false value, but this is {}.",
                            a_type(other, &self.symbols)
                        ),
                        UnaryOp::Neg | UnaryOp::Plus | UnaryOp::BitNot => format!(
                            "The + and - signs only work with numbers, but this is {}.",
                            a_type(other, &self.symbols)
                        ),
                    };
                    self.diags.error(codes::BAD_OPERANDS, location, message);
                }
                Type::Error
            }
            (UnaryOp::Neg | UnaryOp::Plus, Type::String) => {
                self.diags.error(
                    codes::BAD_OPERANDS,
                    location,
                    "Text can't be used with + or - signs: they only work with numbers.",
                );
                Type::Error
            }
            (UnaryOp::Neg | UnaryOp::Plus, Type::Bool) => {
                self.diags.warning(
                    codes::BOOL_NUMBER,
                    location,
                    "A true/false value is used as a number here (1 or 0).",
                );
                Type::Int
            }
            (UnaryOp::Neg | UnaryOp::Plus, Type::Double) => Type::Double,
            (UnaryOp::Neg | UnaryOp::Plus, _) => Type::Int,
            (UnaryOp::Not, Type::String) => {
                self.diags.error(
                    codes::BAD_OPERANDS,
                    location,
                    "'not' needs a true/false value, but this is text.",
                );
                Type::Error
            }
            (UnaryOp::Not, Type::Int | Type::Double | Type::Char) => {
                let message = format!(
                    "'not' needs a true/false value, but this is {}: 0 counts as false and anything else as \
                     true. Use a comparison such as 'x = 0' to make this clear.",
                    a_type(&operand.ty, &self.symbols)
                );
                self.diags.warning(codes::BOOL_NUMBER, location, message);
                Type::Bool
            }
            (UnaryOp::Not, _) => Type::Bool,
        };
        Expr {
            kind: ExprKind::Unary {
                op,
                operand: Box::new(operand),
            },
            ty,
            origin,
        }
    }

    /// A binary operator with its type.
    pub(super) fn binary(&mut self, op: BinaryOp, lhs: Expr, rhs: Expr, origin: Origin) -> Expr {
        let ty = self.binary_type(op, &lhs, &rhs, &origin);
        Expr {
            kind: ExprKind::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            ty,
            origin,
        }
    }

    fn binary_type(&mut self, op: BinaryOp, lhs: &Expr, rhs: &Expr, origin: &Origin) -> Type {
        let (l, r) = (&lhs.ty, &rhs.ty);
        if *l == Type::Error || *r == Type::Error {
            return Type::Error;
        }
        let location = origin.location();
        if op_class(op) == OpClass::Bitwise {
            let symbol = op_symbol(op);
            let left = self.bitwise_operand(l, symbol, location.clone());
            let right = self.bitwise_operand(r, symbol, location);
            return match (left, right) {
                (Some(_), Some(_)) => Type::Int,
                _ => Type::Error,
            };
        }
        let text = *l == Type::String || *r == Type::String;
        let numbers = (
            is_number_or_bool(l, &self.symbols),
            is_number_or_bool(r, &self.symbols),
        );
        if !text && matches!(op_class(op), OpClass::Arithmetic | OpClass::Remainder) {
            // Arithmetic needs numbers (or `bool`s) by name (types.md §1.6).
            match numbers {
                (Some(true), Some(true)) => {}
                (Some(false), _) | (_, Some(false)) => {
                    let other = if numbers.0 == Some(false) { l } else { r };
                    let message = if op_class(op) == OpClass::Remainder {
                        format!(
                            "'mod' only works with whole numbers, not {}.",
                            a_type(other, &self.symbols)
                        )
                    } else {
                        format!(
                            "Can't {} {}: {} only works with numbers.",
                            op_verb(op),
                            a_type(other, &self.symbols),
                            op_symbol(op)
                        )
                    };
                    self.diags.error(codes::BAD_OPERANDS, location, message);
                    return Type::Error;
                }
                // A user type the facts do not know: nothing is certain.
                _ => return Type::Error,
            }
        }
        match op_class(op) {
            // Text and text, or text and a character, join (L16).
            OpClass::Arithmetic if op == BinaryOp::Add && joins_text(l, r) => Type::String,
            OpClass::Arithmetic if text => {
                if op == BinaryOp::Add {
                    let other = if *l == Type::String { r } else { l };
                    let message = format!(
                        "Text can't be added to {} with +: + joins text only with text or a character. Use the \
                         'join' block to put text and other values together.",
                        a_type(other, &self.symbols)
                    );
                    self.diags.error(codes::TEXT_PLUS, location, message);
                } else {
                    let message = format!(
                        "Can't {} text: {} only works with numbers.",
                        op_verb(op),
                        op_symbol(op)
                    );
                    self.diags.error(codes::BAD_OPERANDS, location, message);
                }
                Type::Error
            }
            OpClass::Arithmetic => {
                self.warn_bool_arithmetic(l, r, &location);
                let ty = arithmetic_result(l, r);
                if ty == Type::Double {
                    self.warn_integer_division(lhs);
                    self.warn_integer_division(rhs);
                }
                ty
            }
            OpClass::Remainder if text => {
                self.diags.error(
                    codes::BAD_OPERANDS,
                    location,
                    "'mod' only works with whole numbers, not text.",
                );
                Type::Error
            }
            OpClass::Remainder if *l == Type::Double || *r == Type::Double => {
                let message = "'mod' only works with whole numbers, but this uses a decimal number. Use the \
                               'convert' block to make it a whole number first.";
                self.diags.error(codes::MOD_DECIMAL, location, message);
                Type::Error
            }
            OpClass::Remainder => {
                self.warn_bool_arithmetic(l, r, &location);
                Type::Int
            }
            OpClass::Ordering | OpClass::Equality => self.comparison_type(op, l, r, numbers, location),
            OpClass::Logical => self.logical_type(lhs, rhs),
            OpClass::Bitwise => Type::Error,
        }
    }

    /// An operand of a bitwise operator or shift (`symbol`): a whole number,
    /// `int` or `char` (which C++ promotes to `int`), giving `int`; anything
    /// else is `B2C-E0302` (a `bool` too: C++ would take it as 1 or 0, which
    /// is never what `&&` or `||` would mean). `None` when it does not fit,
    /// also silently for a user type the facts do not know.
    fn bitwise_operand(&mut self, ty: &Type, symbol: &str, location: Location) -> Option<Type> {
        let what = match ty {
            Type::Int | Type::Char => return Some(Type::Int),
            Type::Error => return None,
            Type::Bool => {
                let message = format!(
                    "{} works on the bits of whole numbers, not on true/false values. Use && or || to combine \
                     conditions, and ! to turn one around.",
                    quoted(symbol)
                );
                self.diags.error(codes::BAD_OPERANDS, location, message);
                return None;
            }
            Type::Double => String::from("a decimal number. Use 'convert' to make it a whole number first"),
            Type::String => String::from("text"),
            _ if is_number_or_bool(ty, &self.symbols).is_none() => return None,
            other => a_type(other, &self.symbols),
        };
        let message = format!(
            "{} only works with whole numbers, but this is {what}.",
            quoted(symbol)
        );
        self.diags.error(codes::BAD_OPERANDS, location, message);
        None
    }

    fn warn_bool_arithmetic(&mut self, l: &Type, r: &Type, location: &Location) {
        if *l == Type::Bool || *r == Type::Bool {
            self.diags.warning(
                codes::BOOL_NUMBER,
                location.clone(),
                "A true/false value is used as a number here (true is 1, false is 0). Is that what you meant?",
            );
        }
    }

    /// Comparisons (types.md §1.6), in this order: numbers and `bool`s as in
    /// M2; text with text; text with anything else is `B2C-E0302`; any
    /// other pair must be one type that is `comparable`, else `B2C-E0302`.
    fn comparison_type(
        &mut self,
        op: BinaryOp,
        l: &Type,
        r: &Type,
        numbers: (Option<bool>, Option<bool>),
        location: Location,
    ) -> Type {
        if numbers != (Some(true), Some(true)) {
            match (l, r) {
                (Type::String, Type::String) => return Type::Bool,
                (Type::String, other) | (other, Type::String) => {
                    let message = format!("Can't compare text with {}.", a_type(other, &self.symbols));
                    self.diags.error(codes::BAD_OPERANDS, location, message);
                    return Type::Error;
                }
                _ => {}
            }
            let comparable = l.is_in(TypeClass::Comparable, &self.symbols);
            if l == r && comparable != Some(false) {
                return Type::Bool;
            }
            if numbers.0.is_none() || numbers.1.is_none() {
                // A user type the facts do not know: nothing is certain.
                return Type::Error;
            }
            let message = if l == r {
                format!(
                    "Values of this type can't be compared: {} isn't comparable.",
                    self.type_name(l)
                )
            } else {
                format!(
                    "Can't compare {} with {}.",
                    a_type(l, &self.symbols),
                    a_type(r, &self.symbols)
                )
            };
            self.diags.error(codes::BAD_OPERANDS, location, message);
            return Type::Error;
        }
        match (l, r) {
            (Type::Bool, Type::Bool) if op_class(op) == OpClass::Equality => Type::Bool,
            (Type::Bool, _) | (_, Type::Bool) => {
                let message = if op_class(op) == OpClass::Equality {
                    "This compares a true/false value with a number (true is 1, false is 0). Is that what you \
                     meant?"
                } else {
                    "This puts true/false values in order with < or >, which treats them as 1 and 0. Is that what \
                     you meant?"
                };
                self.diags.warning(codes::BOOL_NUMBER, location, message);
                Type::Bool
            }
            _ => {
                if op_class(op) == OpClass::Equality && (*l == Type::Double || *r == Type::Double) {
                    self.diags.warning(
                        codes::FLOAT_EQUALITY,
                        location,
                        "Checking decimal numbers for exact equality is unreliable because of rounding (0.1 + 0.2 \
                         is not exactly 0.3). Check whether their difference is very small instead.",
                    );
                }
                Type::Bool
            }
        }
    }

    fn logical_type(&mut self, lhs: &Expr, rhs: &Expr) -> Type {
        let mut ok = true;
        for side in [lhs, rhs] {
            let location = side.origin.location();
            match side.ty {
                Type::String => {
                    let message = "'and' and 'or' need true/false values, but this is text.";
                    self.diags.error(codes::BAD_OPERANDS, location, message);
                    ok = false;
                }
                Type::Int | Type::Double | Type::Char => {
                    let message = format!(
                        "'and' and 'or' need true/false values, but this is {}: 0 counts as false and anything \
                         else as true. Use a comparison such as 'x ≠ 0' to make this clear.",
                        a_type(&side.ty, &self.symbols)
                    );
                    self.diags.warning(codes::BOOL_NUMBER, location, message);
                }
                Type::Bool | Type::Error => {}
                Type::Void | Type::Lib(_) | Type::Named(_) => {
                    // A list, a stream, a struct, …: not a condition.
                    if is_number_or_bool(&side.ty, &self.symbols) == Some(false) {
                        let message = format!(
                            "'and' and 'or' need true/false values, but this is {}.",
                            a_type(&side.ty, &self.symbols)
                        );
                        self.diags.error(codes::BAD_OPERANDS, location, message);
                    }
                    ok = false;
                }
            }
        }
        if ok { Type::Bool } else { Type::Error }
    }

    /// `cond ? then_value : else_value` with its type.
    fn conditional(&mut self, cond: Expr, then_value: Expr, else_value: Expr, origin: Origin) -> Expr {
        let cond = self.condition(cond);
        let ty = if let Ok((ty, suspicious)) = conditional_result(&then_value.ty, &else_value.ty) {
            if suspicious {
                self.diags.warning(
                    codes::BOOL_NUMBER,
                    origin.location(),
                    "One choice is a true/false value and the other a number, so the true/false value \
                     becomes 1 or 0. Is that what you meant?",
                );
            }
            ty
        } else {
            let message = format!(
                "Both choices must be the same kind of value, but one is {} and the other is {}.",
                a_type(&then_value.ty, &self.symbols),
                a_type(&else_value.ty, &self.symbols)
            );
            self.diags.error(codes::BRANCH_TYPES, origin.location(), message);
            Type::Error
        };
        let kind = ExprKind::Conditional {
            cond: Box::new(cond),
            then_value: Box::new(then_value),
            else_value: Box::new(else_value),
        };
        Expr { kind, ty, origin }
    }
}

/// Whether a type is in `number` or `bool` (types.md §1.3), what arithmetic
/// and M2's comparisons take: `None` for a user type the facts do not know.
pub(super) fn is_number_or_bool(ty: &Type, facts: &dyn b2c_ir::types::TypeFacts) -> Option<bool> {
    match (
        ty.is_in(TypeClass::Number, facts),
        ty.is_in(TypeClass::Bool, facts),
    ) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

/// A specific message for an operator that slots do not accept.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(input_label("VALUE"), "a value");
        assert_eq!(input_label("COND0"), "a condition");
        assert_eq!(input_label("COND2"), "the condition of 'else if' number 2");
        assert_eq!(input_label("ITEM0"), "item 1");
        assert_eq!(input_label("ARG3"), "input 4");
        assert_eq!(input_label("WEIRD"), "a value for `WEIRD`");
        for name in [
            "A", "B", "BY", "TIMES", "FROM", "TO", "STEP", "LOW", "HIGH", "THEN", "ELSE", "CODE", "PROMPT",
        ] {
            assert!(!input_label(name).contains('`'), "{name}");
        }
        assert_eq!(input_label("SEPARATOR"), "the separator");
        assert_eq!(input_label("FIELD1"), "the value of field 2");
    }

    /// Every value input of the catalog has a friendly label: a message
    /// never names an input by its internal name ("a value for `TEXT`").
    #[test]
    fn every_catalog_input_has_a_label() {
        for block in b2c_catalog::core_catalog().blocks.values() {
            for input in &block.input {
                let names = if input.repeat.is_some() {
                    vec![format!("{}0", input.name), format!("{}1", input.name)]
                } else {
                    vec![input.name.clone()]
                };
                for name in names {
                    let label = input_label(&name);
                    assert!(
                        !label.contains('`') && !label.starts_with("a value for"),
                        "{}: {name} reads {label:?}",
                        block.id
                    );
                }
            }
        }
    }
}
