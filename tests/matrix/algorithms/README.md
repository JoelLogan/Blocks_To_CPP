# Algorithms and ranges

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

`<algorithm>`, `<numeric>`, ranges ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Fill a list with 1 to 10 and print its sum, how many are even, the largest
square, the first number after reversing, the odd numbers tripled (through a
filtered and transformed view) and whether a sorted list holds 8.

## Concepts

`std::iota`, `std::accumulate`, `std::ranges::count_if`, `transform`, `max_element`, `reverse`, `sort`, `binary_search`, `std::views::filter` and `transform` piped.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The calls | the `std` pack's library blocks and the generic function block | [03 §3.11](../../../docs/spec/03-block-language.md#311-the-catalog-and-library-packs) | M4 |

M3's closed table has some of these calls; the rest come with the `std`
pack (decision M4-D5: built-in packs only).

## Test data

No input: the sum 55, 5 even, the largest square 100, the odd numbers
tripled 27 21 15 9 3.
