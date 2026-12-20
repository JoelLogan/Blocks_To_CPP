//! Converts the built-in catalog files (`catalog/core/*.toml`) to JSON for
//! the crate to embed (`definitions::CORE_JSON`): `core_catalog` then reads
//! them with `b2c-model`'s JSON parser, so the WebAssembly core carries no
//! TOML parser (its size budget, ADR-0003). The TOML files stay the source;
//! a test checks that the JSON gives the catalog the TOML gives
//! (`definitions::tests::core_json_is_the_toml`).
//!
//! A file that is not valid TOML, or that holds a TOML date or time (which
//! no catalog key takes, and which JSON has no form for), stops the build
//! with the file's name.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

/// The files of `catalog/core/`, in `definitions::CORE_FILES`'s order.
const FILES: [&str; 12] = [
    "collections",
    "control",
    "errors",
    "files",
    "functions",
    "io",
    "logic",
    "math",
    "program",
    "text",
    "types",
    "variables",
];

type Result<T> = std::result::Result<T, String>;

fn main() -> Result<()> {
    let dir = |name: &str| {
        env::var_os(name)
            .map(PathBuf::from)
            .ok_or(format!("{name} is not set"))
    };
    let core = dir("CARGO_MANIFEST_DIR")?.join("../../catalog/core");
    let out = dir("OUT_DIR")?;
    let mut directives = String::from("cargo::rerun-if-changed=build.rs\n");
    let mut table = String::from("[\n");
    for stem in FILES {
        let source = core.join(format!("{stem}.toml"));
        let target = out.join(format!("{stem}.json"));
        fs::write(&target, convert(&source)?).map_err(|error| format!("{}: {error}", target.display()))?;
        // Writing to a String does not fail.
        let _ = writeln!(directives, "cargo::rerun-if-changed={}", source.display());
        let _ = writeln!(
            table,
            "    (\"{stem}.toml\", include_str!(concat!(env!(\"OUT_DIR\"), \"/{stem}.json\"))),"
        );
    }
    table.push_str("]\n");
    let target = out.join("core_files.rs");
    fs::write(&target, table).map_err(|error| format!("{}: {error}", target.display()))?;
    // Cargo reads a build script's directives from its output.
    print!("{directives}");
    Ok(())
}

/// One catalog file as compact JSON.
fn convert(source: &Path) -> Result<String> {
    let text = fs::read_to_string(source).map_err(|error| format!("{}: {error}", source.display()))?;
    let table: toml::Table =
        toml::from_str(&text).map_err(|error| format!("{} is not valid TOML: {error}", source.display()))?;
    let value = json(&toml::Value::Table(table)).map_err(|what| format!("{}: {what}", source.display()))?;
    serde_json::to_string(&value).map_err(|error| format!("{}: {error}", source.display()))
}

/// A TOML value as a JSON value: a string, an integer, a float, a boolean,
/// an array or a table each as the same JSON value.
fn json(value: &toml::Value) -> Result<serde_json::Value> {
    Ok(match value {
        toml::Value::String(text) => serde_json::Value::String(text.clone()),
        toml::Value::Integer(number) => serde_json::Value::from(*number),
        toml::Value::Float(number) => serde_json::Number::from_f64(*number)
            .map(serde_json::Value::Number)
            .ok_or("a float that JSON cannot hold (an infinity or NaN)")?,
        toml::Value::Boolean(flag) => serde_json::Value::Bool(*flag),
        toml::Value::Datetime(_) => return Err("a TOML date or time, which no catalog key takes".into()),
        toml::Value::Array(items) => serde_json::Value::Array(items.iter().map(json).collect::<Result<_>>()?),
        toml::Value::Table(table) => serde_json::Value::Object(
            table
                .iter()
                .map(|(key, item)| Ok((key.clone(), json(item)?)))
                .collect::<Result<_>>()?,
        ),
    })
}
