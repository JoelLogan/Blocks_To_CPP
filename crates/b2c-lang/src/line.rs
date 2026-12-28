//! Quick Insert's statements (docs/plans/m3-contracts/expr-slots.md §2.4,
//! spec 03 §3.14): one typed line, lexed by the editor into a slot's token
//! list, read as the statement block it stands for.
//!
//! The statement's parts are found here; every expression in it is checked
//! by the slot parser ([`crate::parse_slot`]'s `parser::parse`), so a line's
//! expression errors are the slot's, word for word, at the line's tokens. A
//! part is later stored as a slot as it is: the answer gives each slot as a
//! token range, never text. A new name (`int total = 5`) is a `text` token
//! (or a `ref`, for a name already in scope, which the line declares again)
//! checked with the analysis's rule for declared names
//! ([`crate::lower::checked_name`]), and a type is read by a small grammar
//! over `kw`, `ref` and `text` tokens and answered as the term its type field
//! stores (05 §5.4).
//!
//! What a statement's words are: `print`, `repeat`, `cout`, `endl`, `to`, `in`
//! and the member names of the collection blocks are `text` tokens (no symbol
//! has them); C++'s keywords are `kw` tokens; operators are `op` tokens.
//! `cout`, `cerr` and `endl` are read with or without `std::` (they name no
//! symbol the block keeps); a type's library names (`vector`, `string`) and
//! a sort's (`sort`) are read unqualified only where `std` is visible, as
//! C++ looks them up.
//!
//! The small helpers that every form calls are kept out of line
//! (`#[inline(never)]`): inlined into each caller they cost the editor's
//! WebAssembly module ~2.5 KB more (expr-slots.md §5).

use b2c_ir::SymbolId;
use b2c_ir::sast::BinaryOp;
use b2c_ir::types::{LibType, Type, TypeTerm};
use b2c_model::Token;
use b2c_model::limits::MAX_EXPR_TOKENS;

use crate::codes;
use crate::lower::checked_name;
use crate::messages::{quoted, shown};
use crate::parser::{self, ParseError, ParseErrorKind, Syntax, SyntaxKind};
use crate::slot_messages::{SlotProblem, parse_error_message};

/// The block a line gives: its catalog type, the fields the line decides,
/// its slots as token ranges of the line, and its count of repeated inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineStmt {
    /// The catalog block (`var.declare`, `io.print`, …).
    pub block: &'static str,
    /// Its fields the line sets, in the block's order; the others keep the
    /// catalog's defaults.
    pub fields: Vec<LineField>,
    /// Its value inputs the line fills, each one slot of the line's tokens.
    pub slots: Vec<LineSlot>,
    /// The `extra` count of a block with a repeated input (`itemCount` of
    /// *print*, `argCount` of a call), when the line sets it.
    pub count: Option<LineCount>,
}

/// One field a line sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineField {
    /// The field's name in the catalog (`TYPE`, `OP`, `VAR`).
    pub name: &'static str,
    /// Its value.
    pub value: LineValue,
}

/// The value of a field a line sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineValue {
    /// A dropdown's value (`add`, `to`, `read_only`).
    Option(&'static str),
    /// A checkbox's value.
    Flag(bool),
    /// A reference field: the index of the line's `ref` token that names
    /// its symbol.
    Ref(usize),
    /// A declaration field: the new name, checked.
    Decl(String),
    /// A type field: the type's term as the field stores it, `int` or its
    /// canonical JSON (`{"std::vector":"int"}`, `{"ref":"sym_P"}`).
    Type(String),
}

/// One value input a line fills: the input's name (with its number for a
/// repeated input, `ITEM` and 0 for `ITEM0`) and the token range stored as
/// its slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineSlot {
    /// The input's name in the catalog.
    pub input: &'static str,
    /// The copy of a repeated input, counted from 0.
    pub index: Option<usize>,
    /// Index of the slot's first token.
    pub start: usize,
    /// Index one past its last token.
    pub end: usize,
}

/// The `extra` count a line sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineCount {
    /// The `extra` key.
    pub key: &'static str,
    /// Its value.
    pub count: usize,
}

/// Reads a Quick Insert line's tokens as one statement (see the module
/// comment): the block it gives, or why it gives none.
///
/// `std_visible` says whether unqualified standard names are visible where
/// the block goes; `name_of` gives a `ref` token's name, as for
/// [`crate::parse_slot`].
///
/// # Errors
/// Why the line gives no block, with the token range it points at: the
/// slot parser's problem for an expression (`B2C-E0440`–`B2C-E0443`), the
/// analysis's message for a new name (`B2C-E0220`), `B2C-E0445` for a member
/// call no block makes, and `B2C-E0440` for a statement of another shape.
pub fn parse_line(
    tokens: &[Token],
    std_visible: bool,
    name_of: &dyn Fn(&SymbolId) -> Option<String>,
) -> Result<LineStmt, SlotProblem> {
    let mut end = tokens.len();
    // A trailing `;` is accepted everywhere (EXP-8).
    if end > 0 && is_op(tokens.get(end - 1), ";") {
        end -= 1;
    }
    let line = Line {
        tokens,
        std_visible,
        name_of,
    };
    if end == 0 {
        return Err(line.problem(
            0,
            0,
            "Type a statement, such as int total = 5, x += 1 or print x.",
        ));
    }
    if tokens.len() > MAX_EXPR_TOKENS {
        return Err(line.expr_error(ParseErrorKind::TooManyTokens, 0, tokens.len(), 0, tokens.len()));
    }
    line.statement(end)
}

/// The line being read.
struct Line<'t> {
    tokens: &'t [Token],
    std_visible: bool,
    name_of: &'t dyn Fn(&SymbolId) -> Option<String>,
}

/// What a statement is being built into.
struct Built {
    block: &'static str,
    fields: Vec<LineField>,
    slots: Vec<LineSlot>,
    count: Option<LineCount>,
}

impl Built {
    #[inline(never)]
    fn new(block: &'static str) -> Self {
        Self {
            block,
            fields: Vec::new(),
            slots: Vec::new(),
            count: None,
        }
    }

    #[inline(never)]
    fn field(mut self, name: &'static str, value: LineValue) -> Self {
        self.fields.push(LineField { name, value });
        self
    }

