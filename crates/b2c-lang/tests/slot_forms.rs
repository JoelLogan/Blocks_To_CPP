//! The grammar and number forms of expression slots (expr-slots.md §2.5,
//! package R13e): each form parsed, lowered, typed and printed, each error
//! with its code and message, the folding of the bitwise operators and
//! shifts, the number suffixes, and the forms left to M4 explained. The
//! generated C++ is checked with g++ under C++17 and C++20 (skipped without
//! g++ unless `B2C_REQUIRE_GXX` is set); `b2c-build`'s `slot_forms.rs` builds
//! and runs it with the strict warnings.

// Test code: unwrap/expect/panic and printing to stderr are fine here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr)]
#![allow(clippy::needless_pass_by_value, reason = "helpers take json! values")]

mod common;

use b2c_codegen::{CodegenOptions, generate};
use b2c_ir::diag::Severity;
use b2c_lang::Analysis;
use common::*;
use serde_json::{Value, json};

// --- Building ------------------------------------------------------------------

/// The words a slot stores as keywords (`kw` tokens), as the editor's lexer
/// does: `true`, `false`, the cast keywords, the type names a cast names and
/// the other keywords the parser explains.
const KEYWORDS: &[&str] = &[
    "true",
    "false",
    "static_cast",
    "const_cast",
    "dynamic_cast",
    "reinterpret_cast",
    "int",
    "double",
    "char",
    "bool",
    "float",
    "long",
    "unsigned",
    "nullptr",
    "this",
    "sizeof",
    "new",
    "delete",
    "auto",
];

/// The members of the closed library table, which follow `.` as keywords.
const MEMBERS: &[&str] = &[
    "size", "length", "empty", "at", "front", "top", "contains", "substr",
];

/// Slot tokens from C++ as the editor's lexer stores them: a name is a
/// `ref` to `sym_<name>` (a field after `.` too), a keyword of [`KEYWORDS`]
/// or a library member after `.` is a `kw`, `std::name` is one `kw`, and
/// `$word` is a `text` token (a `kw` after `.`).
fn lexed(src: &str) -> Vec<Value> {
    let chars: Vec<char> = src.chars().collect();
    let mut out: Vec<Value> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let after_dot = out.last() == Some(&json!({"op": "."}));
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric()
                    || chars[i] == '.'
                    || chars[i] == '\''
                    || ((chars[i] == '-' || chars[i] == '+') && matches!(chars[i - 1], 'e' | 'E')))
            {
                i += 1;
            }
            out.push(json!({"num": chars[start..i].iter().collect::<String>()}));
        } else if c.is_ascii_alphabetic() || c == '$' {
            let start = i;
            i += 1;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric()
                    || chars[i] == '_'
                    || (chars[i] == ':' && chars.get(i + 1) == Some(&':')))
            {
                i += if chars[i] == ':' { 2 } else { 1 };
            }
            let word: String = chars[start..i].iter().collect();
            out.push(if let Some(text) = word.strip_prefix('$') {
                // After `.`, a member outside the library table, as a file
                // may hold it.
                if after_dot {
                    json!({"kw": text})
                } else {
                    json!({"text": text})
                }
            } else if word.starts_with("std::")
                || KEYWORDS.contains(&word.as_str())
                || (after_dot && MEMBERS.contains(&word.as_str()))
            {
                json!({"kw": word})
            } else if ["and", "or", "not"].contains(&word.as_str()) {
                json!({"op": word})
            } else {
                json!({"ref": sym(&word)})
            });
        } else if c == '"' || c == '\'' {
            let start = i + 1;
            i = start;
            while chars[i] != c {
                i += 1;
            }
            let value: String = chars[start..i].iter().collect();
            out.push(if c == '"' {
                json!({"str": value})
            } else {
                json!({"chr": value})
            });
            i += 1;
        } else {
            let op = [
                "<=>", "<<", ">>", "==", "!=", "<=", ">=", "&&", "||", "->", "::", "++", "--",
            ]
            .into_iter()
            .find(|op| chars[i..].starts_with(&op.chars().collect::<Vec<_>>()))
            .map_or_else(|| c.to_string(), str::to_owned);
            i += op.chars().count();
            out.push(json!({"op": op}));
        }
    }
    out
}

/// A slot holding `src` as [`lexed`] stores it.
fn slot(src: &str) -> Value {
    json!({"expr": lexed(src)})
}

/// *create* `name` of the type term `ty`, with a value.
fn create(ty: Value, name: &str, value: Value) -> Value {
    json!({"id": id(), "type": "var.declare", "v": 1,
           "fields": {"TYPE": ty, "NAME": {"sym": sym(name), "name": name}},
           "inputs": {"VALUE": value}})
}

