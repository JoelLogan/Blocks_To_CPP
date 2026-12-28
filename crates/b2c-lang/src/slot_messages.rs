//! Parsing one expression slot on its own, for the editor, and the messages
//! of the slot parser (docs/plans/m3-contracts/expr-slots.md §2.2).
//!
//! The analysis reports a slot that does not parse with
//! [`parse_error_message`]; [`parse_slot`] parses a slot without a document
//! and answers with the same code, token range and words, or with the parsed
//! tree. The editor calls it on every keystroke (`slot_parse` of
//! `b2c-core-wasm`), so a syntax error is underlined before the analysis has
//! answered, and the slot, Problems and Quick Insert say the same thing.
//!
//! A draft (`"draft": true`) is parsed too (decision EXP-3): its first
//! problem is reported at its tokens with that problem's code, and a draft
//! that parses is `B2C-E0441` over the whole slot.

use b2c_ir::SymbolId;
use b2c_ir::sast::{BinaryOp, UnaryOp};
use b2c_model::Token;
use b2c_model::limits::{MAX_EXPR_DEPTH, MAX_EXPR_TOKENS};

use crate::codes;
use crate::messages::{quoted, shown};
use crate::parser::{self, ParseError, ParseErrorKind, Syntax, SyntaxKind};
use crate::typing::op_symbol;

/// A parsed slot: one node of its tree, with the token range it covers
/// (`start..end`, parentheses included).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotNode {
    /// What it is: `num`, `str`, `chr`, `bool`, `ref`, `call`, `unary`,
    /// `binary`, `cond`, `index` (`v[i]`), `member` (`p.x`, its field the
    /// node's last token), `method` (`v.size()`), `lib` (`std::sqrt(x)`),
    /// `cast` (`static_cast<int>(x)`) or `list` (`{1, 2}`).
    pub kind: &'static str,
    /// The operator of a `unary` or `binary` node, in its C++ spelling (`!`
    /// for `not`, `&&` for `and`, `||` for `or`), the member's name of a
    /// `method`, the qualified name of a `lib` function, and the type of a
    /// `cast` to `int`, `double`, `char` or `bool`; `None` for the others.
    pub op: Option<&'static str>,
    /// Index of its first token.
    pub start: usize,
    /// Index one past its last token.
    pub end: usize,
    /// Its operands: a call's arguments (its callee is the node's first
    /// token), the operand of a `unary`, the two of a `binary`, the
    /// condition and both values of a `cond`, the value and the position of
    /// an `index`, the value of a `member`, the value and the arguments of
    /// a `method`, the arguments of a `lib` call, the value of a `cast` and
    /// the items of a `list`. Empty for the others.
    pub kids: Vec<SlotNode>,
}

/// Why a slot does not parse, as the analysis reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotProblem {
    /// The diagnostic code: `B2C-E0440` (syntax), `B2C-E0441` (a draft or
    /// a word that is not understood), `B2C-E0442` (too long) or
    /// `B2C-E0443` (too deep).
    pub code: &'static str,
    /// Index of the first token of the problem.
    pub start: usize,
    /// Index one past its last token.
    pub end: usize,
    /// The message, the same words as the analysis's.
    pub message: String,
}

/// Parses an expression slot's tokens with the analysis's parser.
///
/// `name_of` gives the name of a `ref` token's symbol, as the user wrote it
/// (the editor passes each reference's display name), or `None` when there
/// is none; a message quotes it as the analysis quotes a symbol's name
/// (`` `score` ``, or "an unknown name"). The tree has at most
/// `MAX_EXPR_DEPTH` levels of operators and calls, so walking it recursively
/// is safe.
///
/// # Errors
/// The first problem, as the analysis reports it for the same tokens: an
/// empty slot, too many tokens, a `text` token, a syntax error, too deep
/// a nesting, or a draft that parses.
pub fn parse_slot(
    tokens: &[Token],
    draft: bool,
    name_of: &dyn Fn(&SymbolId) -> Option<String>,
) -> Result<SlotNode, SlotProblem> {
    match parser::parse(tokens, draft) {
        Ok(tree) => Ok(node(&tree)),
        Err(error) => {
            let quoted_name = |sym: &SymbolId| {
                name_of(sym).map_or_else(|| String::from("an unknown name"), |name| quoted(&name))
            };
            let (code, message) = parse_error_message(&error, tokens, &quoted_name);
            Err(SlotProblem {
                code,
                start: error.start,
                end: error.end,
                message,
            })
        }
    }
}

