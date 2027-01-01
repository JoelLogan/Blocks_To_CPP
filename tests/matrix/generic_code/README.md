# Templates and constraints

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Templates (function/class), concepts as constraints ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Write a function that finds the largest item of any list whose items can
be ordered, a function that halves any whole number, and a class that holds
two values of any one type, with their sum and a swap. Use each with two
different types.

## Concepts

Function templates with a constraint (`std::totally_ordered`, `std::integral`), a class template, template arguments deduced and written out.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The templates | *for any type [T] that is …* on *define* and on *class* | [03 §3.7.12](../../../docs/spec/03-block-language.md#3712-memory-concurrency-generics-advanced) | M4 |

Constraints are C++20; in a C++17 project the block generates no
constraint (decision M4-D8). Specialisation and variadic templates are Raw
C++ (`raw_blocks`).

## Test data

No input: the largest of 4, 9, 2 is 9, of the fruit *plum*; halves 3 and
5; the pairs sum to 7 and *tocktick*.
