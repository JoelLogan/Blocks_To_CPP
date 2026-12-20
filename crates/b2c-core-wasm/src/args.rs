//! Strict parsing of the JSON arguments of the clipboard exports: the list
//! of block IDs to copy, the paste target, the ID seed, and what the editor
//! already holds about the document (the applied preview's code for a copy,
//! the scope index's answer for a paste; docs/plans/m3-contracts/worker.md
//! §5).
//!
//! These come from the editor, not from a file, but the facade still treats
//! them as untrusted: every text is bounded before it is parsed, unknown and
//! repeated keys are refused, IDs must follow the ID rules (05 §5.4), and an
//! error message never repeats input that did not pass those rules.

use std::collections::BTreeSet;

use b2c_ir::source_map::{FileKind, GeneratedFile, SourceMap};
use b2c_ir::types::ERROR_JSON;
use b2c_ir::{BlockId, ModuleId, Type, TypeTerm};
use b2c_model::{Json, RefKind};
use serde::Deserialize;

use crate::clipboard::VisibleSymbol;
use crate::compact;
use crate::error::FacadeError;
use crate::json;
use crate::options::IndentWidth;

/// The longest block ID list accepted, in bytes: room for
/// [`b2c_model::limits::MAX_BLOCKS`] IDs of the longest kind, quoted and
/// separated by commas.
pub const MAX_BLOCK_IDS_BYTES: usize = b2c_model::limits::MAX_BLOCKS * (b2c_ir::ids::MAX_ID_LEN + 3) + 2;

/// The longest paste target accepted, in bytes. A real target is well under
/// 200 bytes.
pub const MAX_TARGET_BYTES: usize = 1024;

/// The longest input name accepted in a paste target or a scope query.
/// Catalog input names are short upper-case words (`BODY`, `DO0`, `VALUE`).
pub const MAX_INPUT_NAME_LEN: usize = 64;

/// The length of the ID seed in hex digits (256 bits).
pub const SEED_HEX_LEN: usize = 64;

fn invalid(message: impl Into<String>) -> FacadeError {
    FacadeError::InvalidArguments(message.into())
}

/// Parses the block ID list of `clipboard_make`: a JSON array of distinct
/// block IDs, at most [`b2c_model::limits::MAX_BLOCKS`] of them.
///
/// # Errors
/// [`FacadeError::InvalidArguments`] when the text is too long, is not a
/// JSON array of strings, holds a text that is not a block ID, or repeats an
/// ID.
pub fn block_ids(text: &str) -> Result<Vec<BlockId>, FacadeError> {
    const EXPECTED: &str = "the block IDs should be a JSON list of distinct block IDs";
    if text.len() > MAX_BLOCK_IDS_BYTES {
        return Err(invalid(format!(
            "{EXPECTED}, but the list is longer than {MAX_BLOCK_IDS_BYTES} bytes"
        )));
    }
    let raw: Vec<String> = serde_json::from_str(text).map_err(|error| {
        invalid(format!(
            "{EXPECTED} (stopped at line {}, column {})",
            error.line(),
            error.column()
        ))
    })?;
    if raw.len() > b2c_model::limits::MAX_BLOCKS {
        return Err(invalid(format!(
            "{EXPECTED}, but it has more than {} entries",
            b2c_model::limits::MAX_BLOCKS
        )));
    }
    let mut seen = BTreeSet::new();
    let mut ids = Vec::with_capacity(raw.len());
    for (index, text) in raw.iter().enumerate() {
        let id = BlockId::new(text)
            .map_err(|_| invalid(format!("{EXPECTED}; entry {index} is not a block ID")))?;
        if !seen.insert(id.clone()) {
            return Err(invalid(format!("{EXPECTED}; the block {id} is listed twice")));
        }
        ids.push(id);
    }
    Ok(ids)
}

/// Where pasted blocks go (see [`crate::Session::paste_prepare`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteTarget {
    /// The module whose canvas or blocks receive the paste.
    pub module: ModuleId,
    /// The block the paste is relative to; `None` for the module's canvas.
    pub block: Option<BlockId>,
    /// With a block: one of its statement or value inputs, or `None` for
    /// "directly after the block".
    pub input: Option<String>,
}

/// The wire form, `{"module": "…", "block": "…" | null, "input": "…" | null}`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTarget {
    module: String,
    #[serde(default)]
    block: Option<String>,
    #[serde(default)]
    input: Option<String>,
}

