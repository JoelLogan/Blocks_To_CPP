//! `slot_parse` (docs/plans/m3-contracts/expr-slots.md §2.2): one slot parsed
//! on its own says what the analysis of a document says about the same
//! tokens, and no request makes it panic or nest too deeply.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "tests fail by panicking"
)]

mod common;

use b2c_model::limits::{MAX_EXPR_DEPTH, MAX_EXPR_TOKENS};
use common::{example, update};
use proptest::prelude::*;
use serde_json::{Value, json};

/// `slot_parse`'s answer. A tree may nest deeper than `serde_json`'s
/// default limit of 128 (two levels per node), which JavaScript's
/// `JSON.parse` does not have.
fn slot_parse(request: &Value) -> Value {
    let output = b2c_core_wasm::slot_parse(&request.to_string());
    assert!(!output.contains('\n'), "the output is not compact: {output:.200}");
    let mut reader = serde_json::Deserializer::from_str(&output);
    reader.disable_recursion_limit();
    let value = serde::Deserialize::deserialize(&mut reader)
        .unwrap_or_else(|e| panic!("not JSON ({e}): {output:.200}"));
    reader.end().unwrap();
    value
}

/// Tokens in a compact notation: numbers, `$word` text, the keywords
/// `true`, `false` and `nullptr`, and every other word an operator.
fn tokens(src: &str) -> Vec<Value> {
    src.split_whitespace()
        .map(|word| {
            if word.starts_with(|c: char| c.is_ascii_digit()) {
                json!({"num": word})
            } else if let Some(text) = word.strip_prefix('$') {
                json!({"text": text})
            } else if ["true", "false", "nullptr"].contains(&word) {
                json!({"kw": word})
            } else {
                json!({"op": word})
            }
        })
        .collect()
}

/// The diagnostics of `countdown.b2c` with the slot `FROM` of its loop
/// holding `slot`.
fn analysed(slot: &Value) -> Vec<Value> {
    let mut document: Value = serde_json::from_str(&example("countdown")).unwrap();
    let main = &mut document["modules"][0]["workspace"]["blocks"][0];
    let for_range = &mut main["statements"]["BODY"][0];
    assert_eq!(for_range["type"], "control.for_range");
    for_range["inputs"]["FROM"] = slot.clone();
    let preview = update(&document.to_string(), 4);
    preview["diagnostics"].as_array().unwrap().clone()
}

#[test]
fn every_problem_is_the_analysis_s() {
    let long = vec!["1"; MAX_EXPR_TOKENS / 2 + 1].join(" + ");
    let deep = vec!["1"; MAX_EXPR_DEPTH + 2].join(" + ");
    // A file with more tokens is refused when it loads (`B2C-E0122`), so
    // the analysis never sees one; b2c-lang's tests compare this one.
    let answer = slot_parse(&json!({"tokens": tokens(&long), "names": []}));
    assert_eq!(answer["code"], "B2C-E0442");
    assert!(
        answer["message"]
            .as_str()
            .unwrap()
            .starts_with("This expression is too long (513 parts"),
        "{answer}"
    );
    let cases: [(&str, bool); 15] = [
        (&deep, false),
        ("1 + 1", true),
        ("1 + $foo", false),
        ("1 +", false),
        ("1 +", true),
        ("* 1", false),
        ("1 2", false),
        ("( 1 + 2", false),
        ("1 + 2 )", false),
        ("true ? 2", false),
        ("1 : 2", false),
        ("1 , 2", false),
        ("5 ( 3 )", false),
        ("1 << 2", false),
        ("1 == nullptr", false),
    ];
    for (src, draft) in cases {
        let tokens = tokens(src);
        let answer = slot_parse(&json!({"tokens": tokens, "names": [], "draft": draft}));
        assert_eq!(answer["ok"], false, "{src}");
        let slot = if draft {
            json!({"expr": tokens, "draft": true})
        } else {
            json!({"expr": tokens})
        };
        let diagnostics = analysed(&slot);
        let found: Vec<&Value> = diagnostics
            .iter()
            .filter(|d| d["code"] == answer["code"])
            .collect();
        assert_eq!(found.len(), 1, "{src}: {diagnostics:?}");
        let diagnostic = found[0];
        assert_eq!(diagnostic["message"], answer["message"], "{src}");
        assert_eq!(
            diagnostic["primary"]["part"],
            json!({"kind": "tokens", "input": "FROM", "start": answer["start"], "end": answer["end"]}),
            "{src}"
        );
    }
}

