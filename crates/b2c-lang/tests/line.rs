//! Quick Insert's statements (expr-slots.md §2.4, package R13d): every row
//! of the table with the block, fields and slots it gives, each refusal and
//! its message, the type grammar and a new name's check, and a property that
//! no token list makes `parse_line` panic or answer a range outside the line.

// Test code: unwrap/expect/panic are fine here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fmt::Write as _;

use b2c_ir::SymbolId;
use b2c_lang::{LineStmt, LineValue, parse_line};
use b2c_model::Token;
use proptest::prelude::*;

// --- A small lexer, as the editor's lexes a line --------------------------------

/// The names in scope: `name → id`, with the kind's letter (`v` value, `f`
/// function, `t` type, `m` a field of every struct).
const SCOPE: &[(&str, &str)] = &[
    ("x", "sym_x"),
    ("y", "sym_y"),
    ("n", "sym_n"),
    ("i", "sym_i"),
    ("s", "sym_s"),
    ("v", "sym_v"),
    ("m", "sym_m"),
    ("p", "sym_p"),
    ("q", "sym_q"),
    ("running", "sym_running"),
    ("players", "sym_players"),
    ("greet", "sym_greet"),
    ("area", "sym_area"),
    ("Point", "sym_Point"),
    ("Student", "sym_Student"),
];

/// The fields a name after `.` finds.
const FIELDS: &[(&str, &str)] = &[("px", "sym_px"), ("score", "sym_score")];

/// The words the lexer makes keywords (a subset of C++'s).
const KEYWORDS: &[&str] = &[
    "int",
    "double",
    "bool",
    "char",
    "auto",
    "const",
    "true",
    "false",
    "if",
    "while",
    "for",
    "return",
    "break",
    "continue",
    "void",
    "long",
    "float",
    "static_cast",
    "this",
    "else",
    "unsigned",
];

const MEMBERS: &[&str] = &[
    "size", "length", "empty", "at", "front", "top", "contains", "substr",
];
const LIBRARY: &[&str] = &[
    "std::sqrt",
    "std::abs",
    "std::max",
    "std::to_string",
    "std::string",
];

const OPERATORS: &[&str] = &[
    "<<=", ">>=", "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "->", "::", "++", "--", "+=", "-=", "*=",
    "/=", "%=", "&=", "|=", "^=", "+", "-", "*", "/", "%", "<", ">", "!", "~", "&", "|", "^", "?", ":", "(",
    ")", "[", "]", "{", "}", ",", ".", "=", ";",
];

fn id(text: &str) -> SymbolId {
    SymbolId::new(text).expect("id")
}

/// Lexes `line` as the editor does in the `line` mode, `std` visible or not.
fn lex(line: &str, std: bool) -> Vec<Token> {
    let chars: Vec<char> = line.chars().collect();
    let mut out: Vec<Token> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '.') {
                i += 1;
            }
            out.push(Token::Num(chars[start..i].iter().collect()));
        } else if c == '"' || c == '\'' {
            let mut value = String::new();
            i += 1;
            while i < chars.len() && chars[i] != c {
                if chars[i] == '\\' && chars.get(i + 1) == Some(&'n') {
                    value.push('\n');
                    i += 2;
                } else {
                    value.push(chars[i]);
                    i += 1;
                }
            }
            i += 1;
            out.push(if c == '"' {
                Token::Str(value)
            } else {
                Token::Chr(value)
            });
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric()
                    || chars[i] == '_'
                    || (chars[i] == ':' && chars.get(i + 1) == Some(&':') && {
                        i += 1;
                        true
                    }))
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let after_dot = matches!(out.last(), Some(Token::Op(op)) if op == ".");
            out.push(name(&word, after_dot, std));
        } else {
            let rest: String = chars[i..].iter().collect();
            let op = OPERATORS
                .iter()
                .find(|op| rest.starts_with(**op))
                .unwrap_or_else(|| panic!("no operator at {rest}"));
            out.push(Token::Op((*op).to_owned()));
            i += op.chars().count();
        }
    }
    out
}

