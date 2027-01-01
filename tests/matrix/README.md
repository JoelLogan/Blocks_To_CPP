# M4 matrix programs

M4 is done when the C++ coverage matrix
([03 §3.12](../../docs/spec/03-block-language.md#312-c-coverage-matrix)) is
fully green for 1.0 rows, and a sample SFML or raylib project builds through
a library profile
([10 §M4](../../docs/spec/10-roadmap.md#m4-language-breadth-ii)). "Green" is
checked here: each row that was not green at M3's end has a program, written
first as an acceptance test, and turns green when its block project passes
(decision M4-D1, [the M4 plan](../../docs/plans/m4-plan.md#3-decisions-before-m4-starts)).
The suite works as M3's [assignments](../assignments/README.md) did, with
the same test helpers; the sample project is W4's, with its library profile,
and is not one of these.

## Index

| Program | Row of the matrix | Wave | Status |
| --- | --- | --- | --- |
| [`bank_account`](bank_account/README.md) | classes, access control, constructors, destructors, initialiser lists | W2 | pending |
| [`shape_hierarchy`](shape_hierarchy/README.md) | inheritance (incl. multiple), `virtual`, `override`, `final`, abstract | W2 | pending |
| [`vector2d`](vector2d/README.md) | operator overloading, `friend`, static members | W2 | pending |
| [`custom_exceptions`](custom_exceptions/README.md) | exceptions: the user's exception classes | W2 | pending |
| [`grid_alias`](grid_alias/README.md) | type aliases | W2 | pending |
| [`number_types`](number_types/README.md) | fundamental types: `unsigned`, `long`, `long long`, `std::size_t`, `float`, `const`, `auto`, the number suffixes | W1 | pending |
| [`c_arrays`](c_arrays/README.md) | C arrays (the partial row) | W1 | pending |
| [`linked_list`](linked_list/README.md) | pointers, references, smart pointers, move semantics, *moved* parameters | W2 | pending |
| [`manual_memory`](manual_memory/README.md) | raw `new`/`delete` behind *manual memory* | W2 | pending |
| [`modules_classes`](modules_classes/README.md) | multiple files and headers: classes in headers | W2 | pending |
| [`pointer_operators`](pointer_operators/README.md) | all operators: `->`, unary `*` and `&`, `<=>`, `const_cast`, `dynamic_cast` | W3 | pending |
| [`lambdas`](lambdas/README.md) | lambdas, captures, `std::function`, *sort … by* with a lambda (03 §3.13.2) | W3 | pending |
| [`generic_code`](generic_code/README.md) | templates (function and class), concepts as constraints | W3 | pending |
| [`optional_results`](optional_results/README.md) | `pair`, `tuple`, `optional`, `variant`, the structured binding | W3 | pending |
| [`worker_threads`](worker_threads/README.md) | threads, mutexes, atomics, `async`/`future`, condition variables | W3 | pending |
| [`text_views`](text_views/README.md) | `std::string_view`, formatting, `<iomanip>` | W4 | pending |
| [`algorithms`](algorithms/README.md) | `<algorithm>`, `<numeric>`, ranges, through the `std` pack | W4 | pending |
| [`file_tree`](file_tree/README.md) | `<filesystem>`: *create folder*, *for each file in folder*, *delete file*; *read word* | W4 | pending |
| [`stopwatch`](stopwatch/README.md) | `<chrono>` and `<random>`: a seed, the clock, the stopwatch | W4 | pending |
| [`raw_blocks`](raw_blocks/README.md) | the Raw rows: `goto`, variadic templates, macros, unions, bit-fields | W5 | pending |
| [`external_code`](external_code/README.md) | calling existing C/C++ code: *declare external function/type* | W4 | pending |

When g++ is on `PATH`, every run of the test prints the count, such as
`M4 matrix: 0 of 21 green`.

All 21 of M4-D1's programs are written: one for each 1.0 row, or the part
of a row, that was not green at M3's end. The sample project with its
library profile is W4's and is not here.

## The files

[`status.toml`](status.toml) lists every program as `pending` or `green`.
The index above has one row for each, in the same order. Each program has a
folder, `tests/matrix/<name>/`, laid out as an assignment's is
([the assignments' README](../assignments/README.md#the-files)):

- `README.md`: the program as a student would get it, its row of the matrix,
  its concepts, the blocks it needs (with the spec section) and its test
  data. Its opening "Status:" sentence says `pending` or `green`, as
  `status.toml` does.
- `reference.cpp`: a reference solution, standard C++20 only, close to the
  code the blocks will generate. The test compares what it prints, not its
  text. Each `std::cin >>` stands for an *ask* block, with one valid answer
  per line.
- The run data, as a golden test has it: `stdin.txt`, `stdout.txt` (or
  `stdout.regex`), `exit_code.txt` and any input file.
- `<name>.b2c`, the block project, while it is being built.

## What the test checks

[`crates/b2c-build/tests/matrix.rs`](../../crates/b2c-build/tests/matrix.rs)
applies the assignments' checks
([`common/acceptance.rs`](../../crates/b2c-build/tests/common/acceptance.rs)):
a pending program's reference solution is built as the Debug configuration
builds generated code, with warnings as errors, and must give the expected
output; its block project, if there is one, is built and run too, and fails
the test with "now passes: mark it green" once it passes and is ready for
`examples/`. A green program is a golden example. CI runs it where it runs
the assignment test, on Linux (GCC 11, 13 and 15) and on Windows (MSYS2).

```sh
B2C_REQUIRE_GXX=1 cargo test -p b2c-build --test matrix
```

## Turning a program green

As for an assignment
([Turning an assignment green](../assignments/README.md#turning-an-assignment-green)),
with `tests/matrix/` in place of `tests/assignments/` and
`--test matrix` in place of `--test assignments`; the matrix row's
status in 03 §3.12 changes in the same commit.