fn node(tree: &Syntax<'_>) -> SlotNode {
    let (kind, op, kids) = match &tree.kind {
        SyntaxKind::Number(_) => ("num", None, Vec::new()),
        SyntaxKind::Str(_) => ("str", None, Vec::new()),
        SyntaxKind::Char(_) => ("chr", None, Vec::new()),
        SyntaxKind::Bool(_) => ("bool", None, Vec::new()),
        SyntaxKind::Ref(_) => ("ref", None, Vec::new()),
        SyntaxKind::Call { args, .. } => {
            let mut kids = Vec::with_capacity(args.len());
            for arg in args {
                kids.push(node(arg));
            }
            ("call", None, kids)
        }
        SyntaxKind::Unary { op, operand } => ("unary", Some(unary_symbol(*op)), vec![node(operand)]),
        SyntaxKind::Binary { op, lhs, rhs } => {
            ("binary", Some(binary_symbol(*op)), vec![node(lhs), node(rhs)])
        }
        SyntaxKind::Conditional {
            cond,
            then_value,
            else_value,
        } => ("cond", None, vec![node(cond), node(then_value), node(else_value)]),
        SyntaxKind::Lib { name, args, .. } => {
            let mut kids = Vec::with_capacity(args.len());
            for arg in args {
                kids.push(node(arg));
            }
            ("lib", Some(*name), kids)
        }
        SyntaxKind::Cast { ty, value } => {
            let to = match ty {
                Token::Kw(kw) => ["int", "double", "char", "bool"]
                    .into_iter()
                    .find(|basic| basic == kw),
                _ => None,
            };
            ("cast", to, vec![node(value)])
        }
        SyntaxKind::List { items } => {
            let mut kids = Vec::with_capacity(items.len());
            for item in items {
                kids.push(node(item));
            }
            ("list", None, kids)
        }
        SyntaxKind::Index { object, index } => ("index", None, vec![node(object), node(index)]),
        SyntaxKind::Member { object, .. } => ("member", None, vec![node(object)]),
        SyntaxKind::Method { object, name, args } => {
            let mut kids = Vec::with_capacity(args.len() + 1);
            kids.push(node(object));
            for arg in args {
                kids.push(node(arg));
            }
            ("method", Some(*name), kids)
        }
    };
    SlotNode {
        kind,
        op,
        start: tree.start,
        end: tree.end,
        kids,
    }
}

fn unary_symbol(op: UnaryOp) -> &'static str {
    match op {
        UnaryOp::Neg => "-",
        UnaryOp::Plus => "+",
        UnaryOp::Not => "!",
        UnaryOp::BitNot => "~",
    }
}

fn binary_symbol(op: BinaryOp) -> &'static str {
    op_symbol(op)
}

/// A token's text as a message shows it, without backticks.
fn shown_token(tokens: &[Token], at: usize) -> String {
    match tokens.get(at) {
        Some(Token::Kw(text) | Token::Op(text) | Token::Num(text) | Token::Text(text)) => shown(text),
        _ => String::new(),
    }
}

/// Describes a token for a message: numbers, operators, keywords and text
/// in backticks, literals as written, references by `name_of`.
fn describe(token: Option<&Token>, name_of: &dyn Fn(&SymbolId) -> String) -> String {
    match token {
        Some(Token::Num(text) | Token::Op(text) | Token::Kw(text) | Token::Text(text)) => {
            format!("`{}`", shown(text))
        }
        Some(Token::Str(text)) => format!("the text \"{}\"", shown(text)),
        Some(Token::Chr(text)) => format!("the character '{}'", shown(text)),
        Some(Token::Ref(sym)) => name_of(sym),
        None => String::from("the end"),
    }
}