/// The variables most tests use: `i`, `j` (`int`), `c` (`char`), `d`
/// (`double`), `b` (`bool`) and `s` (`std::string`).
fn variables() -> Vec<Value> {
    vec![
        create(json!("int"), "i", slot("12")),
        create(json!("int"), "j", slot("3")),
        create(json!("char"), "c", slot("'a'")),
        create(json!("double"), "d", slot("2.5")),
        create(json!("bool"), "b", slot("true")),
        create(json!("std::string"), "s", slot("\"hello\"")),
    ]
}

/// `main` with [`variables`], then `steps`, then a print of every variable.
fn program(steps: Vec<Value>) -> Vec<Value> {
    program_with(Vec::new(), steps)
}

/// [`program`] with these top-level blocks before `main`.
fn program_with(definitions: Vec<Value>, steps: Vec<Value>) -> Vec<Value> {
    let mut body = variables();
    body.extend(steps);
    body.push(print(vec![
        get("i"),
        get("j"),
        get("c"),
        get("d"),
        get("b"),
        get("s"),
    ]));
    let mut blocks = definitions;
    blocks.push(main(body));
    blocks
}

/// [`program`] analysed as a project of `standard`.
fn analysed(standard: &str, blocks: Vec<Value>) -> Analysis {
    let mut document = serde_json::to_value(doc(blocks)).unwrap();
    document["project"]["language"]["standard"] = json!(standard);
    analyse(&serde_json::from_value(document).unwrap())
}

/// The errors and warnings of a program, as `code: message`.
fn reported(a: &Analysis) -> Vec<String> {
    a.diagnostics
        .iter()
        .filter(|d| d.severity != Severity::Info)
        .map(|d| format!("{}: {}", d.code.0, d.message))
        .collect()
}

/// The C++ of a program that must have no error or warning, checked with
/// g++ (warnings as errors) under C++17 and C++20; the main file's text.
#[track_caller]
fn cpp(blocks: Vec<Value>) -> String {
    let mut text = String::new();
    for standard in ["c++17", "c++20"] {
        let a = analysed(standard, blocks.clone());
        assert!(reported(&a).is_empty(), "{standard}: {:#?}", reported(&a));
        let project = generate(&a.program, &CodegenOptions::default());
        let source = project.files[0].contents.clone();
        assert!(!source.contains("/* error */"), "{source}");
        if gxx::available()
            && let Err(messages) = gxx::syntax_check_strict(&source, standard)
        {
            panic!("g++ rejected the {standard} code:\n{messages}\n--- source ---\n{source}");
        }
        text = source;
    }
    text
}

/// The first error or warning of one slot printed in `main`, as
/// `code: message`.
#[track_caller]
fn problem(src: &str) -> String {
    problem_in("c++20", Vec::new(), src)
}

/// [`problem`] in a project of `standard` with these definitions.
#[track_caller]
fn problem_in(standard: &str, definitions: Vec<Value>, src: &str) -> String {
    let a = analysed(standard, program_with(definitions, vec![print(vec![slot(src)])]));
    reported(&a)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{src}: no problem"))
}

/// Asserts that the C++ `code` holds every line of `lines`.
#[track_caller]
fn holds(code: &str, lines: &[&str]) {
    for line in lines {
        assert!(code.contains(line), "missing {line:?} in:\n{code}");
    }
}

// --- Bitwise operators and shifts ------------------------------------------------

#[test]
fn bitwise_operators_and_shifts_print_with_their_precedence() {
    let code = cpp(program(vec![
        set("i", slot("i & 6 | j ^ 1")),
        set("i", slot("i << 2 >> j")),
        set("i", slot("(i + 1) << 2")),
        set("i", slot("~i & c")),
        set("i", slot("c | 0x20")),
        print(vec![slot("i << 1"), slot("i & 1"), slot("~j")]),
        if_then(
            slot("(i & 1) == 0 && j >> 1 > 0"),
            vec![print(vec![slot("\"even\"")])],
        ),
    ]));
    holds(
        &code,
        &[
            "i = (i & 6) | (j ^ 1);",
            "i = (i << 2) >> j;",
            "i = (i + 1) << 2;",
            "i = ~i & c;",
            "i = c | 32;",
            "std::cout << (i << 1) << (i & 1) << ~j << '\\n';",
            "if ((i & 1) == 0 && j >> 1 > 0) {",
        ],
    );
}

#[test]
fn bitwise_operators_take_whole_numbers_only() {
    assert_eq!(
        problem("d & 1"),
        "B2C-E0302: `&` only works with whole numbers, but this is a decimal number. Use 'convert' to make it a \
         whole number first."
    );
    assert_eq!(
        problem("b | true"),
        "B2C-E0302: `|` works on the bits of whole numbers, not on true/false values. Use && or || to combine \
         conditions, and ! to turn one around."
    );
    assert_eq!(
        problem("s << 1"),
        "B2C-E0302: `<<` only works with whole numbers, but this is text."
    );
    assert_eq!(
        problem("~d"),
        "B2C-E0302: `~` only works with whole numbers, but this is a decimal number. Use 'convert' to make it a \
         whole number first."
    );
    // The result is an `int`: it does not go into text.
    let a = analysed("c++20", program(vec![set("s", slot("i & 1"))]));
    assert_eq!(codes(&a), ["B2C-E0301"]);
}

