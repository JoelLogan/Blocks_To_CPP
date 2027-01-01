# Lambdas and std::function

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Lambdas, captures, `std::function` ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Sort a list of students by score, highest first, with a comparison
written in place. Apply a step to every number of a list with a function
that takes the step as a `std::function`: once a step that captures an
offset by value, once one that counts its calls through a capture by
reference. Keep a greeting in a `std::function` variable and call it.

## Concepts

A lambda passed to *sort … by*, captures by value and by reference, a `std::function` parameter and variable.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The sort | *sort … by* with a *function of … giving …* block | [03 §3.13.2](../../../docs/spec/03-block-language.md#3132-structs-lists-sorting-with-a-lambda) | M4 |
| The lambdas | the lambda block with its captures, `std::function` in the type picker | [03 §3.7.7](../../../docs/spec/03-block-language.md#377-functions) | M4 |

Its first part is 03 §3.13.2's worked example, with a third student.

## Test data

No input: Alan 95, Ada 93, Grace 88; the steps give 11 12 13 and 1 4 9,
in 3 calls.
