//! Records the g++ and linker messages the friendly rules of the editor read
//! (`apps/desktop/src/features/build-run/friendly.ts`, 07 §7.5.3 step 3,
//! w4-editor-tools.md §2.6) from the `g++` on `PATH`, as builds see them:
//! each case is compiled (and linked) as a build compiles a one-unit program,
//! with the *strict* warning level, in the compiler's environment, its
//! messages read from the diagnostics format the toolchain was probed for and
//! turned into diagnostics by [`map_placed`]. What it keeps of each is what
//! the editor gets: the code, severity, source and `raw` text.
//!
//! The recorded file is `apps/desktop/src/features/build-run/fixtures/
//! gcc-<major>-<platform>.json`, which `friendly.test.ts` replays. The test
//! does nothing unless `B2C_FRIENDLY_FIXTURES` is set:
//!
//! * `write` writes the file for the `g++` on `PATH`;
//! * `check` compares the recorded cases with the committed file and, when
//!   they differ (or there is no file for this compiler), prints the file it
//!   would write between two marker lines and fails. CI runs it for each
//!   compiler it has.
//!
//! The build folder's path is replaced by a fixed one of the same shape and
//! the names of g++'s temporary objects (`/tmp/ccAb12Cd.o`) by `ccXXXXXX.o`,
//! so the file does not change from one run to the next, and the notes after
//! the message are left out; every other part of the text is g++'s.

use std::path::Path;

use b2c_ir::sast::CppStandard;
use b2c_ir::source_map::SourceMap;
use b2c_ir::{DiagSource, Diagnostic, Severity};
use b2c_model::{BuildConfiguration, Language, Optimization, WarningLevel};
use b2c_toolchain::command::{BuildInputs, CommandPlan};
use b2c_toolchain::env::{HostEnv, compiler_env};
use b2c_toolchain::flags::ExtraFlags;
use b2c_toolchain::probe::{ProbeOptions, Toolchain, probe};
use b2c_toolchain::target::Platform;
use serde_json::{Value, json};

use super::{MapDirs, map_placed};

/// The start of each case's build folder's name.
const ROOT_PREFIX: &str = "b2c-friendly-";

/// The marker lines around the printed file.
const BEGIN: &str = "----- BEGIN friendly fixture";
const END: &str = "----- END friendly fixture";

/// One program that makes g++ (or the linker) report one message.
struct Case {
    /// Its name in the fixture, which `friendly.test.ts` gives a rule's
    /// expected text.
    name: &'static str,
    /// The diagnostic code recorded (`C:-Wshadow`, `C:error`, `C:link`),
    /// with or without the `=` of an option that takes a level
    /// (`C:-Wimplicit-fallthrough=`, as g++ names it); other messages of the
    /// program are left out.
    code: &'static str,
    standard: CppStandard,
    /// `-O2`: some warnings need the optimiser's analysis.
    optimised: bool,
    /// `-Werror`, as a project that treats warnings as errors builds.
    werror: bool,
    /// Whether a compiler may build the program without the message (the
    /// C++20 `<format>` case, which only GCC 11 and 12 report).
    optional: bool,
    source: &'static str,
}

impl Case {
    const fn new(name: &'static str, code: &'static str, source: &'static str) -> Self {
        Self {
            name,
            code,
            standard: CppStandard::Cpp20,
            optimised: false,
            werror: false,
            optional: false,
            source,
        }
    }

    const fn optimised(mut self) -> Self {
        self.optimised = true;
        self
    }

    const fn werror(mut self) -> Self {
        self.werror = true;
        self
    }

    const fn cpp17(mut self) -> Self {
        self.standard = CppStandard::Cpp17;
        self
    }

    const fn optional(mut self) -> Self {
        self.optional = true;
        self
    }
}

