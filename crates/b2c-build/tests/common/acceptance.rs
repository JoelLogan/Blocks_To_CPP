//! The acceptance suites shared by `assignments.rs` (M3's intro-CS
//! assignments, decision M3-D1) and `matrix.rs` (M4's C++ coverage
//! matrix programs, decision M4-D1). Each suite is a folder of the repository
//! with a `status.toml` and a `README.md` index; `assignments.rs`'s module
//! documentation says what the checks are, for both.

// Test helpers fail the test by panicking; not every test file uses every
// helper.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dead_code)]

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use b2c_build::{FrontendOptions, run_frontend};

use super::repo_root;
use super::run_data::{RunData, build_cpp, build_project};

/// One acceptance suite: where it lives and how its progress line reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Suite {
    /// Its folder, relative to the repository root, such as
    /// `tests/assignments`.
    pub(crate) root: &'static str,
    /// The table of its `status.toml`, such as `assignments`.
    pub(crate) table: &'static str,
    /// The start of its progress line, such as `M3 assignments`.
    pub(crate) label: &'static str,
    /// The heading of its README's section on turning an entry green.
    pub(crate) green_heading: &'static str,
}

/// M3's intro-CS assignments (decision M3-D1).
pub(crate) const ASSIGNMENTS: Suite = Suite {
    root: "tests/assignments",
    table: "assignments",
    label: "M3 assignments",
    green_heading: "Turning an assignment green",
};

/// M4's C++ coverage programs, one for each 1.0 row of the coverage matrix
/// not green at M3's end (decision M4-D1).
pub(crate) const MATRIX: Suite = Suite {
    root: "tests/matrix",
    table: "programs",
    label: "M4 matrix",
    green_heading: "Turning a program green",
};

/// Where an assignment stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    /// Only the reference solution exists, or the block project does not
    /// pass yet.
    Pending,
    /// The block project passes; its run data is a golden test's.
    Green,
}

impl Status {
    /// The word in `status.toml` and in the README's index.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Green => "green",
        }
    }
}

/// One assignment of `status.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Assignment {
    pub(crate) suite: Suite,
    pub(crate) name: String,
    pub(crate) status: Status,
}

impl Assignment {
    /// `tests/assignments/<name>/`.
    pub(crate) fn folder(&self) -> PathBuf {
        repo_root().join(self.suite.root).join(&self.name)
    }

    /// `tests/assignments/<name>/<name>.b2c`, the block project while the
    /// assignment is pending.
    pub(crate) fn draft(&self) -> PathBuf {
        self.folder().join(format!("{}.b2c", self.name))
    }

    /// `examples/<name>.b2c`, the block project once the assignment is
    /// green.
    pub(crate) fn project(&self) -> PathBuf {
        repo_root().join("examples").join(format!("{}.b2c", self.name))
    }

    /// `tests/golden/<name>/`.
    pub(crate) fn golden(&self) -> PathBuf {
        repo_root().join("tests/golden").join(&self.name)
    }

    /// The folder with the run data: this assignment's own while it is
    /// pending, the golden test's once it is green.
    pub(crate) fn run_folder(&self) -> PathBuf {
        match self.status {
            Status::Pending => self.folder(),
            Status::Green => self.golden(),
        }
    }

    /// `reference.cpp`, the hand-written solution.
    pub(crate) fn reference(&self) -> PathBuf {
        self.folder().join("reference.cpp")
    }
}

pub(crate) fn suite_root(suite: Suite) -> PathBuf {
    repo_root().join(suite.root)
}

