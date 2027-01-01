# Files and folders

An M4 matrix program ([index](../README.md)). Status: pending, until the
blocks it needs arrive in M4.

## The row

Streams, files, `<filesystem>` ([03 §3.12](../../../docs/spec/03-block-language.md#312-c-coverage-matrix)).

## The program

Read words from the input until it ends and count them. Create a folder,
write three files into it, list the `.txt` files in name order, delete the
`.log` file and then the folder with what is left. The program leaves the
project folder as it found it.

## Concepts

Reading a word at a time until the input ends, `std::filesystem::create_directory`, `directory_iterator`, a path's extension and file name, `remove`, `remove_all`, `exists`.

## Blocks

| For | Block | Spec | Arrives |
| --- | --- | --- | --- |
| Reading | *read word*, with the console stream blocks | [03 §3.7.6](../../../docs/spec/03-block-language.md#376-input--output) | M4 |
| The filesystem | *create folder*, *for each file in folder*, *delete file*, from the filesystem pack | [03 §3.7.10](../../../docs/spec/03-block-language.md#3710-files) | M4 |

The filesystem pack has its own threat review (M3-D3): a program touches
only what its blocks name, here a folder inside its own. The run check
fails a program that leaves anything behind.

## Test data

Five words on two lines; the files *a.txt*, *b.txt* and *c.log*.