fn name(word: &str, after_dot: bool, std: bool) -> Token {
    if after_dot {
        if let Some((_, sym)) = FIELDS.iter().find(|(name, _)| *name == word) {
            return Token::Ref(id(sym));
        }
        if MEMBERS.contains(&word) {
            return Token::Kw(word.to_owned());
        }
        return Token::Text(word.to_owned());
    }
    if KEYWORDS.contains(&word) {
        return Token::Kw(word.to_owned());
    }
    if let Some((_, sym)) = SCOPE.iter().find(|(name, _)| *name == word) {
        return Token::Ref(id(sym));
    }
    if LIBRARY.contains(&word) {
        return Token::Kw(word.to_owned());
    }
    if std && LIBRARY.contains(&format!("std::{word}").as_str()) {
        return Token::Kw(format!("std::{word}"));
    }
    Token::Text(word.to_owned())
}

/// A symbol's name for the messages: its name in [`SCOPE`] or [`FIELDS`].
fn name_of(sym: &SymbolId) -> Option<String> {
    SCOPE
        .iter()
        .chain(FIELDS)
        .find(|(_, id)| *id == sym.as_str())
        .map(|(name, _)| (*name).to_owned())
}

/// A statement as one line: the block, then each field, slot and count.
fn show(stmt: &LineStmt, tokens: &[Token]) -> String {
    let mut out = String::from(stmt.block);
    for field in &stmt.fields {
        let value = match &field.value {
            LineValue::Option(option) => (*option).to_owned(),
            LineValue::Flag(flag) => flag.to_string(),
            LineValue::Decl(name) => format!("new {name}"),
            LineValue::Type(term) => term.clone(),
            LineValue::Ref(at) => match tokens.get(*at) {
                Some(Token::Ref(sym)) => format!("@{}", name_of(sym).unwrap_or_default()),
                other => panic!("a ref field at {at}: {other:?}"),
            },
        };
        let _ = write!(out, " {}={value}", field.name);
    }
    for slot in &stmt.slots {
        let name = match slot.index {
            Some(index) => format!("{}{index}", slot.input),
            None => slot.input.to_owned(),
        };
        let _ = write!(out, " {name}[{}..{}]", slot.start, slot.end);
    }
    if let Some(count) = &stmt.count {
        let _ = write!(out, " {}={}", count.key, count.count);
    }
    out
}

/// What `line` gives, `std` not visible.
fn read(line: &str) -> String {
    read_with(line, false)
}

fn read_with(line: &str, std: bool) -> String {
    let tokens = lex(line, std);
    match parse_line(&tokens, std, &name_of) {
        Ok(stmt) => show(&stmt, &tokens),
        Err(problem) => panic!("{line}: {problem:?}"),
    }
}

/// Why `line` gives no block: its code, token range and message.
fn refused(line: &str) -> (String, usize, usize, String) {
    refused_with(line, false)
}

fn refused_with(line: &str, std: bool) -> (String, usize, usize, String) {
    let tokens = lex(line, std);
    match parse_line(&tokens, std, &name_of) {
        Ok(stmt) => panic!("{line}: {}", show(&stmt, &tokens)),
        Err(problem) => (
            problem.code.to_owned(),
            problem.start,
            problem.end,
            problem.message,
        ),
    }
}

/// The message alone.
fn why(line: &str) -> String {
    refused(line).3
}

// --- Declarations and types -----------------------------------------------------

#[test]
fn declarations_create_a_variable() {
    assert_eq!(
        read("int total = 5"),
        "var.declare TYPE=int CONST=false NAME=new total VALUE[3..4]"
    );
    assert_eq!(
        read("int total = 5;"),
        "var.declare TYPE=int CONST=false NAME=new total VALUE[3..4]"
    );
    assert_eq!(read("double d"), "var.declare TYPE=double CONST=false NAME=new d");
    assert_eq!(
        read("const int max = 10"),
        "var.declare TYPE=int CONST=true NAME=new max VALUE[4..5]"
    );
    assert_eq!(
        read("auto z = y + 1"),
        "var.declare TYPE=auto CONST=false NAME=new z VALUE[3..6]"
    );
    assert_eq!(
        read("bool ok = true"),
        "var.declare TYPE=bool CONST=false NAME=new ok VALUE[3..4]"
    );
    assert_eq!(
        read("char c = 'a'"),
        "var.declare TYPE=char CONST=false NAME=new c VALUE[3..4]"
    );
    assert_eq!(
        read("std::string name;"),
        "var.declare TYPE=std::string CONST=false NAME=new name"
    );
    // `string` is the standard one only where `std` is visible.
    assert_eq!(
        read_with("string name = \"Ada\"", true),
        "var.declare TYPE=std::string CONST=false NAME=new name VALUE[3..4]"
    );
    // A name already in scope is declared again (an inner variable).
    assert_eq!(
        read("int x = 1"),
        "var.declare TYPE=int CONST=false NAME=new x VALUE[3..4]"
    );
    // A struct or enum by reference.
    assert_eq!(
        read("Point p2"),
        "var.declare TYPE={\"ref\":\"sym_Point\"} CONST=false NAME=new p2"
    );
    // A brace list is the slot as it is.
    assert_eq!(
        read("std::vector<int> v2 = {1, 2}"),
        "var.declare TYPE={\"std::vector\":\"int\"} CONST=false NAME=new v2 VALUE[6..11]"
    );
}

