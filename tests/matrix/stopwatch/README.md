# A seed, the clock and the stopwatch

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

`<chrono>`, `<random>` ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Seed a random engine with 2027 and print its first three numbers (each
modulo 100). Time a pause of 20 ms with a stopwatch and print that it
lasted at least that long, and how long. Print whether today is after the
start of 2026.

## Concepts

A seeded `std::mt19937`, `std::chrono::steady_clock`, a duration cast to milliseconds, `std::this_thread::sleep_for`, `system_clock` and a calendar date.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The blocks | *set random seed*, the clock, the stopwatch, *wait* | [03 §3.7.12](../../../docs/spec/03-block-language.md#3712-memory-concurrency-generics-advanced) | M4 |

The expected output is a pattern (`stdout.regex`) because the elapsed
time varies. The seeded numbers do not: the standard fixes `std::mt19937`'s
sequence, and the reference takes the engine's own numbers, not a
distribution's, whose algorithm each library chooses.

## Test data

No input: the seed 2027 gives 61, 27 and 69.
