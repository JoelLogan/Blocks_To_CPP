//! The M3 acceptance tests: the intro-CS assignments of decision M3-D1
//! (`docs/plans/next-steps.md` §3.3), listed with their status in
//! `tests/assignments/status.toml` (see `tests/assignments/README.md`).
//!
//! * A **pending** assignment's folder, `tests/assignments/<name>/`, holds
//!   the assignment (`README.md`), a reference solution (`reference.cpp`)
//!   and its run data as the golden tests have it: `stdin.txt`,
//!   `stdout.txt` or `stdout.regex`, `exit_code.txt` and any input files.
//!   The reference solution is built with g++ as the debug configuration
//!   builds generated code, with warnings as errors, and run on that data:
//!   it must give the expected output and exit code, which checks the run
//!   data until the blocks exist. While its block project is being built,
//!   it is kept here too, as `<name>.b2c`, and not in `examples/`: every
//!   file there must already pass the tests that read all examples, which
//!   want no diagnostic at all and the canonical form. The project is built
//!   and run as a golden example is; once it passes and is ready for
//!   `examples/`, this test fails with "now passes: mark it green", so
//!   progress is never silent.
//! * A **green** assignment has its block project `examples/<name>.b2c` and
//!   its run data in `tests/golden/<name>/`, where `golden.rs` builds and
//!   runs it and checks the generated C++. Its folder here keeps only
//!   `README.md` and, if it has one, `reference.cpp`, which must pass on the
//!   golden run data.
//!
//! Each assignment's README says where it stands in its opening "Status:"
//! sentence, which must match `status.toml`, as must the index of
//! `tests/assignments/README.md`.
//!
//! Every program runs through `common::run_data`, as in `golden.rs`: in a
//! copy of its run folder, which must be unchanged afterwards. When g++ is
//! there, the run check prints a progress line, such as "M3 assignments: 1
//! of 10 green", even when the test passes. Without g++ it is skipped,
//! unless `B2C_REQUIRE_GXX` is set; the layout checks run everywhere.
//!
//! The checks themselves are in `common::acceptance`, shared with
//! `matrix.rs`, which applies them to M4's coverage programs.

// Test helpers fail the test by panicking.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::acceptance::{ASSIGNMENTS, Assignment, Status, check_layout, check_runs};
use common::acceptance::{index_problems, parse_status, status_line_problem};

#[test]
fn status_toml_is_read_strictly() {
    let good = "# comment\n\n[assignments]\na_1 = \"pending\"\nb = \"green\" # since W2\n";
    let parsed = parse_status(ASSIGNMENTS, good).unwrap();
    assert_eq!(
        parsed,
        [
            Assignment {
                suite: ASSIGNMENTS,
                name: "a_1".to_owned(),
                status: Status::Pending
            },
            Assignment {
                suite: ASSIGNMENTS,
                name: "b".to_owned(),
                status: Status::Green
            },
        ]
    );
    for (bad, expected) in [
        ("a = \"pending\"\n", "header first"),
        ("[assignments]\na = \"done\"\n", "neither"),
        ("[assignments]\na = pending\n", "neither"),
        ("[assignments]\na\n", "expected name"),
        ("[assignments]\nA-b = \"green\"\n", "snake_case"),
        ("[assignments]\na = \"green\"\na = \"pending\"\n", "twice"),
        ("[assignments]\n[assignments]\n", "expected name"),
        ("# nothing\n[assignments]\n", "no assignment"),
    ] {
        let problem = parse_status(ASSIGNMENTS, bad).unwrap_err();
        assert!(problem.contains(expected), "{bad:?}: {problem}");
    }
}

#[test]
fn the_index_is_read_strictly() {
    let listed = parse_status(ASSIGNMENTS, "[assignments]\na = \"pending\"\nb = \"green\"\n").unwrap();
    let row = |name: &str, status: &str| format!("| [`{name}`]({name}/README.md) | x | W2 | {status} |\n");
    let header = "| Assignment | Concepts | Wave | Status |\n| --- | --- | --- | --- |\n";
    let good = format!("{header}{}{}", row("a", "pending"), row("b", "green"));
    assert_eq!(index_problems(ASSIGNMENTS, &good, &listed), Vec::<String>::new());
    for (bad, expected) in [
        (
            format!("{header}{}", row("a", "pending")),
            "b: tests/assignments/README.md has no index row",
        ),
        (
            format!(
                "{header}{}{}{}",
                row("a", "pending"),
                row("b", "green"),
                row("c", "green")
            ),
            "`c` has an index row but is not in status.toml",
        ),
        (
            format!(
                "{header}{}{}{}",
                row("a", "pending"),
                row("b", "green"),
                row("a", "pending")
            ),
            "`a` has a second index row",
        ),
        (
            format!("{header}{}{}", row("b", "green"), row("a", "pending")),
            "not in status.toml's order",
        ),
        (
            format!("{header}{}{}", row("a", "green"), row("b", "green")),
            "`a` is pending in status.toml but `green` in the index",
        ),
        (
            format!(
                "{header}| [`a`](b/README.md) | x | W2 | pending |\n{}",
                row("b", "green")
            ),
            "line 3: an index row starts with",
        ),
    ] {
        let problems = index_problems(ASSIGNMENTS, &bad, &listed).join("\n");
        assert!(problems.contains(expected), "{bad}\n{problems}");
    }
}

#[test]
fn the_status_sentence_is_read_strictly() {
    let pending = Assignment {
        suite: ASSIGNMENTS,
        name: "a".to_owned(),
        status: Status::Pending,
    };
    let green = Assignment {
        suite: ASSIGNMENTS,
        name: "a".to_owned(),
        status: Status::Green,
    };
    let page =
        |status: &str| format!("# A\n\nAn M3 acceptance assignment. Status: {status}\n\n## The assignment\n");
    assert_eq!(status_line_problem(&page("green since W2."), &green), None);
    assert_eq!(status_line_problem(&page("green since M2."), &green), None);
    assert_eq!(
        status_line_problem(&page("pending, until\nthe blocks arrive."), &pending),
        None
    );
    // The sentence may wrap right after "Status:".
    assert_eq!(
        status_line_problem("Status:\npending, until W2.\n", &pending),
        None
    );
    for (readme, assignment, expected) in [
        (
            page("pending, until\nthe blocks it needs arrive in wave W2."),
            &green,
            "a: is green in status.toml but its tests/assignments/a/README.md says \"Status: pending\"",
        ),
        (
            page("green since W2."),
            &pending,
            "a: is pending in status.toml but its tests/assignments/a/README.md says \"Status: green\"",
        ),
        (page("done."), &green, "says \"Status: done\""),
        (page(""), &green, "says \"Status: \""),
        (
            "# A\n\nAn M3 acceptance assignment.\n".to_owned(),
            &green,
            "has no \"Status:\" sentence",
        ),
    ] {
        let problem = status_line_problem(&readme, assignment).unwrap_or_default();
        assert!(problem.contains(expected), "{readme:?}: {problem}");
    }
}

#[test]
fn assignments_are_laid_out_as_their_status_says() {
    check_layout(ASSIGNMENTS);
}

#[test]
fn assignments_pass_their_run_check() {
    check_runs(ASSIGNMENTS);
}