#[test]
fn shifts_are_folded_as_cpp_defines_them() {
    let shift_problem = |standard: &str, src: &str| {
        let a = analysed(standard, program(vec![set("i", slot(src))]));
        reported(&a)
    };
    let too_far = "B2C-E0517: This shifts by 32, but a shift of a whole number must be from 0 to 31 places (an \
                   int has 32 bits), so C++ gives an unpredictable result. Use a smaller amount.";
    assert_eq!(shift_problem("c++20", "1 << 32"), [too_far]);
    assert_eq!(shift_problem("c++17", "i >> 32"), Vec::<String>::new());
    assert_eq!(
        shift_problem("c++17", "1 >> (2 - 3)"),
        [
            "B2C-E0517: This shifts by -1, but a shift of a whole number must be from 0 to 31 places (an int has 32 \
          bits), so C++ gives an unpredictable result. Use a smaller amount."
        ]
    );
    // A negative number shifted left, and a result that does not fit, are
    // defined in C++20 only.
    assert_eq!(shift_problem("c++20", "-1 << 2"), Vec::<String>::new());
    assert_eq!(shift_problem("c++20", "5 << 30"), Vec::<String>::new());
    assert_eq!(shift_problem("c++17", "3 << 30"), Vec::<String>::new());
    assert_eq!(
        shift_problem("c++17", "-1 << 2"),
        [
            "B2C-E0517: This shifts a negative number left, which C++17 leaves undefined (-1 << 2). Multiply \
          instead, or choose C++20 in the project's settings."
        ]
    );
    assert_eq!(
        shift_problem("c++17", "5 << 30"),
        [
            "B2C-E0517: This gives 5368709120, more than the 32 bits of an int hold, which C++17 leaves undefined \
          (5 << 30). Multiply instead, or choose C++20 in the project's settings."
        ]
    );
    // Folded values: `5 & 3 - 3` is 0, so dividing by it is reported.
    assert_eq!(
        codes(&analysed(
            "c++20",
            program(vec![set("i", slot("i / (5 & 3 - 3)"))])
        )),
        ["B2C-E0316"]
    );
    assert_eq!(
        codes(&analysed("c++20", program(vec![set("i", slot("i / (~0 + 1)"))]))),
        ["B2C-E0316"]
    );
    assert_eq!(
        codes(&analysed(
            "c++20",
            program(vec![set("i", slot("i / (1 << 31 >> 31 ^ -1)"))])
        )),
        ["B2C-E0316"]
    );
    cpp(program(vec![set("i", slot("-8 >> 1 | 1 << 31"))]));
}

// --- Number suffixes -------------------------------------------------------------

#[test]
fn number_suffixes_are_read_and_refused() {
    assert_eq!(
        problem("5u"),
        "B2C-E0310: `5u` is an unsigned number (unsigned int), which Blocks2Cpp doesn't have yet: write `5`."
    );
    assert_eq!(
        problem("i + 10UL"),
        "B2C-E0310: `10UL` is an unsigned number (unsigned long), which Blocks2Cpp doesn't have yet: write \
         `10`."
    );
    assert_eq!(
        problem("10zu"),
        "B2C-E0310: `10zu` is an unsigned number (std::size_t), which Blocks2Cpp doesn't have yet: write `10`."
    );
    assert_eq!(
        problem("10L"),
        "B2C-E0310: `10L` is a long, which Blocks2Cpp doesn't have yet: write `10` for an int."
    );
    assert_eq!(
        problem("0xFFll"),
        "B2C-E0310: `0xFFll` is a long long, which Blocks2Cpp doesn't have yet: write `0xFF` for an int."
    );
    assert_eq!(
        problem("2.5f"),
        "B2C-E0310: `2.5f` is a float, which Blocks2Cpp doesn't have yet: write `2.5` for a double."
    );
    assert_eq!(
        problem("1e3L"),
        "B2C-E0310: `1e3L` is a long double, which Blocks2Cpp doesn't have yet: write `1e3` for a double."
    );
    // A number slot holds a signed number as one token.
    let a = analysed(
        "c++20",
        program(vec![set("d", json!({"expr": [{"num": "-2.5f"}]}))]),
    );
    assert_eq!(
        reported(&a),
        ["B2C-E0310: `-2.5f` is a float, which Blocks2Cpp doesn't have yet: write `-2.5` for a double."]
    );
    // Not a suffix: as before.
    assert_eq!(
        problem("5x"),
        "B2C-E0310: `5x` is not a number. Write whole numbers like 42 and decimal numbers like 3.14."
    );
    assert_eq!(
        problem("5lL"),
        "B2C-E0310: `5lL` is not a number. Write whole numbers like 42 and decimal numbers like 3.14."
    );
    assert_eq!(
        problem("017"),
        "B2C-E0310: Write `17`, not `017`: in C++ a number that starts with 0 is octal."
    );
}