/// The assignments of `status.toml`, in its order.
pub(crate) fn assignments(suite: Suite) -> Vec<Assignment> {
    let path = suite_root(suite).join("status.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    parse_status(suite, &text).unwrap_or_else(|problem| panic!("{}: {problem}", path.display()))
}

/// Reads `status.toml`: comments, blank lines, the `[assignments]` header
/// and then one `name = "pending"` or `name = "green"` line per assignment,
/// a comment allowed after the value. The file is TOML, read by hand to
/// this narrow form, so anything else is an error rather than a guess.
pub(crate) fn parse_status(suite: Suite, text: &str) -> Result<Vec<Assignment>, String> {
    let mut in_table = false;
    let mut assignments: Vec<Assignment> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == format!("[{}]", suite.table) && !in_table {
            in_table = true;
            continue;
        }
        if !in_table {
            return Err(format!(
                "line {number}: expected the [{}] header first",
                suite.table
            ));
        }
        let Some((name, value)) = line.split_once('=') else {
            return Err(format!(
                "line {number}: expected name = \"pending\" or name = \"green\""
            ));
        };
        let name = name.trim();
        let value = value
            .split_once('#')
            .map_or(value, |(value, _comment)| value)
            .trim();
        let status = match value {
            "\"pending\"" => Status::Pending,
            "\"green\"" => Status::Green,
            other => {
                return Err(format!(
                    "line {number}: {other} is neither \"pending\" nor \"green\""
                ));
            }
        };
        let snake_case = !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');
        if !snake_case {
            return Err(format!("line {number}: `{name}` is not a snake_case name"));
        }
        if assignments.iter().any(|assignment| assignment.name == name) {
            return Err(format!("line {number}: `{name}` is listed twice"));
        }
        assignments.push(Assignment {
            suite,
            name: name.to_owned(),
            status,
        });
    }
    if assignments.is_empty() {
        return Err("lists no assignment".to_owned());
    }
    Ok(assignments)
}

/// Panics with every collected failure, if any.
pub(crate) fn finish(failures: &[String]) {
    if !failures.is_empty() {
        let mut message = format!("{} assignment failure(s):\n", failures.len());
        for failure in failures {
            let _ = writeln!(message, "--- {failure}");
        }
        panic!("{message}");
    }
}

/// The names of the folders in `folder`.
pub(crate) fn subfolders(folder: &Path) -> BTreeSet<String> {
    std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .map(|path| path.file_name().unwrap().to_str().unwrap().to_owned())
        .collect()
}

/// What is wrong with where one assignment's files are, for its status.
pub(crate) fn layout_problems(assignment: &Assignment) -> Vec<String> {
    let root = assignment.suite.root;
    let name = &assignment.name;
    let folder = assignment.folder();
    let mut problems = Vec::new();
    match std::fs::read_to_string(folder.join("README.md")) {
        Ok(readme) => problems.extend(status_line_problem(&readme, assignment)),
        Err(_) => problems.push(format!("{name}: {root}/{name}/ has no README.md")),
    }
    match assignment.status {
        Status::Pending => {
            if !assignment.reference().is_file() {
                problems.push(format!("{name}: is pending but has no reference.cpp"));
            }
            if let Err(problem) = RunData::read(&folder) {
                problems.push(format!("{name}: {root}/{name}/ {problem}"));
            }
            if assignment.golden().exists() {
                problems.push(format!(
                    "{name}: is pending but tests/golden/{name}/ exists; mark it green or move the run data back"
                ));
            }
            if assignment.project().exists() {
                problems.push(format!(
                    "{name}: is pending but examples/{name}.b2c exists; the tests that read every example fail on \
                     a project that is not finished, so keep it at {root}/{name}/{name}.b2c until this \
                     test says it passes"
                ));
            }
        }
        Status::Green => {
            if !assignment.project().is_file() {
                problems.push(format!("{name}: is green but examples/{name}.b2c does not exist"));
            }
            if let Err(problem) = RunData::read(&assignment.golden()) {
                problems.push(format!("{name}: is green but tests/golden/{name}/ {problem}"));
            }
            // The project and the run data have moved; a copy left here
            // could drift.
            let draft = format!("{name}.b2c");
            let files: BTreeSet<String> = std::fs::read_dir(&folder)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            for file in files {
                if file == "README.md" || file == "reference.cpp" {
                    continue;
                }
                let home = if file == draft {
                    "examples/".to_owned()
                } else {
                    format!("tests/golden/{name}/")
                };
                problems.push(format!(
                    "{name}: is green, so {file} belongs in {home}, not {root}/{name}/"
                ));
            }
        }
    }
    problems
}