#[test]
fn a_slot_that_parses_gives_its_tree() {
    let answer = slot_parse(&json!({
        "tokens": [{"ref": "s_i"}, {"op": "*"}, {"op": "("}, {"num": "2"}, {"op": "+"}, {"num": "1"}, {"op": ")"}],
        "names": ["i"],
    }));
    assert_eq!(
        answer,
        json!({"ok": true, "tree": {"k": "binary", "op": "*", "start": 0, "end": 7, "kids": [
            {"k": "ref", "start": 0, "end": 1},
            {"k": "binary", "op": "+", "start": 2, "end": 7, "kids": [
                {"k": "num", "start": 3, "end": 4},
                {"k": "num", "start": 5, "end": 6},
            ]},
        ]}})
    );
    assert!(analysed(&json!({"expr": [{"num": "2"}, {"op": "+"}, {"num": "1"}]})).is_empty());
}

/// The deepest node of a tree, counting the root as 1.
fn depth(node: &Value) -> usize {
    1 + node["kids"]
        .as_array()
        .map_or(0, |kids| kids.iter().map(depth).max().unwrap_or(0))
}

fn any_token() -> impl Strategy<Value = Value> {
    const OPS: &[&str] = &[
        "+", "-", "*", "/", "%", "==", "!=", "<", "<=", ">", ">=", "&&", "||", "!", "and", "or", "not", "(",
        ")", ",", "?", ":", "<<", "=", "[", ".", ";", "~",
    ];
    prop_oneof![
        6 => prop::sample::select(OPS).prop_map(|op| json!({"op": op})),
        2 => "[0-9.ex']{1,4}".prop_map(|num| json!({"num": num})),
        1 => ".{0,3}".prop_map(|text| json!({"str": text})),
        1 => ".{0,2}".prop_map(|text| json!({"chr": text})),
        2 => "[a-c]".prop_map(|name| json!({"ref": format!("sym_{name}")})),
        1 => prop::sample::select(&["true", "false", "this", "std::sqrt"][..]).prop_map(|kw| json!({"kw": kw})),
        1 => "[a-z]{0,3}".prop_map(|text| json!({"text": text})),
    ]
}

proptest! {
    #[test]
    fn never_panics_and_answers_within_the_limits(
        tokens in prop::collection::vec(any_token(), 0..80),
        draft: bool,
    ) {
        let refs = tokens.iter().filter(|t| t.get("ref").is_some()).count();
        let names: Vec<Value> = (0..refs).map(|n| if n % 3 == 0 { Value::Null } else { json!("x") }).collect();
        let answer = slot_parse(&json!({"tokens": tokens, "names": names, "draft": draft}));
        if answer["ok"] == true {
            prop_assert!(!draft);
            prop_assert_eq!(&answer["tree"]["start"], &json!(0));
            prop_assert_eq!(&answer["tree"]["end"], &json!(tokens.len()));
            prop_assert!(depth(&answer["tree"]) <= MAX_EXPR_DEPTH + 1);
        } else {
            prop_assert_eq!(&answer["ok"], &json!(false));
            let start = answer["start"].as_u64().unwrap();
            let end = answer["end"].as_u64().unwrap();
            prop_assert!(start <= end && end <= tokens.len() as u64, "{}", answer);
            prop_assert!(answer["code"].as_str().unwrap().starts_with("B2C-E044"));
        }
    }

    #[test]
    fn deep_nesting_is_refused_not_overflowed(depth in 0usize..2_000, open in "[(!-]") {
        let mut tokens: Vec<Value> = (0..depth).map(|_| json!({"op": open})).collect();
        tokens.push(json!({"num": "1"}));
        if open == "(" {
            tokens.extend((0..depth).map(|_| json!({"op": ")"})));
        }
        let answer = slot_parse(&json!({"tokens": tokens, "names": []}));
        prop_assert_eq!(answer["ok"] == true, depth <= MAX_EXPR_DEPTH && tokens.len() <= MAX_EXPR_TOKENS);
    }
}
