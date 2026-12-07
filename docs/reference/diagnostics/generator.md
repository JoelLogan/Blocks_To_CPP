# Generating C++ (`B2C-E07xx`)

These problems come from turning the analysed program into C++
([spec §6.8](../../spec/06-compiler-pipeline.md#68-stage--desugaring-and-emission)).
Blocks the analyser accepts should always generate complete C++, so most of
these point at a bug in Blocks2Cpp rather than a mistake in your blocks.

## B2C-E0701: part of the program could not be turned into C++

**Severity:** error · **Source:** generator

**What it means:** the code generator needed a placeholder (`0 /* error */`,
`/* error */;` or an `int /* error */` type) for part of a program that
passed every check. Code with a placeholder would still compile, but it would
not do what the blocks say, so Blocks2Cpp refuses to build it.

**Example message:** *Part of this program could not be turned into C++, so
it was not built. This looks like a bug in Blocks2Cpp; please report it with
the project file.*

**How to fix:** this is almost always a bug in Blocks2Cpp. Please report it
(see [SECURITY.md](../../../SECURITY.md) if the project could be used to
attack someone, otherwise open an issue) and attach the project file. As a
workaround, look for very deeply nested blocks or expressions and split them
into smaller pieces, for example by storing a part in a variable first.

## B2C-E0702: libraries are not supported yet

**Severity:** error · **Source:** generator

**What it means:** the project's build settings list libraries (resolved
through machine-local library profiles, spec §7.4.4). This version of
Blocks2Cpp cannot build projects that use them yet.

**Example message:** *This project uses libraries, which this version of
Blocks2Cpp cannot build yet.*

**How to fix:** remove the libraries from the project's build settings, or
use a newer version of Blocks2Cpp.

## B2C-E0703: part of the standard library newer than the project's C++

**Severity:** error · **Source:** analyser (a *use namespace* block);
catalog (the resolve stage, a block)

**What it means:** a *use namespace* block (*in this file* or *here*) names
a standard namespace that arrives with a newer C++ standard than the
project's: `std::numbers`, `std::ranges` and `std::views` need C++20
([spec §6.14.3](../../spec/06-compiler-pipeline.md#6143-where-directives-go)
rule 6). The block's menu offers them only from C++20, so a block holds one
when the project's standard was changed after it was chosen, or the file
was edited by hand. The resolve stage reports the same code for a block
whose every form needs a newer standard, as the block catalog says (its
`requires` table without `fallback = true`); no block of the catalog is
reported now: *format … with*, which writes `std::format` under C++20,
writes the same text with a helper, `b2c::format`, under C++17.

**Message:** "`std::ranges` needs C++20 or newer, and this project is for
C++17. Choose C++20 or newer in the project settings, or another
namespace." For a block of the catalog, it names the block: "The "format"
block needs C++20 or newer, and this project is for C++17. Choose C++20 or
newer in the project settings, or use other blocks."

**How to fix:** choose C++20 or newer in the project settings, or choose
another namespace (or other blocks).
