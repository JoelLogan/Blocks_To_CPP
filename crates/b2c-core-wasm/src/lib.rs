//! The compiler core for the editor: a thin `wasm-bindgen` facade over the
//! pure compiler crates (`docs/spec/06-compiler-pipeline.md` §6.13,
//! ADR-0003).
//!
//! The editor runs the same Rust code as the backend and the CLI, compiled
//! to WebAssembly, so the live C++ preview cannot drift from what is built.
//! Every export takes strings or bytes and returns one compact JSON string,
//! and the same functions are callable natively (the tests and native tools
//! use them that way):
//!
//! | Export | Returns |
//! |--------|---------|
//! | [`version`] | `{app, catalog, formatVersion, sourceMapVersion}` |
//! | [`load`] | `{ok, document?, diagnostics}`: the loaded document (migrated, blocks upgraded, not resolved), in canonical key order |
//! | [`canonical`] | `{ok, text?, hash?, textHash?, diagnostics}`: the canonical file text (05 §5.2), the content hash (05 §5.11) and the hash of the text |
//! | [`update`] | `{stage, diagnostics, files, sourceMap, buildable, placeholders, contentHash, blockTypes, symbols, slotTypes, textHash}`: the preview and the hash of the canonical text, from one load |
//! | [`symbols_in_scope`] | `[SymbolInfo, …]` or `null`: what a block may refer to, from the last update's analysis (06 §6.5) |
//! | [`conversion_table`] | `[{from, to, conversion}, …]`: the analyser's conversion rule for every pair of static types (06 §6.6) |
//! | [`clipboard_make`] | `{ok, payload?, text?, diagnostics}`: the clipboard payload of copied blocks and their C++ (05 §5.12) |
//! | [`paste_prepare`] | `{ok, blocks?, unresolved, diagnostics}`: a payload's blocks with fresh IDs and re-bound references |
//! | [`slot_parse`] | `{ok: true, tree}` or `{ok: false, code, start, end, message}`: one expression slot parsed on its own, as the analysis parses it |
//! | [`quick_line`] | `{ok: true, stmt}` or `{ok: false, code, start, end, message}`: one Quick Insert line read as a statement block, its expressions as slots |
//!
//! Diagnostics, generated files, source maps and symbols keep the `b2c-ir`
//! serde shapes, the same as `b2c check --format json`
//! (docs/reference/cli.md) and `@blocks2cpp/ipc-types`. A call with
//! arguments that are not valid for the export itself (not a problem in the
//! project or a payload, which is always reported as diagnostics) returns
//! `{"error": {"kind", "message"}}` instead; see [`FacadeError`].
//!
//! # State
//!
//! [`update`] keeps the analysis of the document it previewed, and
//! [`symbols_in_scope`] answers from it, so opening a dropdown never re-runs
//! the pipeline. The editor asks only after its own update has finished, so
//! the answer is about the document it shows. The clipboard exports use
//! what the editor passes about the document they are given (its applied
//! preview, its scope index's answer at a paste target) when it belongs to
//! that document, else the kept analysis when it does, and otherwise analyse
//! that document and keep that one analysis. Each WebAssembly instance has
//! one such [`Session`]; a fresh instance starts without one.
//!
//! # One load per edit
//!
//! After each edit the editor calls [`update`] alone: the document is loaded
//! and hashed once, and the editor decides whether there are unsaved changes
//! by comparing `textHash` with the saved text's. It asks [`canonical`] for
//! the text itself only to save, build or write a recovery snapshot
//! (06 §6.13).
//!
//! # Rules
//!
//! * **Pure:** no I/O, clock, randomness or threads, like the crates it
//!   wraps; the project bytes and clipboard payloads are untrusted and go
//!   through [`b2c_model::load`] and [`b2c_model::load_clipboard`] with every
//!   limit of 05 §5.6 before anything else. Fresh IDs for pasted blocks come
//!   from a seed the editor takes from `crypto.getRandomValues`.
//! * **Never panics:** every result is handled and nothing is indexed
//!   unchecked. Should the module still trap (a bug), the frontend drops the
//!   instance and starts a new one (`resetCore` in `@blocks2cpp/b2c-core-wasm`).
//! * **No hand-written `unsafe`:** the crate denies `unsafe_code` (instead
//!   of the workspace's `forbid`) only because the `#[wasm_bindgen]`
//!   expansion contains `unsafe` glue.
//!
//! The typed functions behind the exports live in [`facade`], [`Session`]
//! and [`scope`].

