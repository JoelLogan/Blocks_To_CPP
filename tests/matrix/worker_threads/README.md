# Threads, locks, atomics and futures

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Threads, mutexes, atomics, `async`/`future`, condition variables ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Add up 1 to 1000 in four threads, each adding its quarter to a locked
total and counting its numbers in an atomic counter. Add up 1 to 100 in the
background and wait for the result. Then hand five jobs to a worker thread
through a queue it waits on with a condition variable, and print what it
handled.

## Concepts

`std::jthread` (joined at the end of its scope), `std::scoped_lock`, `std::atomic`, `std::async` and `std::future`, a condition variable's wait and notify.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| The blocks | *start thread … running*, *wait for thread*, *with lock on*, *run in background … as*, *result of*; the atomic counter and the condition variable (M4-D9) | [03 §3.7.12](../../../docs/spec/03-block-language.md#3712-memory-concurrency-generics-advanced) | M4 |

The output does not depend on scheduling: every thread is joined before
its result is printed, and shared values are locked or atomic. It ran with
ThreadSanitizer (no warning) and 50 times under AddressSanitizer with the
same output.

## Test data

No input: 1000 counted, the sums 500500 and 5050, and 15 from the jobs 1
to 5.