/// Parses a paste target.
///
/// # Errors
/// [`FacadeError::InvalidArguments`] when the text is longer than
/// [`MAX_TARGET_BYTES`], is not an object with only the keys `module`,
/// `block` and `input` (each at most once), when `module` or `block` is not
/// an ID, when `input` is given without a block, or when `input` is not an
/// input name (1 to [`MAX_INPUT_NAME_LEN`] characters from `A`–`Z`, `a`–`z`,
/// `0`–`9` and `_`).
pub fn paste_target(text: &str) -> Result<PasteTarget, FacadeError> {
    const EXPECTED: &str = "the paste target should be {\"module\": <module ID>, \"block\": <block ID> or null, \"input\": <input name> or null}";
    if text.len() > MAX_TARGET_BYTES {
        return Err(invalid(format!(
            "{EXPECTED}, but it is longer than {MAX_TARGET_BYTES} bytes"
        )));
    }
    let wire: WireTarget = serde_json::from_str(text).map_err(|error| {
        invalid(format!(
            "{EXPECTED} (stopped at line {}, column {})",
            error.line(),
            error.column()
        ))
    })?;
    let module =
        ModuleId::new(&wire.module).map_err(|_| invalid(format!("{EXPECTED}; module is not an ID")))?;
    let block = wire
        .block
        .as_deref()
        .map(BlockId::new)
        .transpose()
        .map_err(|_| invalid(format!("{EXPECTED}; block is not an ID")))?;
    let input = wire.input;
    if let Some(name) = &input {
        if block.is_none() {
            return Err(invalid(format!("{EXPECTED}; an input needs a block")));
        }
        if !is_input_name(name) {
            return Err(invalid(format!("{EXPECTED}; input is not an input name")));
        }
    }
    Ok(PasteTarget { module, block, input })
}

/// Whether a text can be an input name: 1 to [`MAX_INPUT_NAME_LEN`]
/// characters from `A`–`Z`, `a`–`z`, `0`–`9` and `_`.
pub fn is_input_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_INPUT_NAME_LEN
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Parses the ID seed: exactly [`SEED_HEX_LEN`] hex digits (either case),
/// 256 bits that the editor takes from `crypto.getRandomValues`.
///
/// # Errors
/// [`FacadeError::InvalidArguments`] for any other text.
pub fn seed(text: &str) -> Result<[u8; 32], FacadeError> {
    let refuse = || {
        invalid(format!(
            "the seed should be {SEED_HEX_LEN} hex digits (256 random bits)"
        ))
    };
    hash(text).ok_or_else(refuse)
}

/// The longest `reuse_json` or `visible_json` accepted, in bytes: three
/// times the largest project file ([`b2c_model::limits::MAX_FILE_BYTES`]),
/// the most UTF-8 a JavaScript string of that many code units can take.
/// The editor passes neither when its text is longer than that many code
/// units, and the core then analyses the document itself.
pub const MAX_KNOWN_BYTES: usize = 3 * b2c_model::limits::MAX_FILE_BYTES;

/// What the editor's applied preview holds, for `clipboard_make`: the
/// document's content hash, the indent width its code was generated with,
/// and its files and source map. A copy of a document with that content
/// hash at that indent width cuts its text from these and analyses nothing
/// (see [`crate::Session::clipboard_make`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reuse {
    /// The content hash of the previewed document (05 §5.11).
    pub content_hash: [u8; 32],
    /// The indent width of its code.
    pub indent_width: IndentWidth,
    /// The preview's generated files.
    pub files: Vec<GeneratedFile>,
    /// The preview's source map, read from its compact form.
    pub source_map: SourceMap,
}

/// What the scope index answers at a paste target, for `paste_prepare`:
/// the content hash of the document it was made for and the symbols
/// visible there (its `visibleAt`). A paste into a document with that
/// content hash binds against these symbols and analyses nothing (see
/// [`crate::Session::paste_prepare`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visible {
    /// The content hash of the indexed document (05 §5.11).
    pub content_hash: [u8; 32],
    /// What binding reads of the symbols visible at the target.
    pub(crate) symbols: Vec<VisibleSymbol>,
}

impl Visible {
    /// How many symbols are visible at the target.
    pub fn len(&self) -> usize {
        self.symbols.len()
    }

    /// Whether no symbol is visible at the target.
    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }
}

