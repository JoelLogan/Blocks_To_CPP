//! The M4 acceptance tests: one program for each 1.0 row of the C++
//! coverage matrix (`docs/spec/03-block-language.md` §3.12) that was not
//! green at M3's end (decision M4-D1, `docs/plans/m4-plan.md` §3), listed
//! with their status in `tests/matrix/status.toml` (see
//! `tests/matrix/README.md`).
//!
//! The checks are M3's assignment checks (`assignments.rs` says what they
//! are), from `common::acceptance`: a **pending** program's reference C++
//! must pass on its run data, and its block project, once it passes and is
//! ready for `examples/`, fails this test with "now passes: mark it green";
//! a **green** program is a golden example. The run check prints a progress
//! line such as "M4 matrix: 0 of 21 green".

// Test helpers fail the test by panicking.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::acceptance::{MATRIX, check_layout, check_runs};

#[test]
fn matrix_programs_are_laid_out_as_their_status_says() {
    check_layout(MATRIX);
}

#[test]
fn matrix_programs_pass_their_run_check() {
    check_runs(MATRIX);
}
