# C arrays

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

C arrays, unions, bit-fields (the C arrays) ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Keep a week's numbers in a C array of 7 and a 2-by-3 grid of decimals in
a two-dimensional one. Print the largest of the week (from a function that
takes the array and its length), its total, the first day after changing
it, and the sum of the grid.

## Concepts

A fixed-size array, a two-dimensional array, indexing and assigning, passing an array with its length, range-`for` over an array.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The arrays | C arrays in the type picker (advanced) | [03 §3.5.1](../../../docs/spec/03-block-language.md#351-the-type-picker) | M4 |
| The function | *define* with an array parameter | [03 §3.7.7](../../../docs/spec/03-block-language.md#377-functions) | M4 |

Unions and bit-fields, the row's other parts, are Raw C++, in
`raw_blocks`.

## Test data

No input: the week 3, 8, 1, 9, 4, 6, 2 (largest 9, total 33) and a grid
summing to 22.5.
