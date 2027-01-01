# User exception classes

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Exceptions (the user exception classes) ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Write two exception classes for withdrawals from a balance of 1000: an
invalid amount (zero or less), derived from `std::invalid_argument`, and
insufficient funds, derived from `std::runtime_error`, which also knows how
much was missing. Ask for a number of withdrawals and each amount, try
each one and say what happened, then print the final balance.

## Concepts

Classes derived from standard exceptions, a constructor that passes a message to its base, an exception with a field and a method, `throw`, catching by the most derived class first.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The classes | *class … inherits* a standard error, *when created with* calling the base's constructor | [03 §3.7.9](../../../docs/spec/03-block-language.md#379-types-structs-classes-enums) | M4 |
| Errors | *throw*, *try … catch* with the user's classes | [03 §3.7.11](../../../docs/spec/03-block-language.md#3711-errors) | M4 |

M3's *catch* lists the standard errors only; M4 adds the project's own
exception classes to its menu.

## Test data

Four withdrawals: 250, −10 (invalid), 40 and 900 (short by 190), which
leaves 710.