#[test]
fn types_are_the_terms_the_type_field_stores() {
    for (line, std, term) in [
        ("std::vector<int> a", false, "{\"std::vector\":\"int\"}"),
        ("vector<int> a", true, "{\"std::vector\":\"int\"}"),
        ("std::deque<double> a", false, "{\"std::deque\":\"double\"}"),
        ("std::set<char> a", false, "{\"std::set\":\"char\"}"),
        ("std::queue<int> a", false, "{\"std::queue\":\"int\"}"),
        ("std::stack<bool> a", false, "{\"std::stack\":\"bool\"}"),
        (
            "std::priority_queue<int> a",
            false,
            "{\"std::priority_queue\":\"int\"}",
        ),
        (
            "std::vector<std::string> a",
            false,
            "{\"std::vector\":\"std::string\"}",
        ),
        (
            "std::vector<Student> a",
            false,
            "{\"std::vector\":{\"ref\":\"sym_Student\"}}",
        ),
        (
            "std::map<std::string, int> a",
            false,
            "{\"std::map\":[\"std::string\",\"int\"]}",
        ),
        (
            "map<string, vector<Student>> a",
            true,
            "{\"std::map\":[\"std::string\",{\"std::vector\":{\"ref\":\"sym_Student\"}}]}",
        ),
        (
            "std::vector<std::vector<int>> a",
            false,
            "{\"std::vector\":{\"std::vector\":\"int\"}}",
        ),
    ] {
        assert_eq!(
            read_with(line, std),
            format!("var.declare TYPE={term} CONST=false NAME=new a"),
            "{line}"
        );
    }
}

#[test]
fn types_that_are_not_explain_themselves() {
    // Unqualified only where `std` is visible, as C++ looks the name up.
    let (code, start, end, message) = refused("vector<int> a");
    assert_eq!((code.as_str(), start, end), ("B2C-E0440", 0, 1));
    assert_eq!(
        message,
        "`vector` is a name of the standard library: write std::vector, or use the namespace std first."
    );
    assert!(
        why("string name").contains("write std::string"),
        "{}",
        why("string name")
    );
    assert_eq!(
        why("std::map<int> a"),
        "This type can't be used: `std::map` takes 2 type arguments, not 1."
    );
    assert_eq!(
        why("std::vector a"),
        "`std::vector` needs the type of its items in < >, as in std::vector<int>."
    );
    assert_eq!(
        why("std::vector<int a"),
        "This `<` is never closed. Add a matching `>` after the type."
    );
    assert_eq!(
        why("long big = 1"),
        "`long` isn't a type Blocks2Cpp has yet. Use int for whole numbers or double for decimals."
    );
    assert_eq!(
        why("void nothing"),
        "A variable can't be `void`: it must hold a value."
    );
    assert_eq!(
        why("std::vector<void> a"),
        "This type can't be used: this type cannot be a template argument."
    );
    let deep = "std::vector<".repeat(9) + "int" + &">".repeat(9) + " a";
    assert_eq!(
        why(&deep),
        "This type can't be used: the type has more than 8 levels of templates."
    );
}

#[test]
fn a_new_name_is_checked_as_the_analysis_checks_it() {
    let (code, start, end, message) = refused("int 9lives = 1");
    assert_eq!((code.as_str(), start, end), ("B2C-E0220", 1, 2));
    assert_eq!(
        message,
        "`9lives` can't be used as a name: a name must start with a letter (A–Z or a–z)."
    );
    assert_eq!(
        why("int if = 1"),
        "`if` can't be used as a name: `if` is a C++ keyword."
    );
    assert_eq!(
        why("int b2c_x = 1"),
        "`b2c_x` can't be used as a name: `b2c_x` is reserved by Blocks2Cpp."
    );
    assert_eq!(
        why("int a__b"),
        "`a__b` can't be used as a name: a name cannot contain two underscores in a row (C++ reserves those names)."
    );
    assert_eq!(
        why("int = 5"),
        "A name is needed after the type, as in int total = 5."
    );
    assert_eq!(
        why("int"),
        "A name is needed after the type, as in int total = 5."
    );
    assert_eq!(
        why("auto z"),
        "`auto` takes its type from the value: give one, as in auto total = 5."
    );
    assert_eq!(
        why("int a(5)"),
        "Give a variable its value with =, as in int total = 5."
    );
}