pub mod args;
pub mod clipboard;
pub mod compact;
mod cut;
pub mod error;
pub mod facade;
mod json;
pub mod options;
pub mod scope;
mod scope_index;
mod session;
mod slot;
mod tree;
mod wire;

use std::cell::RefCell;

use wasm_bindgen::prelude::wasm_bindgen;

pub use args::{PasteTarget, Reuse, Visible};
pub use clipboard::{NOT_DECLARED, Unresolved};
pub use compact::PREVIEW_SOURCE_MAP_VERSION;
pub use error::{FacadeError, Failure};
pub use facade::{
    APP_VERSION, Canonical, GENERATOR_INCOMPLETE, Loaded, Preview, SOURCE_MAP_VERSION, Stage, Update,
    VersionInfo, canonical_document, load_document, preview_document, text_hash, update_document,
    version_info,
};
pub use options::{IndentWidth, MAX_OPTIONS_BYTES, PreviewOptions};
pub use scope::{ConversionRow, STATIC_TYPES};
pub use scope_index::SCOPE_INDEX_VERSION;
pub use session::{ClipboardMade, Pasted, Session};
pub use slot::MAX_SLOT_REQUEST_BYTES;

thread_local! {
    /// The session of this instance (WebAssembly has one thread; natively,
    /// each thread has its own).
    static SESSION: RefCell<Session> = RefCell::new(Session::new());
}

/// Runs `call` with this thread's session, or returns the internal-error
/// envelope when the session cannot be reached (it is in use by a call that
/// is still running, which the single-threaded editor never does, or the
/// thread is shutting down).
fn with_session(call: impl FnOnce(&mut Session) -> String) -> String {
    let unavailable = || {
        wire::error(&FacadeError::Internal(String::from(
            "the compiler core's state is in use by another call",
        )))
    };
    SESSION
        .try_with(|cell| match cell.try_borrow_mut() {
            Ok(mut session) => call(&mut session),
            Err(_) => unavailable(),
        })
        .unwrap_or_else(|_| unavailable())
}

/// The versions of the app, the catalog, the newest project format and the
/// source map format this core implements:
/// `{"app": "0.1.0", "catalog": "1.3.0", "formatVersion": 2, "sourceMapVersion": 2}`.
#[wasm_bindgen]
pub fn version() -> String {
    wire::version(&version_info())
}

/// Loads untrusted project bytes (stage ①, 05 §5.6) and upgrades its blocks
/// (05 §5.7).
///
/// Returns `{"ok": true, "document": {…}, "diagnostics": [...]}` with the
/// document migrated to the current format and its blocks upgraded (but not
/// resolved against the catalog) in canonical key order, and a `B2C-E0603`
/// for each block that could not be upgraded (left as it was), or
/// `{"ok": false, "diagnostics": [...]}` with the `B2C-E01xx` problems.
#[wasm_bindgen]
pub fn load(bytes: &[u8]) -> String {
    wire::load(&load_document(bytes))
}

/// Loads a document (as JSON text) and returns its canonical serialisation,
/// its content hash and the hash of the text: `{"ok": true, "text": "…",
/// "hash": "<64 hex digits>", "textHash": "<64 hex digits>",
/// "diagnostics": []}`, or `{"ok": false, "diagnostics": [...]}`.
///
/// The text is what a save writes (05 §5.2), the hash the build identity
/// (05 §5.11), and `textHash` the SHA-256 of the text, which the editor's
/// unsaved-changes flag compares ([`text_hash`]).
#[wasm_bindgen]
pub fn canonical(document_json: &str) -> String {
    wire::canonical(&canonical_document(document_json))
}