/// What is wrong with the "Status:" sentence of an assignment's own
/// README, if anything: its first word after "Status:" (where the text may
/// wrap) must be the assignment's status in `status.toml`, as in "Status:
/// pending, until …" or "Status: green since W2.".
pub(crate) fn status_line_problem(readme: &str, assignment: &Assignment) -> Option<String> {
    let root = assignment.suite.root;
    let name = &assignment.name;
    let at = format!("{root}/{name}/README.md");
    let mut words = readme.split_whitespace();
    if !words.any(|word| word == "Status:") {
        return Some(format!("{name}: {at} has no \"Status:\" sentence"));
    }
    let said = words
        .next()
        .unwrap_or_default()
        .trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
    let expected = assignment.status.word();
    (said != expected).then(|| {
        format!(
            "{name}: is {expected} in status.toml but its {at} says \"Status: {said}\"; \
             update that sentence ({root}/README.md, \"{}\")",
            assignment.suite.green_heading
        )
    })
}

/// One assignment row of the README's index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IndexRow {
    /// Its number in the file, from 1.
    pub(crate) line: usize,
    pub(crate) name: String,
    /// The last column.
    pub(crate) status: String,
}

/// The assignment rows of the README's index, in order: every line that
/// starts with ``| [` ``, which must go on as ``| [`name`](name/README.md) |``
/// and end with ` | <status> |`.
pub(crate) fn index_rows(suite: Suite, readme: &str) -> Result<Vec<IndexRow>, String> {
    let root = suite.root;
    let mut rows = Vec::new();
    for (index, line) in readme.lines().enumerate() {
        let number = index + 1;
        let Some(rest) = line.strip_prefix("| [`") else {
            continue;
        };
        let name = rest.split_once('`').map_or("", |(name, _)| name);
        let start = format!("| [`{name}`]({name}/README.md) |");
        if name.is_empty() || !line.starts_with(&start) {
            return Err(format!(
                "{root}/README.md line {number}: an index row starts with ``| [`name`](name/README.md) |``"
            ));
        }
        let status = line
            .trim_end()
            .strip_suffix('|')
            .and_then(|row| row.rsplit_once('|'))
            .map_or("", |(_, last)| last.trim());
        rows.push(IndexRow {
            line: number,
            name: name.to_owned(),
            status: status.to_owned(),
        });
    }
    Ok(rows)
}

/// What is wrong with the README's index: it must have one row for each
/// assignment of `status.toml`, in the same order, with its status in the
/// last column, and no other row.
pub(crate) fn index_problems(suite: Suite, readme: &str, assignments: &[Assignment]) -> Vec<String> {
    let root = suite.root;
    let rows = match index_rows(suite, readme) {
        Ok(rows) => rows,
        Err(problem) => return vec![problem],
    };
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    for row in &rows {
        let at = format!("{root}/README.md line {}", row.line);
        if !seen.insert(row.name.as_str()) {
            problems.push(format!("{at}: `{}` has a second index row", row.name));
            continue;
        }
        match assignments.iter().find(|assignment| assignment.name == row.name) {
            None => problems.push(format!(
                "{at}: `{}` has an index row but is not in status.toml",
                row.name
            )),
            Some(assignment) if assignment.status.word() != row.status => problems.push(format!(
                "{at}: `{}` is {} in status.toml but `{}` in the index",
                row.name,
                assignment.status.word(),
                row.status
            )),
            Some(_) => {}
        }
    }
    for assignment in assignments {
        if !seen.contains(assignment.name.as_str()) {
            problems.push(format!(
                "{}: {root}/README.md has no index row for it",
                assignment.name
            ));
        }
    }
    let indexed: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    let listed: Vec<&str> = assignments.iter().map(|a| a.name.as_str()).collect();
    if problems.is_empty() && indexed != listed {
        problems.push(format!(
            "the index of {root}/README.md is not in status.toml's order:\n  index: {}\n  status.toml: {}",
            indexed.join(", "),
            listed.join(", ")
        ));
    }
    problems
}

/// Why a block project that passes its run is not ready for `examples/`
/// yet, if it is not: the tests that read every example also want no
/// diagnostic at all, notes included, and the canonical form that `b2c fmt`
/// writes.
pub(crate) fn not_ready_for_examples(project: &Path) -> Option<String> {
    let bytes = std::fs::read(project).unwrap();
    let frontend = run_frontend(&bytes, &FrontendOptions::default());
    if let Some(first) = frontend.diagnostics.first() {
        return Some(format!(
            "{} diagnostic(s), notes included; the first: {} {}",
            frontend.diagnostics.len(),
            first.code.0,
            first.message
        ));
    }
    match b2c_model::load(&bytes) {
        Ok(document) if b2c_model::to_canonical_json(&document).as_bytes() == bytes.as_slice() => None,
        Ok(_) => Some("it is not in canonical form (`b2c fmt` writes it)".to_owned()),
        Err(error) => Some(error.to_string()),
    }
}