#[test]
fn a_declaration_s_value_has_the_slot_s_errors() {
    // The expression errors are the slot's, word for word, at the line's tokens.
    let (code, start, end, message) = refused("int t = 1 +");
    assert_eq!((code.as_str(), start, end), ("B2C-E0440", 4, 5));
    assert_eq!(
        message,
        "This expression is incomplete: something is missing after `+`."
    );
    let (code, start, end, message) = refused("int t = scroe * 2");
    assert_eq!((code.as_str(), start, end), ("B2C-E0441", 3, 4));
    assert!(message.starts_with("`scroe` isn't understood here."), "{message}");
    assert_eq!(
        refused("int t ="),
        (
            String::from("B2C-E0440"),
            2,
            3,
            String::from("This expression is incomplete: something is missing after `=`.")
        )
    );
}

// --- Setting and changing --------------------------------------------------------

#[test]
fn assignments_set_a_variable_a_field_or_an_item() {
    assert_eq!(read("x = y + 1"), "var.set VAR=@x VALUE[2..5]");
    assert_eq!(read("p.px = 3"), "type.set_field VAR=@p MEMBER=@px VALUE[4..5]");
    assert_eq!(
        read("v[i] = 3"),
        "coll.set_item LIST=@v CHECKED=false INDEX[2..3] VALUE[5..6]"
    );
    assert_eq!(
        read("v.at(i + 1) = 3;"),
        "coll.set_item LIST=@v CHECKED=true INDEX[4..7] VALUE[9..10]"
    );
    assert_eq!(
        read("m[\"Ada\"] = 3"),
        "coll.set_item LIST=@m CHECKED=false INDEX[2..3] VALUE[5..6]"
    );
}

#[test]
fn assignments_that_are_not_explain_themselves() {
    let (code, start, end, message) = refused("x = = 1");
    assert_eq!((code.as_str(), start, end), ("B2C-E0440", 2, 3));
    assert_eq!(
        message,
        "`=` changes a variable, which an expression can't do. Use a 'set' block to change a variable, or `==` to compare."
    );
    let (code, start, end, message) = refused("total = 5");
    assert_eq!((code.as_str(), start, end), ("B2C-E0441", 0, 1));
    assert_eq!(
        message,
        "`total` isn't a variable here. To create one, give it a type, as in int total = …."
    );
    assert_eq!(
        why("p.px.score = 1"),
        "A block can set a variable (x = …), a field of a struct variable (p.x = …) or an item of a collection variable (v[i] = …), not this."
    );
    assert_eq!(why("x + 1 = 2"), why("p.px.score = 1"));
    assert_eq!(
        why("x ="),
        "This expression is incomplete: something is missing after `=`."
    );
}

#[test]
fn compound_assignments_and_steps_change_a_variable() {
    for (op, option) in [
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
    ] {
        assert_eq!(
            read(&format!("x {op} 2")),
            format!("var.change VAR=@x OP={option} BY[2..3]")
        );
    }
    assert_eq!(read("x++"), "var.change VAR=@x OP=add");
    assert_eq!(read("++x;"), "var.change VAR=@x OP=add");
    assert_eq!(read("x--"), "var.change VAR=@x OP=sub");
    assert_eq!(read("--x"), "var.change VAR=@x OP=sub");
    assert_eq!(
        why("p.px += 1"),
        "A 'change' block changes a variable: write x += …, x++ or x--."
    );
    assert_eq!(why("p.px++"), why("p.px += 1"));
    assert!(why("total += 1").starts_with("`total` isn't a variable here."));
    assert!(why("total++").starts_with("`total` isn't a variable here."));
}

// --- Printing ------------------------------------------------------------------

