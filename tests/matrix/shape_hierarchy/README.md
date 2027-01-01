# Shapes: inheritance and polymorphism

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Inheritance (incl. multiple), `virtual`/`override`/`final`/abstract ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Write an abstract class for a shape, with a name, an abstract method for
its area and a method that describes it. Write a circle and a rectangle
that inherit from it, and a square that inherits from the rectangle and
cannot be inherited from. Keep the shapes in one list of owning pointers to
the base class, print each one's description and the total area. Then make
a sign that is both a rectangle and something with a label, and print its
description with its label.

## Concepts

An abstract class (a pure virtual method), `override`, `final` on a class, a base-class constructor called from a derived one, calls through a pointer to the base class, the virtual destructor the class block adds, multiple inheritance.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The classes | *class … inherits* (public; a second base with ⊕), *method* with `⚙` *const*, *abstract*, *override*; the class `⚙` *final* | [03 §3.7.9](../../../docs/spec/03-block-language.md#379-types-structs-classes-enums) | M4 |
| The list | a list of unique pointers to *Shape*, *make unique … with* | [03 §3.7.12](../../../docs/spec/03-block-language.md#3712-memory-concurrency-generics-advanced) | M4 |
| The loop | *for each* (read-only), where `.` becomes `->` | [03 §3.13.3](../../../docs/spec/03-block-language.md#3133-classes-inheritance-polymorphism) | M4 |

Its first part is 03 §3.13.3's worked example. Areas are printed with two
decimals, so the output does not depend on how a `double` prints.

## Test data

No input: a circle of radius 2, a 3-by-4 rectangle, a square of side 2.5
(30.82 in all) and a 1.5-by-0.5 sign labelled *EXIT*.
