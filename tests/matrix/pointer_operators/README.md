# The operators M3 left to M4

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

All operators (`->`, unary `*` and `&`, `<=>`, `const_cast`, `dynamic_cast`) ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Change a number through a pointer to it. Keep two pets of different
classes behind pointers to their base class, print each one's sound, and
let only the dog fetch, found with a checked cast. Show that a null pointer
is null, write through a reference that a `const` one was cast from, and
compare version numbers with the three-way comparison.

## Concepts

`&` and unary `*`, `->`, `nullptr`, `dynamic_cast` to a derived class, `const_cast`, `<=>` and `std::strong_ordering`, a defaulted `<=>`.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The forms | typed into slots: `&x`, `*p`, `p->m`, `nullptr`, `dynamic_cast<…>(…)`, `const_cast<…>(…)`, `a <=> b` (EXP-5) | [03 §3.4](../../../docs/spec/03-block-language.md#34-expression-slots) | M4 |
| The classes and pointers | *class … inherits*, the Memory blocks | [03 §3.7.12](../../../docs/spec/03-block-language.md#3712-memory-concurrency-generics-advanced) | M4 |

`<=>` and `std::strong_ordering` are C++20: in a C++17 project the slot
refuses `<=>`, as feature gating does for other C++20 forms.

## Test data

No input: 41 becomes 42 and then 43; version 2.1 is older than 2.3, 3.0
newer than 2.9.
