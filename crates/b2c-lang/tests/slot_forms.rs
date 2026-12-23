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

// --- [ ], .at, fields and member functions -------------------------------------------

/// *struct* `Point` with the `int` fields `x` and `y` (symbols `sym_x`,
/// `sym_y`, as [`lexed`] names a field), and `Line` with the `Point`s
/// `from` and `to` and a list of `Point`s `marks`.
fn structs() -> Vec<Value> {
    let structure = |name: &str, fields: &[(&str, Value)], printable: bool| {
        let rows: Vec<Value> = fields
            .iter()
            .map(|(field, ty)| json!({"sym": sym(field), "name": field, "type": ty}))
            .collect();
        json!({"id": format!("st_{name}"), "type": "type.struct", "v": 1,
               "fields": {"NAME": {"sym": sym(name), "name": name}, "COMPARABLE": true, "PRINTABLE": printable},
               "extra": {"fields": rows}})
    };
    let point = json!({"ref": sym("Point")});
    vec![
        structure("Point", &[("x", json!("int")), ("y", json!("int"))], true),
        structure(
            "Line",
            &[
                ("from", point.clone()),
                ("to", point.clone()),
                ("marks", json!({"std::vector": point})),
            ],
            false,
        ),
    ]
}

/// The collections the member tests read: `v` (a list of `int`), `q` (a
/// deque of `double`), `m` (a map from text to `int`), `t` (a set of
/// `char`), `line` (a `Line`) and the adaptors `waiting`, `undo` and
/// `best`; each starts from a slot's brace list or empty.
fn collections() -> Vec<Value> {
    let empty = |ty: Value, name: &str| {
        json!({"id": id(), "type": "var.declare", "v": 1,
               "fields": {"TYPE": ty, "NAME": {"sym": sym(name), "name": name}}})
    };
    vec![
        empty(json!({"std::vector": "int"}), "v"),
        empty(json!({"std::deque": "double"}), "q"),
        empty(json!({"std::map": ["std::string", "int"]}), "m"),
        empty(json!({"std::set": "char"}), "t"),
        empty(json!({"ref": sym("Line")}), "line"),
        empty(json!({"std::queue": "int"}), "waiting"),
        empty(json!({"std::stack": "std::string"}), "undo"),
        empty(json!({"std::priority_queue": "int"}), "best"),
    ]
}

/// [`problem`] with [`structs`] and [`collections`].
#[track_caller]
fn member_problem(src: &str) -> String {
    let mut steps = collections();
    steps.push(print(vec![slot(src)]));
    let a = analysed("c++20", program_with(structs(), steps));
    reported(&a)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{src}: no problem"))
}

#[test]
fn items_fields_and_member_functions_print_as_their_blocks() {
    let mut steps = collections();
    steps.extend([
        print(vec![
            slot("v[0] + v.at(i)"),
            slot("q[1] * 2"),
            slot("m.at(\"ann\")"),
            slot("m[s]"),
            slot("s[0]"),
            slot("s.at(j)"),
        ]),
        print(vec![
            slot("line.from.x - line.to.y"),
            slot("line.marks[0].y"),
            slot("line.marks.at(1).x"),
        ]),
        print(vec![
            slot("v.size() - 1"),
            slot("s.length()"),
            slot("s.size()"),
            slot("line.marks.size()"),
            slot("!v.empty()"),
        ]),
        print(vec![
            slot("waiting.front()"),
            slot("undo.top()"),
            slot("best.top() + 1"),
        ]),
        print(vec![
            slot("v.contains(3)"),
            slot("m.contains(\"bo\")"),
            slot("t.contains(c)"),
            slot("q.contains(d)"),
        ]),
        print(vec![slot("s.substr(1, 3)"), slot("s.substr(i, j).length()")]),
        set("i", slot("v.size()")),
    ]);
    let code = cpp(program_with(structs(), steps));
    holds(
        &code,
        &[
            "std::cout << v[0] + v.at(static_cast<std::size_t>(i)) << q[1] * 2 << m.at(\"ann\") << m.at(s)",
            "<< s.at(0) << s.at(static_cast<std::size_t>(j)) << '\\n';",
            "std::cout << line.from.x - line.to.y << line.marks[0].y << line.marks.at(1).x << '\\n';",
            "std::cout << static_cast<int>(v.size()) - 1 << static_cast<int>(s.size())",
            "<< static_cast<int>(s.size()) << static_cast<int>(line.marks.size())",
            "<< (!v.empty() ? \"true\" : \"false\") << '\\n';",
            "std::cout << waiting.front() << undo.top() << best.top() + 1 << '\\n';",
            "std::cout << (std::ranges::find(v, 3) != v.end() ? \"true\" : \"false\")",
            "<< (m.contains(\"bo\") ? \"true\" : \"false\") << (t.contains(c) ? \"true\" : \"false\")",
            "std::cout << s.substr(1, 3)",
            "<< static_cast<int>(s.substr(static_cast<std::size_t>(i), static_cast<std::size_t>(j)).size())",
            "i = static_cast<int>(v.size());",
        ],
    );
}

