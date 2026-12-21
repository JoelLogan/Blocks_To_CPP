//! The expression slot export, `slot_parse` (docs/plans/m3-contracts/expr-slots.md
//! §2.2): one slot's tokens parsed on their own, without a document, with
//! the analysis's parser and messages ([`b2c_lang::parse_slot`]).
//!
//! The request is read with the loader's strict parser and hand-written
//! readers (as the clipboard arguments are, `args.rs`), and the answer is
//! written by hand: `serde` derives for these shapes would cost more of the
//! module's size budget than the parser itself (ADR-0003). The request comes
//! from the editor but is treated as untrusted: it is bounded before it is
//! parsed, unknown and repeated keys are refused, every `ref` must hold a
//! symbol ID (05 §5.4), and a refusal never repeats the input.

use std::fmt::Write as _;

use b2c_lang::{SlotNode, SlotProblem};
use b2c_model::{Json, Token};

use crate::error::FacadeError;
use crate::json;

/// The longest `slot_parse` request accepted, in bytes (256 KiB). A slot
/// the editor's lexer makes is at most 2,000 characters in 512 tokens, well
/// under this.
pub const MAX_SLOT_REQUEST_BYTES: usize = 256 * 1024;

/// What the request asks to parse.
struct Request {
    tokens: Vec<Token>,
    /// Each `ref` token's display name, in token order; `None` for a
    /// symbol the editor has no name for.
    names: Vec<Option<String>>,
    draft: bool,
}

const EXPECTED: &str =
    "the slot should be {\"tokens\": [<token>, …], \"names\": [<name or null>, …], \"draft\": true or false}";

fn refused(what: &str) -> FacadeError {
    FacadeError::InvalidArguments(format!("{EXPECTED}; {what}"))
}

/// Parses the request.
fn request(text: &str) -> Result<Request, FacadeError> {
    if text.len() > MAX_SLOT_REQUEST_BYTES {
        return Err(refused(&format!(
            "it is longer than {MAX_SLOT_REQUEST_BYTES} bytes"
        )));
    }
    let value = b2c_model::parse_json(text).map_err(|error| {
        FacadeError::InvalidArguments(format!(
            "{EXPECTED} (stopped at line {}, column {})",
            error.line, error.column
        ))
    })?;
    let entries = json::object(&value, &["tokens", "names", "draft"])
        .ok_or_else(|| refused("it is not an object with only these keys"))?;
    let tokens = json::field(entries, "tokens")
        .and_then(|tokens| json::each(tokens, token))
        .ok_or_else(|| refused("tokens is not a list of tokens"))?;
    let names = json::field(entries, "names")
        .and_then(|names| json::each(names, name))
        .ok_or_else(|| refused("names is not a list of texts and nulls"))?;
    let draft = match json::field(entries, "draft") {
        None => false,
        Some(flag) => json::flag(flag).ok_or_else(|| refused("draft is not true or false"))?,
    };
    let refs = tokens
        .iter()
        .filter(|token| matches!(token, Token::Ref(_)))
        .count();
    if names.len() != refs {
        return Err(refused(&format!(
            "names has {} entries for {refs} references",
            names.len()
        )));
    }
    Ok(Request { tokens, names, draft })
}

/// One token: an object with exactly one key, a token kind, whose value is
/// a text (a symbol ID for `ref`).
fn token(value: &Json) -> Option<Token> {
    let Json::Object(entries) = value else {
        return None;
    };
    let [(kind, inner)] = &**entries else {
        return None;
    };
    if &**kind == "ref" {
        return json::symbol_id(inner).map(Token::Ref);
    }
    let text = String::from(json::text(inner)?);
    Some(match &**kind {
        "num" => Token::Num(text),
        "str" => Token::Str(text),
        "chr" => Token::Chr(text),
        "op" => Token::Op(text),
        "kw" => Token::Kw(text),
        "text" => Token::Text(text),
        _ => return None,
    })
}

/// A display name or `null`.
#[allow(
    clippy::option_option,
    reason = "three cases: a name, null, and a value that is neither"
)]
fn name(value: &Json) -> Option<Option<String>> {
    match value {
        Json::Null => Some(None),
        other => json::text(other).map(|text| Some(String::from(text))),
    }
}

/// `slot_parse`: the answer to a request, or the error envelope's error.
pub(crate) fn slot_parse(text: &str) -> Result<String, FacadeError> {
    let request = request(text)?;
    // A reference's name for a message: the display name the editor passed
    // for its first use.
    let name_of = |sym: &b2c_ir::SymbolId| {
        let mut nth = 0;
        for token in &request.tokens {
            if let Token::Ref(other) = token {
                if other == sym {
                    break;
                }
                nth += 1;
            }
        }
        request.names.get(nth).cloned().flatten()
    };
    let mut out = String::new();
    match b2c_lang::parse_slot(&request.tokens, request.draft, &name_of) {
        Ok(tree) => {
            out.push_str("{\"ok\":true,\"tree\":");
            write_node(&mut out, &tree);
            out.push('}');
        }
        Err(problem) => write_problem(&mut out, &problem),
    }
    Ok(out)
}

