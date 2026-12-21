//! Fuzzes `slot_parse`, the editor's export that parses one expression slot
//! on its own (docs/plans/m3-contracts/expr-slots.md §2.2, §2.7), with
//! arbitrary text as its request. It must never panic or overflow the stack,
//! and must answer deterministically with compact JSON of one of three
//! forms: a tree whose nodes cover token ranges inside each other within the
//! depth limit, a problem with a slot code and a token range inside the
//! list, or the `invalidArguments` envelope, whose message never repeats the
//! request.

#![no_main]

use b2c_model::limits::MAX_EXPR_DEPTH;
use libfuzzer_sys::fuzz_target;
use serde::Deserialize;
use serde_json::Value;

/// Checks a node and its kids, and returns the depth of its subtree.
fn check_node(node: &Value, start: u64, end: u64) -> usize {
    let from = node["start"].as_u64().expect("start");
    let to = node["end"].as_u64().expect("end");
    assert!(start <= from && from < to && to <= end, "{node}");
    let kind = node["k"].as_str().expect("kind");
    assert!(
        ["num", "str", "chr", "bool", "ref", "call", "unary", "binary", "cond"].contains(&kind),
        "{kind}"
    );
    let kids = node.get("kids").map_or(&[][..], |kids| kids.as_array().expect("kids").as_slice());
    let expected = match kind {
        "unary" => Some(1),
        "binary" => Some(2),
        "cond" => Some(3),
        "call" => None,
        _ => Some(0),
    };
    if let Some(count) = expected {
        assert_eq!(kids.len(), count, "{node}");
    }
    assert_eq!(node.get("op").is_some(), matches!(kind, "unary" | "binary"), "{node}");
    1 + kids.iter().map(|kid| check_node(kid, from, to)).max().unwrap_or(0)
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
        assert!(message.contains("the slot should be "), "{message}");
        // The message names what was expected, never the request.
        if text.len() > 16 {
            assert!(!message.contains(&*text), "{message}");
        }
        return;
    }
    // A well-formed request: count its tokens to bound the ranges.
    let request: Value = serde_json::from_str(&text).expect("a request it accepted is JSON");
    let tokens = request["tokens"].as_array().expect("tokens").len() as u64;
    if answer["ok"] == true {
        let tree = &answer["tree"];
        assert_eq!((tree["start"].as_u64(), tree["end"].as_u64()), (Some(0), Some(tokens)));
        assert!(check_node(tree, 0, tokens) <= MAX_EXPR_DEPTH + 1);
        assert_ne!(request.get("draft"), Some(&Value::Bool(true)), "a draft parsed");
    } else {
        assert_eq!(answer["ok"], false);
        let code = answer["code"].as_str().expect("code");
        assert!(["B2C-E0440", "B2C-E0441", "B2C-E0442", "B2C-E0443"].contains(&code), "{code}");
        let start = answer["start"].as_u64().expect("start");
        let end = answer["end"].as_u64().expect("end");
        assert!(start <= end && end <= tokens, "{answer}");
        assert!(!answer["message"].as_str().expect("message").is_empty());
    }
});