#[test]
fn items_fields_and_member_functions_check_their_values() {
    assert_eq!(
        member_problem("i[0]"),
        "B2C-E0302: `[ ]` works on a list, a deque, a map or text, but `i` is a whole number."
    );
    assert_eq!(
        member_problem("t.at(0)"),
        "B2C-E0302: `at` works on a list, a deque, a map or text, but `t` is a set of char."
    );
    assert_eq!(
        member_problem("v[\"one\"]"),
        "B2C-E0301: The position in `v` needs a whole number, but this is text. Text is not turned into a \
         number automatically."
    );
    assert_eq!(
        member_problem("m[1]"),
        "B2C-E0301: A key of `m` needs text, but this is a whole number. Use the 'join' block to turn it into \
         text."
    );
    assert_eq!(
        member_problem("line.from.z"),
        "B2C-E0444: `Point` has no such field."
    );
    assert_eq!(
        member_problem("i.x"),
        "B2C-E0444: `i` is a whole number, which has no fields: only a struct value has fields after a `.`."
    );
    assert_eq!(
        member_problem("v.length()"),
        "B2C-E0302: `length()` works on text, but `v` is a list of int."
    );
    assert_eq!(
        member_problem("s.empty()"),
        "B2C-E0302: `empty()` works on a collection (for text, compare its length() with 0), but `s` is text."
    );
    assert_eq!(
        member_problem("undo.front()"),
        "B2C-E0302: `front()` works on a queue (a stack or a priority queue gives its next item with top()), \
         but `undo` is a stack of string."
    );
    assert_eq!(
        member_problem("v.size(1)"),
        "B2C-E0306: `size()` takes no values, but 1 is given."
    );
    assert_eq!(
        member_problem("s.substr(1)"),
        "B2C-E0306: `substr()` takes 2 values, but 1 is given."
    );
    assert_eq!(
        member_problem("v.$reserve(3)"),
        "B2C-E0445: `reserve` can't be used in a slot yet; the generic member block comes with library packs. \
         A slot can call size, length, empty, at, front, top, contains and substr."
    );
    assert_eq!(
        member_problem("v.size"),
        "B2C-E0440: `size` is a function: call it with brackets, as in size()."
    );
    assert_eq!(
        member_problem("line . 5"),
        "B2C-E0440: A `.` must be followed by the name of a field or of a member function, as in p.x or \
         v.size()."
    );
    assert_eq!(
        member_problem("v[0"),
        "B2C-E0440: This `[` is never closed. Add a matching `]`."
    );
    // The value is checked against what the slot holds: an item of a list
    // of `int` does not go into text.
    let mut steps = collections();
    steps.push(set("s", slot("v[0]")));
    assert_eq!(
        codes(&analysed("c++20", program_with(structs(), steps))),
        ["B2C-E0301"]
    );
}

// --- Library calls and static_cast ------------------------------------------------------

