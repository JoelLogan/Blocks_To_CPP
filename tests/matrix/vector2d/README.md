# A 2D vector with operators

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Operator overloading, `friend`, static members ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Write a class for a 2D vector of whole numbers with `+`, multiplication by
a number, `==`, a dot product and printing with `<<`. Count every vector
made, in a static member. Ask for two vectors and print their sum, the
first times 3, their dot product, whether addition is commutative for them
and how many vectors were made.

## Concepts

Member operators, a `friend` operator, a static field and a static method, `const` objects.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The class | *class* with *operator* members, a `friend` *operator* `<<`, a static *field* and *method* (`⚙` *static*) | [03 §3.7.9](../../../docs/spec/03-block-language.md#379-types-structs-classes-enums) | M4 |
| Use | the operator blocks on class values, *print* | [03 §3.7.3](../../../docs/spec/03-block-language.md#373-math-and-logic) | M4 |

Six vectors are made: the two read, the sum, the product and the two sums
of the comparison. The count relies on C++17's guaranteed copy elision: a
returned vector is not copied.

## Test data

*a* = (3, 4) and *b* = (1, −2): the sum is (4, 2), the dot product −5.