/// What the editor runs after each edit: loads the document once and runs
/// the whole front half of the pipeline (stages ①–⑦) for the live preview,
/// with the options `{"indentWidth": 2 | 4}`, and keeps the analysis for
/// [`symbols_in_scope`] and the clipboard exports.
///
/// Returns the preview, `{"stage", "diagnostics", "files", "sourceMap",
/// "buildable", "placeholders", "contentHash", "blockTypes", "symbols",
/// "slotTypes"}`, with `"textHash"`: the hash of the document's canonical text, the same as
/// [`canonical`] reports, so the editor knows whether there are unsaved
/// changes without the text itself (`null`, like `contentHash`, when the
/// document does not load).
///
/// Unlike a build, the preview carries on through catalog and analyser
/// errors, so the editor always shows as much C++ as it can; see
/// [`preview_document`] for the exact rules. `symbols` lists every symbol of
/// the program, `blockTypes` the static type of each value block and
/// `slotTypes` that of each expression slot, by block and input. A
/// document that does not load gives stage `load` with the loader's
/// diagnostics and keeps the analysis of the last one that did. Invalid
/// options give `{"error": {"kind": "invalidOptions", …}}` and change
/// nothing.
#[wasm_bindgen]
pub fn update(document_json: &str, options_json: &str) -> String {
    match PreviewOptions::from_json(options_json) {
        Ok(options) => with_session(|session| wire::update(&session.update(document_json, &options))),
        Err(error) => wire::error(&error),
    }
}

/// The symbols a block may refer to, from the analysis of the last
/// [`update`] whose document loaded: a JSON list of `SymbolInfo` (06 §6.5),
/// sorted by name, then ID, or `null` when that analysis has no answer for
/// the block.
///
/// With `input` absent, or the name of a value input, it is what is visible
/// at the block; with the name of one of the block's statement inputs, what
/// is visible at the start of that list (including a loop's counter and a
/// function's parameters). A disabled block in a list or input the analyser
/// reaches answers for its position, like an enabled block there, and every
/// block nested in it answers like it. A parked block (loose, in a loose
/// stack, or nested in one) answers with the parked scope: what is visible
/// at the end of its module's `main` body, or the module's functions alone
/// without one. The answer is `null` when no update has loaded a document
/// yet, and for a block the previewed document does not have (one added
/// since) or that is nested too deeply; an empty list (`[]`) means that
/// nothing is visible there. See [`b2c_lang::Analysis::symbols_in_scope`]
/// for the exact rules.
#[wasm_bindgen]
#[allow(
    clippy::needless_pass_by_value,
    reason = "wasm-bindgen passes an optional string by value"
)]
pub fn symbols_in_scope(block_id: &str, input: Option<String>) -> String {
    with_session(|session| wire::symbols(session.symbols_in_scope(block_id, input.as_deref()).as_deref()))
}

/// The scope index of the last update whose document loaded
/// ([`Session::scope_index`]; the format is in `scope_index.rs`), or `null`
/// before one: what the editor answers the scope query from while the
/// preview runs in its worker (docs/plans/m3-contracts/worker.md §4).
#[wasm_bindgen]
pub fn scope_index() -> String {
    with_session(|session| session.scope_index().unwrap_or_else(|| String::from("null")))
}

/// The analyser's conversion rule ([`b2c_lang::conversion`]) for every
/// pair of static types: a JSON list of
/// `{"from": <type>, "to": <type>, "conversion": "same" | "widening" |
/// "narrowing" | "boolNumber" | "invalid"}`. Only `invalid` is an analyser
/// error; the editor's connection checker refuses exactly those. The rows
/// are every pair of the sample types ([`scope::conversion_table`]).
#[wasm_bindgen]
pub fn conversion_table() -> String {
    wire::conversion_table(&scope::conversion_table())
}