#[test]
fn library_calls_and_casts_print_as_their_blocks() {
    let code = cpp(program(vec![
        set("d", slot("std::sqrt(d) + std::pow(2, i) - std::floor(d / 2)")),
        set("d", slot("std::max(d, 1.5) + std::abs(d) + std::hypot(d, 2)")),
        set("i", slot("std::min(i, j) + std::clamp(i, 0, 10) + std::abs(-j)")),
        set(
            "s",
            slot("std::to_string(i) + std::to_string(d) + std::to_string(b)"),
        ),
        set(
            "i",
            slot("std::stoi(\"42\") + static_cast<int>(std::stod(s + \"1\"))"),
        ),
        set("i", slot("static_cast<int>(d) + static_cast<int>(c)")),
        set("c", slot("static_cast<char>(i + 65)")),
        set("b", slot("static_cast<bool>(i)")),
        set("d", slot("static_cast<double>(i) / j")),
    ]));
    holds(
        &code,
        &[
            "d = std::sqrt(d) + std::pow(2, i) - std::floor(d / 2);",
            "d = std::max<double>(d, 1.5) + std::abs(d) + std::hypot(d, 2);",
            "i = std::min<int>(i, j) + std::clamp<int>(i, 0, 10) + std::abs(-j);",
            // As *as text* writes them, and `+` makes text of them.
            "s = std::string(std::to_string(i)) + b2c::to_text(d) + std::string(b ? \"true\" : \"false\");",
            "i = std::stoi(\"42\") + static_cast<int>(std::stod(s + \"1\"));",
            "i = static_cast<int>(d) + static_cast<int>(c);",
            "c = static_cast<char>(i + 65);",
            "b = static_cast<bool>(i);",
            "d = static_cast<double>(i) / j;",
        ],
    );
}

#[test]
fn library_calls_and_casts_check_their_values() {
    assert_eq!(
        problem("std::sqrt(s)"),
        "B2C-E0301: The value of `std::sqrt` needs a decimal number, but this is text. Text is not turned into \
         a number automatically."
    );
    assert_eq!(
        problem("std::pow(2)"),
        "B2C-E0306: `std::pow` takes 2 values, but 1 is given."
    );
    assert_eq!(
        problem("std::stoi(c)"),
        "B2C-E0301: The value of `std::stoi` needs text, but this is a character. Use the 'join' block to turn \
         it into text."
    );
    assert_eq!(
        problem("std::sqrt + 1"),
        "B2C-E0440: `std::sqrt` is a function: call it with brackets, as in std::sqrt()."
    );
    assert_eq!(
        problem("std::cout"),
        "B2C-E0440: `std::cout` can't be used in an expression; the only keywords allowed are `true` and \
         `false`."
    );
    assert_eq!(
        problem("static_cast<float>(d)"),
        "B2C-E0301: A slot's static_cast converts to int, double, char or bool, not to `float`."
    );
    assert_eq!(
        problem("static_cast<std::string>(i)"),
        "B2C-E0301: A slot's static_cast converts to int, double, char or bool. To turn a value into text, use \
         std::to_string(value)."
    );
    assert_eq!(
        problem("static_cast<int>(s)"),
        "B2C-E0301: Only numbers can be converted to a whole number, but this is text."
    );
    assert_eq!(
        problem("static_cast(d)"),
        "B2C-E0440: Write a cast as static_cast<int>(value), with int, double, char or bool."
    );
    assert_eq!(
        problem("static_cast<int>(1e10)"),
        "B2C-E0517: This turns 10000000000 into a whole number, but it does not fit in one (whole numbers go \
         from -2147483648 to 2147483647), so C++ gives an unpredictable result. Use smaller values, or keep it \
         a decimal number."
    );
}

/// A block of `block_type` with these fields and inputs, as an input.
fn value_block(block_type: &str, fields: Value, inputs: Value) -> Value {
    json!({"block": {"id": id(), "type": block_type, "v": 1, "fields": fields, "inputs": inputs}})
}

/// The codes of the errors and warnings of `create <ty> r = value`.
fn codes_of(ty: &str, value: Value) -> Vec<String> {
    let a = analysed("c++20", program(vec![create(json!(ty), "r", value)]));
    reported(&a)
        .into_iter()
        .map(|line| line.split(':').next().unwrap_or_default().to_owned())
        .collect()
}