    #[inline(never)]
    fn slot(mut self, input: &'static str, (start, end): (usize, usize)) -> Self {
        self.slots.push(LineSlot {
            input,
            index: None,
            start,
            end,
        });
        self
    }

    #[inline(never)]
    fn done(self) -> LineStmt {
        LineStmt {
            block: self.block,
            fields: self.fields,
            slots: self.slots,
            count: self.count,
        }
    }
}

type Answer = Result<LineStmt, SlotProblem>;

/// The words of a print line's stream.
const STREAMS: [(&str, &str); 4] = [
    ("cout", "out"),
    ("std::cout", "out"),
    ("cerr", "err"),
    ("std::cerr", "err"),
];

/// *change*'s options by their compound assignment.
const COMPOUND: [(&str, &str); 10] = [
    ("+=", "add"),
    ("-=", "sub"),
    ("*=", "mul"),
    ("/=", "div"),
    ("%=", "mod"),
    ("&=", "and"),
    ("|=", "or"),
    ("^=", "xor"),
    ("<<=", "shl"),
    (">>=", "shr"),
];

/// The library templates a type may name, by their plain names.
const TEMPLATES: [&str; 7] = [
    "vector",
    "deque",
    "set",
    "map",
    "queue",
    "stack",
    "priority_queue",
];

const COUNTING_LOOP: &str = "A counting loop is for (int i = 0; i < n; ++i): it counts up with < or <= and ++ (or \
                             +=), or down with >= and -- (or -=), with the same counter in all three parts.";
const FOR_EACH: &str = "A for-each loop names its item with auto, as in for (auto& x : list) (editable), for (const \
                        auto& x : list) (read-only) or for (auto x : list) (a copy).";
const FOR_PAIR: &str = "A for-each loop over a map's keys and values goes over a map variable, as in for (auto& \
                        [key, value] : ages).";
const A_LOOP: &str = "Write a loop as for (int i = 0; i < n; ++i), for (auto& x : list) or for x in list.";
const A_VALUE: &str = "This line is a value, not a statement: use it in a block's slot, or write a statement such \
                       as x = 5, print x or if x > 3.";
const SET_WHAT: &str = "A block can set a variable (x = …), a field of a struct variable (p.x = …) or an item of a \
                        collection variable (v[i] = …), not this.";
const CHANGE_WHAT: &str = "A 'change' block changes a variable: write x += …, x++ or x--.";
const A_SORT: &str = "Write a sort as std::ranges::sort(v) or std::sort(v.begin(), v.end()), with std::greater{} for \
                      largest first.";
const NEEDS_NAME: &str = "A name is needed after the type, as in int total = 5.";
const PRINT_WHAT: &str = "Write what to print after <<, as in std::cout << \"Hi\" << name.";

#[inline(never)]
fn is_op(token: Option<&Token>, op: &str) -> bool {
    matches!(token, Some(Token::Op(text)) if text == op)
}

#[inline(never)]
fn is_kw(token: Option<&Token>, kw: &str) -> bool {
    matches!(token, Some(Token::Kw(text)) if text == kw)
}

#[inline(never)]
fn is_text(token: Option<&Token>, word: &str) -> bool {
    matches!(token, Some(Token::Text(text)) if text == word)
}

/// The text of a `text` token.
#[inline(never)]
fn text_of(token: Option<&Token>) -> Option<&str> {
    match token {
        Some(Token::Text(text)) => Some(text),
        _ => None,
    }
}

/// How tightly a binary operator binds, as the slot parser has it.
fn binds(op: BinaryOp) -> u8 {
    match op {
        BinaryOp::Or => 1,
        BinaryOp::And => 2,
        BinaryOp::BitOr => 3,
        BinaryOp::BitXor => 4,
        BinaryOp::BitAnd => 5,
        BinaryOp::Eq | BinaryOp::Ne => 6,
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => 7,
        BinaryOp::Shl | BinaryOp::Shr => 8,
        BinaryOp::Add | BinaryOp::Sub => 9,
        BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => 10,
    }
}

/// Whether a parsed part, which follows an operator binding with `level`,
/// is one operand of it as C++ reads the whole: not an operator that binds
/// as loosely or looser, unless it is in brackets.
fn binds_tighter(tree: &Syntax<'_>, level: u8) -> bool {
    match &tree.kind {
        SyntaxKind::Binary { op, lhs, .. } => binds(*op) > level || lhs.start > tree.start,
        SyntaxKind::Conditional { cond, .. } => cond.start > tree.start,
        _ => true,
    }
}

