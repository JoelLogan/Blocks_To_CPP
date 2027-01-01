# Pairs, tuples, optional and variant

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Containers: `pair`/`tuple`/`optional`/`variant` ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Find a fruit's position in a list, as an optional result. Return a list's
smallest and largest number and its count in one tuple, and unpack it.
Print a pair, and every name and age of a map, unpacked. Ask for an index
and print a reading that is either a number or an error message.

## Concepts

`std::optional` and `value_or`, `std::tuple` returned and unpacked, `std::pair`, the structured binding (also over a map), `std::variant` and `std::holds_alternative`.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The types | the four wrappers in the type picker | [03 §3.5.1](../../../docs/spec/03-block-language.md#351-the-type-picker) | M4 |
| The binding | the structured binding on *create* and on *for each* | [03 §3.7.8](../../../docs/spec/03-block-language.md#378-collections) | M4 |

The structured binding waited for pairs (10 §M4); it arrives with them.

## Test data

Index 3: *pear* at 1, no *kiwi*, 2 to 9 in 4, the readings 300 and *no
reading*.
