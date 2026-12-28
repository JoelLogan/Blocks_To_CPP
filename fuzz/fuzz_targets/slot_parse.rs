//! Fuzzes `slot_parse`, the editor's export that parses one expression slot
//! on its own (docs/plans/m3-contracts/expr-slots.md §2.2, §2.7), with
//! arbitrary text as its request. It must never panic or overflow the stack,
//! and must answer deterministically with compact JSON of one of three
//! forms: a tree whose nodes cover token ranges inside each other within the
//! depth limit, a problem with a slot code and a token range inside the
//! list, or the `invalidArguments` envelope, whose message is one of the
//! export's fixed forms and so never repeats the request.

#![no_main]

use b2c_model::limits::MAX_EXPR_DEPTH;
use libfuzzer_sys::fuzz_target;
use serde::Deserialize;
use serde_json::Value;

/// What every refusal starts with (`b2c-core-wasm/src/error.rs` and `slot.rs`).
const EXPECTED: &str = "the arguments are not valid: the slot should be {\"tokens\": [<token>, …], \"names\": [<name or null>, …], \"draft\": true or false}";

/// The fixed reasons after `EXPECTED; `.
const REASONS: [&str; 4] = [
    "it is not an object with only these keys",
    "tokens is not a list of tokens",
    "names is not a list of texts and nulls",
    "draft is not true or false",
];

/// Whether `text` is one or more ASCII digits.
fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Whether a refusal's message is one of the export's fixed forms: only
/// numbers vary, so nothing of the request is repeated.
fn fixed_form(message: &str) -> bool {
    let Some(rest) = message.strip_prefix(EXPECTED) else {
        return false;
    };
    if let Some(position) = rest
        .strip_prefix(" (stopped at line ")
        .and_then(|r| r.strip_suffix(')'))
    {
        return position
            .split_once(", column ")
            .is_some_and(|(line, column)| digits(line) && digits(column));
    }
    let Some(reason) = rest.strip_prefix("; ") else {
        return false;
    };
    if REASONS.contains(&reason) {
        return true;
    }
    if let Some(bytes) = reason
        .strip_prefix("it is longer than ")
        .and_then(|r| r.strip_suffix(" bytes"))
    {
        return digits(bytes);
    }
    reason
        .strip_prefix("names has ")
        .and_then(|r| r.strip_suffix(" references"))
        .and_then(|r| r.split_once(" entries for "))
        .is_some_and(|(names, refs)| digits(names) && digits(refs))
}

/// Checks a node and its kids, and returns the depth of its subtree.
fn check_node(node: &Value, start: u64, end: u64) -> usize {
    let from = node["start"].as_u64().expect("start");
    let to = node["end"].as_u64().expect("end");
    assert!(start <= from && from < to && to <= end, "{node}");
    let kind = node["k"].as_str().expect("kind");
    let kids = node
        .get("kids")
        .map_or(&[][..], |kids| kids.as_array().expect("kids").as_slice());
    // The kinds of expr-slots.md §2.2 with their kids, and whether each has an `op`.
    let (count_ok, op) = match kind {
        "num" | "str" | "chr" | "bool" | "ref" => (kids.is_empty(), Some(false)),
        "unary" => (kids.len() == 1, Some(true)),
        "binary" | "index" => (kids.len() == 2, Some(kind == "binary")),
        "cond" => (kids.len() == 3, Some(false)),
        "member" => (kids.len() == 1, Some(false)),
        // A cast names its type when it is one of the four basic types.
        "cast" => (kids.len() == 1, None),
        "method" => (!kids.is_empty(), Some(true)),
        "lib" => (true, Some(true)),
        "call" | "list" => (true, Some(false)),
        _ => panic!("{kind}"),
    };
    assert!(count_ok, "{node}");
    if let Some(op) = op {
        assert_eq!(node.get("op").is_some(), op, "{node}");
    }
    1 + kids
        .iter()
        .map(|kid| check_node(kid, from, to))
        .max()
        .unwrap_or(0)
}

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let output = b2c_core_wasm::slot_parse(&text);
    assert_eq!(output, b2c_core_wasm::slot_parse(&text), "not deterministic");
    assert!(!output.contains('\n'), "not compact");
    let mut reader = serde_json::Deserializer::from_str(&output);
    reader.disable_recursion_limit();
    let answer = Value::deserialize(&mut reader).expect("JSON");
    if let Some(error) = answer.get("error") {
        assert_eq!(error["kind"], "invalidArguments");
        let message = error["message"].as_str().expect("message");
        // The message names what was expected, never the request.
        assert!(fixed_form(message), "{message}");
        return;
    }
    // A well-formed request: count its tokens to bound the ranges.
    let request: Value = serde_json::from_str(&text).expect("a request it accepted is JSON");
    let tokens = request["tokens"].as_array().expect("tokens").len() as u64;
    if answer["ok"] == true {
        let tree = &answer["tree"];
        assert_eq!(
            (tree["start"].as_u64(), tree["end"].as_u64()),
            (Some(0), Some(tokens))
        );
        assert!(check_node(tree, 0, tokens) <= MAX_EXPR_DEPTH + 1);
        assert_ne!(request.get("draft"), Some(&Value::Bool(true)), "a draft parsed");
    } else {
        assert_eq!(answer["ok"], false);
        let code = answer["code"].as_str().expect("code");
        assert!(
            ["B2C-E0440", "B2C-E0441", "B2C-E0442", "B2C-E0443", "B2C-E0445"].contains(&code),
            "{code}"
        );
        let start = answer["start"].as_u64().expect("start");
        let end = answer["end"].as_u64().expect("end");
        assert!(start <= end && end <= tokens, "{answer}");
        assert!(!answer["message"].as_str().expect("message").is_empty());
    }
});