/// What the run check found for one assignment.
#[derive(Default)]
pub(crate) struct Checked {
    pub(crate) failures: Vec<String>,
    /// A pending assignment's block project that does not pass yet.
    pub(crate) not_yet: Option<String>,
}

/// Builds and runs the reference solution and, while the assignment is
/// pending, its block project. A green assignment's project is
/// `golden.rs`'s to run.
pub(crate) fn check(assignment: &Assignment, work: &Path) -> Checked {
    let root = assignment.suite.root;
    let name = &assignment.name;
    let mut checked = Checked::default();
    let data = match RunData::read(&assignment.run_folder()) {
        Ok(data) => data,
        Err(problem) => {
            checked.failures.push(format!("{name}: run data: {problem}"));
            return checked;
        }
    };
    if assignment.reference().is_file() {
        let out = work.join("references").join(name);
        std::fs::create_dir_all(&out).unwrap();
        if let Err(problem) =
            build_cpp(&assignment.reference(), &out).and_then(|program| data.check(&program))
        {
            checked.failures.push(format!("{name}: reference.cpp: {problem}"));
        }
    }
    let draft = assignment.draft();
    if assignment.status == Status::Pending && draft.is_file() {
        let shown = format!("{root}/{name}/{name}.b2c");
        match build_project(&draft, &work.join("cache")).and_then(|program| data.check(&program)) {
            Ok(()) => match not_ready_for_examples(&draft) {
                None => checked.failures.push(format!(
                    "{name}: {shown} now passes: mark it green ({root}/README.md says how)"
                )),
                Some(reason) => {
                    checked.not_yet = Some(format!(
                        "{name}: {shown} passes its run but is not ready for examples/ yet: {reason}"
                    ));
                }
            },
            Err(problem) => {
                let first = problem.lines().next().unwrap_or_default();
                checked.not_yet = Some(format!("{name}: {shown} does not pass yet: {first}"));
            }
        }
    }
    checked
}

/// Checks that every entry of `suite` is laid out as its status says.
pub(crate) fn check_layout(suite: Suite) {
    let root = suite.root;
    let assignments = assignments(suite);
    let mut failures = Vec::new();
    let listed: BTreeSet<String> = assignments.iter().map(|a| a.name.clone()).collect();
    for folder in subfolders(&suite_root(suite)).difference(&listed) {
        failures.push(format!("{root}/{folder}/ is not listed in {root}/status.toml"));
    }
    let readme = std::fs::read_to_string(suite_root(suite).join("README.md")).unwrap();
    failures.extend(index_problems(suite, &readme, &assignments));
    for assignment in &assignments {
        if !assignment.folder().is_dir() {
            let name = &assignment.name;
            failures.push(format!("{name}: {root}/{name}/ does not exist"));
            continue;
        }
        failures.extend(layout_problems(assignment));
    }
    finish(&failures);
}

/// Builds and runs every entry of `suite` (skipped without g++).
pub(crate) fn check_runs(suite: Suite) {
    if super::gxx().is_none() {
        return;
    }
    let assignments = assignments(suite);
    // One folder for the reference programs and one build cache for the
    // projects, so the compiler is probed once for each.
    let work = tempfile::tempdir().unwrap();
    let mut failures = Vec::new();
    let mut not_yet = Vec::new();
    // Green assignments that passed every check here.
    let mut green = 0;
    for assignment in &assignments {
        let checked = check(assignment, work.path());
        if assignment.status == Status::Green && checked.failures.is_empty() {
            green += 1;
        }
        failures.extend(checked.failures);
        not_yet.extend(checked.not_yet);
    }
    // Written to the real standard error, which the test harness does not
    // capture, so the progress shows in every run.
    let mut progress = format!("{}: {green} of {} green", suite.label, assignments.len());
    if !not_yet.is_empty() {
        let _ = write!(progress, "; {} pending with a block project", not_yet.len());
    }
    let mut stderr = std::io::stderr().lock();
    let _ = writeln!(stderr, "{progress}");
    for line in &not_yet {
        let _ = writeln!(stderr, "  {line}");
    }
    drop(stderr);
    finish(&failures);
}
