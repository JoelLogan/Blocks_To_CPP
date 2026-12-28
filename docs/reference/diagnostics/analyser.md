# Analyser diagnostics

The analyser (crate `b2c-lang`) checks a project after its blocks have been
matched against the catalog. It reports problems with names, types, program
structure and flow, plus a few lints. See
[spec §6.4–6.6](../../spec/06-compiler-pipeline.md#64-stage--lowering-to-the-semantic-ast)
for the design and [§6.12](../../spec/06-compiler-pipeline.md#612-diagnostics-model)
for the diagnostics model.

* **Errors** block building and running. The analyser reports an error only
  when it is certain: when g++ would reject the generated code, or when the
  generated code would not mean what the blocks say.
* **Warnings** point at code that is legal C++ but probably a mistake.
* **Info** notes never need action.

Every diagnostic points at a block, and at the part of the block where the
problem is: a field (such as `NAME`), a value input (such as `COND0`), or a
range of pieces (tokens) inside an expression typed into a slot. The
expression with the problem gets the type *unknown*, and nothing involving
an unknown value is reported again, so one mistake gives one message.

Examples use the block notation of [spec §3.2](../../spec/03-block-language.md#32-notation-used-in-this-document):
`[x]` is a field, `(value)` a value input, `<cond>` a condition.

Codes by area:

| Codes | Area |
|-------|------|
| `B2C-E02xx` | Names and scopes |
| `B2C-E03xx` | Types and conversions, and division by zero (`B2C-E0316`) |
| `B2C-E04xx` | Structure, flow and expression slots |
| `B2C-W05xx`, `B2C-I05xx`, `B2C-E0517` | Lints, and numbers too large (literals and worked-out calculations) |

## B2C-E0201 Not declared

* **Severity:** error
* **Meaning:** a block or expression refers to a variable or function that is
  declared nowhere in the project. This happens when the block that created
  it was deleted, or when a project file was edited by hand. Pasting reports
  it too, for a pasted block that refers to a variable or function with no
  match where it was pasted; the message then names the original. A type
  setting or a function input's type that names a struct or enum that was
  deleted gets it too, at that setting, and a `use namespace` block whose
  namespace was deleted.
* **Example:** the `create [int] [score]` block was deleted, but
  `print (score)` still refers to it.
* **Message:** "This refers to a variable or function that doesn't exist (any
  more). Choose another one, or create it again." / "This type refers to a
  struct or enum that doesn't exist (any more). Choose another type." / "This
  block uses a namespace that no longer exists. Choose another one, or remove
  the block."
* **How to fix:** pick another variable in the block's dropdown, or create the
  variable again with a `create variable` block; for a type, choose another
  type.

## B2C-E0202 Used before it is created

* **Severity:** error
* **Meaning:** a variable is used above the block that creates it, in the same
  group of blocks (or a group nested inside it). A variable exists only from
  its `create` block onwards. Also reported when an `auto` variable is used in
  its own starting value, because its type is not known yet, and when the
  path of *open file* uses the file it opens.
* **Example:**

  ```text
  print (total)
  create [int] [total] = (0)
  ```

* **Message:** "`total` is used before it is created. Move this block below
  the block that creates `total`." / "`data` is the file this block opens,
  so its path can't use it: C++ would read the new file there. Rename the
  file or the variable."
* **How to fix:** move the `create` block above the first block that uses the
  variable.

## B2C-E0203 Out of scope

* **Severity:** error
* **Meaning:** a symbol is used outside the part of the program where it
  exists: a variable created inside an `if` or a loop is used after it, a
  variable of `when program starts` is used in a function, a function's input
  is used outside the function (also in a default value of an input), or a
  `for` counter is used outside its loop (including in the loop's own start,
  end or step). Also a `use namespace` block naming a namespace that only
  other modules have, none of which shares anything in it, so this module's
  file cannot see it.
* **Example:**

  ```text
  if <ready> then
  │ create [int] [bonus] = (10)
  print (bonus)
  ```

* **Message:** "`bonus` can't be used here: it only exists from the block that
  creates it to the end of that group of blocks (including the blocks nested
  inside them)." / in a default value: "`first` is an input of the function
  `make`, and a default value can't use the inputs: C++ works it out before
  the function runs. Use a value, or a constant, instead." / for a `use
  namespace` block: "`geo` can't be used in this module: its definitions are
  in other modules, which share none of them. Share one of them, or use
  `geo` in a module that has it."
* **How to fix:** create the variable earlier, outside the inner group of
  blocks, and only *set* it inside. To share a value with a function, pass it
  as an input.

## B2C-E0204 Created in a disabled or unattached block

* **Severity:** error
* **Meaning:** the symbol is created by a block that is disabled (or inside a
  disabled block), or by a block that is not attached to `when program
  starts` or a function. Such blocks are not part of the program.
* **Example:** `create [int] [lives]` is disabled, but `print (lives)` is not.
* **Message:** "`lives` is created in a disabled block. Enable that block, or
  choose something else."
* **How to fix:** enable the block (or attach it to the program), or stop
  using the symbol.

## B2C-E0205 Hidden by another name

* **Severity:** error
* **Meaning:** blocks refer to symbols by identity, but C++ code refers to
  them by name. Here the block refers to a variable or input, while a newer
  variable with the same name hides it, so the C++ code would use the newer
  one, and C++ has no way to name the hidden one. Also reported when the
  path of *open file* reads a variable called like the file it opens: C++
  declares the stream from its name on, so `std::ifstream data(data);`
  would read the new stream. And when a default value of a struct's field
  names a global, or calls a function, called like any field of that
  struct: inside a struct, C++ finds the field.

  A global or a function hidden by a local variable, a function's input, a
  loop variable, a caught error or an opened file is not this error: the
  code names it `::count` (or `geo::count` in a namespace), which C++
  finds, and only the hiding name is warned about
  ([`B2C-W0501`](#b2c-w0501-name-hides-another)). That includes a default
  value of a function input that names a global, or calls a function,
  called like that input or an input before it (`int n = ::count`).
* **Example:**

  ```text
  create [int] [x] = (1)
  if <ready> then
  │ create [int] [x] = (x + 1)      ← this `x + 1` means the outer x
  ```

  In C++, `int x = x + 1;` reads the new, uninitialised `x`.
* **Message:** "This refers to an outer `x`, but a newer variable also called
  `x` hides it here, so C++ would use the newer one. Rename one of them." /
  for a field's default value, "This uses the global `count`, but `Point`
  has a field called `count`, and inside a struct C++ finds the field by
  that name, also in default values. Rename the field or the global."
* **How to fix:** give one of the two symbols a different name.

## B2C-E0206 Definition of another module

* **Severity:** error
* **Meaning:** a block uses a function, a global, a struct or an enum of
  another module that the module does not share: a call, a global read or
  set, or a type (of a variable, an input, a field or *new … with*). A
  module uses its own definitions and those the other modules share
  (*share with other modules* on their blocks), which their headers
  declare.
* **Message:** "`helper` belongs to module `utils`, which does not share
  it. To use it here, tick 'share with other modules' on its 'define'
  block." For a global: "… on its 'global' block."; for a struct or an
  enum: "`Student` belongs to module `util`, which does not share it. To
  use it here, tick 'share with other modules' on its 'struct' block." (or
  *'enum' block*), with the place where it is created as a related place.
* **How to fix:** share the definition in its module, or move it into the
  module that uses it.

## B2C-E0207 Wrong kind of symbol

* **Severity:** error
* **Meaning:** a function is used as a value without calling it, a variable is
  called like a function, or a block tries to change a function. Also a type
  that refers to a symbol that is not a struct or an enum (a variable chosen
  as a type), a struct or enum of a kind the block does not take, and a
  member that the chosen struct or enum does not have ("`speed` is not a
  field of `Student`.").
* **Example:** typing `area * 2` in a slot, where `area` is a function.
* **Message:** "`area` is a function, not a value. To run it and use its
  result, call it: use its call block or write area() in an expression." /
  "`geo` is a namespace, not a variable: choose one of the definitions it
  holds." / for a `use namespace` block: "`inner` is inside the namespace
  `geo`, and only a namespace that is not inside another one can be used in
  a file. Use `geo` instead." (*use namespace … here*: "… can be used
  here.") / "`total` is not a namespace. Choose a namespace to use."
* **How to fix:** call the function (`area(3, 4) * 2`), or pick a variable
  instead.

## B2C-E0210 Duplicate name

* **Severity:** error
* **Meaning:** two variables (or function inputs) with the same name exist in
  the same scope, which C++ does not allow. A function's body counts as the
  same scope as its inputs, and a `for` loop's body as the same scope as its
  counter. Also two fields of a struct, or two values of an enum, with the
  same name; a field named like its struct; a struct or enum named like
  another struct, enum or function of its module; a global named like
  another global, a struct, an enum or a function of its module; two
  modules sharing definitions with one name (two shared functions are
  `B2C-E0211`); and a variable, function
  input, loop item, caught error, the program's arguments or a field named
  like a struct or enum (the generated C++ names the type as it is, so C++
  would find the other name instead). Also a namespace named like a
  function, struct, enum or global of any module, shared or not, in the same
  enclosing namespace.
* **Example:**

  ```text
  create [int] [count] = (0)
  create [int] [count] = (1)
  ```

* **Message:** "There is already a variable called `count` here. Choose
  another name." / "Two fields of `Student` are called `mark`. Rename one of
  them." / "A field can't have the name of its struct (`Student`). Rename
  the field." / "There is already a struct or enum called `Student`. Rename
  one of them." / "There is already a global called `total`. Rename one of
  them." / "There is already a function called `area`, and C++ would not
  know which of the two the name means. Rename the global or the other one."
  / "`Student` is the name of a struct, so C++ would not find the struct by
  that name where `Student` exists. Choose another name." / "A field can't
  have the name of a struct or an enum: inside `Car`, C++ would find the
  field `Color` instead of the enum. Rename the field." / "`Point` is
  already shared by module `shapes`. Two modules can't share definitions
  with one name, so rename one of them." / "There is already a function
  called `helper` of module `utils` in the same place, and C++ would not
  know which of the two the name means. Rename the namespace or the
  function."
* **How to fix:** rename one of them.

## B2C-E0211 Duplicate function

* **Severity:** error
* **Meaning:** two functions of a module have one name, and a call could not
  tell them apart: some number of arguments that both take gives the same
  list of input types (counting inputs with default values, and ignoring
  whether an input is a copy, editable or read-only). Functions with one name
  and different inputs (overloads) are fine: `area` of two `int`s and `area`
  of two `double`s. Also two modules that both share a function with one
  name, whatever their inputs: the functions of one name that are shared
  must be in one module, since otherwise what a call means would depend on
  which headers its file includes. Functions that are not shared may have
  the same name in different modules.
* **Example:** `define [area] with ([int] w) ([int] h)` twice, or `define
  [show] with ([int] n)` beside `define [show] with ([int] n) ([int] width =
  (0))`, since `show (1)` fits both.
* **Message:** "Two functions called `area` take the same inputs (int, int),
  so a call could not tell them apart." / "Two functions called `beep` can
  both be called with no inputs, so a call could not tell them apart." /
  "`show` is already shared by module `report`. Overloads of a shared
  function must be in one module, so rename this one."
* **How to fix:** change the inputs of one of the functions, or rename one,
  e.g. `circle_area` and `rectangle_area`.

## B2C-E0212 Duplicate symbol ID

* **Severity:** error
* **Meaning:** two blocks declare a symbol with the same internal ID. This
  only happens in a damaged project file; the first declaration is kept.
* **Example:** a project file edited by hand, where two `create variable`
  blocks both declare `"sym": "sym_score"`.
* **Message:** "This block declares a symbol that another block already
  declares (they share an ID). The project file may be damaged: delete this
  block and create it again."
* **How to fix:** delete the reported block and create it again.

## B2C-E0213 Name of a shared definition

* **Severity:** error
* **Meaning:** in a project of several modules, a definition that is not
  shared has the name of a shared definition of the same namespace, in its
  own module or in another one. Once the module's C++ file includes the
  other header, both definitions are found by that name and C++ cannot tell
  which one a use means, so the name is refused in every module, whatever
  the file includes.
* **Example:** module `convert` shares `scale`, and module `main` has its
  own `scale` that it does not share; or module `stock` shares the global
  `count`, and module `main` has a global `count` of its own.
* **Message:** "`scale` is also shared by module `convert`. A function that
  is not shared can't have the name of a shared function of any module: once
  this file includes `convert.hpp`, C++ could not tell the two apart. Rename
  this `scale`." (it names the kinds of both: *A struct that is not shared
  can't have the name of a shared global variable …*). When the file does
  include that header, the message says
  why, and the problem's related places show the use and each header on the
  way: "`scale` is also shared by module `convert`, whose header
  `convert.hpp` this file includes because it uses `to_celsius`. Rename this
  `scale`." / "… this file includes through `table.hpp`, which it includes
  because it uses `print_table`. …" / "… this file includes because a 'use
  header of module' block names it. …" / in the same module: "`pick` is also
  the name of a function this module shares, and C++ could not tell the two
  apart. Rename one of them, or share this one too."
* **How to fix:** rename one of the two, or share the module's own one and
  use it instead.

## B2C-E0214 Shared definition needs one that is not shared

* **Severity:** error
* **Meaning:** a shared definition goes into its module's header, and what
  the header shows of it (a function's inputs, result and default values; a
  struct's fields and their default values; a constant's or a global's type)
  names a definition of the module that is not shared. Other modules could
  not use it.
* **Example:** a shared function `area` with an input of type `Box`, where
  the struct `Box` is not shared.
* **Message:** "`area` is shared, but its input `box` has the type `Box`,
  which is not. Share `Box` too." / "`kind_of` is shared, but the type of
  its input `boxes` uses `Box`, which is not. Share `Box` too." / "`kind_of`
  is shared, but its result has the type `Kind`, which is not. Share `Kind`
  too." / "`scaled` is shared, but the default value of its input `x` uses
  `unit`, which is not. Share `unit` too." / "`Crate` is shared, but its
  field `box` has the type `Box`, which is not. Share `Box` too." / "`Crate`
  is shared, but the default value of its field `size` uses `unit`, which
  is not. Share `unit` too." / "`kFirst` is shared, but its type is `Kind`,
  which is not. Share `Kind` too." / "`spare` is shared, but its type uses
  `Box`, which is not. Share `Box` too." What a function's body, a
  variable's starting value or a constant's value uses never counts: they
  are only in the module's own file. A shared constant whose value names
  something not shared is declared `extern const` in the header, so other
  modules can't use it where a value fixed when the program is built is
  needed (`B2C-E0424`).
* **How to fix:** share the definition it names too, or stop sharing the
  first one.

## B2C-E0215 Name of the standard library

* **Severity:** error
* **Meaning:** with a `use namespace` block or *Textbook style*, a struct,
  enum or namespace of the program has a name that a used namespace also
  declares as a type or a namespace (`list`, `pair`, `chrono`), so C++ would
  find the standard one where the program means its own. Only the names of
  the project's C++ standard count. A type counts in each module that uses
  it (its own module among them); a namespace in each module that names it
  (opens it, uses one of its definitions from outside it, or names it in a
  `use namespace` block). With *Textbook style* a file counts as using
  `std` when it includes a standard header, which is where Textbook style
  writes `using namespace std;`. A user namespace in use can clash the same
  way.
* **Example:** a struct `list` in a module that prints something, with
  *Textbook style* on.
* **Message:** "`list` is also the name of a type in the standard library
  (`std`), which 'use namespace' or Textbook style makes visible where this
  struct is used, so C++ would not know which one `list` means. Rename the
  struct, for example to `List`." / for a namespace: "`chrono` is also the
  name of a namespace or type in the standard library (`std`), which 'use
  namespace' or Textbook style makes visible where this namespace is named,
  so C++ would not know which one it means. Rename the namespace, for example
  to `Chrono`."
* **How to fix:** rename it, for example with a capital letter (`List`).

## B2C-E0216 Name that several definitions share

* **Severity:** error
* **Meaning:** a name typed in an expression slot (or a Quick Insert line)
  could mean more than one thing where it is, so the editor keeps it as you
  typed it and the slot is unfinished. C++ looks for a name in the
  function, then in each namespace around it from the innermost out, then
  in the global namespace together with every namespace that a
  `use namespace` block or *Textbook style* makes visible there, and stops
  at the first that has the name. When that place has several definitions
  of the name (a function `max` of the program and the standard
  `std::max`, or a global `area` and `geo::area` with *use namespace geo*),
  C++ could not tell which one is meant. A variable or input of the name
  hides every definition, and a namespace around the slot hides the global
  namespace, so neither is reported. A name that C++ finds nowhere but that
  several namespaces declare (`geo::area` and `shapes::area`, typed outside
  both) is reported too. A name chosen from a block's menu, or one already
  in a slot that you do not edit, is never looked up again, so it is never
  reported.
* **Example:** `max(a, b)` typed in a slot, with *Textbook style* on and a
  function `max` in the program.
* **Message:** "`max` could mean `::max` or `std::max`: both are visible
  here, so C++ can't tell which one you mean. Write the one you mean." /
  with more: "`max` could mean `::max`, `geo::max` or `std::max`: all of
  them are visible here, …"
* **How to fix:** write the name in full (`::max`, `geo::max`, `std::max`),
  or choose a quick fix: *Use “::max”*, *Use “std::max”*, one for each,
  in Problems and in the block's menu.

## B2C-E0219 Namespaces nested too deeply

* **Severity:** error
* **Meaning:** *namespace* blocks are nested more than 14 deep. The first
  namespace past the limit is reported; the ones inside it are not reported
  again.
* **Message:** "This namespace is inside 14 other namespaces, which is as
  deep as namespaces go. Move it, or the namespaces in it, out of one of the
  namespaces around it."
* **How to fix:** move some of the definitions into a namespace that is
  nested less deeply.

## B2C-E0220 Invalid name

* **Severity:** error
* **Meaning:** a name is not a valid C++ identifier for user code
  ([spec §8.4.1](../../spec/08-security.md#841-identifiers)). A name must start
  with a letter (A–Z or a–z), contain only letters, digits and underscores,
  be at most 64 characters long, contain no `__`, and not be a C++ keyword, a
  standard macro (such as `NULL`) or a name reserved by Blocks2Cpp (`main`,
  `std`, anything starting with `b2c`). Function names must also not clash
  with C library names such as `abs` or `time`, or with the C++ standard
  library functions that read numbers from text (`stoi`, `stod`, …): a call
  such as `stoi(text)` would match both functions.
* **Example:** `create [int] [2fast]`, or `define [abs]`.
* **Message:** "`int` can't be used as a name: `int` is a C++ keyword."
* **How to fix:** choose another name.

## B2C-E0221 Module name kept for Blocks2Cpp

* **Severity:** error
* **Meaning:** a module's name starts with `b2c` (in any case), which is
  kept for the files Blocks2Cpp writes itself, such as `b2c_support.hpp`.
  The project still opens, so the module can be renamed, but it does not
  build, run or export. Until then its file is shown as `module<N>.cpp`,
  with `N` the module's place in the project.
* **Example:** a module called `b2c_tools`.
* **Message:** "Module names that start with `b2c` are kept for files that
  Blocks2Cpp writes. Rename the module."
* **How to fix:** rename the module.

## B2C-E0301 Wrong type of value

* **Severity:** error
* **Meaning:** a value of one type is used where another type is needed, and
  C++ cannot convert it (or would convert it to something unexpected): text
  where a number or true/false value is needed, a number or true/false value
  where text is needed, a question for `ask` that is not text, or a `convert`
  block given text. A character is not text either, except that `set` can
  give a text variable a single character (`s = 'a';` is valid C++, while a
  text variable can't *start* with a character value). It is also a value
  outside the kind of value a block needs (a whole number where a list, a
  set, a queue or a stack is needed), a variable that `ask` can't fill in
  (such as a list), and a block that takes its type from its place plugged
  in where another kind of value is needed. A `for each` loop goes through a
  list, a deque, a set or text, not a map (that is `for each key, value`),
  and its *editable* mode changes the items of a list or a deque only, and
  not those of a list of true/false values. A list, a struct or another
  constructed type converts only to the same type. A block the catalog kept
  as it is (`B2C-E0602`, `B2C-E0603`) checks nothing about the values in its
  inputs, and its own value counts as unknown, so neither is reported here.
* **Example:** `create [int] [age] = ("twelve")`.
* **Message:** "`age` needs a whole number, but this is text. Text is not
  turned into a number automatically." / "`ages` is a map from text to int,
  but this block goes through a list, a deque, a set or text. Use 'for each
  key, value' for a map." / "The items of a list of true/false values can't
  be changed one by one in a loop. Choose 'copy', and use 'set item' to
  change an item." / "Only text or a character can be added to the end of
  `s`, but this is a whole number. Use the 'as text' block to add it as
  text." / "Only a true/false variable can be flipped, but `n` holds a whole
  number."
* **How to fix:** use a value of the right type. Use `join` to turn numbers
  into text.

## B2C-E0302 Operator used with the wrong values

* **Severity:** error
* **Meaning:** an operator does not work with these values: arithmetic or
  `mod` on text, comparing text with a number or character, `and`/`or`/`not`
  on text, `change by` on a text variable, `change … add to the end` on a
  variable that is not text, or a bitwise `change` (`&=`, `|=`, `^=`, `<<=`,
  `>>=`) on a variable that is not an `int`. In a slot, the bitwise
  operators `&`, `|`, `^`, `~` and the shifts `<<`, `>>` take whole numbers
  only (`int` or `char`; a true/false value is refused, since `&&` and `||`
  are meant), and `[ ]`, `.at`, `size()`, `length()`, `empty()`, `front()`,
  `top()`, `contains` and `substr` are refused on values they do not work
  on ("`length()` works on text, but `v` is a list of int."). Arithmetic,
  the signs and
  `change by` need numbers (or true/false values), and `and`, `or` and `not`
  true/false values (or numbers), so a list or a struct is refused there
  too. Two values that are not numbers, true/false values or text can be
  compared only when they have the same type and that type is comparable
  (see `B2C-E0313`): "Can't compare a list of int with a list of double."
* **Example:** `(name) - (1)` where `name` is text.
* **Message:** "Can't subtract text: - only works with numbers." / "`n`
  holds a whole number, and 'add to the end' only works on text. Choose
  another operation in this block's menu."
* **How to fix:** use values of the right type, or a block meant for text
  (such as `join`).

## B2C-E0303 Text added with +

* **Severity:** error
* **Meaning:** `+` is used with text and a value that is not text or a
  character. In C++, `+` joins a `std::string` with another `std::string`,
  with quoted text or with a character, in either order, and Blocks2Cpp
  accepts exactly that (`name + "!"`, `'(' + name`, `"Hi " + name`; two
  pieces of quoted text are joined too, and the generated C++ then turns the
  first one into a `std::string`, as in `std::string("a") + "b"`). Text and a
  number or a true/false value do not join with `+`: `name + 1` does not
  compile, and `"Score: " + 1` compiles but does something else entirely, so
  the `join` block is needed. Two characters are not text: `'a' + 'b'` adds
  their codes as whole numbers, as in C++.
* **Example:** `"Score: " + score` typed in a slot, where `score` is a whole
  number.
* **Message:** "Text can't be added to a whole number with +: + joins text
  only with text or a character. Use the 'join' block to put text and other
  values together."
* **How to fix:** use `join ("Score: ") (score)`.

## B2C-E0304 mod with decimal numbers

* **Severity:** error
* **Meaning:** `mod` (`%`) only works with whole numbers; C++ rejects it for
  `double`.
* **Example:** `(7.5) mod (2)`.
* **Message:** "'mod' only works with whole numbers, but this uses a decimal
  number. Use the 'convert' block to make it a whole number first."
* **How to fix:** convert the decimal number with `(x) as [int]`.

## B2C-E0305 No value

* **Severity:** error
* **Meaning:** a function that gives back nothing (`void`) is used where a
  value is needed.
* **Example:** `create [int] [x] = (greet ("Ada"))` where `greet` returns
  nothing.
* **Message:** "`greet` gives back nothing, so it can't be used as a value.
  Use the statement version of the block to just run it."
* **How to fix:** use the statement call block, or make the function return a
  value.

## B2C-E0306 Wrong number of values for a function

* **Severity:** error
* **Meaning:** a call gives a function more values than it has inputs, or
  fewer than its inputs without a default value, or *new … with* has a
  number of parts other than its struct's fields, or the pattern of
  *format … with* has a number of places (`{}`) other than its values, or a
  member function or library function in a slot gets another number of
  values than it takes ("`substr()` takes 2 values, but 1 is given.").
* **Example:** `area (5)` typed in a slot, where `area` has the inputs
  `width` and `height`.
* **Message:** "`area` needs 2 values, but 1 is given." / "`greet` needs 1
  to 2 values, but 0 are given." (`times` has a default value) / "`beep`
  needs at most 1 value, but 2 are given." / "`Student` has 2 fields, but
  this block has 1 part. Choose the struct again so that the block has one
  part for each field." / "The pattern has 1 place for values, but the
  block gives it 2 values. Add or remove values with ⊕ and ⊖, or change the
  pattern."
* **How to fix:** add or remove values in the call block (⊕ / ⊖).

## B2C-E0307 Editable input needs a variable

* **Severity:** error
* **Meaning:** the function can change an *editable* input (`T&` in C++), so
  the call must give a variable of exactly the input's type that may be
  changed, not a value, a calculation, a constant or a loop counter. The
  same holds for an editable input's default value.
* **Example:** `add to (score + 1) (5)` where the first input of `add to` is
  editable.
* **Message:** "The `total` input of `add_to` is editable (the function may
  change it), so it needs a variable, not a value or calculation."
* **How to fix:** pass a variable, or change the input's mode to *copy* or
  *read-only*.

## B2C-E0308 Can't be changed

* **Severity:** error
* **Meaning:** a block changes something that may not change: a constant (a
  `create` block with *const* ticked, or a global constant), the counter of a
  `for` loop, the item of a `for each` loop in *read-only* mode
  (or the key or value of `for each key, value`), a read-only function input,
  or the error a `catch` part caught. A `for each` loop in *editable* mode
  changes the items of its collection, so the collection must be a variable
  that may change. Inside a `for each` (or `for each key, value`) loop over
  a variable, *add*, *remove item at*, *remove* and *clear* can't change
  that variable: C++ may free the items the loop is going through.
* **Example:** `set [max] to (10)` where `max` was created with *const* ticked.
* **Message:** "`max` was created as a constant, so it can't be changed.
  Untick 'const' in its 'create' block if it needs to change." / "`score` is
  read-only: the loop that creates it gives it each item in turn, and the
  blocks inside can't change it. In a 'for each' loop over a list, choose
  'copy' to change a copy of each item, or 'editable' to change the items
  themselves." / for a caught error, "`e` is the error caught by a 'catch'
  part, so it can't be changed. Create a variable for a value that changes."
  / for a global constant, "`kMax` is a global constant, so it can't be
  changed. Choose 'variable' in its 'global' block if it needs to change."
  / for the program's arguments, "`args` holds the program's arguments and
  is read-only. Create a variable set to it to change a copy." / inside a
  loop over it, "`numbers` can't gain or lose items inside a 'for each'
  loop that goes through it: the loop would lose its place. Collect the
  changes in another collection and make them after the loop."
* **How to fix:** untick *const*, choose *variable* in a *global* block, use
  another variable, or change the input's or the loop's mode.

## B2C-E0309 auto without a starting value

* **Severity:** error
* **Meaning:** a variable or a global of type *auto* takes its type from its
  starting value, so it needs one.
* **Example:** `create [auto] [x]`, `global [variable] [auto] [x]`.
* **Message:** "`x` has the type 'auto', so it needs a starting value to take
  its type from. Give it a value, or choose a type."
* **How to fix:** give it a value, or choose a type such as `int`.

## B2C-E0310 Not a number

* **Severity:** error
* **Meaning:** a number block or a number in an expression is not valid C++
  number syntax. Whole numbers are written like `42`, `0x2A` or `0b101`
  (with optional `'` separators); decimal numbers like `3.14`, `.5` or `1e-3`.
  A number may start with one `-` or `+` (`-1`, `+3`), which is applied as a
  sign. A whole number with a leading `0` is not allowed, because C++ would
  read it as octal; it gets its own message. A number with a C++ suffix
  (`5u`, `10L`, `10ull`, `10z`, `2.5f`) is read and checked, then refused,
  because its type (`unsigned`, `long`, `std::size_t`, `float`) is none that
  Blocks2Cpp has yet; the message names the type and what to write instead.
* **Example:** `1.2.3`, `--1`, `012`, `5u`.
* **Message:** "`1.2.3` is not a number. Write whole numbers like 42 and
  decimal numbers like 3.14." For a leading zero: "Write `12`, not `012`: in
  C++ a number that starts with 0 is octal." For a suffix: "`5u` is an
  unsigned number (unsigned int), which Blocks2Cpp doesn't have yet: write
  `5`." / "`2.5f` is a float, which Blocks2Cpp doesn't have yet: write `2.5`
  for a double."
* **How to fix:** correct the number.

## B2C-E0311 Different kinds of values in a conditional value

* **Severity:** error
* **Meaning:** the two choices of `if … then … else` (or `?:`) have types with
  no common type, such as text and a number.
* **Example:** `if <won> then ("yes") else (0)`.
* **Message:** "Both choices must be the same kind of value, but one is text
  and the other is a whole number."
* **How to fix:** make both choices the same kind of value.

## B2C-E0312 Invalid text or character

* **Severity:** error
* **Meaning:** a text value, or the message of `check at compile time`,
  contains the NUL character or is longer than 64 KiB, or a character value
  is not exactly one plain ASCII character, or the pattern of *format …
  with* is not one `std::format` takes: a brace without its pair (`{{` and
  `}}` are a brace of their own), a place other than `{}` or `{:spec}` with
  the spec `[[fill]align][width][.precision][letter]`, or a place that does
  not fit its value (decimal places on a whole number, `{:d}` on text).
* **Example:** `character 'é'`, `character 'ab'`.
* **Message:** "This character can't be used: a character value must be a
  plain ASCII character; use text for 'é'." / "This pattern can't be used
  by 'format': a '{' has no '}' after it (write '{{' for a brace of its
  own)." / "Place 1 of the pattern does not fit its value, a whole number: a
  number of decimal places or a letter such as 'f' needs a value of its
  kind."
* **How to fix:** use a text value for anything other than one ASCII
  character.

## B2C-E0313 Not comparable

* **Severity:** error
* **Meaning:** a type that must be comparable is not. A set and a priority
  queue keep their items in order, and a map its keys, so they must be
  comparable: the variable could be declared, but every insert, lookup or
  ordering would fail to compile, so the type is reported where it is
  written (the type setting, or a function input's type). A struct ticked
  *comparable* must have fields whose types are all comparable, or C++
  would delete its comparison operators; that is reported at the tick,
  naming the first field that is not, and the struct then counts as not
  comparable. `contains` compares the items of a list or a deque with the
  value it looks for, so they must be comparable too. Text, numbers, true/false values, enums, structs that are
  comparable, and lists, deques, sets, maps, queues and stacks of
  comparable values are comparable.
* **Example:** `create [set of Point] [seen]` where the struct `Point` is not
  ticked *comparable*.
* **Message:** "A set keeps its items in order, so they must be comparable,
  and `Point` is not. Tick 'comparable' on `Point`, or use a list." /
  "`Team` is ticked 'comparable', but its field `members` holds `Player`,
  which is not comparable. Tick 'comparable' on `Player` too, or untick it
  here." / "To look for an item, the items of `pts` must be comparable, and
  `Point` is not. Tick comparable on `Point`."
* **How to fix:** tick *comparable* on the struct (and on the structs its
  fields hold), or use a list, which does not need comparable items.

## B2C-E0314 Not printable

* **Severity:** error
* **Meaning:** a value that `print` or `join` must turn into text cannot be
  (and *format … with* takes only whole and decimal numbers, characters,
  true/false values and text):
  a list, a deque, a set, a map, a queue, a stack or a priority queue (they
  are printed item by item), a file, an error, or a struct not ticked
  *printable*. A struct ticked *printable* must have fields whose types are
  all printable; that is reported at the tick, naming the first field that
  is not. *join* and *as text* take no struct at all, printable or not:
  C++ cannot add one to text.
* **Example:** `print (scores)` where `scores` is a list of int.
* **Message:** "A list can't be printed in one go. Use 'for each' to go
  through its items." / "`Point` can't be printed. Tick 'printable' on
  `Point`, or use its fields one by one." / "`Point` can't be joined into
  text in one go. Join its fields instead."
* **How to fix:** print the items with `for each`, print a struct's fields
  one by one, or tick *printable* on the struct.

## B2C-E0315 No type from its place

* **Severity:** error
* **Meaning:** a block that takes its type from the place it is plugged into
  (such as `list of`, whose items' type comes from the variable it is stored
  in) is plugged in where nothing says which type it should have: in
  `print`, in a `create` block whose type is `auto`, or in `for each`. A
  list in braces typed in a slot (`{1, 2, 3}`) is the same: it takes its
  type from the slot's place (a `create` with a chosen type, `set`,
  `return`, a function's input, an item of another list).
* **Example:** `create [auto] [scores] = (list of (1) (2))`, or `{1, 2}`
  typed in a `print`.
* **Message:** "This block takes its type from where it is plugged in, but
  nothing there says which type it should have. Plug it in where the type is
  known, such as the value of a 'create' block with a chosen type."
* **How to fix:** choose a type in the `create` block, or store the value in
  a variable of a known type first.

## B2C-E0316 Division by zero

* **Severity:** error
* **Meaning:** a whole number is divided by zero, or `mod` takes the
  remainder of a division by zero, and the value divided by is always 0: a
  literal `0`, a calculation the analyser works out to 0, or a constant
  whose value is 0. The program would stop with a crash there (C++ leaves
  the result undefined). Also reported for `change [x] divided by (0)` and
  `change [x] mod (0)` on a whole-number or character variable. A division in
  a part of an expression that never runs is not reported: the right side of
  `false and …` or `true or …`, and the value of `if <true> then (…) else
  (…)` that is not chosen. Dividing a decimal number by zero is `B2C-W0506`.
* **Example:** `create [int] [share] = (total / 0)`, or `(10) mod (zero)`
  where `zero` is a constant created as 0.
* **Message:** "This divides a whole number by zero: the value it divides by
  is always 0. That stops the program with a crash. Check the value you
  divide by." For `mod`: "This works out the remainder ('mod') of a division
  by zero: …"
* **How to fix:** divide by the value you meant; check that a divisor is not
  0 with an `if` block before dividing.

## B2C-E0401 Outside a loop

* **Severity:** error
* **Meaning:** `leave loop` (`break`) or `skip to next round` (`continue`) is
  not inside a loop. A function body is never inside the caller's loop.
  Also reported for a `leave loop` whose nearest loop or `switch` around it
  is a `switch`, however many `if`, `try` or file blocks are between: in
  C++ its `break` would leave only the switch, and the loop would go on.
  `skip to next round` in a switch inside a loop is fine: it reaches the
  loop.
* **Example:**

  ```text
  repeat while <true>
  │ switch on (choice)
  │ case (0)
  │ │ leave loop      ← would only leave the switch
  ```

* **Message:** "'leave loop' can only be used inside a loop." / "In C++
  'leave loop' here would only leave the switch, not the loop around it. To
  leave the loop, set a variable that the loop checks, or use 'return' in a
  function."
* **How to fix:** move the block into a loop, or remove it. To leave a loop
  from a switch, set a true/false variable that the loop's condition checks,
  or move the loop into a function and use `return`.

## B2C-E0402 throw the error again outside a catch part

* **Severity:** error
* **Meaning:** `throw the error again` (`throw;`) is not inside a `catch`
  part of a `try` block, so there is no caught error to throw again. Inside
  a catch part it may be at any depth of other blocks.
* **Message:** "'throw the error again' can only be used inside a 'catch'
  part, where there is an error to throw again."
* **How to fix:** move the block into a `catch` part, or use `throw` with a
  new error.

## B2C-E0403 return needs a value

* **Severity:** error
* **Meaning:** a `return` block has no value, but the function gives back a
  value. In `when program starts`, `return` needs an exit code.
* **Example:** `return` (without a value) in `define [area] … returns
  [double]`.
* **Message:** "`area` must give back a decimal number, so this 'return' needs
  a value."
* **How to fix:** give the `return` block a value, or use `stop program with
  exit code` in `when program starts`.

## B2C-E0404 return with a value in a function that gives back nothing

* **Severity:** error
* **Meaning:** a `return` block has a value, but the function returns
  nothing.
* **Example:** `return (1)` in `define [greet] … returns [nothing]`.
* **Message:** "`greet` gives back nothing, so this 'return' can't have a
  value. Remove the value, or change what the function gives back."
* **How to fix:** remove the value, or change the function's *returns* type.

## B2C-E0405 No 'when program starts' block

* **Severity:** error
* **Meaning:** the project has no enabled `when program starts` block, so the
  program has nowhere to begin.
* **Example:** a project that only defines functions, or whose `when program
  starts` block is disabled.
* **Message:** "Add a 'when program starts' block: every program begins
  there." (or, when the block exists but is disabled: "The 'when program
  starts' block is disabled. Enable it so the program has a place to begin.")
* **How to fix:** add (or enable) a `when program starts` block.

## B2C-E0406 More than one 'when program starts' block

* **Severity:** error
* **Meaning:** a program can only begin in one place. The first block (by
  module, then by block ID) is used; the others are reported but still
  checked.
* **Example:** two `when program starts` blocks on the canvas, one of them
  left over from an experiment.
* **Message:** "There is more than one 'when program starts' block. A program
  can only begin in one place, so keep just one of them."
* **How to fix:** keep just one `when program starts` block; turn the others
  into functions.

## B2C-E0410 Missing return

* **Severity:** error
* **Meaning:** a function that gives back a value can reach its end without a
  `return` block. A path also ends at `stop program` or in a loop that never
  ends (`forever` without `leave loop`, or `repeat while <true>`).
* **Example:**

  ```text
  define [sign] with ([int] n) returns [int]
  │ if <n > 0> then
  │ │ return (1)
  ```

* **Message:** "`sign` must give back a whole number, but it can reach its end
  without a 'return' block. Add a 'return' block at the end (or on every
  path)."
* **How to fix:** add a `return` block at the end, or an `else` part that
  returns.

## B2C-E0420 Structs that hold each other

* **Severity:** error
* **Meaning:** a struct has a field whose type is the struct itself, or a
  struct that (through its own fields) holds the first one. A value of such
  a struct would have to hold a whole copy of itself, which C++ does not
  allow. A list of the struct is fine, since a list holds its items
  elsewhere.
* **Example:** `struct [Node]` with a field `[Node] next`.
* **Message:** "`Node` holds a `Node` in its field `next`, so each `Node`
  would have to hold a whole copy of itself, which C++ does not allow. Make
  the field a list (a list keeps its items elsewhere), or remove it." /
  "`Player` holds a `Team` in its field `team`, which holds a `Player` in its
  field `captain`, so each `Player` would have to hold a whole copy of
  itself, which C++ does not allow. Make one of these fields a list (a list
  keeps its items elsewhere), or remove it."
* **How to fix:** use a list of the struct for the field (`list of Node`),
  or remove the field.

## B2C-E0421 Definitions that depend on each other

* **Severity:** error
* **Meaning:** the definitions of a module depend on each other in a circle
  that C++ cannot order, such as two globals whose starting values are each
  worked out from the other. Each definition must come after the ones it
  uses.
  A global's starting value also needs every global that the functions it
  calls read (through every call), and a default value of a function input
  needs the functions it calls declared first. So a default value cannot
  call its own function, which C++ declares only after its inputs, and
  shared functions of different modules cannot have default values that
  call each other.
* **Example:** `global [int] [a] = (b + 1)` and `global [int] [b] = (a + 1)`.
* **Message:** "These definitions each need the next one first, in a circle
  that C++ cannot put in order: `a` needs `b` needs `a`. Change one of them
  so that it no longer needs the next." / for a global set from its own
  value, "`z` needs its own value to be set first, which C++ cannot do.
  Change it so that it no longer needs itself." / for a default value that
  calls its own function, "The default value of `n` calls `f` itself, but
  C++ knows `f` only after the whole first line of its definition, inputs
  included. Use a value, a constant or another function instead."
* **How to fix:** give one of them a starting value that does not use the
  other, and set it later in `when program starts`.

## B2C-E0422 Modules that need each other's headers

* **Severity:** error
* **Meaning:** the headers of two or more modules would have to include
  each other, which C++ cannot do: what one module shares needs something
  another module shares, and the other way round, though no definition
  needs itself.
* **Example:** module `shapes` shares a struct holding a `Palette` of module
  `colours`, and `colours` shares a constant whose type is an enum of
  `shapes`. Or module `a` shares `f`, whose default value calls `g` of
  module `b`, and `b` shares `h`, whose default value calls `k` of `a`.
* **Message:** "`a.hpp` would need `b.hpp`, because the default value of
  `f` uses `g` of module `b`, but `b.hpp` already needs `a.hpp`. Two headers
  can't each include the other. Move `f` into module `b`, or `h` into module
  `a`." / "`shapes.hpp` would need `colours.hpp`, because `Shape` holds
  `Palette` of module `colours`, but `colours.hpp` already needs
  `shapes.hpp`. …" / "… because the type of `kKind` uses `Kind` of module
  `shapes` …" Round more headers: "… but `b.hpp` already needs `a.hpp`
  through `c.hpp`. Two headers can't each include the other. Move one of
  these shared functions into another module." (*shared definitions* when
  not all are functions). The problem's related places show the rest of the
  circle.
* **How to fix:** move one of the definitions into the other module.

## B2C-E0423 Global set from another module's global

* **Severity:** error
* **Meaning:** a global's starting value uses a global of another module,
  directly or through the functions it calls. C++ sets the globals of
  different modules in an order it does not say, so the other global may
  not have its value yet. A constant whose value is fixed when the program
  is built is fine.
* **Example:** `global [std::string] [greeting]` set from `name` of module
  `people`.
* **Message:** "`greeting` is set from `name` of module `people` before
  the program starts, and C++ does not say which of the two is set first.
  Set `greeting` at the start of 'when program starts', or make `name` a
  constant with a fixed value." For another module's constant that is not
  fixed when the program is built (a `std::string`, for example): "… Set
  `greeting` at the start of 'when program starts' instead." The problem's
  related place is the other global. Reads through the functions the value
  calls, their default values and the default values of the structs it
  builds count; reads in `when program starts` never do.
* **How to fix:** set the global at the start of `when program starts`, or
  make the other global a constant with a fixed value.

## B2C-E0424 Not fixed when the program is built

* **Severity:** error
* **Meaning:** a value that C++ needs when it builds the program is not
  fixed then: a `case` label of a `switch`, the condition of `check at
  compile time`, or the value of a variable made `constexpr` in its
  *create* block's ⚙, which must also be a whole number, a decimal number,
  a character or a true/false value. A label must be a whole number, a character, a value of an
  enum, or a calculation from those and constants with fixed values. A
  condition may use numbers, characters, true/false values and such
  constants. Variables and the answers of functions are only known when the
  program runs. Another module's shared constant counts only when its
  header holds its value (`inline constexpr`): a shared constant whose value
  uses something its module does not share is declared `extern const`, so
  other modules know its value only when the program runs.
* **Example:** `case (limit)` where `limit` is a variable, or `case (1.5)`.
* **Message:** "A 'case' label must be a value that is fixed when the program
  is built: a whole number, a character, a value of an enum, or a constant
  whole number or character with a fixed value." / "The condition of 'check
  at compile time' must be fixed when the program is built: use numbers,
  characters, true/false values and constants with fixed values, not
  variables or the answers of functions." / "A 'constexpr' variable's value
  must be fixed when the program is built: use numbers, characters,
  true/false values and constants with fixed values, not variables or the
  answers of functions. Or untick 'constexpr' in the block's ⚙." / "Only a
  whole number, a decimal number, a character or a true/false value can be
  'constexpr'. Untick 'constexpr' in the block's ⚙, or tick 'constant'
  instead." / when another module's `extern const` constant is the only
  reason: "`kLimit` belongs to module `stock`, whose header declares it
  `extern const` without its value, because its value uses something
  `stock` does not share. So this module knows `kLimit` only when the
  program runs, and a 'case' label must be fixed when the program is built.
  To use it here, share what its value uses too, so that the header holds
  its value." (or "… and the condition of 'check at compile time' must be
  …", or "… and a 'constexpr' variable's value must be … its value. Or
  untick 'constexpr' in the block's ⚙.")
* **How to fix:** use a number, a character or an enum value, or make the
  variable a constant with a fixed starting value; for `constexpr`, untick
  it, or tick *constant* instead. For another module's constant, share
  what its value uses, so that its header holds the value. A `constexpr` decimal number, or a
  global decimal constant with a fixed value (which is `constexpr`), may be
  read in another `constexpr` value, as C++ allows; a `const` local decimal
  number may not.

## B2C-E0425 Two cases with the same value

* **Severity:** error
* **Meaning:** two `case` labels of one `switch` have the same value, so C++
  could not tell which part to run. Values are compared after they are
  worked out, so `'A'` and `65` are the same, and so are `(2 + 3)` and `5`.
* **Example:** `case (1)` … `case (1)`.
* **Message:** "Another 'case' of this switch has the same value (1). Each
  case needs its own value: remove one of them, or put their blocks together
  in one case."
* **How to fix:** change or remove one of the labels, or put the blocks of
  both cases into one.

## B2C-E0426 Input without a default after one with a default

* **Severity:** error
* **Meaning:** a function input has no default value, but an input before it
  has one. A call may leave out inputs only from the end, so once an input
  has a default, every input after it needs one too.
* **Example:** `define [greet] with ([string] name = ("you")) ([int] times)`.
* **Message:** "`times` has no default value, but `name` before it has one.
  In C++, once an input of `greet` has a default value, every input after it
  needs one too: give `times` a default value, or remove the default value of
  `name`."
* **How to fix:** give the later inputs defaults too, or move the inputs with
  defaults to the end.

## B2C-E0427 go on into the next case in the wrong place

* **Severity:** error
* **Meaning:** `go on into the next case` (`[[fallthrough]];`) is not the
  last block of a case directly in the case, or it is in the last part of
  the switch, where there is no next case. C++ allows it only right before
  the next case.
* **Message:** "'go on into the next case' must be the last block of a case,
  directly in the case (not inside another block). Move it to the end of the
  case." / "'go on into the next case' can't be used in the last part of a
  switch: there is no next case to go on into. Remove it."
* **How to fix:** move the block to the end of the case, or remove it.

## B2C-E0428 Check fails when the program is built

* **Severity:** error
* **Meaning:** the condition of `check at compile time` (`static_assert`) is
  false, so g++ would stop building the program with the check's message.
* **Example:** `check at compile time <(MAX_PLAYERS) < (2)>` where
  `MAX_PLAYERS` is a constant 4.
* **Message:** "This check fails when the program is built: its condition is
  false. Fix the values it checks, or remove the check."
* **How to fix:** fix the constants the check reads, or the condition.

## B2C-E0430 Incomplete or damaged block

* **Severity:** error
* **Meaning:** a block lacks something the analyser needs: a value in a value
  input (a global constant's starting value included), a name, a chosen variable or function, or a valid setting (type,
  dropdown choice, checkbox, function input row). A type setting or a
  function input's type must be one a variable can hold, so a file or an
  error type is refused there, and `nothing` (void) is allowed only as what a
  function gives back; *auto* is refused on a global shared with other
  modules, which its header declares with its type. Also reported when the block in a value input is
  disabled. A block from the toolbox in which
  nothing is chosen yet gets it once it is attached; left loose or disabled,
  it gets nothing ([ADR-0012](../../adr/0012-parked-blocks.md)). A field or
  input the block catalog already reported (`B2C-E06xx`), and the fields
  and inputs of a block the catalog kept as it is (made by a newer version,
  `B2C-E0602`, or too old to upgrade, `B2C-E0603`), are not reported again
  ([spec §6.1](../../spec/06-compiler-pipeline.md#61-overview)).
  In C++17 also reported for an empty part of `new … with` before a filled
  one when its field has a default value: C++17 has no designated
  initialisers, so the field would be set to an empty value (`P{{}, 5}`),
  not to its default as in C++20 (`P{.y = 5}`).
* **Example:** an `if` block whose condition slot is empty, or a `set` block
  with no variable chosen.
* **Message:** "This block needs a condition." / "This block needs the
  separator." / "Choose a variable in this
  block." / "Choose a collection in this block." / "`pow` is not one of the
  choices for this setting." / "`auto` is not a type this block can use." / "`kMax` is a constant, so it needs a value: give it
  one, or choose 'variable'." / "The program's arguments need a name." /
  "In C++17, an empty part before a filled one sets its field to an empty
  value, so `x` would not get its default value. Fill in this part, or
  choose C++20 in the project's settings." / "Choose a map in this block." /
  "This 'for each' loop needs a name for its item." / "This 'open file'
  block needs a name for its file." / "Choose a file opened for reading in
  this block." / "Choose a text variable for the line in this block." /
  "Choose a file opened for writing in this block." / "Choose a struct in
  this block." / "Choose a field in this block."
* **How to fix:** fill in the missing part, or choose the setting again.

## B2C-E0431 Blocks nested too deeply

* **Severity:** error
* **Meaning:** blocks are nested more than 64 levels deep (statements and
  values together); blocks below that level are not analysed. Also reported
  when the values of a block expand to too many levels together with the
  blocks around them: an `and` block with 32 conditions is 31 levels of
  `&&`, so a few such blocks nested in each other are too deep to turn into
  C++, although the blocks themselves are not.
* **Example:** 70 `if` blocks, each inside the previous one; or eight `and`
  blocks with 32 conditions each, each the first condition of the next.
* **Message:** "These blocks are nested too deeply (more than 64 levels). Move
  some of them into a function." / "The values in this block are nested too
  deeply, together with the blocks around it, to be turned into C++. Split
  them up using variables, or move some of the blocks into a function."
* **How to fix:** move part of the blocks into a function, or store
  intermediate values in variables.

## B2C-E0440 Expression syntax

* **Severity:** error
* **Meaning:** text typed into a slot does not follow the expression grammar
  ([spec §3.4](../../spec/03-block-language.md#34-expression-slots)). The
  message names the problem and the diagnostic points at the pieces involved:
  a missing value or operator, an unclosed `(`, a `?` without `:`, a stray
  `,` or `:`, an unclosed `[`, a `.` without a field or member function
  after it, a member function without its brackets, `( )` after something
  that is not a function, or an operator that slots do not accept. Slots
  only compute values: `=`, `+=` and `++` change variables (use `set` and
  `change` blocks). The forms whose types come later (M4) are explained:
  `->`, unary `*` and `&`, `this` and `nullptr` (pointers and classes),
  `const_cast` and `dynamic_cast`, template arguments (`f<int>(x)`) and
  `<=>`; and so are those no slot takes: `reinterpret_cast`, `new`,
  `delete`, `sizeof`, lambdas and a type name where a value is expected.
* **Example:** `x = 1` in a condition.
* **Message:** "`=` changes a variable, which an expression can't do. Use a
  'set' block to change a variable, or `==` to compare."
* **How to fix:** correct the expression as the message suggests.

## B2C-E0441 Unfinished expression

* **Severity:** error
* **Meaning:** a slot holds a word that is neither a known variable or
  function nor quoted text, or it is an unfinished draft whose text parses
  (the message is then over the whole slot). A draft that does not parse
  reports its first problem instead, at its tokens: `B2C-E0440`, for
  example.
* **Example:** `score + bonsu` typed in a slot, where no variable is called
  `bonsu`.
* **Message:** "`foo` isn't understood here. Use a variable or function that
  exists, put text in quotes, or finish typing the expression."
* **How to fix:** finish the expression; create the variable first if it is
  meant to be one.

## B2C-E0442 Expression too long

* **Severity:** error
* **Meaning:** a slot has more than 512 pieces (numbers, names, operators,
  brackets).
* **Example:** a formula typed or pasted into one slot that adds up 300
  numbers.
* **Message:** "This expression is too long (599 parts; the limit is 512).
  Split it up using variables."
* **How to fix:** split the expression using variables.

## B2C-E0443 Expression nested too deeply

* **Severity:** error
* **Meaning:** an expression typed in a slot has more than 64 levels of
  operators, brackets, signs, calls or conditional values inside each other.
  In a chain such as `a + b + c + …`, each operator is one level, because C++
  reads it as `((a + b) + c) + …`; so a slot can add up at most 65 values in
  one chain. The diagnostic points at the piece where the limit is passed.
* **Example:** `f(f(f(…f(1)…)))` with 65 calls, or 66 numbers joined by `+`.
* **Message:** "This expression is too complex: it has more than 64 levels of
  operators, brackets or calls inside each other (in a chain such as a + b +
  c, each operator counts as a level). Split it up using variables."
* **How to fix:** split the expression using variables, e.g. compute partial
  sums first.

## B2C-E0444 No such field

* **Severity:** error
* **Meaning:** a slot reads a field with `.` from a value that has no such
  field: the struct has no field of that name (it may have been removed), or
  the value is not a struct at all. Member functions such as `v.size()` are
  not fields; they have brackets.
* **Example:** `p.z`, where `p` is a `Point` with the fields `x` and `y`;
  `count.x`, where `count` is an `int`.
* **Message:** "`Point` has no such field." / "`count` is a whole number,
  which has no fields: only a struct value has fields after a `.`."
* **How to fix:** choose one of the struct's fields, or read the field from
  a struct value.

## B2C-E0445 Member function not available in a slot

* **Severity:** error
* **Meaning:** a slot calls a member function that no block of this version
  writes. A slot can call `size`, `length`, `empty`, `at`, `front`, `top`,
  `contains` and `substr`, the member functions of the collection and text
  blocks; the generic member block, which calls any member function of a
  library type, comes with library packs.
* **Example:** `v.reserve(10)` in a slot (from a project file; the editor
  keeps such a word as unfinished text).
* **Message:** "`reserve` can't be used in a slot yet; the generic member
  block comes with library packs. A slot can call size, length, empty, at,
  front, top, contains and substr."
* **How to fix:** use one of the member functions a slot can call, or the
  block that does what you need.

## B2C-W0501 Name hides another

* **Severity:** warning
* **Meaning:** a new variable (or loop counter, or function input) has the
  same name as a variable from an enclosing block, as a function, or as a
  global of the module. This is legal C++, but it is easy to mix the two up,
  and where the variable exists the menus offer it, not the hidden function
  or global. A block that already uses the hidden global or calls the
  hidden function there still works: the code names it `::count` or
  `::f()` (`geo::count` in a namespace). A block that uses a hidden
  variable is [`B2C-E0205`](#b2c-e0205-hidden-by-another-name).
* **Message:** "`x` hides another variable called `x` from an enclosing block.
  This works, but it is easy to mix them up, so consider another name." /
  "`count` has the same name as a global variable, so that global variable
  can't be used where `count` exists. This works, but it is easy to mix them
  up, so consider another name."
* **How to fix:** choose a different name.

## B2C-W0502 Unreachable block

* **Severity:** warning
* **Meaning:** a block can never run, because the block before it never
  completes: it always returns, stops the program, leaves or skips the loop
  (`leave loop`, `skip to next round`), or repeats forever. Reported once,
  on the first such block.
* **Example:**

  ```text
  return (total)
  print ("done")      ← never runs
  ```

* **Message:** "This block can never run: the program never gets past the
  block before it, which always returns, stops the program, leaves or skips
  the loop, or repeats forever. Remove this block or move it."
* **How to fix:** remove the block, or move it before the block that jumps
  away.

## B2C-W0503 Used before it has a value

* **Severity:** warning
* **Meaning:** a number, character or true/false variable created without a
  starting value is read before any block gives it one, so it still has its
  default value (0 or false). Also reported when a variable is used in its own
  starting value. The check is simple and cautious: it warns only when no
  path to the use assigns the variable, and assignments anywhere in a loop
  count for the whole loop. Passing the variable to an *editable* function
  input counts as giving it a value.
* **Example:**

  ```text
  create [int] [count]
  change [count] by (1)
  ```

* **How to fix:** give the variable a starting value in its `create` block,
  or set it first.

## B2C-W0505 Block not attached

* **Severity:** warning (from M5 a project can raise it to an error with a
  lint level)
* **Meaning:** a block lies on the canvas without being attached to `when
  program starts` or a function, so it is *parked*
  ([ADR-0012](../../adr/0012-parked-blocks.md)): it is saved and shown, but it
  does not run and the generated C++ does not change. Run still works. A
  statement with blocks attached below it is one parked stack, reported once,
  on its top block. A parked block that you disabled is not reported.
  Parked code is not checked until it is attached, apart from the block
  catalog's checks (an unknown block type, for example, is still an error).
  A variable or name that is not chosen yet is not an error while the block
  is parked (`B2C-E0430` asks for it once the block is attached).
  A variable created inside a parked stack can be chosen in the blocks below
  it in that stack; it is not part of the program until the stack is
  attached.
* **Example:** a `print ("Hello")` dropped next to `when program starts`
  instead of inside it.
* **Message:** one of:
  * "This block isn't attached to 'when program starts' or a function, so it
    doesn't run."
  * "This block and the 2 blocks below it aren't attached to 'when program
    starts' or a function, so they don't run."
  * "This block gives a value, but it isn't plugged into another block, so it
    isn't used." (a value block, such as `(a + b)`)
* **How to fix:** attach the block where it should run (or plug a value block
  into an input), delete it, or disable it to keep it parked without a
  warning.

## B2C-W0506 Decimal result is infinity or not a number

* **Severity:** warning
* **Meaning:** a decimal number is divided by a value that is always 0, or a
  calculation of decimal numbers that the analyser works out is too large
  for a `double` (more than about 1.8 × 10³⁰⁸). C++ follows IEEE 754 there:
  the result is infinity (`inf`), or not a number (`nan`) for 0 / 0, and the
  program goes on with it. That is legal, but hardly ever meant. Also
  reported for `change [x] divided by (0)` on a decimal variable. When the
  infinity or NaN of a division by zero goes straight into a whole number
  (`create [int] [y] = (x / 0.0)`, or `change [x] divided by (0.0)` on a
  whole-number variable), it is the error `B2C-E0517` instead: a whole
  number cannot hold it, and C++ leaves the result undefined. As for
  `B2C-E0316`, a part of an expression that never runs is not reported.
* **Example:** `create [double] [average] = (total / 0.0)`, or `(1e308) ×
  (10)`.
* **Message:** "This divides by zero: the value it divides by is always 0, so
  the result is infinity or 'nan' (not a number) instead of a number you can
  use. Check the value you divide by." / "This calculation gives a result too
  large for a decimal number (the largest is about 1.8e308), so it becomes
  infinity. Check the values."
* **How to fix:** divide by the value you meant, or check it with an `if`
  block first.

## B2C-W0507 Catch part that never runs

* **Severity:** warning
* **Meaning:** a `catch` part of a `try` block catches an error that an
  earlier part already catches: the same error, or every error
  (`std::exception`, the base of the other three). The earlier part always
  gets it first. g++ warns about this too, so a project with it does not
  build when warnings are errors. The invalid argument, out-of-range and
  runtime errors do not hide one another, so their parts may come in any
  order.
* **Example:** `catch [std::exception] as [e]` followed by `catch
  [std::out_of_range] as [e]`.
* **Message:** after a part for every error, "This part never runs: a part
  before it catches every error, so every out-of-range error too. Move this
  part above that one."; after a part for the same error, "This part never
  runs: a part before it already catches every out-of-range error. Remove one
  of the two, or choose another error here."
* **How to fix:** move the more specific part up, before the part that
  catches every error, or remove the second part for the same error.

## B2C-W0508 Switch misses values of its enum

* **Severity:** warning
* **Meaning:** a `switch` on an enum value has no `default` part and no case
  for some of the enum's values, so for those values none of its parts
  runs. That may be meant, but it is often a value added to the enum later
  and forgotten here.
* **Example:** a switch on an `Action` with cases for `Add` and `Quit` but not
  `List`.
* **Message:** "This switch on `Action` has no case for `List`, and no default
  part, so for that value none of its parts runs. Add a case for each value,
  or a default part." The generated code then gets an empty `default` part,
  so g++ does not warn as well.
* **How to fix:** add the missing cases, or a `default` part.

## B2C-W0510 Whole-number division where a decimal is expected

* **Severity:** warning
* **Meaning:** two whole numbers are divided, so the result is rounded towards
  zero (7 / 2 gives 3), and then used where a decimal number is expected
  (stored in a decimal variable, mixed with decimals, or converted to a
  decimal). A math block converts its values to decimals when it works with
  decimal numbers: the functions of one or two numbers (`math.fn` and
  `math.fn_two`, such as *round*, *square root* and *power*) always, and
  *absolute value*, *larger* or *smaller* and *kept between* when one of
  their values is a decimal number. With whole numbers only, those three
  convert nothing, so `std::max(total / 2, 1)` is not reported, wherever its
  result goes. A typed expression is checked as its blocks are.
* **Example:** `create [double] [average] = (total / count)` with whole-number
  `total` and `count`.
* **How to fix:** write one side as a decimal (`7.0 / 2`), or convert one side
  to a decimal number before dividing.

## B2C-W0511 Exact comparison of decimal numbers

* **Severity:** warning
* **Meaning:** `=`/`==` or `≠`/`!=` compares decimal numbers. Rounding makes
  this unreliable: 0.1 + 0.2 is not exactly 0.3.
* **Example:** `if <(price * 3) = (0.3)> then`, where `price` is a decimal
  number.
* **Message:** "Checking decimal numbers for exact equality is unreliable
  because of rounding (0.1 + 0.2 is not exactly 0.3). Check whether their
  difference is very small instead."
* **How to fix:** check whether the difference is very small instead, for
  example `(a - b) < 0.000001 and (b - a) < 0.000001`.

## B2C-I0513 Loop that never stops

* **Severity:** info
* **Meaning:** a `forever` loop contains no `leave loop`, `return` or `stop
  program` block, so it runs until the program is closed. That is fine for
  programs meant to run until stopped.
* **Example:** `forever { print ("tick") }`.
* **Message:** "This 'forever' loop never stops: there is no 'leave loop',
  'return' or 'stop program' block inside it. That is fine if the program
  should run until it is closed."
* **How to fix:** nothing, if that is intended; otherwise add a way out.

## B2C-E0517 Number too large

* **Severity:** error
* **Meaning:** a number does not fit its type: whole numbers (`int`) go from
  -2147483648 to 2147483647 (`int` is 32 bits on every system Blocks2Cpp
  supports), and decimal numbers up to about 1.8 × 10³⁰⁸.
  (`-2147483648` itself is fine; it is generated as `-2147483647 - 1`,
  because C++ reads it as a minus sign applied to 2147483648, which is too
  large.) Also reported for a calculation of whole numbers that the analyser
  works out (from numbers, constants and the math and logic blocks) whose
  result does not fit, such as `2147483647 + 1` or `65536 × 65536`, and for
  `(x) as [int]` of a decimal number the analyser works out that does not
  fit: C++ leaves the result undefined (g++ usually wraps it round to a
  wrong number). The same goes for a decimal division by a value that is
  always 0 whose result (infinity or `nan`) goes straight into a whole
  number: a whole-number or character variable, parameter or return value,
  a count, loop bound, random-number bound or exit code, `(x) as [int]`, or
  `change [x] divided by (0.0)` on a whole-number variable. A shift in a
  slot that the analyser works out is reported too when C++ leaves it
  undefined: by a negative amount or by 32 or more (`1 << 32`), and, in a
  C++17 project, a negative number shifted left or a result beyond 32 bits
  (`5 << 30`), which C++20 defines. A part of an expression that never runs
  is not reported, as for `B2C-E0316`.
* **Example:** `create [int] [big] = (3000000000)`, or `(2147483647) + (1)`.
* **Message:** "`3000000000` is too large for a whole number (the largest is
  2147483647). Write it as a decimal number, such as 3000000000.0, if you
  need it." Below the smallest whole number: "`-3000000000` is too small for
  a whole number (the smallest is -2147483648). …" For a calculation: "This
  calculation gives 2147483648, which is too large for a whole number (the
  largest is 2147483647), so C++ gives an unpredictable result. Use smaller
  values, or decimal numbers." For a conversion: "This turns 10000000000
  into a whole number, but it does not fit in one (whole numbers go from
  -2147483648 to 2147483647), so C++ gives an unpredictable result. …" For a
  division by zero: "This divides by zero: the value it divides by is always
  0, so the result is infinity or 'nan' (not a number), and it is then
  stored as a whole number, which cannot hold either, so C++ gives an
  unpredictable result. Check the value you divide by."
* **How to fix:** use smaller numbers, or decimal numbers.

## B2C-W0518 Value may lose information

* **Severity:** warning
* **Meaning:** a value is stored where it may not fit: a decimal number into a
  whole number (the part after the decimal point is dropped), or a number
  into a character. C++ does this silently. Also reported when a count, loop
  bound, random-number bound or exit code, which should be whole numbers, is
  a decimal number.
* **Example:** `create [int] [half] = (7.5)`, or `repeat (2.5) times`.
* **Message:** "`half` needs a whole number, but this is a decimal number, so
  the part after the decimal point will be dropped. Use the 'convert' block
  to show that this is intended." / "The number of times to repeat should be
  a whole number, but this is a decimal number. Use the 'convert' block to
  make it a whole number."
* **How to fix:** if this is intended, show it with the `(x) as [int]` block;
  otherwise use a variable of the right type.

## B2C-W0519 True/false values mixed with numbers

* **Severity:** warning
* **Meaning:** a true/false value is used as a number (it becomes 1 or 0),
  including in a `convert` block, or a number is used as a condition (0
  counts as false, anything else as true). C++ allows both, but they are
  usually mistakes, such as `1 < x < 3`, which compares the result of `1 < x`
  with 3.
* **Example:** `if <1 < x < 3> then`.
* **Message:** "This puts true/false values in order with < or >, which treats
  them as 1 and 0. Is that what you meant?"
* **How to fix:** use a comparison (`x ≠ 0`), or combine comparisons with
  `and`: `1 < x and x < 3`.

## B2C-W0521 Comment left out

* **Severity:** warning
* **Meaning:** a block's comment is longer than 64 KiB, so it is not copied
  into the C++ code.
* **Example:** a whole text file pasted into a block comment.
* **Message:** "This block's comment is left out of the C++ code: text can be
  at most 65536 bytes long. Shorten it."
* **How to fix:** shorten the comment.

## B2C-W0522 Loop step not positive

* **Severity:** warning
* **Meaning:** the step of a `for` loop is zero or negative. The direction
  (`to`, `through` or `down to`) already decides whether the loop counts up or
  down, so the step must be more than 0; otherwise the loop never finishes or
  never starts.
* **Example:** `for [i] from (10) down to (0) step (-1)`.
* **Message:** "The step must be more than 0: the direction ('to', 'through'
  or 'down to') decides whether the loop counts up or down. With this step
  the loop would never finish or never start."
* **How to fix:** use a positive step (`step (1)`).

## B2C-I0523 Namespace already in use

* **Severity:** info
* **Meaning:** a `use namespace` block names a namespace that is already in
  use at that place, so it writes nothing. The sources count in this order
  (spec §6.14.3 rule 5): *Textbook style*, which counts for `std` in a file
  that includes a standard header, where it writes `using namespace std;`;
  then the *use namespace … in this file* block with the smallest block ID
  (of two for one namespace in a module, the one with the larger ID gets
  it); then, for a *use namespace … here* block, the outermost earlier
  *here* block whose region holds it, a region running from its block to
  the end of the statement list it is in, nested blocks included. A *here*
  block in a function inside the namespace it names gets it too. In a file
  with no standard header, a `use namespace std` block writes the line
  itself, with `#include <cstddef>`. A block that names a standard
  sub-namespace adds its header even when it gets this.
* **Message:** "`std` is already in use in this file: Textbook style is on
  in the project settings, and this file includes a standard header. This
  block changes nothing." / "`geo` is already in use in this file through
  another 'use namespace' block. This block changes nothing." / for a *use
  namespace … here* block: "`geo` is already in use in this file through a
  'use namespace … in this file' block. This block changes nothing." /
  "`std` is already in use here through another 'use namespace' block. This
  block changes nothing." / "This block is inside the namespace `geo`,
  whose names are already in use here. This block changes nothing."
* **How to fix:** remove the block, or leave it: it changes nothing.