/// `B2C-W0510` for a value of a library call that divides two whole numbers
/// is reported where the call converts that value to a decimal number, as
/// the analyser reference has it ("converted to a decimal"): every value of
/// a function that takes decimal numbers (`std::sqrt`, `std::pow`), and the
/// values of `std::max`, `std::abs` and `std::clamp` when the call is
/// decimal (`std::max<double>(i / 2, d)`). A whole-number call
/// (`std::max<int>(i / 2, 1)`) converts nothing, whatever its result goes
/// into. The slot form and its block say the same (expr-slots.md §12,
/// R13q).
#[test]
fn library_calls_warn_about_whole_number_division_as_their_blocks() {
    let div = || arith("div", get("i"), slot("2"));
    let max = |b: &str| json!({"A": div(), "B": slot(b)});
    let w0510 = &["B2C-W0510"][..];
    let none: &[&str] = &[];
    let cases: Vec<(&str, &str, Value, &[&str])> = vec![
        // Whole-number calls: nothing is converted.
        (
            "int",
            "std::max(i / 2, 1)",
            value_block("math.minmax", json!({"FN": "max"}), max("1")),
            none,
        ),
        (
            "double",
            "std::min(i / 2, 1)",
            value_block("math.minmax", json!({"FN": "min"}), max("1")),
            none,
        ),
        (
            "int",
            "std::abs(i / 2)",
            value_block("math.abs", json!({}), json!({"VALUE": div()})),
            none,
        ),
        (
            "int",
            "std::clamp(i / 2, 0, 10)",
            value_block(
                "math.clamp",
                json!({}),
                json!({"VALUE": div(), "LOW": slot("0"), "HIGH": slot("10")}),
            ),
            none,
        ),
        // Decimal calls: the division is converted.
        (
            "double",
            "std::max(i / 2, d)",
            value_block("math.minmax", json!({"FN": "max"}), max("d")),
            w0510,
        ),
        (
            "double",
            "std::clamp(i / 2, 0, d)",
            value_block(
                "math.clamp",
                json!({}),
                json!({"VALUE": div(), "LOW": slot("0"), "HIGH": slot("d")}),
            ),
            w0510,
        ),
        (
            "double",
            "std::sqrt(i / 2)",
            value_block("math.fn", json!({"FN": "sqrt"}), json!({"VALUE": div()})),
            w0510,
        ),
        (
            "double",
            "std::pow(i / 2, 2)",
            value_block(
                "math.fn_two",
                json!({"FN": "pow"}),
                json!({"A": div(), "B": slot("2")}),
            ),
            w0510,
        ),
        // A decimal division is no whole-number one.
        (
            "double",
            "std::sqrt(d / 2)",
            value_block(
                "math.fn",
                json!({"FN": "sqrt"}),
                json!({"VALUE": arith("div", get("d"), slot("2"))}),
            ),
            none,
        ),
    ];
    for (ty, src, block, expected) in cases {
        assert_eq!(codes_of(ty, slot(src)), expected, "{src} as a slot");
        assert_eq!(codes_of(ty, block), expected, "{src} as its block");
    }
}

// --- Text with + and join -----------------------------------------------------------------

/// A *join* and the `+` of its slot form print the same C++: the first part
/// becomes a `std::string` object only when neither it nor the second part
/// is one, since `"a" + "b"` would add pointers (expr-slots.md §12, R13q).
/// A number joined by its *as text* is not an object to the check, in
/// either form.
#[test]
fn a_join_prints_as_its_slot_form() {
    let as_text = |value: Value| value_block("text.as_text", json!({}), json!({"VALUE": value}));
    let cases: Vec<(Value, &str, &str)> = vec![
        (
            join(vec![text("Hi "), get("s")]),
            "\"Hi \" + s",
            "s = \"Hi \" + s;",
        ),
        (
            join(vec![text("Hi "), get("s"), text("!")]),
            "\"Hi \" + s + \"!\"",
            "s = \"Hi \" + s + \"!\";",
        ),
        (join(vec![get("s"), text("!")]), "s + \"!\"", "s = s + \"!\";"),
        (
            join(vec![text("a"), text("b")]),
            "\"a\" + \"b\"",
            "s = std::string(\"a\") + \"b\";",
        ),
        (
            join(vec![text("a"), text("b"), get("s")]),
            "\"a\" + \"b\" + s",
            "s = std::string(\"a\") + \"b\" + s;",
        ),
        (
            join(vec![text("n = "), as_text(get("i"))]),
            "\"n = \" + std::to_string(i)",
            "s = std::string(\"n = \") + std::to_string(i);",
        ),
        (
            join(vec![text("<"), join(vec![get("s"), text(">")])]),
            "\"<\" + (s + \">\")",
            "s = \"<\" + (s + \">\");",
        ),
    ];
    for (block, src, line) in cases {
        let from_block = cpp(program(vec![set("s", block)]));
        holds(&from_block, &[line]);
        let from_slot = cpp(program(vec![set("s", slot(src))]));
        holds(&from_slot, &[line]);
    }
}

