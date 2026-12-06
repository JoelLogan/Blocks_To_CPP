//! Integration tests for b2c-codegen: snapshots of the generated C++ (each
//! one also compiled with g++), the support helpers at run time, encoder round
//! trips, an expression oracle, source maps, determinism and robustness.

// Test code: unwrap/expect/panic and printing to stderr are fine here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr)]

mod builder;
mod collections;
mod determinism;
mod examples;
mod gxx;
mod oracle;
mod robustness;
mod roundtrip;
mod runtime;
mod snapshots;
mod source_map;
mod std_names;
mod text_plus;
mod types;

use std::collections::BTreeSet;

use b2c_codegen::{CodegenOptions, generate};
use b2c_ir::layout::Layout;
use b2c_ir::sast::Program;
use b2c_ir::source_map::GeneratedProject;
use b2c_ir::spelling::DirectiveSource;
use b2c_ir::standard_headers::StandardHeaders;

/// Options with a fixed app version, so snapshots do not change with releases.
pub(crate) fn options(project: &str) -> CodegenOptions {
    CodegenOptions {
        project_name: project.to_owned(),
        app_version: String::from("1.0.0"),
        ..CodegenOptions::default()
    }
}

/// All files of a project as one text (one file: just its contents).
pub(crate) fn render(project: &GeneratedProject) -> String {
    if let [file] = project.files.as_slice() {
        return file.contents.clone();
    }
    project
        .files
        .iter()
        .map(|f| format!("==> {} <==\n{}", f.path, f.contents))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Checks the layout rules every generated file follows.
pub(crate) fn assert_style(project: &GeneratedProject) {
    for file in &project.files {
        let text = &file.contents;
        assert!(
            text.ends_with('\n') && !text.ends_with("\n\n"),
            "{}: must end with exactly one newline",
            file.path
        );
        assert!(
            !text.contains("\n\n\n"),
            "{}: at most one empty line in a row",
            file.path
        );
        assert!(!text.contains('\r'), "{}: only \\n line endings", file.path);
        for (index, line) in text.lines().enumerate() {
            assert_eq!(
                line,
                line.trim_end(),
                "{}:{}: trailing whitespace",
                file.path,
                index + 1
            );
        }
    }
}

/// Generates a program, checks the layout rules, the source map's basic
/// invariants and the analyser's answer to which `.cpp` files include a
/// standard header, and returns the result.
pub(crate) fn generate_checked(program: &Program, options: &CodegenOptions) -> GeneratedProject {
    let project = generate(program, options);
    assert_style(&project);
    source_map::assert_well_formed(&project);
    assert_standard_headers(program, &project);
    project
}

/// Checks `b2c_ir::standard_headers` against the generated files: the
/// `.cpp` of a module includes a standard header, itself, through
/// `b2c_support.hpp` or through a project header, directly or not (06
/// §6.14.3 rule 2), exactly when it says so or a file block names a
/// standard sub-namespace, not counting the `<cstddef>` a *use namespace
/// std* block adds to a file with none. The analyser
/// counts `std` as nominated by Textbook style, and code generation writes
/// its directive, by that answer, so a disagreement between the two would
/// show here.
pub(crate) fn assert_standard_headers(program: &Program, project: &GeneratedProject) {
    let fits = program.layout.modules.len() == program.modules.len()
        && program
            .layout
            .modules
            .iter()
            .zip(&program.modules)
            .all(|(files, module)| files.module == module.id);
    let flat;
    let layout = if fits {
        &program.layout
    } else {
        flat = Layout::flat(&program.modules, &program.symbols);
        &flat
    };
    let headers = StandardHeaders::of(&program.modules, &program.symbols, layout, program.standard);
    let file = |path: &str| project.files.iter().find(|file| file.path == path);
    for (m, files) in layout.modules.iter().enumerate() {
        let mut includes = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut queue = vec![format!("{}.cpp", files.stem.as_str())];
        while let Some(path) = queue.pop() {
            if !seen.insert(path.clone()) {
                continue;
            }
            for line in file(&path)
                .map(|found| found.contents.lines())
                .into_iter()
                .flatten()
            {
                if let Some(rest) = line.strip_prefix("#include <") {
                    includes.insert(format!("<{rest}"));
                } else if let Some(rest) = line.strip_prefix("#include \"") {
                    queue.push(rest.trim_end_matches('"').to_owned());
                }
            }
        }
        let directives = program.spellings.directives.get(&files.module);
        let block = directives
            .is_some_and(|found| matches!(found.std, Some(DirectiveSource::Block(_))) || found.std_here);
        // The `<cstddef>` a block adds to a file with no standard header does
        // not count; the header of a standard sub-namespace a file block
        // names does, which the analyser adds to what the Semantic AST needs.
        let standard = includes.iter().any(|header| !block || header != "<cstddef>");
        let sub = directives.is_some_and(|found| !found.sub.is_empty());
        assert_eq!(
            headers.source(layout, m) || sub,
            standard,
            "{}.cpp includes {includes:?}",
            files.stem.as_str()
        );
        if let Some(found) = directives {
            assert_eq!(found.standard_header, standard, "{}.cpp", files.stem.as_str());
        }
    }
}
