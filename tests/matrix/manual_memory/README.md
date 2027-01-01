# Raw new and delete

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Raw `new`/`delete` (opt-in) ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

With the project's *manual memory* setting on, make an array of the first
*n* squares with `new[]`, add them up, free it, and keep the total in a
counter object made with `new` and freed with `delete`.

## Concepts

`new[]` and `delete[]`, `new` and `delete`, `->` on a raw pointer.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The blocks | *new … (args)*, *delete (p)*, behind *manual memory* ☑ | [03 §3.7.12](../../../docs/spec/03-block-language.md#3712-memory-concurrency-generics-advanced) | M4 |

Each use gets the lint that suggests a smart pointer
(03 §3.7.12), a note the project shows; the example's project would need it
silenced, or the lint counted, before it can be an example. W2's contract
decides which.

## Test data

Size 4: 1 + 4 + 9 + 16 = 30.