// --- Brace lists -------------------------------------------------------------------------

/// `int total(const std::vector<int>& items)` and `std::vector<int>
/// pair()`, for the brace lists of calls and of `return`.
fn list_functions() -> Vec<Value> {
    let list = json!({"std::vector": "int"});
    vec![
        json!({"id": "fn_total", "type": "func.define", "v": 1,
               "fields": {"NAME": {"sym": sym("total"), "name": "total"}, "RETURNS": "int"},
               "extra": {"params": [{"sym": sym("items"), "name": "items", "type": list.clone(), "mode": "read_only"}]},
               "statements": {"BODY": [ret(Some(slot("items.size()")))]}}),
        json!({"id": "fn_pair", "type": "func.define", "v": 1,
               "fields": {"NAME": {"sym": sym("pair"), "name": "pair"}, "RETURNS": list},
               "statements": {"BODY": [ret(Some(slot("{1, 2}")))]}}),
    ]
}

#[test]
fn brace_lists_take_the_type_of_their_place() {
    let grid = json!({"std::vector": {"std::vector": "int"}});
    let code = cpp(program_with(
        list_functions(),
        vec![
            create(json!({"std::vector": "int"}), "v", slot("{1, i, j + 1}")),
            create(json!({"std::deque": "double"}), "q", slot("{1, 2.5, d}")),
            create(json!({"std::set": "char"}), "t", slot("{'a', c}")),
            create(grid.clone(), "g", slot("{{1, 2}, {}, {i}}")),
            set("v", slot("{}")),
            json!({"id": id(), "type": "coll.add", "v": 1, "fields": {"LIST": {"ref": sym("g")}},
                   "inputs": {"VALUE": slot("{4, 5}")}}),
            set("i", slot("total({3, 4}) + total(pair()) + total(v)")),
            print(vec![slot("q.size()"), slot("t.size()"), slot("g.size()")]),
        ],
    ));
    holds(
        &code,
        &[
            "std::vector<int> v = {1, i, j + 1};",
            "std::deque<double> q = {1, 2.5, d};",
            "std::set<char> t = {'a', c};",
            "std::vector<std::vector<int>> g = {{1, 2}, {}, {i}};",
            "v = {};",
            "g.push_back({4, 5});",
            "i = total({3, 4}) + total(pair()) + total(v);",
            "return {1, 2};",
        ],
    );
}

#[test]
fn brace_lists_need_a_list_place() {
    let no_place = "B2C-E0315: A list in braces takes its type from where it is, but nothing here says which type \
                    it should have. Use it where the type is known, such as the value of a 'create' block with a \
                    chosen type, or an input of a function.";
    assert_eq!(problem("{1, 2}"), no_place);
    let a = analysed("c++20", program(vec![create(json!("auto"), "x", slot("{1}"))]));
    assert_eq!(reported(&a), [no_place]);
    let a = analysed("c++20", program(vec![set("i", slot("{1}"))]));
    assert_eq!(
        reported(&a),
        ["B2C-E0301: A list in braces makes a list, a deque or a set, but a whole number is needed here."]
    );
    let a = analysed(
        "c++20",
        program(vec![create(
            json!({"std::vector": "int"}),
            "v",
            slot("{1, \"two\"}"),
        )]),
    );
    assert_eq!(
        reported(&a),
        [
            "B2C-E0301: An item of the list needs a whole number, but this is text. Text is not turned into a number \
          automatically."
        ]
    );
    let a = analysed(
        "c++20",
        program(vec![create(json!({"std::vector": "int"}), "v", slot("{2.5}"))]),
    );
    assert_eq!(codes(&a), ["B2C-W0518"]);
    assert_eq!(
        problem("1 + {2}"),
        "B2C-E0440: A list in braces, such as {1, 2, 3}, can only be a whole value or an input of a function, \
         not part of a calculation."
    );
    assert_eq!(
        problem("{1, 2"),
        "B2C-E0440: This `{` is never closed. Add a matching `}`, with a `,` between the items."
    );
    assert_eq!(problem("std::abs({1})"), no_place);
}