/// Copies blocks of a document (05 §5.12).
///
/// `block_ids_json` is a JSON list of distinct block IDs of the document,
/// in copy order; `options_json` is the preview options,
/// `{"indentWidth": 2 | 4}`, the indent width of the C++ on `text/plain`.
/// `reuse_json` is `null` (absent) or the editor's applied preview,
/// `{"contentHash", "indentWidth", "files", "sourceMap"}` with the files
/// and the compact source map as `update` returned them: when the
/// document's content hash and the indent width equal these, the C++ is cut
/// from them and nothing is analysed; otherwise they are ignored
/// (docs/plans/m3-contracts/worker.md §5).
///
/// Returns `{"ok": true, "payload": "<canonical clipboard JSON>", "text":
/// "<their C++>", "diagnostics": []}`, where `text` is absent when none of
/// the blocks produce code. A document that does not load gives
/// `{"ok": false, "diagnostics": [...]}`; invalid options give
/// `{"error": {"kind": "invalidOptions", …}}`; a malformed list or
/// `reuse_json`, or an ID that is not a block of the document, gives
/// `{"error": {"kind": "invalidArguments", …}}`. See
/// [`Session::clipboard_make`].
#[wasm_bindgen]
#[allow(
    clippy::needless_pass_by_value,
    reason = "wasm-bindgen passes an optional string by value"
)]
pub fn clipboard_make(
    document_json: &str,
    block_ids_json: &str,
    options_json: &str,
    reuse_json: Option<String>,
) -> String {
    let made = || -> Result<String, FacadeError> {
        let ids = args::block_ids(block_ids_json)?;
        let options = PreviewOptions::from_json(options_json)?;
        let reuse = match reuse_json.as_deref() {
            Some(text) => Some(args::reuse(text)?),
            None => None,
        };
        Ok(with_session(|session| {
            wire::clipboard_made(&session.clipboard_make(document_json, &ids, &options, reuse.as_ref()))
        }))
    };
    made().unwrap_or_else(|error| wire::error(&error))
}

/// Prepares a clipboard payload for pasting (05 §5.12).
///
/// `target_json` is `{"module": <module ID>, "block": <block ID> | null,
/// "input": <input name> | null}`: the module's canvas (`block` null), the
/// start of a block's statement list or one of its value inputs (`input`),
/// or the place directly after a block (`input` null). `seed_hex` is 64 hex
/// digits of fresh randomness (`crypto.getRandomValues`) from which the new
/// IDs are derived.
///
/// Returns `{"ok": true, "blocks": [...], "unresolved": [{"sym", "name"}],
/// "diagnostics": [...]}`: the blocks to insert, in order, with fresh IDs
/// (none used in the document) and references re-bound by qualified name
/// and kind among the symbols visible at the target (on the canvas, and in
/// or after a parked block, the parked scope of 06 §6.5); references that find
/// nothing are listed in `unresolved` with a `B2C-E0201` each. When no
/// visible symbol has the recorded name, a reference whose original symbol
/// is visible at the target with the same kind keeps it, even if it was
/// renamed since the copy; projects that share symbol IDs (copies of one
/// example) therefore bind such references silently, whatever the symbol is
/// called in the target (06 §6.14.11).
///
/// For a canvas target a copied loose stack stays one block with a `stack`;
/// for a target in or after a block, the stacked blocks follow their head
/// in `blocks` and no block has a `stack`, so the list can be inserted into
/// the statement list as it is.
///
/// `visible_json` is `null` (absent) or the editor's scope index answer at
/// the target, `{"contentHash", "symbols"}` (its `visibleAt`): when the
/// document's content hash equals `contentHash`, references are bound
/// against these symbols and nothing is analysed; otherwise it is ignored
/// (docs/plans/m3-contracts/worker.md §5). The binding rules are the same
/// either way.
///
/// A payload or document that does not load gives `{"ok": false,
/// "unresolved": [], "diagnostics": [...]}` with the loader's codes; a
/// malformed target, seed or `visible_json`, or a target the document does
/// not have, gives `{"error": {"kind": "invalidArguments", …}}`. See
/// [`Session::paste_prepare`].
#[wasm_bindgen]
#[allow(
    clippy::needless_pass_by_value,
    reason = "wasm-bindgen passes an optional string by value"
)]
pub fn paste_prepare(
    clipboard_text: &str,
    document_json: &str,
    target_json: &str,
    seed_hex: &str,
    visible_json: Option<String>,
) -> String {
    let pasted = || -> Result<String, FacadeError> {
        let target = args::paste_target(target_json)?;
        let seed = args::seed(seed_hex)?;
        let visible = match visible_json.as_deref() {
            Some(text) => Some(args::visible(text)?),
            None => None,
        };
        Ok(with_session(|session| {
            wire::pasted(&session.paste_prepare(
                clipboard_text,
                document_json,
                &target,
                seed,
                visible.as_ref(),
            ))
        }))
    };
    pasted().unwrap_or_else(|error| wire::error(&error))
}