impl<'t> Line<'t> {
    #[inline(never)]
    fn at(&self, index: usize) -> Option<&'t Token> {
        self.tokens.get(index)
    }

    #[inline(never)]
    fn problem(&self, start: usize, end: usize, message: &str) -> SlotProblem {
        SlotProblem {
            code: codes::SLOT_SYNTAX,
            start,
            end: end.min(self.tokens.len()),
            message: String::from(message),
        }
    }

    fn quoted_name(&self, sym: &SymbolId) -> String {
        (self.name_of)(sym).map_or_else(|| String::from("an unknown name"), |name| quoted(&name))
    }

    /// The slot parser's problem of kind `kind` at `start..end` of the part
    /// `from..to` of the line, in its words.
    fn expr_error(
        &self,
        kind: ParseErrorKind,
        start: usize,
        end: usize,
        from: usize,
        to: usize,
    ) -> SlotProblem {
        let part = self.tokens.get(from..to).unwrap_or_default();
        let error = ParseError {
            kind,
            start: start - from,
            end: end - from,
        };
        let (code, message) = parse_error_message(&error, part, &|sym| self.quoted_name(sym));
        SlotProblem {
            code,
            start,
            end,
            message,
        }
    }

    /// Parses the part `start..end` as an expression slot. An empty part
    /// is the slot parser's *A value is missing before …* at the token
    /// after it, or *incomplete after …* at the one before it.
    #[inline(never)]
    fn expr(&self, start: usize, end: usize) -> Result<Syntax<'t>, SlotProblem> {
        if start >= end {
            return Err(if start < self.tokens.len() {
                self.expr_error(ParseErrorKind::ExpectedValue, start, start + 1, start, start + 1)
            } else {
                let before = start.saturating_sub(1);
                self.expr_error(ParseErrorKind::Incomplete, before, before + 1, before, before + 1)
            });
        }
        let part = self.tokens.get(start..end).unwrap_or_default();
        parser::parse(part, false).map_err(|error| {
            let (code, message) = parse_error_message(&error, part, &|sym| self.quoted_name(sym));
            SlotProblem {
                code,
                start: start + error.start,
                end: start + error.end,
                message,
            }
        })
    }

    /// Checks the part `start..end` as a slot and gives its range.
    #[inline(never)]
    fn slot(&self, start: usize, end: usize) -> Result<(usize, usize), SlotProblem> {
        self.expr(start, end)?;
        Ok((start, end))
    }

    /// The index of the bracket closing the one at `open` (`(`, `[` or `{`),
    /// before `end`.
    #[inline(never)]
    fn closing(&self, open: usize, end: usize) -> Option<usize> {
        let mut depth = 0usize;
        for index in open..end {
            match self.at(index) {
                Some(Token::Op(op)) if op == "(" || op == "[" || op == "{" => depth += 1,
                Some(Token::Op(op)) if op == ")" || op == "]" || op == "}" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some(index);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// The indices in `start..end`, outside brackets, of the operator `op`.
    fn top_level(&self, start: usize, end: usize, op: &str) -> Vec<usize> {
        let mut found = Vec::new();
        let mut depth = 0usize;
        for index in start..end {
            match self.at(index) {
                Some(Token::Op(text)) if text == "(" || text == "[" || text == "{" => depth += 1,
                Some(Token::Op(text)) if text == ")" || text == "]" || text == "}" => {
                    depth = depth.saturating_sub(1);
                }
                Some(Token::Op(text)) if depth == 0 && text == op => found.push(index),
                _ => {}
            }
        }
        found
    }

    /// The part `start..end` without one pair of brackets around all of it.
    fn unwrapped(&self, start: usize, end: usize) -> (usize, usize) {
        if end > start && is_op(self.at(start), "(") && self.closing(start, end) == Some(end - 1) {
            (start + 1, end - 1)
        } else {
            (start, end)
        }
    }

    /// The part `start..end` split at the operator `op` outside brackets.
    #[inline(never)]
    fn parts(&self, start: usize, end: usize, op: &str) -> Vec<(usize, usize)> {
        let mut parts = Vec::new();
        let mut from = start;
        for at in self.top_level(start, end, op) {
            parts.push((from, at));
            from = at + 1;
        }
        parts.push((from, end));
        parts
    }

    // --- Statements ---------------------------------------------------------

    /// The statement of tokens `0..end`.
    fn statement(&self, end: usize) -> Answer {
        let first = self.at(0);
        match first {
            Some(Token::Kw(kw)) => match kw.as_str() {
                "break" | "continue" => {
                    if end > 1 {
                        return Err(self.problem(1, end, &format!("`{kw}` stands alone on its line.")));
                    }
                    let block = if kw == "break" {
                        "control.break"
                    } else {
                        "control.continue"
                    };
                    return Ok(Built::new(block).done());
                }
                "return" => {
                    let built = Built::new("func.return");
                    return Ok(if end == 1 {
                        built.done()
                    } else {
                        built.slot("VALUE", self.slot(1, end)?).done()
                    });
                }
                "if" | "while" => return self.condition(kw == "if", end),
                "for" => return self.for_loop(end),
                _ if self.starts_type(0) => return self.declaration(end),
                _ => {}
            },
            Some(Token::Text(word)) => match word.as_str() {
                "repeat" => return self.repeat(end),
                "print" => return self.print(end),
                _ if STREAMS.iter().any(|(name, _)| name == word) && end > 1 => {
                    return self.cout(end);
                }
                _ if STREAMS.iter().any(|(name, _)| name == word) => {
                    return Err(self.problem(0, 1, PRINT_WHAT));
                }
                _ if self.starts_type(0) => return self.declaration(end),
                _ => {}
            },
            Some(Token::Ref(_)) if self.starts_type(0) => return self.declaration(end),
            _ => {}
        }
        if let Some(stmt) = self.assignment(end)? {
            return Ok(stmt);
        }
        if let Some(stmt) = self.step(end)? {
            return Ok(stmt);
        }
        if let Some(stmt) = self.call(end)? {
            return Ok(stmt);
        }
        // Anything else: a value, or the slot parser's problem.
        self.expr(0, end)?;
        Err(self.problem(0, end, A_VALUE))
    }

    /// Whether a declaration's type starts at `at`: a type keyword, a
    /// library type's name, or a `ref` (a struct or enum) followed by the
    /// new name.
    fn starts_type(&self, at: usize) -> bool {
        match self.at(at) {
            Some(Token::Kw(kw)) => matches!(
                kw.as_str(),
                "const"
                    | "int"
                    | "double"
                    | "bool"
                    | "char"
                    | "auto"
                    | "std::string"
                    | "void"
                    | "long"
                    | "short"
                    | "float"
                    | "unsigned"
                    | "signed"
            ),
            Some(Token::Text(word)) => {
                let plain = word.strip_prefix("std::").unwrap_or(word);
                let template = TEMPLATES.contains(&plain) && is_op(self.at(at + 1), "<");
                let library = word.starts_with("std::") && LibType::from_cpp_name(word).is_some();
                let named = matches!(self.at(at + 1), Some(Token::Text(_) | Token::Ref(_)));
                template || library || (plain == "string" && named)
            }
            Some(Token::Ref(_)) => matches!(self.at(at + 1), Some(Token::Text(_) | Token::Ref(_))),
            _ => false,
        }
    }

    /// `[const] type name [= value]`: *create*.
    fn declaration(&self, end: usize) -> Answer {
        let constant = is_kw(self.at(0), "const");
        let from = usize::from(constant);
        let (term, after, half) = self.type_at(from, end, 0)?;
        if half {
            return Err(self.problem(after, after + 1, "This `>` has no matching `<`."));
        }
        let key = match &term {
            TypeTerm::Name(name) if &**name == "auto" => String::from("auto"),
            term => {
                let ty = Type::from_term(term).map_err(|error| {
                    self.problem(from, after, &format!("This type can't be used: {error}."))
                })?;
                if let Type::Lib(app) = &ty
                    && !app.ty().is_value()
                {
                    return Err(self.problem(
                        from,
                        after,
                        &format!(
                            "A variable can't hold a {}: it isn't a value. Use the blocks of its category.",
                            app.ty().cpp_name()
                        ),
                    ));
                }
                term.key()
            }
        };
        if after >= end {
            return Err(self.problem(from, after, NEEDS_NAME));
        }
        let name = self.new_name(after, NEEDS_NAME)?;
        let mut built = Built::new("var.declare")
            .field("TYPE", LineValue::Type(key.clone()))
            .field("CONST", LineValue::Flag(constant))
            .field("NAME", LineValue::Decl(name));
        let rest = after + 1;
        if rest == end {
            if key == "auto" {
                return Err(self.problem(
                    from,
                    rest,
                    "`auto` takes its type from the value: give one, as in auto total = 5.",
                ));
            }
            return Ok(built.done());
        }
        if !is_op(self.at(rest), "=") {
            return Err(self.problem(
                rest,
                rest + 1,
                "Give a variable its value with =, as in int total = 5.",
            ));
        }
        built = built.slot("VALUE", self.slot(rest + 1, end)?);
        Ok(built.done())
    }

    /// The new name at `at`: a `text` token, or a `ref` (a name in scope
    /// declared again) by its name, checked as the analysis checks it.
    #[inline(never)]
    fn new_name(&self, at: usize, missing: &str) -> Result<String, SlotProblem> {
        let name = match self.at(at) {
            Some(Token::Text(text) | Token::Kw(text) | Token::Num(text)) => text.clone(),
            Some(Token::Ref(sym)) => (self.name_of)(sym).unwrap_or_default(),
            _ => return Err(self.problem(at, at + 1, missing)),
        };
        checked_name(&name, false)
            .map(|_| name)
            .map_err(|message| SlotProblem {
                code: codes::INVALID_NAME,
                start: at,
                end: at + 1,
                message,
            })
    }

    /// A type at `at`: its term, the index after it, and whether that is a
    /// `>>` whose first `>` closed the type (`vector<vector<int>>`). `depth`
    /// counts the templates around it, up to [`Type::MAX_DEPTH`], so the
    /// recursion is bounded.
    fn type_at(&self, at: usize, end: usize, depth: usize) -> Result<(TypeTerm, usize, bool), SlotProblem> {
        let token = self.at(at).filter(|_| at < end);
        let simple = |name: &str| {
            TypeTerm::name(name)
                .map(|term| (term, at + 1, false))
                .map_err(|_| self.problem(at, at + 1, NEEDS_NAME))
        };
        match token {
            Some(Token::Kw(kw)) => match kw.as_str() {
                "void" if depth == 0 => Err(self.problem(at, at + 1, "A variable can't be `void`: it must hold a value.")),
                "int" | "double" | "bool" | "char" | "auto" | "std::string" | "void" => simple(kw),
                "long" | "short" | "float" | "unsigned" | "signed" => Err(self.problem(
                    at,
                    at + 1,
                    &format!("`{kw}` isn't a type Blocks2Cpp has yet. Use int for whole numbers or double for decimals."),
                )),
                _ => Err(self.problem(at, at + 1, NEEDS_NAME)),
            },
            Some(Token::Ref(sym)) => Ok((TypeTerm::Ref(sym.clone()), at + 1, false)),
            Some(Token::Text(word)) => {
                let qualified = if word.starts_with("std::") {
                    word.clone()
                } else if self.std_visible {
                    format!("std::{word}")
                } else {
                    let known = word == "string" || TEMPLATES.contains(&word.as_str());
                    let message = if known {
                        format!(
                            "`{}` is a name of the standard library: write std::{}, or use the namespace std first.",
                            shown(word),
                            shown(word)
                        )
                    } else {
                        String::from(NEEDS_NAME)
                    };
                    return Err(self.problem(at, at + 1, &message));
                };
                if qualified == "std::string" {
                    return simple("std::string");
                }
                let Some(lib) = LibType::from_cpp_name(&qualified) else {
                    return Err(self.problem(at, at + 1, NEEDS_NAME));
                };
                if lib.arity() == 0 {
                    return simple(lib.cpp_name());
                }
                if !is_op(self.at(at + 1), "<") {
                    let name = lib.cpp_name();
                    return Err(self.problem(
                        at,
                        at + 1,
                        &format!("`{name}` needs the type of its items in < >, as in {name}<int>."),
                    ));
                }
                if depth >= Type::MAX_DEPTH {
                    return Err(self.problem(
                        at,
                        at + 1,
                        "This type can't be used: the type has more than 8 levels of templates.",
                    ));
                }
                self.template_args(lib, at + 1, end, depth)
            }
            _ => Err(self.problem(at, at + 1, NEEDS_NAME)),
        }
    }

    /// The arguments of a template from its `<` at `open` to its `>` (or
    /// the first or second half of a `>>`), as [`Line::type_at`] answers.
    fn template_args(
        &self,
        lib: LibType,
        open: usize,
        end: usize,
        depth: usize,
    ) -> Result<(TypeTerm, usize, bool), SlotProblem> {
        let mut args = Vec::new();
        let mut at = open + 1;
        let (close, half) = loop {
            let (arg, after, half) = self.type_at(at, end, depth + 1)?;
            args.push(arg);
            if half {
                // The argument's `>>` closes this template too.
                break (after + 1, false);
            }
            match self.at(after).filter(|_| after < end) {
                Some(Token::Op(op)) if op == "," => at = after + 1,
                Some(Token::Op(op)) if op == ">" => break (after + 1, false),
                Some(Token::Op(op)) if op == ">>" => break (after, true),
                _ => {
                    return Err(self.problem(
                        open,
                        open + 1,
                        "This `<` is never closed. Add a matching `>` after the type.",
                    ));
                }
            }
        };
        let term = TypeTerm::app(lib.cpp_name(), args)
            .map_err(|error| self.problem(open - 1, close, &format!("This type can't be used: {error}.")))?;
        Ok((term, close, half))
    }

    // --- Assignments ----------------------------------------------------------

    /// `x = …`, `p.f = …`, `v[i] = …`, `v.at(i) = …` and `x op= …`; `None`
    /// for a line without an assignment outside brackets.
    fn assignment(&self, end: usize) -> Result<Option<LineStmt>, SlotProblem> {
        let mut at = None;
        let mut depth = 0usize;
        for index in 0..end {
            match self.at(index) {
                Some(Token::Op(op)) if op == "(" || op == "[" || op == "{" => depth += 1,
                Some(Token::Op(op)) if op == ")" || op == "]" || op == "}" => depth = depth.saturating_sub(1),
                Some(Token::Op(op))
                    if depth == 0 && (op == "=" || COMPOUND.iter().any(|(compound, _)| compound == op)) =>
                {
                    at = Some((index, op.as_str()));
                    break;
                }
                _ => {}
            }
        }
        let Some((at, op)) = at else {
            return Ok(None);
        };
        if op == "=" {
            let value = self.slot(at + 1, end);
            return self.set(at, value).map(Some);
        }
        let option = COMPOUND
            .iter()
            .find(|(compound, _)| *compound == op)
            .map_or("add", |(_, option)| option);
        let var = self.variable(0, at, CHANGE_WHAT)?;
        let by = self.slot(at + 1, end)?;
        Ok(Some(
            Built::new("var.change")
                .field("VAR", LineValue::Ref(var))
                .field("OP", LineValue::Option(option))
                .slot("BY", by)
                .done(),
        ))
    }

    /// The `ref` token that is all of `start..end`, a variable to set or
    /// change; an unknown name, or `message` for anything else.
    #[inline(never)]
    fn variable(&self, start: usize, end: usize, message: &str) -> Result<usize, SlotProblem> {
        match self.at(start) {
            Some(Token::Ref(_)) if end == start + 1 => Ok(start),
            Some(Token::Text(text)) if end == start + 1 => Err(SlotProblem {
                code: codes::SLOT_DRAFT,
                start,
                end,
                message: format!(
                    "{} isn't a variable here. To create one, give it a type, as in int {} = ….",
                    quoted(text),
                    shown(text)
                ),
            }),
            _ => Err(self.problem(start, end, message)),
        }
    }

    /// What `lhs = value` sets, the left side being `0..at`.
    fn set(&self, at: usize, value: Result<(usize, usize), SlotProblem>) -> Answer {
        let lhs_is = |index: usize, op: &str| is_op(self.at(index), op);
        // `p.f = …`.
        if at == 3
            && matches!(self.at(0), Some(Token::Ref(_)))
            && lhs_is(1, ".")
            && matches!(self.at(2), Some(Token::Ref(_)))
        {
            return Ok(Built::new("type.set_field")
                .field("VAR", LineValue::Ref(0))
                .field("MEMBER", LineValue::Ref(2))
                .slot("VALUE", value?)
                .done());
        }
        // `v[i] = …`.
        if at > 3
            && matches!(self.at(0), Some(Token::Ref(_)))
            && lhs_is(1, "[")
            && self.closing(1, at) == Some(at - 1)
        {
            let index = self.slot(2, at - 1)?;
            return Ok(Built::new("coll.set_item")
                .field("LIST", LineValue::Ref(0))
                .field("CHECKED", LineValue::Flag(false))
                .slot("INDEX", index)
                .slot("VALUE", value?)
                .done());
        }
        // `v.at(i) = …`.
        if at > 5
            && matches!(self.at(0), Some(Token::Ref(_)))
            && lhs_is(1, ".")
            && is_kw(self.at(2), "at")
            && lhs_is(3, "(")
            && self.closing(3, at) == Some(at - 1)
        {
            let index = self.slot(4, at - 1)?;
            return Ok(Built::new("coll.set_item")
                .field("LIST", LineValue::Ref(0))
                .field("CHECKED", LineValue::Flag(true))
                .slot("INDEX", index)
                .slot("VALUE", value?)
                .done());
        }
        let var = self.variable(0, at, SET_WHAT)?;
        Ok(Built::new("var.set")
            .field("VAR", LineValue::Ref(var))
            .slot("VALUE", value?)
            .done())
    }

    /// `x++`, `++x`, `x--`, `--x`: *change* by 1 (the input's default).
    fn step(&self, end: usize) -> Result<Option<LineStmt>, SlotProblem> {
        let (op, start, stop) = match (self.at(0), self.at(end - 1)) {
            (Some(Token::Op(op)), _) if op == "++" || op == "--" => (op, 1, end),
            (_, Some(Token::Op(op))) if end > 1 && (op == "++" || op == "--") => (op, 0, end - 1),
            _ => return Ok(None),
        };
        let var = self.variable(start, stop, CHANGE_WHAT)?;
        let option = if op == "++" { "add" } else { "sub" };
        Ok(Some(
            Built::new("var.change")
                .field("VAR", LineValue::Ref(var))
                .field("OP", LineValue::Option(option))
                .done(),
        ))
    }

    // --- Printing ---------------------------------------------------------------

    /// `print a, b`: *print* with a new line.
    fn print(&self, end: usize) -> Answer {
        if end == 1 {
            return Err(self.problem(0, 1, "Write what to print after print, as in print \"Hi\", name."));
        }
        let mut items = Vec::new();
        for (start, stop) in self.parts(1, end, ",") {
            items.push(self.slot(start, stop)?);
        }
        Ok(print_block(true, "out", &items))
    }

    /// `std::cout << a << b [<< std::endl]`.
    fn cout(&self, end: usize) -> Answer {
        let stream = text_of(self.at(0))
            .and_then(|word| STREAMS.iter().find(|(name, _)| *name == word))
            .map_or("out", |(_, stream)| stream);
        if !is_op(self.at(1), "<<") {
            return Err(self.problem(1, 2, PRINT_WHAT));
        }
        let parts = self.parts(2, end, "<<");
        let mut items = Vec::new();
        let mut newline = false;
        let count = parts.len();
        for (index, (start, stop)) in parts.into_iter().enumerate() {
            let last = index + 1 == count;
            let token = self.at(start).filter(|_| stop == start + 1);
            if is_text(token, "endl") || is_text(token, "std::endl") {
                if !last {
                    return Err(self.problem(
                        start,
                        stop,
                        "`endl` can only end a print line. Use one print block for each line.",
                    ));
                }
                newline = true;
                continue;
            }
            if last && matches!(token, Some(Token::Str(text) | Token::Chr(text)) if text == "\n") {
                newline = true;
                continue;
            }
            if start == stop && last && count == 1 {
                return Err(self.problem(0, end, PRINT_WHAT));
            }
            let tree = self.expr(start, stop)?;
            if !binds_tighter(&tree, binds(BinaryOp::Shl)) {
                return Err(self.problem(
                    start,
                    stop,
                    "C++ reads this as (std::cout << …) < …: put brackets around the value to print, as in \
                     std::cout << (a < b).",
                ));
            }
            items.push((start, stop));
        }
        if items.is_empty() {
            return Err(self.problem(0, end, PRINT_WHAT));
        }
        Ok(print_block(newline, stream, &items))
    }

    // --- Control ------------------------------------------------------------------

    /// The part `start..end` without a final `{`.
    fn before_brace(&self, start: usize, end: usize) -> usize {
        if end > start && is_op(self.at(end - 1), "{") {
            end - 1
        } else {
            end
        }
    }

    /// `if c` and `while c`, with brackets around the condition and a final
    /// `{` accepted.
    fn condition(&self, is_if: bool, end: usize) -> Answer {
        let end = self.before_brace(1, end);
        let (start, stop) = self.unwrapped(1, end);
        if start >= stop {
            let word = if is_if { "if" } else { "while" };
            return Err(self.problem(
                0,
                end,
                &format!("Write the condition after {word}, as in {word} x > 3."),
            ));
        }
        let cond = self.slot(start, stop)?;
        Ok(if is_if {
            LineStmt {
                block: "control.if",
                fields: Vec::new(),
                slots: vec![LineSlot {
                    input: "COND",
                    index: Some(0),
                    start: cond.0,
                    end: cond.1,
                }],
                count: None,
            }
        } else {
            Built::new("control.while")
                .field("MODE", LineValue::Option("while"))
                .slot("COND", cond)
                .done()
        })
    }

    /// `repeat n [times]`.
    fn repeat(&self, end: usize) -> Answer {
        let mut end = self.before_brace(1, end);
        if end > 2 && is_text(self.at(end - 1), "times") {
            end -= 1;
        }
        if end <= 1 {
            return Err(self.problem(
                0,
                end.max(1),
                "Write how many times after repeat, as in repeat 10.",
            ));
        }
        Ok(Built::new("control.repeat")
            .slot("TIMES", self.slot(1, end)?)
            .done())
    }

    /// `for (…)`, `for i = a to b`, `for x in list`.
    fn for_loop(&self, end: usize) -> Answer {
        let end = self.before_brace(1, end);
        if is_op(self.at(1), "(") {
            let close = self.closing(1, end);
            if close != Some(end - 1) {
                return Err(self.problem(0, end, A_LOOP));
            }
            let inner = (2, end - 1);
            if !self.top_level(inner.0, inner.1, ";").is_empty() {
                return self
                    .counting(inner)
                    .ok_or_else(|| self.problem(0, end, COUNTING_LOOP))?;
            }
            if !self.top_level(inner.0, inner.1, ":").is_empty() {
                return self.range_for(inner, end);
            }
            return Err(self.problem(0, end, A_LOOP));
        }
        // `for each x in list`, `for x in list`, `for i = a to b`.
        let name = if is_text(self.at(1), "each") { 2 } else { 1 };
        if is_text(self.at(name + 1), "in") {
            let item = self.new_name(name, A_LOOP)?;
            if name + 2 >= end {
                return Err(self.problem(0, end, "Write what to go through after in, as in for x in list."));
            }
            let list = self.slot(name + 2, end)?;
            return Ok(Built::new("coll.for_each")
                .field("ITEM", LineValue::Decl(item))
                .field("MODE", LineValue::Option("read_only"))
                .slot("LIST", list)
                .done());
        }
        if is_op(self.at(2), "=") || is_text(self.at(2), "from") {
            return self.friendly_range(end);
        }
        Err(self.problem(0, end, A_LOOP))
    }

    /// `for i = a to b [step k]` (also `from`, `through`, `down to`).
    fn friendly_range(&self, end: usize) -> Answer {
        let counter = self.new_name(1, A_LOOP)?;
        let mut depth = 0usize;
        let mut limit = None;
        let mut step = None;
        for index in 3..end {
            match self.at(index) {
                Some(Token::Op(op)) if op == "(" || op == "[" || op == "{" => depth += 1,
                Some(Token::Op(op)) if op == ")" || op == "]" || op == "}" => depth = depth.saturating_sub(1),
                Some(Token::Text(word)) if depth == 0 && limit.is_none() => {
                    limit = match word.as_str() {
                        "to" => Some(("to", index, index + 1)),
                        "through" => Some(("through", index, index + 1)),
                        "down" if is_text(self.at(index + 1), "to") => Some(("down_to", index, index + 2)),
                        _ => None,
                    };
                }
                Some(Token::Text(word)) if depth == 0 && word == "step" && step.is_none() => {
                    step = Some(index);
                }
                _ => {}
            }
        }
        let Some((direction, word, after)) = limit else {
            return Err(self.problem(
                0,
                end,
                "Write a counting loop as for i = 0 to 10, with to, through or down to.",
            ));
        };
        let from = self.slot(3, word)?;
        let to = self.slot(after, step.unwrap_or(end))?;
        let mut built = Built::new("control.for_range")
            .field("VAR", LineValue::Decl(counter))
            .field("DIRECTION", LineValue::Option(direction))
            .slot("FROM", from)
            .slot("TO", to);
        if let Some(step) = step {
            built = built.slot("STEP", self.slot(step + 1, end)?);
        }
        Ok(built.done())
    }

    /// `for (int i = a; i < b; ++i)` inside the brackets `start..end`;
    /// `None` for a header of another shape.
    fn counting(&self, (start, end): (usize, usize)) -> Option<Answer> {
        let parts = self.parts(start, end, ";");
        let [init, cond, update] = parts.as_slice() else {
            return None;
        };
        // `int i = a`.
        if init.1 < init.0 + 4 || !is_kw(self.at(init.0), "int") || !is_op(self.at(init.0 + 2), "=") {
            return None;
        }
        let counter = self.at(init.0 + 1)?;
        if !matches!(counter, Token::Text(_) | Token::Ref(_)) {
            return None;
        }
        let same = |index: usize| self.at(index) == Some(counter);
        // `i < b`, `i <= b`, `i >= b`.
        if cond.1 < cond.0 + 3 || !same(cond.0) {
            return None;
        }
        let relation = match self.at(cond.0 + 1) {
            Some(Token::Op(op)) => op.as_str(),
            _ => return None,
        };
        // `++i`, `i++`, `--i`, `i--`, `i += k`, `i -= k`.
        let (up, step) = match (self.at(update.0), self.at(update.0 + 1)) {
            (Some(Token::Op(op)), _)
                if update.1 == update.0 + 2 && same(update.0 + 1) && (op == "++" || op == "--") =>
            {
                (op == "++", None)
            }
            (_, Some(Token::Op(op)))
                if same(update.0) && update.1 == update.0 + 2 && (op == "++" || op == "--") =>
            {
                (op == "++", None)
            }
            (_, Some(Token::Op(op)))
                if same(update.0) && update.1 > update.0 + 2 && (op == "+=" || op == "-=") =>
            {
                (op == "+=", Some((update.0 + 2, update.1)))
            }
            _ => return None,
        };
        let direction = match (relation, up) {
            ("<", true) => "to",
            ("<=", true) => "through",
            (">=", false) => "down_to",
            _ => return None,
        };
        let name = match self.new_name(init.0 + 1, A_LOOP) {
            Ok(name) => name,
            Err(problem) => return Some(Err(problem)),
        };
        Some(self.counting_loop(name, direction, (init.0 + 3, init.1), *cond, step, (start, end)))
    }

    /// *for … from … to …* of a counting loop's parts: its counter `name`
    /// and `direction`, the start value `from`, the condition `cond` (the
    /// counter, the relation, then the limit), the step, and the inside of
    /// the brackets `inner`.
    fn counting_loop(
        &self,
        name: String,
        direction: &'static str,
        from: (usize, usize),
        cond: (usize, usize),
        step: Option<(usize, usize)>,
        inner: (usize, usize),
    ) -> Answer {
        let from = self.slot(from.0, from.1)?;
        let limit = self.expr(cond.0 + 2, cond.1)?;
        if !binds_tighter(&limit, binds(BinaryOp::Lt)) {
            return Err(self.problem(inner.0 - 2, inner.1 + 1, COUNTING_LOOP));
        }
        let mut built = Built::new("control.for_range")
            .field("VAR", LineValue::Decl(name))
            .field("DIRECTION", LineValue::Option(direction))
            .slot("FROM", from)
            .slot("TO", (cond.0 + 2, cond.1));
        if let Some((start, end)) = step {
            built = built.slot("STEP", self.slot(start, end)?);
        }
        Ok(built.done())
    }

    /// `for (auto& x : list)` and its kin inside the brackets `start..end`
    /// of the line `0..line_end`.
    fn range_for(&self, (start, end): (usize, usize), line_end: usize) -> Answer {
        let each = || self.problem(0, line_end, FOR_EACH);
        let constant = is_kw(self.at(start), "const");
        let auto = start + usize::from(constant);
        if !is_kw(self.at(auto), "auto") {
            return Err(each());
        }
        let reference = is_op(self.at(auto + 1), "&");
        let name = auto + 1 + usize::from(reference);
        // `auto& [k, v] : m`.
        if is_op(self.at(name), "[") {
            let pair = || self.problem(0, line_end, FOR_PAIR);
            if !reference
                || !is_op(self.at(name + 2), ",")
                || !is_op(self.at(name + 4), "]")
                || !is_op(self.at(name + 5), ":")
            {
                return Err(pair());
            }
            let map = name + 6;
            if end != map + 1 || !matches!(self.at(map), Some(Token::Ref(_))) {
                return Err(pair());
            }
            let key = self.new_name(name + 1, FOR_PAIR)?;
            let value = self.new_name(name + 3, FOR_PAIR)?;
            return Ok(Built::new("coll.for_each_pair")
                .field("MAP", LineValue::Ref(map))
                .field("KEY", LineValue::Decl(key))
                .field("VALUE", LineValue::Decl(value))
                .done());
        }
        let mode = match (constant, reference) {
            (false, true) => "editable",
            (true, true) => "read_only",
            (false, false) => "copy",
            (true, false) => return Err(each()),
        };
        if !is_op(self.at(name + 1), ":") || !matches!(self.at(name), Some(Token::Text(_) | Token::Ref(_))) {
            return Err(each());
        }
        let item = self.new_name(name, FOR_EACH)?;
        if name + 2 >= end {
            return Err(self.problem(
                0,
                line_end,
                "Write what to go through after the :, as in for (auto& x : list).",
            ));
        }
        let list = self.slot(name + 2, end)?;
        Ok(Built::new("coll.for_each")
            .field("ITEM", LineValue::Decl(item))
            .field("MODE", LineValue::Option(mode))
            .slot("LIST", list)
            .done())
    }

    // --- Calls --------------------------------------------------------------------

    /// The arguments of the call whose `(` is at `open` and `)` at `close`.
    fn arguments(&self, open: usize, close: usize) -> Result<Vec<(usize, usize)>, SlotProblem> {
        if close == open + 1 {
            return Ok(Vec::new());
        }
        let mut args = Vec::new();
        for (start, stop) in self.parts(open + 1, close, ",") {
            args.push(self.slot(start, stop)?);
        }
        Ok(args)
    }

    /// `f(a, b)`, `v.push_back(x)` and the other collection calls, and the
    /// sorts; `None` for a line that is no call of these shapes.
    fn call(&self, end: usize) -> Result<Option<LineStmt>, SlotProblem> {
        let close = end - 1;
        if !is_op(self.at(close), ")") {
            return Ok(None);
        }
        match (self.at(0), self.at(1)) {
            // `f(a, b)`.
            (Some(Token::Ref(_)), Some(Token::Op(op)))
                if op == "(" && self.closing(1, end) == Some(close) =>
            {
                let args = self.arguments(1, close)?;
                let mut built = Built::new("func.call_stmt").field("FUNC", LineValue::Ref(0));
                for (index, range) in args.iter().enumerate() {
                    built.slots.push(LineSlot {
                        input: "ARG",
                        index: Some(index),
                        start: range.0,
                        end: range.1,
                    });
                }
                built.count = Some(LineCount {
                    key: "argCount",
                    count: args.len(),
                });
                Ok(Some(built.done()))
            }
            // `v.name(…)`.
            (Some(Token::Ref(sym)), Some(Token::Op(op)))
                if op == "."
                    && matches!(self.at(2), Some(Token::Text(_)))
                    && is_op(self.at(3), "(")
                    && self.closing(3, end) == Some(close) =>
            {
                self.member_call(sym, close).map(Some)
            }
            // `std::ranges::sort(v)`, `std::sort(v.begin(), v.end())`.
            (Some(Token::Text(word)), Some(Token::Op(op)))
                if op == "("
                    && self.closing(1, end) == Some(close)
                    && (word == "std::ranges::sort"
                        || word == "std::sort"
                        || (self.std_visible && (word == "ranges::sort" || word == "sort"))) =>
            {
                self.sort(close).map(Some)
            }
            _ => Ok(None),
        }
    }

    /// `v.name(…)`, whose `)` is at `close`.
    fn member_call(&self, list: &SymbolId, close: usize) -> Answer {
        let name = text_of(self.at(2)).unwrap_or_default();
        let (block, takes): (&'static str, usize) = match name {
            "push_back" | "push" | "insert" => ("coll.add", 1),
            "clear" => ("coll.clear", 0),
            "pop" => ("coll.remove_next", 0),
            "erase" => ("coll.remove_value", 1),
            _ => {
                let owner = (self.name_of)(list).unwrap_or_default();
                return Err(SlotProblem {
                    code: codes::NOT_A_SLOT_MEMBER,
                    start: 2,
                    end: 3,
                    message: format!(
                        "No block calls `{}.{}`; the generic member block comes with library packs.",
                        shown(&owner),
                        shown(name)
                    ),
                });
            }
        };
        let parts = if close == 4 {
            0
        } else {
            self.parts(4, close, ",").len()
        };
        if parts != takes {
            let owner = (self.name_of)(list).unwrap_or_default();
            let message = match (takes, name) {
                (0, _) => format!("`{name}` takes no value: write {}.{name}().", shown(&owner)),
                (_, "erase") => format!("`{name}` takes one value, as in {}.erase(3).", shown(&owner)),
                _ => format!("`{name}` takes one value, as in {}.{name}(3).", shown(&owner)),
            };
            return Err(self.problem(2, close + 1, &message));
        }
        let built = Built::new(block).field("LIST", LineValue::Ref(0));
        if takes == 0 {
            return Ok(built.done());
        }
        // `v.erase(v.begin() + i)`: *remove item at*.
        if name == "erase"
            && self.member_of(4, "begin")
            && self.at(4) == self.at(0)
            && is_op(self.at(9), "+")
            && close > 10
        {
            return Ok(Built::new("coll.remove_at")
                .field("LIST", LineValue::Ref(0))
                .slot("INDEX", self.slot(10, close)?)
                .done());
        }
        Ok(built.slot("VALUE", self.slot(4, close)?).done())
    }

    /// A sort, whose `)` is at `close`: `(v)` or `(v.begin(), v.end())`,
    /// then an optional `std::greater{}`.
    fn sort(&self, close: usize) -> Answer {
        let parts = self.parts(2, close, ",");
        let wrong = || self.problem(0, close + 1, A_SORT);
        let list = match parts.first() {
            Some(&(start, stop)) if stop == start + 1 && matches!(self.at(start), Some(Token::Ref(_))) => {
                start
            }
            Some(&(start, stop)) if stop == start + 5 && matches!(self.at(start), Some(Token::Ref(_))) => {
                let second = parts.get(1).copied().ok_or_else(wrong)?;
                if !self.member_of(start, "begin")
                    || second.1 != second.0 + 5
                    || !self.member_of(second.0, "end")
                {
                    return Err(wrong());
                }
                if self.at(second.0) != self.at(start) {
                    return Err(wrong());
                }
                start
            }
            _ => return Err(wrong()),
        };
        let used = if parts.first().is_some_and(|(start, stop)| stop - start == 5) {
            2
        } else {
            1
        };
        let order = match parts.get(used..) {
            Some([]) => "ascending",
            Some([(start, stop)]) if self.is_greater(*start, *stop) => "descending",
            _ => return Err(wrong()),
        };
        Ok(Built::new("coll.sort")
            .field("LIST", LineValue::Ref(list))
            .field("ORDER", LineValue::Option(order))
            .done())
    }

    /// Whether `x.word()` is at `at`, `x` a `ref`.
    #[inline(never)]
    fn member_of(&self, at: usize, word: &str) -> bool {
        matches!(self.at(at), Some(Token::Ref(_)))
            && is_op(self.at(at + 1), ".")
            && is_text(self.at(at + 2), word)
            && is_op(self.at(at + 3), "(")
            && is_op(self.at(at + 4), ")")
    }

    /// Whether `start..end` is `std::greater{}`, `std::greater<>()`,
    /// `std::greater<int>()` or `std::ranges::greater()` (`greater` alone
    /// where `std` is visible).
    fn is_greater(&self, start: usize, end: usize) -> bool {
        let named = text_of(self.at(start)).is_some_and(|word| {
            word == "std::greater"
                || word == "std::ranges::greater"
                || (self.std_visible && (word == "greater" || word == "ranges::greater"))
        });
        if !named {
            return false;
        }
        let mut at = start + 1;
        if is_op(self.at(at), "<") {
            at += 1;
            if !is_op(self.at(at), ">") {
                at += 1;
            }
            if !is_op(self.at(at), ">") {
                return false;
            }
            at += 1;
        }
        end == at + 2
            && ((is_op(self.at(at), "{") && is_op(self.at(at + 1), "}"))
                || (is_op(self.at(at), "(") && is_op(self.at(at + 1), ")")))
    }
}

/// *print* of `items`.
fn print_block(newline: bool, stream: &'static str, items: &[(usize, usize)]) -> LineStmt {
    let mut built = Built::new("io.print")
        .field("NEWLINE", LineValue::Flag(newline))
        .field("STREAM", LineValue::Option(stream));
    for (index, (start, end)) in items.iter().enumerate() {
        built.slots.push(LineSlot {
            input: "ITEM",
            index: Some(index),
            start: *start,
            end: *end,
        });
    }
    built.count = Some(LineCount {
        key: "itemCount",
        count: items.len(),
    });
    built.done()
}
