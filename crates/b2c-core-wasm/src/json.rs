//! Small readers over the strict JSON parser of `b2c-model`
//! ([`b2c_model::parse_json`]), for the JSON the editor passes beside a
//! document: the clipboard arguments of docs/plans/m3-contracts/worker.md §5
//! and the preview's compact source map. They are written by hand rather
//! than derived with `serde`, whose code for these types would take the
//! module over its size budget (ADR-0003). The parser has already refused
//! repeated keys; [`object`] refuses keys a form does not have.
//!
//! Each reader gives `None` for a value of the wrong form, so a caller's
//! message says what was expected and never repeats the input.

use b2c_ir::{BlockId, ModuleId, SymbolId};
use b2c_model::Json;

/// The entries of an object, in their order.
pub(crate) type Entries = [(Box<str>, Json)];

/// The entries of `value` when it is an object whose keys are all among
/// `keys`.
pub(crate) fn object<'a>(value: &'a Json, keys: &[&str]) -> Option<&'a Entries> {
    match value {
        Json::Object(entries) if entries.iter().all(|(key, _)| keys.contains(&&**key)) => Some(entries),
        _ => None,
    }
}

/// The value of `key` among `entries`.
pub(crate) fn field<'a>(entries: &'a Entries, key: &str) -> Option<&'a Json> {
    entries
        .iter()
        .find(|(name, _)| &**name == key)
        .map(|(_, value)| value)
}

/// The value of `key` when `value` is an object that has it.
pub(crate) fn get<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    match value {
        Json::Object(entries) => field(entries, key),
        _ => None,
    }
}

/// An optional module ID: `Some(None)` when `key` is absent or `null`,
/// `Some(Some(…))` for a module ID, `None` for anything else.
#[allow(
    clippy::option_option,
    reason = "three cases: absent or null, a module ID, and a value that is not one"
)]
pub(crate) fn maybe_module(entries: &Entries, key: &str) -> Option<Option<ModuleId>> {
    match field(entries, key) {
        None | Some(Json::Null) => Some(None),
        Some(value) => module_id(value).map(Some),
    }
}

/// Every item of an array, when `read` accepts each. (A plain loop: the
/// adapters of `collect::<Option<Vec<_>>>()` cost more code per type.)
pub(crate) fn each<T>(value: &Json, read: fn(&Json) -> Option<T>) -> Option<Vec<T>> {
    let items = list(value)?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(read(item)?);
    }
    Some(out)
}

/// A string.
pub(crate) fn text(value: &Json) -> Option<&str> {
    match value {
        Json::String(text) => Some(text),
        _ => None,
    }
}

/// An array.
pub(crate) fn list(value: &Json) -> Option<&[Json]> {
    match value {
        Json::Array(items) => Some(items),
        _ => None,
    }
}

/// `true` or `false`.
pub(crate) fn flag(value: &Json) -> Option<bool> {
    match value {
        Json::Bool(flag) => Some(*flag),
        _ => None,
    }
}

/// A whole number from 0 to `u64::MAX` (not `1.0`, as with `serde`).
pub(crate) fn whole(value: &Json) -> Option<u64> {
    match value {
        Json::Number(number) => number.as_u64(),
        _ => None,
    }
}

/// A whole number from 0 to `u32::MAX`.
pub(crate) fn number(value: &Json) -> Option<u32> {
    whole(value).and_then(|number| u32::try_from(number).ok())
}

/// A module ID (05 §5.4).
pub(crate) fn module_id(value: &Json) -> Option<ModuleId> {
    ModuleId::new(text(value)?).ok()
}

/// A block ID (05 §5.4).
pub(crate) fn block_id(value: &Json) -> Option<BlockId> {
    BlockId::new(text(value)?).ok()
}

/// A symbol ID (05 §5.4).
pub(crate) fn symbol_id(value: &Json) -> Option<SymbolId> {
    SymbolId::new(text(value)?).ok()
}