/// The message of `B2C-E0216` (06 §6.14.11): `name`, typed in a slot,
/// could mean each entity of `spellings`, written as the qualified name that
/// picks it (`::max`, `geo::max`, `std::max`), in that order. The editor's
/// lexer writes the same words (`packages/blockly-ext/src/slots/lex.ts`).
pub(crate) fn ambiguous_name_message(name: &str, spellings: &[String]) -> String {
    let quoted_all: Vec<String> = spellings.iter().map(|spelling| quoted(spelling)).collect();
    let (list, which) = match quoted_all.split_last() {
        Some((last, rest)) if rest.len() >= 2 => {
            (format!("{} or {last}", rest.join(", ")), "all of them are")
        }
        Some((last, rest)) => (format!("{} or {last}", rest.join(", ")), "both are"),
        None => (String::new(), "both are"),
    };
    format!(
        "{} could mean {list}: {which} visible here, so C++ can't tell which one you mean. Write the one you \
         mean.",
        quoted(name)
    )
}

/// The code and message of a slot that does not parse: the one place both
/// the analysis and [`parse_slot`] take them from.
#[allow(clippy::too_many_lines, reason = "one arm per kind of error")]
pub(crate) fn parse_error_message(
    error: &ParseError,
    tokens: &[Token],
    name_of: &dyn Fn(&SymbolId) -> String,
) -> (&'static str, String) {
    use ParseErrorKind as K;
    let token = describe(tokens.get(error.start), name_of);
    match error.kind {
        K::TooManyTokens => (
            codes::SLOT_TOO_LONG,
            format!(
                "This expression is too long ({} parts; the limit is {MAX_EXPR_TOKENS}). Split it up using \
                 variables.",
                tokens.len()
            ),
        ),
        K::TooDeep => (
            codes::SLOT_TOO_DEEP,
            format!(
                "This expression is too complex: it has more than {MAX_EXPR_DEPTH} levels of operators, \
                 brackets or calls inside each other (in a chain such as a + b + c, each operator counts as a \
                 level). Split it up using variables."
            ),
        ),
        K::Draft => (
            codes::SLOT_DRAFT,
            String::from("This expression isn't finished yet. Complete it, or remove it."),
        ),
        K::TextToken => (
            codes::SLOT_DRAFT,
            format!(
                "{token} isn't understood here. Use a variable or function that exists, put text in quotes, or \
                 finish typing the expression."
            ),
        ),
        K::Incomplete => (
            codes::SLOT_SYNTAX,
            format!("This expression is incomplete: something is missing after {token}."),
        ),
        K::ExpectedValue => (codes::SLOT_SYNTAX, format!("A value is missing before {token}.")),
        K::MissingOperator => (
            codes::SLOT_SYNTAX,
            format!("{token} can't follow the value before it. Is an operator such as + or == missing?"),
        ),
        K::UnclosedParen => (
            codes::SLOT_SYNTAX,
            String::from("This `(` is never closed. Add a matching `)`."),
        ),
        K::UnmatchedClose => (codes::SLOT_SYNTAX, String::from("This `)` has no matching `(`.")),
        K::MissingColon => (
            codes::SLOT_SYNTAX,
            String::from("This `?` needs a matching `:`, as in: condition ? value if true : value if false."),
        ),
        K::StrayColon => (codes::SLOT_SYNTAX, String::from("This `:` has no matching `?`.")),
        K::StrayComma => (
            codes::SLOT_SYNTAX,
            String::from("A `,` can only separate the values given to a function, as in f(a, b)."),
        ),
        K::NotCallable => (
            codes::SLOT_SYNTAX,
            String::from("Only functions can be called with ( ). Is an operator missing before this `(`?"),
        ),
        K::UnsupportedOp => (
            codes::SLOT_SYNTAX,
            unsupported_op_message(tokens.get(error.start)),
        ),
        K::UnclosedBracket => (
            codes::SLOT_SYNTAX,
            String::from("This `[` is never closed. Add a matching `]`."),
        ),
        K::UnmatchedBracket => (codes::SLOT_SYNTAX, String::from("This `]` has no matching `[`.")),
        K::NoMember => (
            codes::SLOT_SYNTAX,
            String::from(
                "A `.` must be followed by the name of a field or of a member function, as in p.x or \
                 v.size().",
            ),
        ),
        K::MissingCall => (
            codes::SLOT_SYNTAX,
            format!(
                "{token} is a function: call it with brackets, as in {}().",
                shown_token(tokens, error.start)
            ),
        ),
        K::UnknownMember => (
            codes::NOT_A_SLOT_MEMBER,
            format!(
                "{token} can't be used in a slot yet; the generic member block comes with library packs. A slot \
                 can call size, length, empty, at, front, top, contains and substr."
            ),
        ),
        K::UnclosedBrace => (
            codes::SLOT_SYNTAX,
            String::from("This `{` is never closed. Add a matching `}`, with a `,` between the items."),
        ),
        K::CastSyntax => (
            codes::SLOT_SYNTAX,
            String::from("Write a cast as static_cast<int>(value), with int, double, char or bool."),
        ),
        K::UnsupportedKeyword => (codes::SLOT_SYNTAX, keyword_message(tokens, error.start, &token)),
        K::Refused => (
            codes::SLOT_SYNTAX,
            match tokens.get(error.start) {
                Some(Token::Op(op)) if op == "[" => String::from(
                    "A lambda (`[](…) { … }`) can't be used in a slot: a slot is one value. Use a function block \
                     instead.",
                ),
                _ => format!(
                    "{token} as a prefix works on pointers (dereference, or address of), which come in a later \
                     version (M4). Use the variable itself."
                ),
            },
        ),
    }
}

