# A bank account class

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Structs, classes, access control, constructors, destructors, initialiser lists ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Write a class for a bank account with an owner and a balance, both
private. Its constructor takes the owner and the opening balance; it has a
method to deposit, a method to withdraw that refuses more than the balance
and says whether it worked, and read-only methods for the owner and the
balance. When an account is destroyed it says it is closing. Ask for the
owner, the opening balance and a number of operations, each a letter (`d`
to deposit, `w` to withdraw) and an amount. Print what each operation did
and the final balance.

## Concepts

A class with private fields, a constructor with a member-initialiser list, a destructor, `const` methods, methods that change the object, an object destroyed at the end of its scope.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The class | *class*, *field* (private), *method* (`⚙` *const*), *when created with* (the initialiser list), *when destroyed* | [03 §3.7.9](../../../docs/spec/03-block-language.md#379-types-structs-classes-enums) | M4 |
| Calls | a method call on an object | [03 §3.7.9](../../../docs/spec/03-block-language.md#379-types-structs-classes-enums) | M4 |
| Input and the loop | *ask*, *repeat*, *if … else* | [03 §3.7.6](../../../docs/spec/03-block-language.md#376-input--output) | M4 |

The destructor's message is the last line: the account lives in `main`'s
scope, so it is destroyed as `main` returns, after the final balance.

## Test data

Owner *Ana Silva*, opening balance 100, then five operations: deposit 50,
withdraw 30, withdraw 500 (refused), deposit 5, withdraw 125, which leaves
0.
