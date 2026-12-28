//! Fuzzes `quick_line`, the editor's export that reads one Quick Insert line
//! as the statement block it stands for (docs/plans/m3-contracts/expr-slots.md
//! §2.4, §2.7), with arbitrary text as its request. It must never panic or
//! overflow the stack, and must answer deterministically with compact JSON
//! of one of three forms: a statement of a known block whose slots are token
//! ranges inside the line and whose reference fields name `ref` tokens, a
//! problem with a known code and a token range inside the line, or the
//! `invalidArguments` envelope, whose message is one of the export's fixed
//! forms and so never repeats the request.

#![no_main]

use libfuzzer_sys::fuzz_target;
use serde_json::Value;

/// What every refusal starts with (`b2c-core-wasm/src/error.rs` and `slot.rs`).
const EXPECTED: &str = "the arguments are not valid: the line should be {\"tokens\": [<token>, …], \"names\": [<name or null>, …], \"std\": true or false}";

/// The fixed reasons after `EXPECTED; `.
const REASONS: [&str; 4] = [
    "it is not an object with only these keys",
    "tokens is not a list of tokens",
    "names is not a list of texts and nulls",
    "std is not true or false",
];

/// The blocks a line can give (expr-slots.md §2.4's table).
const BLOCKS: [&str; 22] = [
    "var.declare",
    "var.set",
    "type.set_field",
    "coll.set_item",
    "var.change",
    "io.print",
    "control.if",
    "control.while",
    "control.repeat",
    "control.for_range",
    "coll.for_each",
    "coll.for_each_pair",
    "func.return",
    "control.break",
    "control.continue",
    "func.call_stmt",
    "coll.add",
    "coll.clear",
    "coll.remove_at",
    "coll.remove_value",
    "coll.remove_next",
    "coll.sort",
];

/// The codes of a refusal.
const CODES: [&str; 7] = [
    "B2C-E0220",
    "B2C-E0440",
    "B2C-E0441",
    "B2C-E0442",
    "B2C-E0443",
    "B2C-E0444",
    "B2C-E0445",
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

/// Checks a statement against the request's tokens.
fn check_stmt(stmt: &Value, tokens: &[Value]) {
    let block = stmt["block"].as_str().expect("block");
    assert!(BLOCKS.contains(&block), "{block}");
    let len = tokens.len() as u64;
    let mut repeated = 0;
    if let Some(slots) = stmt.get("slots") {
        for (input, range) in slots.as_object().expect("slots") {
            let start = range[0].as_u64().expect("start");
            let end = range[1].as_u64().expect("end");
            assert!(start < end && end <= len, "{input}: {range}");
            if input.ends_with(|c: char| c.is_ascii_digit()) && !input.starts_with("COND") {
                repeated += 1;
            }
        }
    }
    if let Some(refs) = stmt.get("refs") {
        for (field, at) in refs.as_object().expect("refs") {
            let at = usize::try_from(at.as_u64().expect("index")).expect("index");
            assert!(tokens[at].get("ref").is_some(), "{field} at {at}");
        }
    }
    if let Some(declare) = stmt.get("declare") {
        for (field, name) in declare.as_object().expect("declare") {
            let name = name.as_str().expect("name");
            assert!(
                name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') && !name.is_empty(),
                "{field}: {name}"
            );
        }
    }
    if let Some(extra) = stmt.get("extra") {
        let (_, count) = extra.as_object().expect("extra").iter().next().expect("a count");
        assert_eq!(count.as_u64(), Some(repeated), "{stmt}");
    }
}

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let output = b2c_core_wasm::quick_line(&text);
    assert_eq!(output, b2c_core_wasm::quick_line(&text), "not deterministic");
    assert!(!output.contains('\n'), "not compact");
    let answer: Value = serde_json::from_str(&output).expect("JSON");
    if let Some(error) = answer.get("error") {
        assert_eq!(error["kind"], "invalidArguments");
        let message = error["message"].as_str().expect("message");
        // The message names what was expected, never the request.
        assert!(fixed_form(message), "{message}");
        return;
    }
    // A well-formed request: its tokens bound the ranges.
    let request: Value = serde_json::from_str(&text).expect("a request it accepted is JSON");
    let tokens = request["tokens"].as_array().expect("tokens");
    if answer["ok"] == true {
        check_stmt(&answer["stmt"], tokens);
    } else {
        assert_eq!(answer["ok"], false);
        let code = answer["code"].as_str().expect("code");
        assert!(CODES.contains(&code), "{code}");
        let start = answer["start"].as_u64().expect("start");
        let end = answer["end"].as_u64().expect("end");
        assert!(start <= end && end <= tokens.len() as u64, "{answer}");
        assert!(!answer["message"].as_str().expect("message").is_empty());
    }
});