/// Parses the applied preview's code for a copy (`reuse_json`):
/// `{"contentHash": <64 hex digits>, "indentWidth": 2 | 4, "files":
/// [<generated file>, …], "sourceMap": <compact source map, version 2>}`,
/// the files and the source map as the preview has them. It is read with
/// the loader's strict parser and hand-written readers (`crate::json`), not
/// `serde` derives, to keep the module within its size budget.
///
/// # Errors
/// [`FacadeError::InvalidArguments`] when the text is longer than
/// [`MAX_KNOWN_BYTES`] or is not JSON (a key repeated in an object
/// included), is not an object with exactly these keys, the content hash is
/// not 64 hex digits, the indent width is not 2 or 4, a file is not a
/// generated file (`{"path", "kind": "source" | "header", "module"?,
/// "contents"}` and no other key), or the source map is not a well-formed
/// compact map of version 2 (another version, a key it does not have, a
/// range list that is not a multiple of seven numbers, an index out of
/// range). Ranges that do not fit the files are not an error: the cut skips
/// them.
pub fn reuse(text: &str) -> Result<Reuse, FacadeError> {
    const EXPECTED: &str = "the preview to reuse should be {\"contentHash\": <64 hex digits>, \"indentWidth\": 2 or 4, \"files\": [...], \"sourceMap\": <compact source map>}";
    let refuse = |what: &str| refusal(EXPECTED, what);
    let (value, content_hash) = known(
        text,
        EXPECTED,
        &["contentHash", "indentWidth", "files", "sourceMap"],
    )?;
    let field = |key: &str| json::get(&value, key);
    let indent_width = field("indentWidth")
        .and_then(json::whole)
        .and_then(IndentWidth::from_spaces)
        .ok_or_else(|| refuse("indentWidth must be 2 or 4"))?;
    let files = field("files")
        .and_then(|files| json::each(files, generated_file))
        .ok_or_else(|| refuse("files is not a list of generated files"))?;
    let source_map = field("sourceMap")
        .and_then(compact::read)
        .ok_or_else(|| refuse("sourceMap is not a compact source map of version 2"))?;
    Ok(Reuse {
        content_hash,
        indent_width,
        files,
        source_map,
    })
}

/// A generated file as the preview has it: `{"path", "kind": "source" |
/// "header", "module"?: <module ID> | null, "contents"}`.
fn generated_file(value: &Json) -> Option<GeneratedFile> {
    let entries = json::object(value, &["path", "kind", "module", "contents"])?;
    Some(GeneratedFile {
        path: json::text(json::field(entries, "path")?)?.to_owned(),
        kind: match json::text(json::field(entries, "kind")?)? {
            "source" => FileKind::Source,
            "header" => FileKind::Header,
            _ => return None,
        },
        module: json::maybe_module(entries, "module")?,
        contents: json::text(json::field(entries, "contents")?)?.to_owned(),
    })
}

/// Parses the scope index's answer at a paste target (`visible_json`):
/// `{"contentHash": <64 hex digits>, "symbols": [<SymbolInfo>, …]}`. Each
/// symbol is checked against the form of `SymbolInfo` (06 §6.5) and kept
/// only with what binding reads ([`VisibleSymbol`]); like `reuse_json`, it
/// is read without `serde` derives.
///
/// # Errors
/// [`FacadeError::InvalidArguments`] when the text is longer than
/// [`MAX_KNOWN_BYTES`] or is not JSON (a key repeated in an object
/// included), is not an object with exactly these keys, the content hash is
/// not 64 hex digits, or a symbol is not a `SymbolInfo`: a key its kind does
/// not have or a missing one, an ID that does not follow the ID rules, or a
/// type that is not one.
pub fn visible(text: &str) -> Result<Visible, FacadeError> {
    const EXPECTED: &str = "the symbols visible at the paste target should be {\"contentHash\": <64 hex digits>, \"symbols\": [...]}";
    let (value, content_hash) = known(text, EXPECTED, &["contentHash", "symbols"])?;
    let symbols = json::get(&value, "symbols")
        .and_then(|symbols| json::each(symbols, symbol))
        .ok_or_else(|| refusal(EXPECTED, "symbols is not a list of symbols"))?;
    Ok(Visible {
        content_hash,
        symbols,
    })
}

/// The keys of every `SymbolInfo`, whatever its kind.
const SYMBOL_KEYS: [&str; 7] = ["id", "name", "kind", "type", "module", "declBlock", "shared"];

