# Classes across modules

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Multiple files / headers (classes in headers) ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Write an inventory class in a module of its own, shared with the others,
with a method to add an item and a count, one for the total and one for a
summary. In the main module, fill a shelf with three items and print its
summary and total.

## Concepts

A class shared by a module: its definition in the header, its members defined out of line in the module's `.cpp`, used from another module.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The class | *class* with *share with other modules* ☑ | [03 §3.7.9](../../../docs/spec/03-block-language.md#379-types-structs-classes-enums) | M4 |
| The modules | the module strip, *use header of module* | [03 §3.7.13](../../../docs/spec/03-block-language.md#3713-organisation) | M4 |

The reference is one file, marked where each part of the three files
goes (`inventory.hpp`, `inventory.cpp`, `main.cpp`): the test compares what
the program prints. ADR-0019 says how a shared class is split.

## Test data

No input: apples ×12, pears ×5, plums ×8, 25 in all.