/// `{"k": …, "op"?: …, "start": …, "end": …, "kids"?: […]}`. The tree has
/// at most `MAX_EXPR_DEPTH` levels, so the recursion is bounded.
fn write_node(out: &mut String, node: &SlotNode) {
    let _ = write!(out, "{{\"k\":\"{}\"", node.kind);
    if let Some(op) = node.op {
        let _ = write!(out, ",\"op\":\"{op}\"");
    }
    let _ = write!(out, ",\"start\":{},\"end\":{}", node.start, node.end);
    if !node.kids.is_empty() {
        out.push_str(",\"kids\":[");
        for (index, kid) in node.kids.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            write_node(out, kid);
        }
        out.push(']');
    }
    out.push('}');
}

/// `{"ok": false, "code": …, "start": …, "end": …, "message": …}`.
fn write_problem(out: &mut String, problem: &SlotProblem) {
    let message = serde_json::to_string(&problem.message)
        .unwrap_or_else(|_| String::from("\"This expression could not be read.\""));
    let _ = write!(
        out,
        "{{\"ok\":false,\"code\":\"{}\",\"start\":{},\"end\":{},\"message\":{message}}}",
        problem.code, problem.start, problem.end
    );
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)] // tests fail by panicking
mod tests {
    use super::*;

    fn refusal(text: &str) -> String {
        match slot_parse(text) {
            Err(FacadeError::InvalidArguments(message)) => message,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn answers_a_tree_or_a_problem() {
        let tree =
            slot_parse(r#"{"tokens":[{"ref":"sym_a"},{"op":"+"},{"num":"1"}],"names":["a"]}"#).unwrap();
        assert_eq!(
            tree,
            r#"{"ok":true,"tree":{"k":"binary","op":"+","start":0,"end":3,"kids":[{"k":"ref","start":0,"end":1},{"k":"num","start":2,"end":3}]}}"#
        );
        let problem =
            slot_parse(r#"{"tokens":[{"ref":"sym_a"},{"ref":"sym_b"}],"names":["a","b\"c"]}"#).unwrap();
        assert_eq!(
            problem,
            r#"{"ok":false,"code":"B2C-E0440","start":1,"end":2,"message":"`b\"c` can't follow the value before it. Is an operator such as + or == missing?"}"#
        );
        let unknown = slot_parse(r#"{"tokens":[{"num":"1"},{"ref":"sym_b"}],"names":[null]}"#).unwrap();
        assert!(unknown.contains("\"an unknown name can't follow"), "{unknown}");
        let draft = slot_parse(r#"{"tokens":[{"num":"1"}],"names":[],"draft":true}"#).unwrap();
        assert!(
            draft.starts_with(r#"{"ok":false,"code":"B2C-E0441","start":0,"end":1,"#),
            "{draft}"
        );
        let empty = slot_parse(r#"{"tokens":[],"names":[]}"#).unwrap();
        assert!(
            empty.starts_with(r#"{"ok":false,"code":"B2C-E0440","start":0,"end":0,"#),
            "{empty}"
        );
    }

    #[test]
    fn refuses_malformed_requests_without_repeating_them() {
        let secret = "sym_\u{202e}x";
        for (text, needle) in [
            (String::from("[]"), "not an object"),
            (String::from(r#"{"tokens":[],"names":[],"x":1}"#), "not an object"),
            (String::from(r#"{"names":[]}"#), "tokens is not"),
            (String::from(r#"{"tokens":[]}"#), "names is not"),
            (
                format!(r#"{{"tokens":[{{"ref":"{secret}"}}],"names":["a"]}}"#),
                "tokens is not",
            ),
            (
                format!(r#"{{"tokens":[{{"{secret}":"x"}}],"names":[]}}"#),
                "tokens is not",
            ),
            (
                String::from(r#"{"tokens":[{"num":"1","op":"+"}],"names":[]}"#),
                "tokens is not",
            ),
            (
                String::from(r#"{"tokens":[{"num":1}],"names":[]}"#),
                "tokens is not",
            ),
            (String::from(r#"{"tokens":[],"names":[1]}"#), "names is not"),
            (
                String::from(r#"{"tokens":[],"names":["a"]}"#),
                "1 entries for 0 references",
            ),
            (
                String::from(r#"{"tokens":[],"names":[],"draft":1}"#),
                "draft is not",
            ),
            (
                String::from(r#"{"tokens":[],"tokens":[],"names":[]}"#),
                "stopped at line 1",
            ),
            (String::from("{"), "stopped at line 1"),
            (" ".repeat(MAX_SLOT_REQUEST_BYTES + 1), "longer than"),
        ] {
            let message = refusal(&text);
            assert!(message.contains(needle), "{text}: {message}");
            assert!(!message.contains(secret), "{message}");
            assert!(message.starts_with(EXPECTED), "{message}");
        }
    }
}
