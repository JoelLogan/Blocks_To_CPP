//! The catalog snapshot cases of `catalog/core/program.toml`, with package
//! C2's arguments of `main` (w2.md §1.9), package S's *use header* and
//! *check at compile time* (§1.6), W3 package N1's *namespace* and *use
//! namespace* (w3-modules.md §2.12), R9a's *use namespace … here* (W3's
//! package S, §1.4) and R9b's *use header of module* (modules.md §7.3).

use serde_json::{Value, json};

use super::{Blocks, Case, X, declaration, nested, only_step, reference, tokens};

/// *use header* with `header`, on the canvas.
fn use_header(b: &Blocks, header: &str) -> Value {
    b.block(
        "program.use_header",
        &json!({ "x": 400, "y": 40, "fields": { "HEADER": header } }),
    )
}

/// *namespace* `geo` on the canvas, holding the function `f` (giving back
/// nothing, with an empty body) in its mouth.
fn namespace_geo(b: &Blocks) -> Value {
    let mut member = b.function("void", &[]);
    if let Some(parts) = member.as_object_mut() {
        parts.remove("x");
        parts.remove("y");
    }
    b.block(
        "program.namespace",
        &json!({
            "x": 400, "y": 40,
            "fields": { "NAME": declaration("s_geo", "geo") },
            "statements": { "DEFINITIONS": [member] },
        }),
    )
}

/// `program.main` alone, `program.exit` in `main` and in a function; *use
/// header* beside an empty `main`, and naming a header a block of the program
/// includes already; *use header of module* naming its own module; *check at
/// compile time* of `true`, and of a constant;
/// *namespace* and the *use namespace* blocks ([`namespace_cases`]).
pub(super) fn cases(b: &Blocks) -> Vec<Case> {
    vec![
        Case::new("program.main", "alone", vec![b.main(&[])]),
        Case::variant(
            "program.main",
            "args",
            "with arguments, named args, printing how many there are",
            vec![b.block(
                "program.main",
                &json!({
                    "x": 40, "y": 40,
                    "fields": { "ARGS": true, "ARGV": declaration("s_args", "args") },
                    "statements": { "BODY": [b.print(&nested(&b.block(
                        "coll.length",
                        &json!({ "fields": { "LIST": reference("s_args") } }),
                    )))] },
                }),
            )],
        ),
        only_step(b, "program.exit"),
        Case::variant(
            "program.exit",
            "in-function",
            "the body of the void function f (std::exit), next to an empty main",
            vec![b.main(&[]), b.function("void", &[b.plain("program.exit")])],
        ),
        Case::new(
            "program.use_header",
            "next to an empty main, as the toolbox gives it (<cmath>)",
            vec![
                b.main(&[]),
                b.block("program.use_header", &json!({ "x": 400, "y": 40 })),
            ],
        ),
        Case::variant(
            "program.use_header",
            "merged",
            "<iostream> and <cmath> next to a main that prints 2.5 rounded (math.fn as the toolbox gives it): \
             each header is included once",
            vec![
                use_header(b, "<iostream>"),
                b.main(&[b.print(&nested(&b.plain("math.fn")))]),
                use_header(b, "<cmath>"),
            ],
        ),
        // The toolbox's choice in a project of one module is the module
        // itself, which has no header (modules.md §7.3); a project of
        // several is built and run in `use_module.rs`.
        Case::new(
            "program.use_module",
            "next to an empty main, naming its own module, the project's only one: nothing is included",
            vec![
                b.main(&[]),
                b.block(
                    "program.use_module",
                    &json!({ "x": 400, "y": 40, "fields": { "MODULE": "mod_main" } }),
                ),
            ],
        ),
        only_step(b, "program.check"),
        Case::variant(
            "program.check",
            "constant",
            "after the constant x (an int, 3), checking that x × 2 = 6 with a quoted message",
            vec![b.main(&[
                {
                    let mut constant = b.create_x(&json!({ "CONST": true }));
                    constant["inputs"] = json!({ "VALUE": tokens(&json!([{ "num": "3" }])) });
                    constant
                },
                b.block(
                    "program.check",
                    &json!({
                        "fields": { "MESSAGE": "x is \"three\"" },
                        "inputs": { "COND": tokens(&json!([
                            reference(X), { "op": "*" }, { "num": "2" }, { "op": "==" }, { "num": "6" }
                        ])) },
                    }),
                ),
            ])],
        ),
    ]
    .into_iter()
    .chain(namespace_cases(b))
    .collect()
}

/// *namespace* holding a function and *use namespace* as the toolbox gives
/// it, each beside an empty `main`, and naming `std::chrono` before a
/// *wait*; *use namespace … here* as the toolbox gives it, and naming
/// `std::this_thread` before a *wait*.
fn namespace_cases(b: &Blocks) -> Vec<Case> {
    vec![
        Case::new(
            "program.namespace",
            "geo, holding the void function f with an empty body, next to an empty main",
            vec![b.main(&[]), namespace_geo(b)],
        ),
        Case::new(
            "program.use_namespace",
            "next to an empty main, as the toolbox gives it (::std)",
            vec![
                b.main(&[]),
                b.block("program.use_namespace", &json!({ "x": 400, "y": 40 })),
            ],
        ),
        Case::variant(
            "program.use_namespace",
            "chrono",
            "std::chrono, next to a main whose only step is wait as the toolbox gives it",
            vec![
                b.main(&[b.plain("control.wait")]),
                b.block(
                    "program.use_namespace",
                    &json!({ "x": 400, "y": 40, "fields": { "NS": "::std::chrono" } }),
                ),
            ],
        ),
        only_step(b, "program.use_namespace_here"),
        Case::variant(
            "program.use_namespace_here",
            "this-thread",
            "std::this_thread, the first step of main, before wait as the toolbox gives it",
            vec![b.main(&[
                b.block(
                    "program.use_namespace_here",
                    &json!({ "fields": { "NS": "::std::this_thread" } }),
                ),
                b.plain("control.wait"),
            ])],
        ),
    ]
}
