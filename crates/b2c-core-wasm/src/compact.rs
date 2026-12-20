//! The preview's compact source map (M3-5, docs/plans/m3-contracts/w5-performance.md §4.1):
//! the same ranges as [`SourceMap`] (06 §6.9), in numbers instead of one object per range, so
//! that the editor parses an answer of a few hundred thousand characters in a fraction of the
//! time. Only the preview's JSON has this form: the IR's map, what a build writes and what
//! `cut.rs` reads keep the form of version 1.
//!
//! Version 2:
//!
//! ```json
//! {"version": 2, "modules": ["mod_main", …], "blocks": ["b001", …],
//!  "parts": [{"kind": "whole"}, …],
//!  "files": [{"path": "main.cpp", "module"?: "mod_main",
//!             "ranges": [startLine, startColumn, endLine, endColumn, module, block, part, …]}]}
//! ```
//!
//! Seven numbers per range, in the IR's order; `module`, `block` and `part` are indexes into the
//! lists above, which hold each module ID, block ID and part once, in first use. A file's
//! `module` key is there only when the IR's file has one (ADR-0019).

use std::collections::HashMap;

use b2c_ir::diag::Part;
use b2c_ir::source_map::{FileMap, MappedRange, Position, SourceMap};
use b2c_ir::{BlockId, ModuleId};
use b2c_model::Json;
use serde::{Serialize, Serializer};

use crate::json;

/// The version of the compact form.
pub const PREVIEW_SOURCE_MAP_VERSION: u32 = 2;

/// Numbers per range.
const STRIDE: usize = 7;

/// The compact form as it is written (it is read by [`read`]).
#[derive(Serialize)]
struct Compact {
    version: u32,
    modules: Vec<ModuleId>,
    blocks: Vec<BlockId>,
    parts: Vec<Part>,
    files: Vec<CompactFile>,
}

#[derive(Serialize)]
struct CompactFile {
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    module: Option<ModuleId>,
    ranges: Vec<u32>,
}

/// Interns values in first use.
struct Table<T> {
    list: Vec<T>,
    seen: HashMap<T, u32>,
}

impl<T: Clone + Eq + std::hash::Hash> Table<T> {
    fn new() -> Self {
        Self {
            list: Vec::new(),
            seen: HashMap::new(),
        }
    }

    fn of(&mut self, value: &T) -> u32 {
        if let Some(&index) = self.seen.get(value) {
            return index;
        }
        let index = u32::try_from(self.list.len()).unwrap_or(u32::MAX);
        self.list.push(value.clone());
        self.seen.insert(value.clone(), index);
        index
    }
}

fn compact(map: &SourceMap) -> Compact {
    let mut modules = Table::new();
    let mut blocks = Table::new();
    let mut parts: Table<Part> = Table::new();
    let files = map
        .files
        .iter()
        .map(|file| {
            let mut ranges = Vec::with_capacity(file.ranges.len() * STRIDE);
            for range in &file.ranges {
                ranges.extend([
                    range.start.line,
                    range.start.column,
                    range.end.line,
                    range.end.column,
                    modules.of(&range.module),
                    blocks.of(&range.block),
                    parts.of(&range.part),
                ]);
            }
            CompactFile {
                path: file.path.clone(),
                module: file.module.clone(),
                ranges,
            }
        })
        .collect();
    Compact {
        version: PREVIEW_SOURCE_MAP_VERSION,
        modules: modules.list,
        blocks: blocks.list,
        parts: parts.list,
        files,
    }
}

/// Serialises the preview's source map in the compact form (`serialize_with` of
/// [`crate::Preview::source_map`]); `None` stays `null`.
///
/// # Errors
/// The serializer's.
#[allow(
    clippy::ref_option,
    reason = "serde's serialize_with passes the field by reference"
)]
pub(crate) fn serialize<S: Serializer>(map: &Option<SourceMap>, serializer: S) -> Result<S::Ok, S::Error> {
    map.as_ref().map(compact).serialize(serializer)
}

/// Reads the compact form back into the IR's map, for tests and for any reader that wants the
/// form of version 1; `None` for anything that is not a well-formed compact map of this version
/// (see [`read`]).
pub fn expand(json: &str) -> Option<SourceMap> {
    read(&b2c_model::parse_json(json).ok()?)
}

