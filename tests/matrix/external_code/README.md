# Calling existing C code

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Calling existing C/C++ code ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Two functions and a struct are existing C code. Make blocks of them and
print a text's checksum and the distance between two points.

## Concepts

`extern "C"` code, a C struct used as a type, calling C functions with C types.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The existing code | *C++ declarations* (or a library profile) | [03 §3.10](../../../docs/spec/03-block-language.md#310-raw-c-blocks) | M4 |
| The blocks made of it | *declare external function*, *declare external type* | [03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix) | M4 |

The matrix names *declare external function/type* as the way; the
blocks are W4's.

## Test data

No input: the checksum of *Blocks2Cpp* is 2737; (1, 2) to (4, 6) is 7.