/// A `SymbolInfo` (06 §6.5), checked in full and kept with what binding
/// reads.
fn symbol(value: &Json) -> Option<VisibleSymbol> {
    let Json::Object(entries) = value else {
        return None;
    };
    let get = |key: &str| json::field(entries, key);
    let kind = json::text(get("kind")?)?;
    // The keys of the kind, and the kind a payload names it by.
    let (own, ref_kind): (&[&str], Option<RefKind>) = match kind {
        "variable" | "global" => (&["isConst"], Some(RefKind::Variable)),
        "parameter" => (&["mode"], Some(RefKind::Parameter)),
        "loopVariable" => (&[], Some(RefKind::LoopVariable)),
        "function" => (&["params", "returns", "optional"], Some(RefKind::Function)),
        "struct" => (&["fields", "comparable", "printable"], Some(RefKind::Struct)),
        "field" => (&["owner"], Some(RefKind::Field)),
        "enum" => (&["values"], Some(RefKind::Enum)),
        "enumerator" => (&["owner"], Some(RefKind::Enumerator)),
        "namespace" => (&["parent"], None),
        _ => return None,
    };
    if !entries
        .iter()
        .all(|(key, _)| SYMBOL_KEYS.contains(&&**key) || own.contains(&&**key))
    {
        return None;
    }
    // Whether the values of the kind's keys have its form.
    let symbols = |key: &str| {
        get(key)
            .and_then(json::list)
            .is_some_and(|ids| ids.iter().all(|id| json::symbol_id(id).is_some()))
    };
    let flag = |key: &str| get(key).and_then(json::flag).is_some();
    let formed = match ref_kind {
        Some(RefKind::Variable) => flag("isConst"),
        Some(RefKind::Parameter) => matches!(
            get("mode").and_then(json::text),
            Some("copy" | "editable" | "read_only")
        ),
        Some(RefKind::Function) => {
            symbols("params")
                && get("returns").is_some_and(is_type)
                && get("optional").is_none_or(|optional| json::whole(optional).is_some())
        }
        Some(RefKind::Struct) => symbols("fields") && flag("comparable") && flag("printable"),
        Some(RefKind::Enum) => symbols("values"),
        None => get("parent")
            .is_none_or(|parent| matches!(parent, Json::Null) || json::symbol_id(parent).is_some()),
        // A loop variable has no keys of its own; a field's or an
        // enumerator's owner is read below.
        _ => true,
    };
    let owner = match ref_kind {
        Some(RefKind::Field | RefKind::Enumerator) => Some(json::symbol_id(get("owner")?)?),
        _ => None,
    };
    if !formed
        || !get("type").is_some_and(is_type)
        || json::block_id(get("declBlock")?).is_none()
        || get("shared").is_some_and(|shared| json::flag(shared).is_none())
    {
        return None;
    }
    Some(VisibleSymbol {
        id: json::symbol_id(get("id")?)?,
        name: json::text(get("name")?)?.to_owned(),
        module: json::module_id(get("module")?)?,
        kind: ref_kind,
        owner,
    })
}

/// Whether `value` is a type in its term form, as `Type`'s `Deserialize`
/// reads it (types.md §3.1): a term of the right shape whose names make a
/// type, or `"error"`.
fn is_type(value: &Json) -> bool {
    match term(value) {
        Some(TypeTerm::Name(name)) if &*name == ERROR_JSON => true,
        Some(term) => Type::from_term(&term).is_ok(),
        None => false,
    }
}

/// A type term: a name, `{"ref": <symbol ID>}`, or a one-key template
/// object whose value is one term or a list of two to [`Type::MAX_NAMES`]
/// terms. The parser bounds the nesting, and so this recursion.
fn term(value: &Json) -> Option<TypeTerm> {
    match value {
        Json::String(name) => TypeTerm::name(name).ok(),
        Json::Object(entries) => {
            let [(key, argument)] = &**entries else {
                return None;
            };
            if &**key == "ref" {
                return json::symbol_id(argument).map(TypeTerm::Ref);
            }
            let arguments = match argument {
                Json::Array(items) if !(2..=Type::MAX_NAMES).contains(&items.len()) => return None,
                Json::Array(_) => json::each(argument, term)?,
                one => vec![term(one)?],
            };
            TypeTerm::app(key, arguments).ok()
        }
        _ => None,
    }
}

