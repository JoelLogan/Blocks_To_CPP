//! The scope index's lookup as the editor's `ScopeIndex` does it
//! (`packages/b2c-core-wasm/src/scopeIndex.ts`), over the JSON of
//! `scope_index()` and the update's `symbols` alone: the reference the
//! scope index and the clipboard's `visible_json` are checked against.

use std::collections::{BTreeSet, HashMap};

use serde_json::Value;

/// The index's lookup: what the editor's `ScopeIndex` does with it.
pub(crate) struct Lookup {
    index: Value,
    /// The update's symbols.
    symbols: Vec<Value>,
    blocks: HashMap<String, Value>,
    members: HashMap<i64, Vec<i64>>,
}

impl Lookup {
    pub(crate) fn new(index: Value, update: &Value) -> Self {
        let blocks = index["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| (entry[0].as_str().unwrap().to_owned(), entry.clone()))
            .collect();
        let members = index["members"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                let list: Vec<i64> = entry
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|n| n.as_i64().unwrap())
                    .collect();
                (list[0], list[1..].to_vec())
            })
            .collect();
        Self {
            index,
            symbols: update["symbols"].as_array().unwrap().clone(),
            blocks,
            members,
        }
    }

    fn numbers(&self, key: &str) -> Vec<i64> {
        self.index[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_i64().unwrap())
            .collect()
    }

    /// The index of the own name of the name at `index` (the last part of
    /// `geo::count`), or -1 when `names` lacks it, as no trail node has it.
    fn own_name(&self, index: i64) -> i64 {
        let names = self.index["names"].as_array().unwrap();
        let name = names[usize::try_from(index).unwrap()].as_str().unwrap();
        let own = name.rsplit_once("::").map_or(name, |(_, own)| own);
        names
            .iter()
            .position(|n| n.as_str() == Some(own))
            .map_or(-1, |at| i64::try_from(at).unwrap())
    }

    /// The symbols visible at `(node, module)`, sorted as the scope query sorts.
    fn visible(&self, node: i64, module: i64) -> Vec<Value> {
        let trail = self.numbers("trail");
        let mut names = BTreeSet::new();
        let mut found = Vec::new();
        let mut at = node;
        while at >= 0 {
            let i = usize::try_from(at).unwrap();
            let Some(step) = trail.get(i * 3..i * 3 + 3) else {
                break;
            };
            if names.insert(step[1]) && step[2] >= 0 {
                found.push(step[2]);
            }
            at = if step[0] < at { step[0] } else { -1 };
        }
        let mut own = BTreeSet::new();
        if module >= 0
            && let Some(functions) = self.index["functions"].get(usize::try_from(module).unwrap())
        {
            let list: Vec<i64> = functions
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_i64().unwrap())
                .collect();
            for pair in list.chunks(2) {
                own.insert(pair[0]);
                if !names.contains(&self.own_name(pair[0])) && pair[1] >= 0 {
                    found.push(pair[1]);
                }
            }
        }
        // Then the definitions other modules share, unless a name of the
        // trail hides their own name or the module has a definition of their
        // name with their namespaces (`geo::count`).
        for triple in self.numbers("shared").chunks(3) {
            if triple[0] != module
                && !names.contains(&self.own_name(triple[1]))
                && !own.contains(&triple[1])
                && triple[2] >= 0
            {
                found.push(triple[2]);
            }
        }
        let mut out = BTreeSet::new();
        for symbol in found {
            out.insert(symbol);
            out.extend(self.members.get(&symbol).into_iter().flatten().copied());
        }
        // Symbol indexes follow the update's order, which is the answer's.
        out.into_iter()
            .map(|symbol| self.symbols[usize::try_from(symbol).unwrap()].clone())
            .collect()
    }

    pub(crate) fn at(&self, block: &str, input: Option<&str>) -> Option<Vec<Value>> {
        let entry = self.blocks.get(block)?.as_array()?;
        let mut position = (entry[1].as_i64()?, entry[2].as_i64()?);
        if let Some(name) = input {
            for cell in entry[3..].chunks(3) {
                if cell[0].as_str() == Some(name) {
                    position = (cell[1].as_i64()?, cell[2].as_i64()?);
                }
            }
        }
        if position.1 < 0 {
            return None;
        }
        Some(self.visible(position.0, position.1))
    }

    pub(crate) fn after(&self, block: &str) -> Option<Vec<Value>> {
        let mut visible = self.at(block, None)?;
        let created = self.index["created"]
            .as_array()
            .unwrap()
            .iter()
            .find(|pair| pair[0].as_str() == Some(block))
            .map(|pair| self.symbols[usize::try_from(pair[1].as_i64().unwrap()).unwrap()].clone());
        if let Some(own) = created {
            visible.retain(|info| {
                info["name"] != own["name"] || matches!(info["kind"].as_str(), Some("field" | "enumerator"))
            });
            visible.push(own);
            visible.sort_by(|a, b| {
                (a["name"].as_str().unwrap(), a["id"].as_str().unwrap())
                    .cmp(&(b["name"].as_str().unwrap(), b["id"].as_str().unwrap()))
            });
        }
        Some(visible)
    }

    pub(crate) fn parked(&self, module: &str) -> Vec<Value> {
        let modules = self.index["modules"].as_array().unwrap();
        match modules.iter().position(|m| m.as_str() == Some(module)) {
            Some(index) => self.visible(self.numbers("parked")[index], i64::try_from(index).unwrap()),
            None => Vec::new(),
        }
    }
}

/// Every block ID of a document, with the names of its inputs and statement lists.
pub(crate) fn blocks_of(document: &Value) -> Vec<(String, Vec<String>)> {
    let mut found = Vec::new();
    let mut pending: Vec<&Value> = Vec::new();
    for module in document["modules"].as_array().into_iter().flatten() {
        pending.extend(module["workspace"]["blocks"].as_array().into_iter().flatten());
    }
    while let Some(block) = pending.pop() {
        let Some(id) = block["id"].as_str() else {
            continue;
        };
        let mut inputs = Vec::new();
        for key in ["inputs", "statements"] {
            if let Some(map) = block[key].as_object() {
                for (name, value) in map {
                    inputs.push(name.clone());
                    match value {
                        Value::Array(list) => pending.extend(list),
                        Value::Object(_) => pending.extend(value.get("block")),
                        _ => {}
                    }
                }
            }
        }
        pending.extend(block["stack"].as_array().into_iter().flatten());
        found.push((id.to_owned(), inputs));
    }
    found
}

impl Lookup {
    /// `visibleAt` (`visible_at` of `src/scope.rs`): what a paste at the
    /// target binds against. Without a block, the parked scope; with an
    /// input, what is visible there; otherwise after the block. A block
    /// without an answer sees the module's functions and user types, with
    /// their members.
    pub(crate) fn visible_at(&self, module: &str, block: Option<&str>, input: Option<&str>) -> Vec<Value> {
        let Some(block) = block else {
            return self.parked(module);
        };
        let answer = match input {
            Some(_) => self.at(block, input),
            None => self.after(block),
        };
        answer.unwrap_or_else(|| {
            self.symbols
                .iter()
                .filter(|info| {
                    info["module"].as_str() == Some(module)
                        && matches!(
                            info["kind"].as_str(),
                            Some("function" | "struct" | "enum" | "field" | "enumerator")
                        )
                })
                .cloned()
                .collect()
        })
    }
}