#[test]
fn print_lines_give_print_with_their_items() {
    assert_eq!(
        read("print \"hi\", x"),
        "io.print NEWLINE=true STREAM=out ITEM0[1..2] ITEM1[3..4] itemCount=2"
    );
    assert_eq!(
        read("cout << \"a, b\" << x << endl"),
        "io.print NEWLINE=true STREAM=out ITEM0[2..3] ITEM1[4..5] itemCount=2"
    );
    assert_eq!(
        read("std::cout << x;"),
        "io.print NEWLINE=false STREAM=out ITEM0[2..3] itemCount=1"
    );
    assert_eq!(
        read("std::cout << x * (y + 1) << \"\\n\""),
        "io.print NEWLINE=true STREAM=out ITEM0[2..9] itemCount=1"
    );
    assert_eq!(
        read("cout << x << '\\n'"),
        "io.print NEWLINE=true STREAM=out ITEM0[2..3] itemCount=1"
    );
    assert_eq!(
        read("std::cerr << \"oops\" << std::endl"),
        "io.print NEWLINE=true STREAM=err ITEM0[2..3] itemCount=1"
    );
    assert_eq!(
        read("cout << (x < y)"),
        "io.print NEWLINE=false STREAM=out ITEM0[2..7] itemCount=1"
    );
}

#[test]
fn print_lines_that_are_not_explain_themselves() {
    assert_eq!(
        why("print"),
        "Write what to print after print, as in print \"Hi\", name."
    );
    assert_eq!(
        why("cout"),
        "Write what to print after <<, as in std::cout << \"Hi\" << name."
    );
    assert_eq!(why("cout <<"), why("cout"));
    assert_eq!(why("cout << endl"), why("cout"));
    let (_, start, end, message) = refused("cout << x < y");
    assert_eq!((start, end), (2, 5));
    assert_eq!(
        message,
        "C++ reads this as (std::cout << …) < …: put brackets around the value to print, as in std::cout << (a < b)."
    );
    let (_, start, end, message) = refused("cout << endl << x");
    assert_eq!((start, end), (2, 3));
    assert_eq!(
        message,
        "`endl` can only end a print line. Use one print block for each line."
    );
    let (code, start, end, _) = refused("print \"a\",");
    assert_eq!((code.as_str(), start, end), ("B2C-E0440", 2, 3));
    let (code, start, end, message) = refused("cout << \"a\" << << x");
    assert_eq!((code.as_str(), start, end), ("B2C-E0440", 4, 5));
    assert_eq!(message, "A value is missing before `<<`.");
}

// --- Control ---------------------------------------------------------------------

#[test]
fn conditions_and_loops_give_their_blocks() {
    assert_eq!(read("if x > 3"), "control.if COND0[1..4]");
    assert_eq!(read("if (x > 3) {"), "control.if COND0[2..5]");
    // The outer brackets go only when they are one pair around the whole condition.
    assert_eq!(read("if (x > 1) && (y < 2)"), "control.if COND0[1..12]");
    assert_eq!(read("if ((x > 1))"), "control.if COND0[2..7]");
    assert_eq!(read("while running"), "control.while MODE=while COND[1..2]");
    assert_eq!(read("while (running) {"), "control.while MODE=while COND[2..3]");
    assert_eq!(read("repeat 10"), "control.repeat TIMES[1..2]");
    assert_eq!(read("repeat 3 times {"), "control.repeat TIMES[1..2]");
    assert_eq!(read("repeat (n)"), "control.repeat TIMES[1..4]");
}

#[test]
fn conditions_that_are_not_explain_themselves() {
    assert_eq!(why("if"), "Write the condition after if, as in if x > 3.");
    assert_eq!(
        why("while ()"),
        "Write the condition after while, as in while x > 3."
    );
    assert_eq!(
        why("repeat"),
        "Write how many times after repeat, as in repeat 10."
    );
    let (code, start, end, _) = refused("if x > 1)");
    assert_eq!((code.as_str(), start, end), ("B2C-E0440", 4, 5));
    let (code, start, end, _) = refused("if (x > 1");
    assert_eq!((code.as_str(), start, end), ("B2C-E0440", 1, 2));
}