/// Parses `reuse_json` or `visible_json` with the loader's strict parser
/// after bounding it: an object with exactly `keys`, one of them
/// `contentHash`, which is returned with the value.
fn known(text: &str, expected: &str, keys: &[&str]) -> Result<(Json, [u8; 32]), FacadeError> {
    if text.len() > MAX_KNOWN_BYTES {
        return Err(invalid(format!(
            "{expected}, but it is longer than {MAX_KNOWN_BYTES} bytes"
        )));
    }
    let value = b2c_model::parse_json(text).map_err(|error| {
        invalid(format!(
            "{expected} (stopped at line {}, column {})",
            error.line, error.column
        ))
    })?;
    if json::object(&value, keys).is_none_or(|entries| entries.len() != keys.len()) {
        return Err(refusal(expected, "it is not an object with exactly these keys"));
    }
    let content_hash = json::get(&value, "contentHash")
        .and_then(json::text)
        .and_then(hash)
        .ok_or_else(|| refusal(expected, "contentHash is not 64 hex digits"))?;
    Ok((value, content_hash))
}

/// The refusal of `reuse_json` or `visible_json`: what was expected and
/// what is wrong, never the input.
fn refusal(expected: &str, what: &str) -> FacadeError {
    invalid(format!("{expected}; {what}"))
}

/// 64 hex digits (either case) as 32 bytes.
fn hash(text: &str) -> Option<[u8; 32]> {
    if text.len() != SEED_HEX_LEN {
        return None;
    }
    let digit = |b: u8| char::from(b).to_digit(16);
    let mut bytes = [0u8; 32];
    for (byte, pair) in bytes.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
        let &[high, low] = pair else {
            return None;
        };
        *byte = u8::try_from(digit(high)? << 4 | digit(low)?).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)] // tests fail by panicking
mod tests {
    use super::*;

    fn refused<T: std::fmt::Debug>(result: Result<T, FacadeError>) -> String {
        match result {
            Err(FacadeError::InvalidArguments(message)) => message,
            other => panic!("expected invalid arguments, got {other:?}"),
        }
    }

