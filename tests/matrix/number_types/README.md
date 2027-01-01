# The fundamental types

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Fundamental types, literals, `auto`, `const`, `constexpr` ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Ask for a large count and a price. With a constant of each of the number
types M3 does not have (`unsigned`, `long`, `long long`, `std::size_t` and
`float`), print a sum, an unsigned value that wraps below zero, a product
of each, and a `float` price turned into a `double`.

## Concepts

The five number types, their literal suffixes (`7u`, `10L`, `2LL`, `2.0f`), `const` and `auto` declarations, a conversion between them.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The types | the type picker's new number rows, *const*, *auto* | [03 §3.5.1](../../../docs/spec/03-block-language.md#351-the-type-picker) | M4 |
| The literals | number suffixes typed into slots (EXP-6) | [03 §3.4](../../../docs/spec/03-block-language.md#34-expression-slots) | M4 |

C++20 has no literal suffix for `std::size_t`: `3uz` is C++23, and g++
refuses it in C++20 mode (`use of C++23 'size_t' integer constant`). So
until the project's standard is C++23, a `std::size_t` literal must be
generated as `static_cast<std::size_t>(3)`, or the suffix gated by the
standard; the reference uses the cast. The wrapped value assumes a 32-bit
`unsigned int`, as on every target the app supports.

## Test data

4,000,000,000 and 2.5: the `long long` is 8,000,000,000, the wrapped
`unsigned` 4,294,967,295.