/// Reads a compact map from its parsed JSON (also as part of the clipboard's `reuse_json`,
/// `crate::args::reuse`), with hand-written readers rather than `serde` derives, which would
/// add their code to the module (docs/plans/m3-contracts/worker.md §5). `None` for anything
/// that is not a well-formed compact map of this version: another version, a key the form
/// does not have or a missing one, a range list that is not a multiple of seven numbers, an
/// index out of range, an ID that does not follow the ID rules, or a part that is not one.
pub(crate) fn read<'a>(value: &'a Json) -> Option<SourceMap> {
    let map = json::object(value, &["version", "modules", "blocks", "parts", "files"])?;
    if json::number(json::field(map, "version")?)? != PREVIEW_SOURCE_MAP_VERSION {
        return None;
    }
    // Each entry of the three lists is checked here and read where a range
    // uses it.
    let modules = json::list(json::field(map, "modules")?)?;
    let blocks = json::list(json::field(map, "blocks")?)?;
    let parts = json::list(json::field(map, "parts")?)?;
    if !(modules.iter().all(|module| json::module_id(module).is_some())
        && blocks.iter().all(|block| json::block_id(block).is_some())
        && parts.iter().all(|value| part(value).is_some()))
    {
        return None;
    }
    let entry = |list: &'a [Json], cell: &Json| list.get(usize::try_from(json::number(cell)?).ok()?);
    let mut files = Vec::new();
    for file in json::list(json::field(map, "files")?)? {
        let file = json::object(file, &["path", "module", "ranges"])?;
        let cells = json::list(json::field(file, "ranges")?)?;
        if cells.len() % STRIDE != 0 {
            return None;
        }
        let mut ranges = Vec::with_capacity(cells.len() / STRIDE);
        for range in cells.chunks_exact(STRIDE) {
            let [
                start_line,
                start_column,
                end_line,
                end_column,
                module,
                block,
                kind,
            ] = range
            else {
                return None;
            };
            ranges.push(MappedRange {
                start: Position {
                    line: json::number(start_line)?,
                    column: json::number(start_column)?,
                },
                end: Position {
                    line: json::number(end_line)?,
                    column: json::number(end_column)?,
                },
                module: json::module_id(entry(modules, module)?)?,
                block: json::block_id(entry(blocks, block)?)?,
                part: part(entry(parts, kind)?)?,
            });
        }
        files.push(FileMap {
            path: json::text(json::field(file, "path")?)?.to_owned(),
            module: json::maybe_module(file, "module")?,
            ranges,
        });
    }
    // The IR's version, which an expanded map is in.
    Some(SourceMap {
        version: crate::facade::SOURCE_MAP_VERSION,
        files,
    })
}

/// A [`Part`] in its JSON form (`{"kind": "whole"}`, `{"kind": "field", "name": …}`,
/// `{"kind": "input", "name": …}`, `{"kind": "tokens", "input": …, "start": …, "end": …}`).
fn part(value: &Json) -> Option<Part> {
    let kind = json::text(json::get(value, "kind")?)?;
    Some(match kind {
        "whole" => {
            json::object(value, &["kind"])?;
            Part::Whole
        }
        "field" | "input" => {
            let name = json::text(json::field(json::object(value, &["kind", "name"])?, "name")?)?.to_owned();
            if kind == "field" {
                Part::Field { name }
            } else {
                Part::Input { name }
            }
        }
        "tokens" => {
            let entries = json::object(value, &["kind", "input", "start", "end"])?;
            Part::Tokens {
                input: json::text(json::field(entries, "input")?)?.to_owned(),
                start: json::number(json::field(entries, "start")?)?,
                end: json::number(json::field(entries, "end")?)?,
            }
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(line: u32, block: &str, part: Part) -> MappedRange {
        MappedRange {
            start: Position { line, column: 1 },
            end: Position { line, column: 9 },
            module: ModuleId::new("mod_main").expect("id"),
            block: BlockId::new(block).expect("id"),
            part,
        }
    }

    #[test]
    fn a_map_survives_the_round_trip() {
        let map = SourceMap {
            version: 1,
            files: vec![
                FileMap {
                    path: String::from("main.cpp"),
                    module: Some(ModuleId::new("mod_main").expect("id")),
                    ranges: vec![
                        range(1, "b1", Part::Whole),
                        range(
                            2,
                            "b2",
                            Part::Field {
                                name: String::from("NAME"),
                            },
                        ),
                        range(3, "b1", Part::Whole),
                    ],
                },
                FileMap {
                    path: String::from("b2c_support.hpp"),
                    module: None,
                    ranges: Vec::new(),
                },
            ],
        };
        let json = serde_json::to_string(&compact(&map)).expect("json");
        assert!(
            json.starts_with(r#"{"version":2,"modules":["mod_main"],"blocks":["b1","b2"]"#),
            "{json}"
        );
        assert!(
            json.contains(r#""ranges":[1,1,1,9,0,0,0,2,1,2,9,0,1,1,3,1,3,9,0,0,0]"#),
            "{json}"
        );
        assert!(!json.contains(r#""path":"b2c_support.hpp","module""#), "{json}");
        assert_eq!(expand(&json), Some(map));
    }

    #[test]
    fn malformed_maps_expand_to_nothing() {
        for json in [
            "",
            "null",
            r#"{"version":1,"modules":[],"blocks":[],"parts":[],"files":[]}"#,
            r#"{"version":2,"modules":[],"blocks":[],"parts":[],"files":[{"path":"a","ranges":[1,2,3]}]}"#,
            r#"{"version":2,"modules":["m"],"blocks":["b"],"parts":[{"kind":"whole"}],"files":[{"path":"a","ranges":[1,1,1,2,0,0,1]}]}"#,
            r#"{"version":2,"modules":["m"],"blocks":["b"],"parts":[{"kind":"whole"}],"files":[{"path":"a","ranges":[1,1,1,2,0,5,0]}]}"#,
        ] {
            assert_eq!(expand(json), None, "{json}");
        }
    }
}
