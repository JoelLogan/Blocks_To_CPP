# Type aliases

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Enums (scoped + unscoped), type aliases, namespaces ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Name a row of whole numbers and a grid of rows with type aliases. Write a
function that builds a multiplication table of a given size as a grid, and
one that adds up a grid. Ask for the size, print the table and its sum.

## Concepts

`using` aliases, an alias of an alias, aliases as parameter and result types.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The aliases | *type alias* | [03 §3.7.9](../../../docs/spec/03-block-language.md#379-types-structs-classes-enums) | M4 |
| The rest | *define* with a result, lists, nested *for each* | [03 §3.7.8](../../../docs/spec/03-block-language.md#378-collections) | M4 |

Enums and namespaces are green since M3; this program covers the row's
last part. Each row is printed with a space after every number.

## Test data

Size 3: the table 1–9 and the sum 36.