#[test]
fn counting_loops_give_for_range() {
    assert_eq!(
        read("for (int i = 0; i < 10; ++i)"),
        "control.for_range VAR=new i DIRECTION=to FROM[5..6] TO[9..10]"
    );
    assert_eq!(
        read("for (int k = 1; k <= n; k++) {"),
        "control.for_range VAR=new k DIRECTION=through FROM[5..6] TO[9..10]"
    );
    assert_eq!(
        read("for (int k = n; k >= 0; --k)"),
        "control.for_range VAR=new k DIRECTION=down_to FROM[5..6] TO[9..10]"
    );
    assert_eq!(
        read("for (int k = 0; k < n; k += 2)"),
        "control.for_range VAR=new k DIRECTION=to FROM[5..6] TO[9..10] STEP[13..14]"
    );
    assert_eq!(
        read("for (int k = 10; k >= 0; k -= 3)"),
        "control.for_range VAR=new k DIRECTION=down_to FROM[5..6] TO[9..10] STEP[13..14]"
    );
    assert_eq!(
        read("for (int k = 0; k < (n && running); k++)"),
        "control.for_range VAR=new k DIRECTION=to FROM[5..6] TO[9..14]"
    );
    assert_eq!(
        read("for k = 0 to 10"),
        "control.for_range VAR=new k DIRECTION=to FROM[3..4] TO[5..6]"
    );
    assert_eq!(
        read("for k from 1 through n step 2"),
        "control.for_range VAR=new k DIRECTION=through FROM[3..4] TO[5..6] STEP[7..8]"
    );
    assert_eq!(
        read("for k = 10 down to 0"),
        "control.for_range VAR=new k DIRECTION=down_to FROM[3..4] TO[6..7]"
    );
    // A counter that already exists is a new one in the loop, as in C++.
    assert_eq!(
        read("for (int i = 0; i < n; i++)"),
        "control.for_range VAR=new i DIRECTION=to FROM[5..6] TO[9..10]"
    );
}

#[test]
fn other_loop_headers_are_explained() {
    let header = "A counting loop is for (int i = 0; i < n; ++i): it counts up with < or <= and ++ (or +=), \
                  or down with >= and -- (or -=), with the same counter in all three parts.";
    for line in [
        "for (int k = 0; k > 10; ++k)",
        "for (int k = 0; k < 10; --k)",
        "for (int k = 0; j < 10; ++k)",
        "for (int k = 0; k < 10; ++j)",
        "for (int k = 0; k < 10; k = k + 1)",
        "for (double k = 0; k < 10; ++k)",
        "for (int k = 0; k < n && running; ++k)",
        "for (int k = 0; k < 10)",
        "for (;;)",
    ] {
        assert_eq!(why(line), header, "{line}");
    }
    assert_eq!(
        why("for k = 0"),
        "Write a counting loop as for i = 0 to 10, with to, through or down to."
    );
    assert_eq!(
        why("for"),
        "Write a loop as for (int i = 0; i < n; ++i), for (auto& x : list) or for x in list."
    );
    assert_eq!(why("for x"), why("for"));
}

#[test]
fn range_loops_give_for_each() {
    assert_eq!(
        read("for (auto& pl : players)"),
        "coll.for_each ITEM=new pl MODE=editable LIST[6..7]"
    );
    assert_eq!(
        read("for (const auto& pl : players) {"),
        "coll.for_each ITEM=new pl MODE=read_only LIST[7..8]"
    );
    assert_eq!(
        read("for (auto pl : players)"),
        "coll.for_each ITEM=new pl MODE=copy LIST[5..6]"
    );
    assert_eq!(
        read("for pl in players"),
        "coll.for_each ITEM=new pl MODE=read_only LIST[3..4]"
    );
    assert_eq!(
        read("for each pl in players"),
        "coll.for_each ITEM=new pl MODE=read_only LIST[4..5]"
    );
    assert_eq!(
        read("for (auto& [k, w] : m)"),
        "coll.for_each_pair MAP=@m KEY=new k VALUE=new w"
    );
    assert_eq!(
        read("for (const auto& [k, w] : m)"),
        "coll.for_each_pair MAP=@m KEY=new k VALUE=new w"
    );
}

#[test]
fn other_range_loops_are_explained() {
    let each = "A for-each loop names its item with auto, as in for (auto& x : list) (editable), \
                for (const auto& x : list) (read-only) or for (auto x : list) (a copy).";
    for line in [
        "for (int pl : players)",
        "for (const auto pl : players)",
        "for (auto&& pl : players)",
        "for (auto& : players)",
    ] {
        assert_eq!(why(line), each, "{line}");
    }
    assert_eq!(
        why("for (auto& [k, w] : m.at(1))"),
        "A for-each loop over a map's keys and values goes over a map variable, as in for (auto& [key, value] : ages)."
    );
    assert_eq!(why("for (auto [k, w] : m)"), why("for (auto& [k, w] : m.at(1))"));
    assert_eq!(
        why("for (auto& pl : )"),
        "Write what to go through after the :, as in for (auto& x : list)."
    );
    assert_eq!(
        why("for pl in"),
        "Write what to go through after in, as in for x in list."
    );
}