/// The type names a slot may hold as keywords, which are no values.
const TYPES: [&str; 13] = [
    "int",
    "double",
    "char",
    "bool",
    "float",
    "long",
    "short",
    "unsigned",
    "signed",
    "void",
    "auto",
    "wchar_t",
    "std::string",
];

/// The message of a keyword where a value is expected (`token`, the one at
/// `at`): the forms whose meaning is M4's (expr-slots.md §2.5, decision
/// EXP-5), the ones no slot takes, a type name (a template's argument
/// after `name<`, M4's too), and any other keyword.
fn keyword_message(tokens: &[Token], at: usize, token: &str) -> String {
    let word = match tokens.get(at) {
        Some(Token::Kw(word)) => word.as_str(),
        _ => "",
    };
    let after_name = at >= 2
        && matches!(tokens.get(at - 1), Some(Token::Op(op)) if op == "<")
        && matches!(tokens.get(at - 2), Some(Token::Ref(_) | Token::Kw(_)));
    match word {
        _ if after_name && TYPES.contains(&word) => String::from(
            "Template arguments, as in f<int>(x), come with generic functions in a later version (M4).",
        ),
        "this" => String::from(
            "`this` is the object a member function runs on; classes with member functions come in a later \
             version (M4).",
        ),
        "nullptr" => String::from("`nullptr` is a pointer, and pointers come in a later version (M4)."),
        "const_cast" | "dynamic_cast" => format!(
            "{token} works on pointers and classes, which come in a later version (M4). To convert a number, \
             write static_cast<int>(value)."
        ),
        "reinterpret_cast" => String::from(
            "`reinterpret_cast` reads memory as another type, which a slot never does. To convert a number, \
             write static_cast<int>(value).",
        ),
        "new" | "delete" => format!("{token} manages memory by hand, which a slot can't do."),
        "sizeof" | "alignof" | "typeid" | "decltype" | "noexcept" => {
            format!("{token} can't be used in a slot.")
        }
        _ if TYPES.contains(&word) => format!(
            "{token} is a type, not a value. To convert a value, write static_cast<{}>(value).",
            shown(word)
        ),
        _ => format!(
            "{token} can't be used in an expression; the only keywords allowed are `true` and `false`."
        ),
    }
}