    #[test]
    fn block_id_lists() {
        assert_eq!(block_ids("[]").unwrap(), Vec::<BlockId>::new());
        let ids = block_ids(r#"["b1", "blk_X9"]"#).unwrap();
        assert_eq!(
            ids.iter().map(BlockId::as_str).collect::<Vec<_>>(),
            ["b1", "blk_X9"]
        );
        for text in [
            "",
            "{}",
            "null",
            r#"["b1", 2]"#,
            r#"["b-1"]"#,
            r#"[""]"#,
            r#"["b1", "b1"]"#,
            r#"["b1"] x"#,
            &format!("[\"{}\"]", "a".repeat(33)),
        ] {
            let message = refused(block_ids(text));
            assert!(
                message.starts_with("the block IDs should be"),
                "{text}: {message}"
            );
        }
        assert!(refused(block_ids(r#"["b1", "b1"]"#)).contains("b1 is listed twice"));
        // Invalid text is never repeated.
        assert!(!refused(block_ids(r#"["<script>"]"#)).contains("script"));
    }

    #[test]
    fn block_id_lists_are_bounded() {
        let long = format!("[{}]", " ".repeat(MAX_BLOCK_IDS_BYTES));
        assert!(refused(block_ids(&long)).contains("longer than"));
        let too_many = format!("[{}]", vec!["\"b\""; b2c_model::limits::MAX_BLOCKS + 1].join(","));
        assert!(too_many.len() <= MAX_BLOCK_IDS_BYTES);
        assert!(refused(block_ids(&too_many)).contains("more than 100000 entries"));
    }

    #[test]
    fn paste_targets() {
        let target = paste_target(r#"{"module": "mod_main", "block": "b005", "input": "BODY"}"#).unwrap();
        assert_eq!(target.module.as_str(), "mod_main");
        assert_eq!(target.block.as_ref().map(BlockId::as_str), Some("b005"));
        assert_eq!(target.input.as_deref(), Some("BODY"));
        let canvas = paste_target(r#"{"module": "m", "block": null, "input": null}"#).unwrap();
        assert_eq!(canvas.block, None);
        assert_eq!(canvas.input, None);
        let short = paste_target(r#"{"module": "m"}"#).unwrap();
        assert_eq!(short, canvas);
        for text in [
            "",
            "[]",
            "{}",
            r#"{"module": 1}"#,
            r#"{"module": "m-1"}"#,
            r#"{"module": "m", "block": "b x"}"#,
            r#"{"module": "m", "input": "BODY"}"#,
            r#"{"module": "m", "block": "b", "input": ""}"#,
            r#"{"module": "m", "block": "b", "input": "BO DY"}"#,
            r#"{"module": "m", "module": "n"}"#,
            r#"{"module": "m", "extra": true}"#,
            r#"{"module": "m", "__proto__": {}}"#,
        ] {
            let message = refused(paste_target(text));
            assert!(
                message.starts_with("the paste target should be"),
                "{text}: {message}"
            );
        }
        let long = format!(r#"{{"module": "m"{}}}"#, " ".repeat(MAX_TARGET_BYTES));
        assert!(refused(paste_target(&long)).contains("longer than 1024 bytes"));
        let name = "A".repeat(MAX_INPUT_NAME_LEN + 1);
        assert!(
            refused(paste_target(&format!(
                r#"{{"module": "m", "block": "b", "input": "{name}"}}"#
            )))
            .contains("not an input name")
        );
    }

    #[test]
    fn input_names() {
        assert!(is_input_name("BODY"));
        assert!(is_input_name("DO0"));
        assert!(is_input_name(&"A".repeat(MAX_INPUT_NAME_LEN)));
        assert!(!is_input_name(""));
        assert!(!is_input_name(&"A".repeat(MAX_INPUT_NAME_LEN + 1)));
        assert!(!is_input_name("A-B"));
        assert!(!is_input_name("É"));
    }

    #[test]
    fn reused_previews() {
        let hash = "Ab".repeat(32);
        let text = format!(
            r#"{{"contentHash": "{hash}", "indentWidth": 2,
                "files": [{{"path": "main.cpp", "kind": "source", "contents": "int x;\n"}}],
                "sourceMap": {{"version": 2, "modules": ["m"], "blocks": ["b1"], "parts": [{{"kind": "whole"}}],
                              "files": [{{"path": "main.cpp", "ranges": [1, 1, 1, 7, 0, 0, 0]}}]}}}}"#
        );
        let reuse = reuse(&text).unwrap();
        assert_eq!(reuse.content_hash, [0xab; 32]);
        assert_eq!(reuse.indent_width, IndentWidth::Two);
        assert_eq!(reuse.files.len(), 1);
        assert_eq!(reuse.source_map.files[0].ranges[0].block.as_str(), "b1");
        for bad in [
            String::new(),
            String::from("null"),
            text.replace(&hash, "ab"),
            text.replace("\"indentWidth\": 2", "\"indentWidth\": 8"),
            text.replace("\"source\"", "\"script\""),
            text.replace("\"version\": 2", "\"version\": 1"),
            text.replace("0, 0, 0]", "0, 0]"),
            text.replace("0, 0, 0]", "0, 1, 0]"),
            text.replace("\"indentWidth\"", "\"extra\": 1, \"indentWidth\""),
            text.replace("\"indentWidth\": 2,", ""),
            // A repeated key, and unknown or missing keys at every level.
            text.replace("\"indentWidth\": 2,", "\"indentWidth\": 2, \"indentWidth\": 2,"),
            text.replace("\"kind\": \"source\"", "\"kind\": \"source\", \"extra\": 1"),
            text.replace("\"kind\": \"source\",", ""),
            text.replace("\"version\": 2,", "\"version\": 2, \"extra\": 1,"),
            text.replace(
                "\"path\": \"main.cpp\", \"ranges\"",
                "\"path\": \"main.cpp\", \"extra\": 1, \"ranges\"",
            ),
            text.replace("{\"kind\": \"whole\"}", "{\"kind\": \"whole\", \"name\": \"X\"}"),
            text.replace("{\"kind\": \"whole\"}", "{\"kind\": \"all\"}"),
            // Not IDs, not numbers.
            text.replace("[\"m\"]", "[\"m-1\"]"),
            text.replace("[\"b1\"]", "[\"\"]"),
            text.replace("1, 1, 1, 7", "1, 1, 1.5, 7"),
            text.replace("1, 1, 1, 7", "1, -1, 1, 7"),
            text.replace("\"indentWidth\": 2", "\"indentWidth\": 2.0"),
            text.replace("\"contents\": \"int x;\\n\"", "\"contents\": 1"),
            text.replace(
                "\"kind\": \"source\"",
                "\"kind\": \"source\", \"module\": \"m n\"",
            ),
        ] {
            let message = refused(super::reuse(&bad));
            assert!(
                message.starts_with("the preview to reuse should be"),
                "{bad}: {message}"
            );
            assert!(!message.contains("main.cpp"), "{message}");
        }
        let long = format!("{text}{}", " ".repeat(MAX_KNOWN_BYTES));
        assert!(refused(super::reuse(&long)).contains("longer than"));
        // An optional module, absent or null, and every kind of part.
        let with_module = text
            .replace("\"kind\": \"source\"", "\"kind\": \"header\", \"module\": \"m\"")
            .replace(
                "\"path\": \"main.cpp\", \"ranges\"",
                "\"path\": \"main.cpp\", \"module\": null, \"ranges\"",
            )
            .replace(
                "[{\"kind\": \"whole\"}]",
                r#"[{"kind": "whole"}, {"kind": "field", "name": "N"}, {"kind": "input", "name": "I"},
                   {"kind": "tokens", "input": "E", "start": 1, "end": 3}]"#,
            )
            .replace("0, 0, 0]", "0, 0, 0, 2, 1, 2, 3, 0, 0, 3]");
        let reuse = super::reuse(&with_module).unwrap();
        assert_eq!(reuse.files[0].kind, FileKind::Header);
        assert_eq!(reuse.files[0].module.as_ref().map(ModuleId::as_str), Some("m"));
        assert_eq!(reuse.source_map.files[0].module, None);
        assert_eq!(
            reuse.source_map.files[0].ranges[1].part,
            b2c_ir::Part::Tokens {
                input: String::from("E"),
                start: 1,
                end: 3,
            }
        );
        // A syntax error says where, not what.
        let message = refused(super::reuse("{\"contentHash\": \"<script>"));
        assert!(message.contains("stopped at line 1, column"), "{message}");
        assert!(!message.contains("script"), "{message}");
    }

    /// One `SymbolInfo` of each kind, as the core writes them.
    fn symbols_of_every_kind() -> Vec<serde_json::Value> {
        use b2c_ir::sast::PassMode;
        use b2c_ir::{SymbolId, SymbolInfo, SymbolInfoKind};
        let id = |text: &str| SymbolId::new(text).unwrap();
        let info = |name: &str, kind: SymbolInfoKind, ty: Type| SymbolInfo {
            id: id(&format!("s_{name}")),
            name: name.to_owned(),
            kind,
            ty,
            module: ModuleId::new("mod_main").unwrap(),
            decl_block: BlockId::new("b1").unwrap(),
            shared: name == "area",
        };
        let vector =
            Type::from_term(&TypeTerm::app("std::vector", vec![TypeTerm::name("int").unwrap()]).unwrap())
                .unwrap();
        [
            info("x", SymbolInfoKind::Variable { is_const: true }, vector),
            info(
                "n",
                SymbolInfoKind::Parameter {
                    mode: PassMode::ReadOnly,
                },
                Type::Int,
            ),
            info("i", SymbolInfoKind::LoopVariable, Type::Int),
            info("count", SymbolInfoKind::Global { is_const: false }, Type::Error),
            info(
                "area",
                SymbolInfoKind::Function {
                    params: vec![id("s_n")],
                    returns: Type::Int,
                    optional: 1,
                },
                Type::Int,
            ),
            info(
                "Shape",
                SymbolInfoKind::Struct {
                    fields: vec![id("s_width")],
                    comparable: true,
                    printable: false,
                },
                Type::Int,
            ),
            info("width", SymbolInfoKind::Field { owner: id("s_Shape") }, Type::Int),
            info(
                "Colour",
                SymbolInfoKind::Enum {
                    values: vec![id("s_Red")],
                },
                Type::Int,
            ),
            info(
                "Red",
                SymbolInfoKind::Enumerator {
                    owner: id("s_Colour"),
                },
                Type::Int,
            ),
            info(
                "geo",
                SymbolInfoKind::Namespace {
                    parent: Some(id("s_top")),
                },
                Type::Int,
            ),
            info("top", SymbolInfoKind::Namespace { parent: None }, Type::Int),
        ]
        .iter()
        .map(|info| serde_json::to_value(info).unwrap())
        .collect()
    }

    #[test]
    fn every_kind_of_symbol_is_read_as_serde_reads_it() {
        let hash = "0".repeat(64);
        let symbols = symbols_of_every_kind();
        let text = serde_json::json!({"contentHash": hash, "symbols": symbols}).to_string();
        let visible = visible(&text).unwrap();
        let kinds: Vec<_> = visible.symbols.iter().map(|symbol| symbol.kind).collect();
        assert_eq!(
            kinds,
            [
                Some(RefKind::Variable),
                Some(RefKind::Parameter),
                Some(RefKind::LoopVariable),
                Some(RefKind::Variable),
                Some(RefKind::Function),
                Some(RefKind::Struct),
                Some(RefKind::Field),
                Some(RefKind::Enum),
                Some(RefKind::Enumerator),
                None,
                None,
            ]
        );
        assert_eq!(
            visible.symbols[6].owner.as_ref().map(b2c_ir::SymbolId::as_str),
            Some("s_Shape")
        );
        assert_eq!(
            visible.symbols[8].owner.as_ref().map(b2c_ir::SymbolId::as_str),
            Some("s_Colour")
        );
        assert_eq!(
            visible
                .symbols
                .iter()
                .filter(|symbol| symbol.owner.is_some())
                .count(),
            2
        );
        assert_eq!(visible.symbols[4].module.as_str(), "mod_main");
        // Each symbol changed in one way: refused here exactly when serde's
        // `SymbolInfo` refuses it, or has a key that `SymbolInfo` does not
        // write (which serde would ignore).
        let edits: [(&str, serde_json::Value); 12] = [
            ("extra", serde_json::json!(1)),
            ("id", serde_json::json!("s-1")),
            ("name", serde_json::json!(1)),
            ("type", serde_json::json!("string")),
            ("type", serde_json::json!({"std::vector": ["int"]})),
            ("type", serde_json::json!({"ref": "s x"})),
            ("module", serde_json::json!(null)),
            ("declBlock", serde_json::json!("")),
            ("shared", serde_json::json!("yes")),
            ("kind", serde_json::json!("constant")),
            ("isConst", serde_json::json!(true)),
            ("owner", serde_json::json!("s_other")),
        ];
        for symbol in &symbols {
            for (key, value) in &edits {
                let mut changed = symbol.clone();
                changed[*key] = value.clone();
                let one = serde_json::json!({"contentHash": hash, "symbols": [changed]}).to_string();
                let lean = super::visible(&one);
                let full: Result<b2c_ir::SymbolInfo, _> = serde_json::from_value(changed.clone());
                if *key == "extra" || (full.is_ok() && symbol.get(*key).is_none()) {
                    assert!(lean.is_err(), "{changed}");
                } else {
                    assert_eq!(lean.is_ok(), full.is_ok(), "{changed}");
                }
            }
            for key in symbol.as_object().unwrap().keys() {
                let mut without = symbol.clone();
                without.as_object_mut().unwrap().remove(key);
                let one = serde_json::json!({"contentHash": hash, "symbols": [without]}).to_string();
                let full: Result<b2c_ir::SymbolInfo, _> = serde_json::from_value(without.clone());
                assert_eq!(super::visible(&one).is_ok(), full.is_ok(), "{without}");
            }
        }
    }

    #[test]
    fn visible_symbols() {
        let hash = "0".repeat(64);
        let text = format!(
            r#"{{"contentHash": "{hash}", "symbols": [{{"id": "s_x", "name": "x", "kind": "variable", "isConst": false,
                 "type": "int", "module": "m", "declBlock": "b1"}}]}}"#
        );
        let visible = visible(&text).unwrap();
        assert_eq!(visible.content_hash, [0; 32]);
        assert_eq!(visible.symbols[0].name, "x");
        assert_eq!(visible.symbols[0].kind, Some(RefKind::Variable));
        for bad in [
            String::from("[]"),
            text.replace(&hash, &"g".repeat(64)),
            text.replace("\"variable\"", "\"nothing\""),
            text.replace("\"symbols\"", "\"extra\": 1, \"symbols\""),
            text.replace("\"symbols\"", "\"symbols\": [], \"symbols\""),
            text.replace("\"name\": \"x\"", "\"name\": \"x\", \"name\": \"y\""),
            format!(r#"{{"contentHash": "{hash}"}}"#),
        ] {
            let message = refused(super::visible(&bad));
            assert!(
                message.starts_with("the symbols visible at the paste target should be"),
                "{bad}: {message}"
            );
        }
    }

    #[test]
    fn seeds() {
        let text = "00ff10Ab".repeat(8);
        let seed = seed(&text).unwrap();
        assert_eq!(seed[..4], [0x00, 0xff, 0x10, 0xab]);
        assert_eq!(seed[28..], [0x00, 0xff, 0x10, 0xab]);
        for bad in [
            String::new(),
            "0".repeat(63),
            "0".repeat(65),
            format!("{}g", "0".repeat(63)),
            format!("{}é", "0".repeat(62)),
            " ".repeat(64),
        ] {
            assert!(refused(super::seed(&bad)).contains("64 hex digits"), "{bad:?}");
        }
    }
}