/// Every case, one per rule or per form of a rule's message. A program
/// still running (the linker's `cannot open output file …: Permission
/// denied`) is not here: it needs a running program on Windows.
const CASES: &[Case] = &[
    Case::new(
        "conversion",
        "C:-Wconversion",
        "int main() {\n    long long big = 1;\n    int small = big;\n    return small;\n}\n",
    ),
    Case::new(
        "float-conversion",
        "C:-Wfloat-conversion",
        "int main() {\n    double d = 2.5;\n    int i = d;\n    return i;\n}\n",
    ),
    Case::new(
        "sign-conversion",
        "C:-Wsign-conversion",
        "int main() {\n    int i = -1;\n    unsigned int u = i;\n    return static_cast<int>(u > 0);\n}\n",
    ),
    Case::new(
        "sign-compare",
        "C:-Wsign-compare",
        "#include <vector>\nint main() {\n    std::vector<int> v{1, 2};\n    int n = 1;\n    return n < v.size() ? 0 : 1;\n}\n",
    ),
    Case::new(
        "shadow",
        "C:-Wshadow",
        "int main() {\n    int shadowed = 1;\n    {\n        int shadowed = 2;\n        return shadowed;\n    }\n}\n",
    ),
    Case::new(
        "shadow-as-error",
        "C:-Wshadow",
        "int f(int x) {\n    {\n        int x = 2;\n        return x;\n    }\n}\nint main() {\n    return f(1);\n}\n",
    )
    .werror(),
    Case::new(
        "unused-variable",
        "C:-Wunused-variable",
        "int main() {\n    int unused;\n    return 0;\n}\n",
    ),
    Case::new(
        "unused-but-set-variable",
        "C:-Wunused-but-set-variable",
        "int main() {\n    int set;\n    set = 1;\n    return 0;\n}\n",
    ),
    Case::new(
        "maybe-uninitialized",
        "C:-Wmaybe-uninitialized",
        "#include <cstdlib>\nint main(int argc, char** argv) {\n    int m;\n    if (argc > 1) {\n        m = std::atoi(argv[1]);\n    }\n    return m + 1;\n}\n",
    )
    .optimised(),
    Case::new(
        "uninitialized",
        "C:-Wuninitialized",
        "int main() {\n    int u;\n    return u;\n}\n",
    ),
    Case::new(
        "div-by-zero",
        "C:-Wdiv-by-zero",
        "int main() {\n    int z = 1 / 0;\n    return z;\n}\n",
    ),
    Case::new(
        "overflow",
        "C:-Woverflow",
        "int main() {\n    char c = 300;\n    return c;\n}\n",
    ),
    Case::new(
        "double-promotion",
        "C:-Wdouble-promotion",
        "int main() {\n    float f = 1.5f;\n    double d = f + 1.0;\n    return static_cast<int>(d);\n}\n",
    ),
    Case::new(
        "implicit-fallthrough",
        "C:-Wimplicit-fallthrough",
        "int main(int argc, char**) {\n    int r = 0;\n    switch (argc) {\n    case 1:\n        r = 1;\n    case 2:\n        r = 2;\n        break;\n    default:\n        break;\n    }\n    return r;\n}\n",
    ),
    Case::new(
        "null-dereference",
        "C:-Wnull-dereference",
        "int main() {\n    int* p = nullptr;\n    return *p;\n}\n",
    )
    .optimised(),
    Case::new(
        "missing-header",
        "C:error",
        "#include \"nothere.h\"\nint main() {\n    return 0;\n}\n",
    ),
    Case::new(
        "format-cxx20",
        "C:error",
        "#include <format>\nint main() {\n    return static_cast<int>(std::format(\"{}\", 1).size());\n}\n",
    )
    .optional(),
    Case::new(
        "format-cxx17",
        "C:error",
        "#include <format>\nint main() {\n    return static_cast<int>(std::format(\"{}\", 1).size());\n}\n",
    )
    .cpp17(),
    Case::new(
        "print-unprintable",
        "C:error",
        "#include <iostream>\nstruct Point {\n    int x;\n};\nint main() {\n    std::cout << Point{1};\n}\n",
    ),
    Case::new(
        "undefined-reference",
        "C:link",
        "int f(int);\nint main() {\n    return f(1);\n}\n",
    ),
];