#[test]
fn return_break_and_continue() {
    assert_eq!(read("return x"), "func.return VALUE[1..2]");
    assert_eq!(read("return;"), "func.return");
    assert_eq!(read("break;"), "control.break");
    assert_eq!(read("continue"), "control.continue");
    assert_eq!(why("break x"), "`break` stands alone on its line.");
    assert_eq!(why("continue 1"), "`continue` stands alone on its line.");
}

// --- Calls ---------------------------------------------------------------------

#[test]
fn calls_give_call_statements() {
    assert_eq!(
        read("greet(\"Ada\", 3)"),
        "func.call_stmt FUNC=@greet ARG0[2..3] ARG1[4..5] argCount=2"
    );
    assert_eq!(read("greet();"), "func.call_stmt FUNC=@greet argCount=0");
    assert_eq!(
        read("greet(x + 1)"),
        "func.call_stmt FUNC=@greet ARG0[2..5] argCount=1"
    );
    assert_eq!(
        read("greet({1, 2})"),
        "func.call_stmt FUNC=@greet ARG0[2..7] argCount=1"
    );
    let (code, start, end, _) = refused("greet(1, )");
    assert_eq!((code.as_str(), start, end), ("B2C-E0440", 4, 5));
}

#[test]
fn member_calls_give_the_collection_blocks() {
    assert_eq!(read("v.push_back(3)"), "coll.add LIST=@v VALUE[4..5]");
    assert_eq!(read("q.push(x + 1)"), "coll.add LIST=@q VALUE[4..7]");
    assert_eq!(read("s.insert(3);"), "coll.add LIST=@s VALUE[4..5]");
    assert_eq!(read("v.clear()"), "coll.clear LIST=@v");
    assert_eq!(read("q.pop()"), "coll.remove_next LIST=@q");
    assert_eq!(read("s.erase(3)"), "coll.remove_value LIST=@s VALUE[4..5]");
    assert_eq!(
        read("v.erase(v.begin() + i)"),
        "coll.remove_at LIST=@v INDEX[10..11]"
    );
    assert_eq!(
        read("v.erase(v.begin() + (i + 1))"),
        "coll.remove_at LIST=@v INDEX[10..15]"
    );
    assert_eq!(read("std::ranges::sort(v)"), "coll.sort LIST=@v ORDER=ascending");
    assert_eq!(
        read("std::ranges::sort(v, std::greater{})"),
        "coll.sort LIST=@v ORDER=descending"
    );
    assert_eq!(
        read("std::sort(v.begin(), v.end())"),
        "coll.sort LIST=@v ORDER=ascending"
    );
    assert_eq!(
        read("std::sort(v.begin(), v.end(), std::greater<int>());"),
        "coll.sort LIST=@v ORDER=descending"
    );
    assert_eq!(
        read_with("sort(v.begin(), v.end())", true),
        "coll.sort LIST=@v ORDER=ascending"
    );
    assert_eq!(
        read_with("ranges::sort(v)", true),
        "coll.sort LIST=@v ORDER=ascending"
    );
}

#[test]
fn other_member_calls_are_explained() {
    let (code, start, end, message) = refused("v.reserve(10)");
    assert_eq!((code.as_str(), start, end), ("B2C-E0445", 2, 3));
    assert_eq!(
        message,
        "No block calls `v.reserve`; the generic member block comes with library packs."
    );
    assert_eq!(
        why("v.push_back()"),
        "`push_back` takes one value, as in v.push_back(3)."
    );
    assert_eq!(why("v.clear(1)"), "`clear` takes no value: write v.clear().");
    assert_eq!(
        why("v.erase(v.begin() + i, v.end())"),
        "`erase` takes one value, as in v.erase(3)."
    );
    assert_eq!(
        why("v.size()"),
        "This line is a value, not a statement: use it in a block's slot, or write a statement such as x = 5, print x or if x > 3."
    );
    assert_eq!(
        why("std::sort(v.begin(), m.end())"),
        "Write a sort as std::ranges::sort(v) or std::sort(v.begin(), v.end()), with std::greater{} for largest first."
    );
    assert_eq!(
        why("std::ranges::sort(v + 1)"),
        why("std::sort(v.begin(), m.end())")
    );
    assert!(
        why("sort(v)").starts_with("`sort` isn't understood here."),
        "{}",
        why("sort(v)")
    );
}

