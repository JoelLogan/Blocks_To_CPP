# A linked list: pointers, references, smart pointers and move

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Pointers, references, smart pointers, move semantics ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Build a singly linked list of numbers read from the input, each node
owning the next through a unique pointer, with a function that puts a
number in front. Print the first number and the sum (walking the list
through plain pointers). Double a number through its address, show how
many owners a shared pointer has, and hand a list of words to a function
that takes it by moving.

## Concepts

`std::unique_ptr` and `std::make_unique`, `std::shared_ptr` and its count, raw pointers that do not own, `->`, the address of and the value at, a reference, `std::move`, a *moved* (`&&`) parameter.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| Pointers | *address of*, *value at*, *null*, *(p) is null* | [03 §3.7.12](../../../docs/spec/03-block-language.md#3712-memory-concurrency-generics-advanced) | M4 |
| Smart pointers | *make unique … with*, *make shared … with* | [03 §3.7.12](../../../docs/spec/03-block-language.md#3712-memory-concurrency-generics-advanced) | M4 |
| Moving | *move*, the *moved* parameter mode | [03 §3.7.7](../../../docs/spec/03-block-language.md#377-functions) | M4 |

The program never uses a list after moving it: the analyser warns on a
moved-from variable's later use (03 §3.7.12), and a block project must be
free of diagnostics to become an example.

## Test data

Three numbers, 10, 20 and 30, pushed in front: the first is 30, the sum
60.