/// The `g++` on `PATH`, probed.
fn gxx_on_path() -> Toolchain {
    let name = if cfg!(windows) { "g++.exe" } else { "g++" };
    let found = std::env::var_os("PATH")
        .and_then(|path| {
            std::env::split_paths(&path)
                .map(|dir| dir.join(name))
                .find(|candidate| candidate.is_file())
        })
        .expect("B2C_FRIENDLY_FIXTURES is set but g++ is not on PATH");
    let path = b2c_toolchain::paths::canonical(&found).unwrap();
    let toolchain = probe(&path, &ProbeOptions::default()).unwrap();
    assert!(toolchain.is_usable(), "{:#?}", toolchain.problems);
    toolchain
}

/// The build folder's stand-in in the fixture.
fn stand_in(platform: Platform) -> &'static str {
    match platform {
        Platform::Linux => "/home/student/.cache/blocks2cpp/build",
        Platform::Windows => "C:\\Users\\student\\AppData\\Local\\Blocks2Cpp\\build",
    }
}

/// `raw` with the build folder replaced by [`stand_in`] (in each spelling
/// g++ and the linker use), g++'s temporary object names fixed, and without
/// its notes: the rules read only the message's first line, and the notes
/// (an overload's dozens of candidates) name the library's own files.
fn normalised(raw: &str, root: &Path, platform: Platform) -> String {
    let shown = root.display().to_string();
    let forward = shown.replace('\\', "/");
    let stand_in = stand_in(platform);
    let mut text = raw.replace(&shown, stand_in);
    if forward != shown {
        text = text.replace(&forward, &stand_in.replace('\\', "/"));
    }
    // Any other spelling of the folder (a URI, a short 8.3 name on Windows).
    let other = regex::Regex::new(&format!(r#"[^\s'`"]*{ROOT_PREFIX}[A-Za-z0-9]+"#)).unwrap();
    let text = other.replace_all(&text, stand_in.replace('\\', "/"));
    let temporary = regex::Regex::new(r"cc[A-Za-z0-9]{6}\.o\b").unwrap();
    let text = temporary.replace_all(&text, "ccXXXXXX.o");
    let note = regex::Regex::new(r"^(?:.*?:\d+(?::\d+)?: )?note: ").unwrap();
    text.lines()
        .take_while(|line| !note.is_match(line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn severity_name(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

fn source_name(source: DiagSource) -> &'static str {
    match source {
        DiagSource::Linker => "linker",
        _ => "compiler",
    }
}

/// The diagnostics of one case, as a build of it would report them.
/// The build folder is kept until the caller has read the diagnostics.
fn compile(case: &Case, toolchain: &Toolchain) -> (Vec<Diagnostic>, tempfile::TempDir) {
    let root = tempfile::Builder::new().prefix(ROOT_PREFIX).tempdir().unwrap();
    let gen_dir = root.path().join("gen");
    let diag_dir = root.path().join("diag");
    let tmp_dir = root.path().join("tmp");
    let out_dir = root.path().join("out");
    for dir in [&gen_dir, &diag_dir, &tmp_dir, &out_dir] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let source = gen_dir.join("main.cpp");
    std::fs::write(&source, case.source).unwrap();
    let configuration = BuildConfiguration {
        optimization: if case.optimised {
            Optimization::Speed
        } else {
            Optimization::None
        },
        debug_info: !case.optimised,
        sanitizers: Vec::new(),
        warnings: WarningLevel::Strict,
        warnings_as_errors: case.werror,
        hardening: false,
    };
    let extra = ExtraFlags::default();
    let inputs = BuildInputs::new(
        toolchain,
        &configuration,
        Language {
            standard: case.standard,
            gnu_extensions: false,
        },
        gen_dir.clone(),
        &extra,
    );
    let plan = CommandPlan::new(&inputs).unwrap();
    let executable = out_dir.join(if cfg!(windows) { "main.exe" } else { "main" });
    let step = plan.compile_and_link(&source, &executable);
    let env = compiler_env(
        toolchain.platform(),
        toolchain.bin_dir(),
        &tmp_dir,
        &HostEnv::from_process(&[]),
    );
    let command = step.process_command(&diag_dir, &env, None).unwrap();
    let captured = b2c_process::run_captured(&command).unwrap();
    let parsed = step.read_diagnostics(&diag_dir, &captured.stderr);
    let dirs = MapDirs {
        gen_dir,
        ide_dir: root.path().join("ide"),
    };
    let diagnostics = map_placed(&parsed, &SourceMap::default(), &dirs)
        .into_iter()
        .map(|mapped| mapped.diagnostic)
        .collect();
    (diagnostics, root)
}

/// The fixture's cases for `toolchain`, one entry per recorded diagnostic.
fn record(toolchain: &Toolchain) -> Vec<Value> {
    let platform = toolchain.platform();
    let mut entries = Vec::new();
    for case in CASES {
        let (diagnostics, root) = compile(case, toolchain);
        let matching: Vec<&Diagnostic> = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code.0.trim_end_matches('=') == case.code)
            .collect();
        assert!(
            case.optional || !matching.is_empty(),
            "case {}: no {} diagnostic; the build reported {:#?}",
            case.name,
            case.code,
            diagnostics
        );
        for diagnostic in matching {
            entries.push(json!({
                "case": case.name,
                "code": diagnostic.code.0,
                "severity": severity_name(diagnostic.severity),
                "source": source_name(diagnostic.source),
                "raw": normalised(diagnostic.raw.as_deref().unwrap_or_default(), root.path(), platform),
            }));
        }
    }
    entries
}

/// The fixture file's name for `toolchain`.
fn file_name(toolchain: &Toolchain) -> String {
    let major = toolchain.version.map_or(0, |version| version.major);
    let platform = match toolchain.platform() {
        Platform::Linux => "linux",
        Platform::Windows => "windows",
    };
    format!("gcc-{major}-{platform}.json")
}

/// The fixture file's text.
fn file_text(toolchain: &Toolchain, cases: &[Value]) -> String {
    let version = toolchain
        .version
        .map(|version| format!("{}.{}.{}", version.major, version.minor, version.patch))
        .unwrap_or_default();
    let document = json!({
        "recordedWith": format!("g++ {version}"),
        "cases": cases,
    });
    let mut text = serde_json::to_string_pretty(&document).unwrap();
    text.push('\n');
    text
}

#[test]
fn friendly_rule_fixtures_match_the_compiler() {
    let Some(mode) = std::env::var_os("B2C_FRIENDLY_FIXTURES") else {
        return;
    };
    let toolchain = gxx_on_path();
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src/features/build-run/fixtures");
    let path = dir.join(file_name(&toolchain));
    let cases = record(&toolchain);
    let text = file_text(&toolchain, &cases);
    match mode.to_str() {
        Some("write") => {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, &text).unwrap();
            println!("wrote {}", path.display());
        }
        Some("check") => {
            // The compiler's full version may change (a new MSYS2 build)
            // without its messages changing: only the cases are compared.
            let committed = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .and_then(|document| document.get("cases").cloned());
            if committed != Some(Value::Array(cases)) {
                println!(
                    "{BEGIN} {} ({}) -----",
                    file_name(&toolchain),
                    toolchain.version_text
                );
                print!("{text}");
                println!("{END} {} -----", file_name(&toolchain));
                panic!(
                    "{} does not hold what {} reports; the file it should be is printed above",
                    path.display(),
                    toolchain.version_text
                );
            }
        }
        _ => panic!("B2C_FRIENDLY_FIXTURES must be `write` or `check`"),
    }
}