// --- Anything else -------------------------------------------------------------

#[test]
fn values_and_unknown_words_are_explained() {
    assert_eq!(
        why("x == 1"),
        "This line is a value, not a statement: use it in a block's slot, or write a statement such as x = 5, print x or if x > 3."
    );
    assert_eq!(why("std::sqrt(x)"), why("x == 1"));
    let (code, start, end, message) = refused("hello world");
    assert_eq!((code.as_str(), start, end), ("B2C-E0441", 0, 1));
    assert!(message.starts_with("`hello` isn't understood here."), "{message}");
    assert_eq!(
        refused(""),
        (
            String::from("B2C-E0440"),
            0,
            0,
            String::from("Type a statement, such as int total = 5, x += 1 or print x.")
        )
    );
    assert_eq!(refused(";").0, "B2C-E0440");
    // `else` is a keyword the slot explains.
    assert_eq!(refused("else").0, "B2C-E0440");
}

// --- Properties ------------------------------------------------------------------

fn any_token() -> impl Strategy<Value = Token> {
    prop_oneof![
        3 => prop::sample::select(OPERATORS).prop_map(|op| Token::Op(op.to_owned())),
        2 => prop::sample::select(KEYWORDS).prop_map(|kw| Token::Kw(kw.to_owned())),
        2 => "[0-9]{1,2}".prop_map(Token::Num),
        1 => "[a-c]{0,2}".prop_map(Token::Str),
        2 => prop::sample::select(SCOPE).prop_map(|(_, sym)| Token::Ref(id(sym))),
        2 => prop::sample::select(&["print", "repeat", "cout", "endl", "to", "in", "push_back", "std::vector", "std::sort", "begin", "zz"][..])
            .prop_map(|text| Token::Text(text.to_owned())),
    ]
}

proptest! {
    #[test]
    fn never_panics_and_ranges_are_in_the_line(tokens in prop::collection::vec(any_token(), 0..30), std: bool) {
        match parse_line(&tokens, std, &name_of) {
            Ok(stmt) => {
                for slot in &stmt.slots {
                    prop_assert!(slot.start < slot.end && slot.end <= tokens.len(), "{:?}", slot);
                }
                for field in &stmt.fields {
                    if let LineValue::Ref(at) = field.value {
                        prop_assert!(matches!(tokens.get(at), Some(Token::Ref(_))));
                    }
                }
            }
            Err(problem) => {
                prop_assert!(problem.start <= problem.end && problem.end <= tokens.len(), "{:?}", problem);
                prop_assert!(!problem.message.is_empty());
            }
        }
    }

    #[test]
    fn deep_types_are_refused_not_overflowed(depth in 0usize..300) {
        let mut tokens = Vec::new();
        for _ in 0..depth {
            tokens.push(Token::Text(String::from("std::vector")));
            tokens.push(Token::Op(String::from("<")));
        }
        tokens.push(Token::Kw(String::from("int")));
        for _ in 0..depth {
            tokens.push(Token::Op(String::from(">")));
        }
        tokens.push(Token::Text(String::from("a")));
        let result = parse_line(&tokens, false, &name_of);
        prop_assert_eq!(result.is_ok(), depth <= 8);
    }
}

#[test]
fn expression_errors_are_the_slot_s_word_for_word() {
    for value in [
        "1 +",
        "(x",
        "x y",
        "x ? 1",
        "a.b",
        "v.reserve(1)",
        "x = 1",
        "nullptr",
        "x +* 2",
    ] {
        let slot = lex(value, false);
        let expected = b2c_lang::parse_slot(&slot, false, &name_of).expect_err(value);
        let tokens = lex(&format!("y = {value}"), false);
        let problem = parse_line(&tokens, false, &name_of).expect_err(value);
        assert_eq!(
            (problem.code, problem.start, problem.end, problem.message),
            (
                expected.code,
                expected.start + 2,
                expected.end + 2,
                expected.message
            ),
            "{value}"
        );
    }
}
