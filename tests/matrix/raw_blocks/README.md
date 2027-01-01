# The Raw C++ rows

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

`goto`, variadic templates, specialisation, macros, unions, bit-fields (the ⚙ Raw rows) ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

With *C++ declarations* blocks, define a macro, a union, a struct with
bit-fields, a variadic function template and a specialisation of a
function template; use each from ordinary blocks. With a *C++ statements*
block, count tries with a `goto`.

## Concepts

Each ⚙ Raw row of the matrix but coroutines and inline assembly: a `#define`, a `union`, bit-fields, `sizeof...`, an explicit specialisation, a label and `goto`.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| Declarations | *C++ declarations* | [03 §3.10](../../../docs/spec/03-block-language.md#310-raw-c-blocks) | M4 |
| Statements | *C++ statements*, *C++ expression … of type* | [03 §3.10](../../../docs/spec/03-block-language.md#310-raw-c-blocks) | M4 |

A project with Raw C++ shows *Contains Raw C++ (n)* and asks for trust
before it builds (M4-D3). Coroutines and inline assembly, the row's last
parts, are left out: GCC 11 needs `-fcoroutines` for coroutines, and inline
assembly depends on the target; both stay Raw C++ without a program.

## Test data

No input: 49, 65, the flags 1 and 5, 3 arguments, *int other*, 3 tries.