// --- Forms left to M4, and forms no slot takes ---------------------------------------------

#[test]
fn the_forms_of_m4_are_explained_not_built() {
    let syntax = |src: &str| {
        let found = problem(src);
        found
            .strip_prefix("B2C-E0440: ")
            .unwrap_or_else(|| panic!("{src}: {found}"))
            .to_owned()
    };
    assert_eq!(
        syntax("i -> x"),
        "`->` reads a member through a pointer, and pointers come in a later version (M4). Use `.` on a struct \
         value."
    );
    assert_eq!(
        syntax("*i"),
        "`*` as a prefix works on pointers (dereference, or address of), which come in a later version (M4). \
         Use the variable itself."
    );
    assert_eq!(
        syntax("j + &i"),
        "`&` as a prefix works on pointers (dereference, or address of), which come in a later version (M4). \
         Use the variable itself."
    );
    assert_eq!(
        syntax("this"),
        "`this` is the object a member function runs on; classes with member functions come in a later \
         version (M4)."
    );
    assert_eq!(
        syntax("i == nullptr"),
        "`nullptr` is a pointer, and pointers come in a later version (M4)."
    );
    assert_eq!(
        syntax("const_cast(i)"),
        "`const_cast` works on pointers and classes, which come in a later version (M4). To convert a number, \
         write static_cast<int>(value)."
    );
    assert_eq!(
        syntax("dynamic_cast(i)"),
        "`dynamic_cast` works on pointers and classes, which come in a later version (M4). To convert a \
         number, write static_cast<int>(value)."
    );
    assert_eq!(
        syntax("i <=> j"),
        "The three-way comparison `<=>` gives a std::strong_ordering, which no block can use yet (M4). \
         Compare with <, == or > instead."
    );
    assert_eq!(
        syntax("f<int>(i)"),
        "Template arguments, as in f<int>(x), come with generic functions in a later version (M4)."
    );
    assert_eq!(
        syntax("std::max<double>(i, d)"),
        "Template arguments, as in f<int>(x), come with generic functions in a later version (M4)."
    );
    // Forms no slot takes.
    assert_eq!(
        syntax("reinterpret_cast(i)"),
        "`reinterpret_cast` reads memory as another type, which a slot never does. To convert a number, write \
         static_cast<int>(value)."
    );
    assert_eq!(
        syntax("new int"),
        "`new` manages memory by hand, which a slot can't do."
    );
    assert_eq!(syntax("sizeof(i)"), "`sizeof` can't be used in a slot.");
    assert_eq!(
        syntax("int"),
        "`int` is a type, not a value. To convert a value, write static_cast<int>(value)."
    );
    assert_eq!(
        syntax("[i](j)"),
        "A lambda (`[](…) { … }`) can't be used in a slot: a slot is one value. Use a function block instead."
    );
    assert_eq!(
        syntax("i :: j"),
        "`::` belongs inside a name: a slot holds `std::sqrt` or `Color::red` as one name, typed without \
         spaces."
    );
    assert_eq!(
        syntax("i = 1"),
        "`=` changes a variable, which an expression can't do. Use a 'set' block to change a variable, or `==` \
         to compare."
    );
    assert_eq!(
        syntax("i++"),
        "`++` changes a variable, which an expression can't do. Use a 'change' block instead."
    );
    assert_eq!(
        syntax("i, j"),
        "A `,` can only separate the values given to a function, as in f(a, b)."
    );
    assert_eq!(
        syntax("i; j"),
        "`;` can't be used in an expression: an expression is a single value."
    );
}
