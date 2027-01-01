# String views and formatting

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

`std::string`, `string_view`, formatting, `<iomanip>` ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Ask for a full name and, through a `std::string_view` and without copying
it, print its first word, whether it starts with *Ada* and its length. Then
print text padded to a width on the left and on the right, a number padded
with zeros, a decimal with three places and a number in hexadecimal.

## Concepts

`std::string_view` as a parameter and result, `starts_with`, `substr`, `std::setw`, `std::left`, `std::right`, `std::setfill`, `std::setprecision`, `std::hex`.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The view | `std::string_view` in the type picker, its members from the `std` pack | [03 §3.11](../../../docs/spec/03-block-language.md#311-the-catalog-and-library-packs) | M4 |
| Formatting | *format … with*, the `<iomanip>` blocks of the `std` pack | [03 §3.7.4](../../../docs/spec/03-block-language.md#374-text) | M4 |

`std::format` is not used: GCC 11 and 12, which the app supports, have no
`<format>`.

## Test data

*Ada Lovelace*: the first word *Ada*, length 12.