/// Parses one expression slot on its own, without a document, with the
/// analysis's parser and messages (docs/plans/m3-contracts/expr-slots.md
/// §2.2; [`b2c_lang::parse_slot`]): what the editor's slot field asks on
/// every keystroke, so a syntax error is underlined before the analysis has
/// answered. It needs no session.
///
/// `request_json` is `{"tokens": [<token>, …], "names": [<name> | null, …],
/// "draft": true | false}`: the slot's tokens as a project file stores them
/// (05 §5.4), each `ref` token's display name in token order (`null` when
/// the editor has none), for the messages, and whether the slot is a draft
/// (absent: `false`). At most [`MAX_SLOT_REQUEST_BYTES`] bytes.
///
/// Returns `{"ok": true, "tree": <node>}`, where a node is `{"k", "op"?,
/// "start", "end", "kids"?}`: its kind (`num`, `str`, `chr`, `bool`, `ref`,
/// `call`, `unary`, `binary` or `cond`), a `unary` or `binary` node's
/// operator in its C++ spelling, the token range it covers, and its
/// operands (a call's arguments; the condition and both values of a
/// `cond`). Or `{"ok": false, "code", "start", "end", "message"}`: the first
/// problem, with the code, token range and message the analysis gives for
/// the same tokens (`B2C-E0440` to `B2C-E0443`); a draft that parses is
/// `B2C-E0441` over the whole slot. A request that is not of this form
/// gives `{"error": {"kind": "invalidArguments", …}}`, which never repeats
/// it.
#[wasm_bindgen]
pub fn slot_parse(request_json: &str) -> String {
    slot::slot_parse(request_json).unwrap_or_else(|error| wire::error(&error))
}

/// Reads one Quick Insert line as the statement block it stands for
/// (docs/plans/m3-contracts/expr-slots.md §2.4; [`b2c_lang::parse_line`]),
/// each of its expressions checked by the slot parser, so a line's errors
/// are the slots'. It needs no session.
///
/// `request_json` is `{"tokens": [<token>, …], "names": [<name> | null, …],
/// "std": true | false}`: the line as the editor's lexer made it, in the
/// form of a slot's tokens (05 §5.4), each `ref` token's display name in
/// token order, and whether unqualified standard names are visible where
/// the block goes (absent: `false`). At most [`MAX_SLOT_REQUEST_BYTES`]
/// bytes.
///
/// Returns `{"ok": true, "stmt": {"block", "fields"?, "refs"?, "declare"?,
/// "slots"?, "extra"?}}`: the catalog block, its dropdown, checkbox and type
/// values by field, the token index of the `ref` each reference field names,
/// each declaration's new name, each value input's slot as a token range
/// `[start, end]` of the line (`ITEM0`, `ITEM1`, … for a repeated input),
/// and the count of its repeated input. Or `{"ok": false, "code", "start",
/// "end", "message"}`: why the line gives no block, with the token range
/// to mark. A request that is not of this form gives `{"error": {"kind":
/// "invalidArguments", …}}`, which never repeats it.
#[wasm_bindgen]
pub fn quick_line(request_json: &str) -> String {
    slot::quick_line(request_json).unwrap_or_else(|error| wire::error(&error))
}