fn unsupported_op_message(token: Option<&Token>) -> String {
    let op = match token {
        Some(Token::Op(op)) => op.as_str(),
        _ => "",
    };
    let shown_op = format!("`{}`", shown(op));
    match op {
        "=" => String::from(
            "`=` changes a variable, which an expression can't do. Use a 'set' block to change a variable, or \
             `==` to compare.",
        ),
        "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>=" | "++" | "--" => format!(
            "{shown_op} changes a variable, which an expression can't do. Use a 'change' block instead."
        ),
        "{" => String::from(
            "A list in braces, such as {1, 2, 3}, can only be a whole value or an input of a function, not part \
             of a calculation.",
        ),
        ";" | "}" => {
            format!("{shown_op} can't be used in an expression: an expression is a single value.")
        }
        "->" => String::from(
            "`->` reads a member through a pointer, and pointers come in a later version (M4). Use `.` on a \
             struct value.",
        ),
        "::" => String::from(
            "`::` belongs inside a name: a slot holds `std::sqrt` or `Color::red` as one name, typed without \
             spaces.",
        ),
        "<=>" => String::from(
            "The three-way comparison `<=>` gives a std::strong_ordering, which no block can use yet (M4). \
             Compare with <, == or > instead.",
        ),
        _ => format!("{shown_op} isn't an operator that can be used here."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> SymbolId {
        SymbolId::new(name).expect("id")
    }

    /// Names every symbol by its ID; `sym_none` has no name.
    fn name(sym: &SymbolId) -> Option<String> {
        (sym.as_str() != "sym_none").then(|| sym.as_str().to_owned())
    }

    #[test]
    fn trees_have_kinds_operators_and_ranges() {
        let tokens = [
            Token::Op(String::from("not")),
            Token::Ref(id("sym_f")),
            Token::Op(String::from("(")),
            Token::Num(String::from("1")),
            Token::Op(String::from(",")),
            Token::Str(String::from("a")),
            Token::Op(String::from(")")),
            Token::Op(String::from("and")),
            Token::Kw(String::from("true")),
            Token::Op(String::from("?")),
            Token::Chr(String::from("x")),
            Token::Op(String::from(":")),
            Token::Ref(id("sym_c")),
        ];
        let tree = parse_slot(&tokens, false, &name).expect("parses");
        assert_eq!((tree.kind, tree.op, tree.start, tree.end), ("cond", None, 0, 13));
        let [cond, then, other] = tree.kids.as_slice() else {
            panic!("three kids")
        };
        assert_eq!((then.kind, then.start, then.end), ("chr", 10, 11));
        assert_eq!((other.kind, other.start, other.end), ("ref", 12, 13));
        assert_eq!((cond.kind, cond.op), ("binary", Some("&&")));
        let [not, yes] = cond.kids.as_slice() else {
            panic!("two kids")
        };
        assert_eq!((yes.kind, yes.start), ("bool", 8));
        assert_eq!((not.kind, not.op, not.start, not.end), ("unary", Some("!"), 0, 7));
        let call = &not.kids[0];
        assert_eq!((call.kind, call.start, call.end), ("call", 1, 7));
        let kinds: Vec<_> = call.kids.iter().map(|k| (k.kind, k.start, k.end)).collect();
        assert_eq!(kinds, [("num", 3, 4), ("str", 5, 6)]);
    }

    #[test]
    fn drafts_are_parsed() {
        let tokens = [Token::Ref(id("sym_a")), Token::Op(String::from("+"))];
        let problem = parse_slot(&tokens, true, &name).expect_err("incomplete");
        assert_eq!((problem.code, problem.start, problem.end), ("B2C-E0440", 1, 2));
        assert!(
            problem.message.contains("missing after `+`"),
            "{}",
            problem.message
        );
        let tokens = [Token::Ref(id("sym_a"))];
        let problem = parse_slot(&tokens, true, &name).expect_err("a draft");
        assert_eq!((problem.code, problem.start, problem.end), ("B2C-E0441", 0, 1));
        assert!(problem.message.contains("isn't finished"), "{}", problem.message);
    }

    #[test]
    fn references_are_named_by_the_caller() {
        let tokens = [Token::Ref(id("sym_a")), Token::Ref(id("sym_b"))];
        let problem = parse_slot(&tokens, false, &name).expect_err("missing operator");
        assert_eq!(
            problem.message,
            "`sym_b` can't follow the value before it. Is an operator such as + or == missing?"
        );
        let tokens = [Token::Ref(id("sym_a")), Token::Ref(id("sym_none"))];
        let problem = parse_slot(&tokens, false, &name).expect_err("missing operator");
        assert!(
            problem.message.starts_with("an unknown name can't follow"),
            "{}",
            problem.message
        );
    }

    #[test]
    fn unsupported_operators() {
        let msg = |op: &str| unsupported_op_message(Some(&Token::Op(op.to_owned())));
        assert!(msg("=").contains("'set' block"));
        assert!(msg("++").contains("'change' block"));
        assert!(msg(";").contains("single value"));
        assert!(msg("->").contains("M4"));
        assert!(msg("<=>").contains("M4"));
        assert!(msg("::").contains("one name"));
        assert!(msg("@").contains("isn't an operator"));
        assert!(unsupported_op_message(None).contains("isn't an operator"));
    }
}
