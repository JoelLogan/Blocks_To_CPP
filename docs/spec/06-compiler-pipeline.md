# 6. Translation Pipeline: Blocks → C++

> Status: **Draft v0.1** · Crates: `b2c-ir` (shared types), `b2c-model`, `b2c-catalog`, `b2c-lang`, `b2c-codegen` · Related ADRs: [0003](../adr/0003-rust-core-native-and-wasm.md), [0010](../adr/0010-wasm-delivery-under-the-csp.md)

## 6.1 Overview

```text
 .b2c JSON / IPC payload / clipboard
        │
  ① Load & validate            b2c-model     limits, schema, UTF-8/text rules, migrations          → Document
  ② Resolve catalog            b2c-catalog   block types, versions, packs, field/extra validation  → ResolvedDocument
  ③ Lower                      b2c-lang      blocks → Semantic AST (SAST), expression parsing      → Sast
  ④ Resolve names & scopes     b2c-lang      symbol table, scope tree, reference binding           → Sast + Symbols
  ⑤ Type-check & lint          b2c-lang      gradual types, overloads, flow checks, lints          → TypedSast + Diagnostics
  ⑥ Desugar & order            b2c-codegen   SAST → C++ AST (CAST), dependency ordering, header split → Cast
  ⑦ Emit                       b2c-codegen   pretty-print, includes, helpers, source map            → GeneratedProject
```

The types passed between stages (the SAST, symbols, typed text leaves,
diagnostics and source maps) live in `b2c-ir`, so each stage depends only on
the contract it consumes, not on the crate that produced it.

In a project with several modules, stage ⑤ also computes the **layout**
(`compute_layout`, `crates/b2c-lang/src/layout.rs`): each module's file
stem, its header and includes, the forward declarations and the order of
every file over one declaration graph (§6.7), and the problems that need
them, such as `B2C-E0213`, `B2C-E0422` and `B2C-E0423`. Stage ⑥ prints
what the layout decided.

Block upgrades ([05 §5.7](05-project-format.md#57-versioning-and-migration))
are the first step of stage ②, and the app also runs them when it loads a
document for the editor.

Every stage is a **pure, deterministic function**: no I/O, no clock, no
randomness, and no global mutable state. The same code runs natively in the
backend and CLI, and as WebAssembly in the editor. A stage that finds errors
still produces output where it can. The editor's preview, `b2c check` and
the build all run stages ①–⑤ on any document that loads, so they report the
same diagnostics; only a load failure stops early. Each problem is reported
once: the analyser does not repeat as `E0430` a problem the catalog reported
at the same field or input (or, for a function input, on the whole block),
nor report the fields and inputs of a block the catalog kept as it was
without a check (`E0601`–`E0603`, `E0620`). Generating and compiling files
requires zero errors.

**The live preview is best-effort.** Once stage ① succeeds, the editor's
preview (`b2c-core-wasm`) continues through catalog and analyser errors and
always returns C++, with `/* error */` placeholders where a part could not be
generated, and `buildable: false`. Only a load failure gives no files. The
analyser must never panic on a document whose resolution failed; a test runs
it on every file of the security suite that loads, and on the examples with a
dangling reference added. The preview
composes the stages exactly as the build does (`b2c_build::run_frontend`):
the same generator options, with the workspace's app version, the banner, the
inline helpers and the indent width from the settings. Two tests keep them
equal: the preview's files must match the golden files of `tests/golden/`,
and `b2c-app` compares the preview's files with the build's `gen/` files for
every example at indent widths 2 and 4.

**Core invariants:**

1. **Only stage ⑦ produces C++ text,** and it accepts only typed CAST nodes.
2. **User-provided text reaches C++ through a validating type:** `Ident`,
   `StrLit`, `CharLit`, `NumLit`, `Comment` or `RawCode`. There is no
   `String`-to-output path ([§6.8.2](#682-typed-text-parse-dont-validate)).
3. **Output is re-printed from ASTs, never spliced from input strings.** The
   only exceptions are Raw C++ blocks and trusted catalog templates, and both
   carry their provenance into the source map so the UI can mark them.
4. **Determinism.** The same document, catalog version, options and
   toolchain capabilities (including any probed standard names,
   [§6.14.8](#6148-the-standard-name-table)) always produce byte-identical
   output. This is enforced by tests that generate
   twice, and in different block orders, then compare.

## 6.2 Stage ① Load and validate

* A strict JSON parser of our own that **rejects duplicate keys** at every
  level (reporting where they are), enforces the depth limit and a cap on the
  number of values while parsing, and gives a line and column for every
  error. The limits from
  [05 §5.6](05-project-format.md#56-validation-limits) are checked before
  allocation-heavy work (the size check happens before parsing).
* Strongly typed structs with `deny_unknown_fields`. Field values are decoded
  into enums and newtypes, never left as untyped JSON. The decoder reports
  every problem it finds, not just the first. An unknown key is `B2C-E0110`,
  or `B2C-E0108` (*made with a newer version*) when the file's
  `generator.app` is newer than this app
  ([05 §5.7](05-project-format.md#57-versioning-and-migration)).
* Type terms in type fields and parameter rows
  ([05 §5.4](05-project-format.md#54-block-nodes)) are measured first (at
  most 8 levels of templates and 32 names, `B2C-E0140`), then decoded into
  names, references and templates with one spelling each.
* Format migrations (the `formatVersion` chain) run on the parsed JSON tree
  before decoding, because an older file may not fit the current types. They
  run only for a file older than version 1; versions 1 and 2 differ only by
  added keys and load as they are
  ([05 §5.7](05-project-format.md#57-versioning-and-migration)). The
  upgraded tree then goes through the full decoder and validation.
* Output: `Document`, plus load diagnostics (`B2C-E01xx`).

## 6.3 Stage ② Resolve catalog

* Block upgrades ([05 §5.7](05-project-format.md#57-versioning-and-migration))
  are the first step of stage ②, and the app also runs them when it loads a
  document for the editor: blocks of an older version and of a retired type
  are upgraded, and a block that cannot be upgraded stays as it was and is
  `B2C-E0603`.
* Each block's `type@v` is looked up in the catalog (core + std pack + project
  packs). Unknown types produce a placeholder
  "missing block" (shown greyed out with a *Missing pack: X* badge, and
  preserved on save) plus diagnostic `B2C-E0601`.
* Fields are validated against their kinds: dropdown values must be one of the
  options; a type field takes the types of its list and, when it has a type
  pattern, every type of its variable's class (so `create` takes every type
  a variable can hold, but not a file, an error or `void`;
  [03 §3.11.1](03-block-language.md#3111-catalog-format)); a `header` field
  takes a header of the closed header table (§6.10); checkboxes must be
  booleans, number fields hold non-empty text, and declarations have the
  `{sym, name}` shape. A function parameter's type is checked against the
  row's listed types and its class the same way (`B2C-E0614`). A struct or
  enum (`{"ref": …}`) always passes this stage: the analyser checks it
  (`B2C-E0201`, `E0207`). A type or header that this catalog does not know,
  or does not allow there, in a file from a newer catalog is `B2C-E0602`,
  and the block is kept as it is; one that no catalog could have written is
  `E0607` or `E0614`. Whether a number is a valid literal in range (`E0310`,
  `E0517`) and a name a valid identifier (`E0220`) is checked when lowering.
  An absent name or reference field is how the editor saves a block in which
  nothing is chosen yet, so it is not a catalog problem: lowering reports it
  (`E0430`, *Choose a variable in this block.*), and a parked or disabled
  block without one never stops a build
  ([ADR-0012](../adr/0012-parked-blocks.md)).
* `extra` (mutator state) is validated against the block's declared schema,
  and the ⊕ counts must match the inputs present.
* The catalog builds each block's **signature** when it loads
  (`Catalog::sigs()`: its type variables, the patterns of its parts in
  catalog order, its output and its headers;
  [03 §3.11.1](03-block-language.md#3111-catalog-format)) and checks the
  patterns then. The analyser takes the table as an argument
  (`b2c_lang::analyze_with`, and `analyze_checked_with` for a document the
  catalog checked), so `b2c-lang` reads the catalog's contract without
  depending on `b2c-catalog`.

## 6.4 Stage ③ Lowering to the Semantic AST

The SAST is a **language-level** tree that sits closer to the blocks than to C++
syntax. Every node carries `origin: Origin { block: BlockId, part: Part }`,
where `Part` is `Whole | Field(name) | Input(name) | Token(range)`.

Main node kinds (abridged):

```rust
enum Item {                               // top-level
    Main(MainDef), Function(FunctionDef), Struct(StructDef), Class(ClassDef),
    Enum(EnumDef), Alias(AliasDef), Global(GlobalDef), Namespace(NamespaceDef),
    ExternFunction(ExternDecl), RawDecl(RawCode),
}
enum Stmt {
    VarDecl(VarDecl), Assign(Assign), CompoundAssign(CompoundAssign),
    If(If), Switch(Switch), While(While), DoWhile(DoWhile), Repeat(Repeat),
    ForRange(ForRange), ForEach(ForEach), Forever(Body),
    Break, Continue, Return(Option<Expr>), ExprStmt(Expr),
    Print(Print), Ask(Ask), FileOpen(FileOpen), ForEachLine(ForEachLine),
    Try(Try), Throw(Throw), Rethrow, Lock(LockBlock), ThreadStart(ThreadStart),
    Template(TemplateStmt),               // library-pack statement
    Raw(RawCode),
}
enum Expr {
    Literal(Literal), SymbolRef(SymbolId), Unary(..), Binary(..), Ternary(..),
    Call(Call), MemberAccess(..), Index(..), Cast(..), Lambda(Lambda),
    Construct(Construct), ListLiteral(..), Template(TemplateExpr), Raw(RawExpr),
}
```

**In M3** (wave W2) the SAST of `crates/b2c-ir` has the items `Main`,
`Function`, `Struct`, `Enum`, `Global` and `UseHeader`. Besides M2's
statements it has `Switch`, `DoWhile`, `RangeFor`, `Try`, `Throw`,
`Rethrow`, `FallThrough`, `FileLines`, `OpenFile`, `WriteFile`,
`CollectionOp` (add, set item, clear, remove at, remove a value, remove
next, sort), `SetField`, `Decimals`, `Wait`, `Flip` and `StaticCheck`; the
expressions `Item`, `Size`, `IsEmpty`, `Contains`, `Next`, `ListOf`,
`Field`, `New`, `Enumerator`, `Letter`, `TextLength`, `TextCall`,
`ToNumber`, `AsText`, `ErrorMessage`, `MathCall`, `RandomReal`, `ReadLine`
and `FileExists`; and *change*'s `CompoundOp` gains `Append`, `BitAnd`,
`BitOr`, `BitXor`, `Shl` and `Shr`. A parameter keeps its default value
(`Param::default`), and `main` its *with arguments* list (`MainDef::args`).
Default values and the globals' starting values are lowered once every
function is declared, before any body, with no parameter in scope; the
starting value of a global of type `auto` comes before the default values,
and after that of any `auto` global it reads, so that everything that reads
the global sees the type its value gives it.

* **Expression slots** are parsed here. The token list
  ([03 §3.4](03-block-language.md#34-expression-slots)) is parsed by a
  hand-written recursive-descent / precedence-climbing parser with an explicit
  depth limit of 64. It produces the same `Expr` nodes that blocks produce, so
  later stages cannot tell a typed expression from a block-built one. A `num`
  token, like a number block, may start with one `-` or `+`, which lowering
  applies as a unary operator: a `NumLit` never carries a sign, and
  `-2147483648` becomes `-2147483647 - 1`. **In M3** (R13) the parser takes
  the forms of [03 §3.4](03-block-language.md#34-expression-slots)'s
  grammar, and each is lowered to the node the block that writes the same
  C++ lowers to, with that block's checks: the bitwise operators and shifts
  to new `BinaryOp`s (`BitOr`, `BitXor`, `BitAnd`, `Shl`, `Shr`) and
  `UnaryOp::BitNot`, `[ ]` and `.at( )` to `Item` (or `Letter` on text),
  `.` to `Field`, the members of the closed table to `Size`, `TextLength`,
  `IsEmpty`, `Next`, `Contains` and `TextCall`, the library calls to
  `MathCall`, `AsText` and `ToNumber`, `static_cast` to `Convert`, and a
  brace list to `ListOf`. A field the struct does not have is
  `B2C-E0444`, a member call outside the table `B2C-E0445`, and a number
  with a suffix `E0310` (its type does not exist yet). The parse errors are
  `E0440` (syntax, with a message for each form left to M4 or not
  accepted), `E0441` (a `text` token or a draft that parses), `E0442` (more
  than 512 tokens) and `E0443` (deeper than 64); their messages are written
  by one function that the analysis and the two editor exports share, so a
  slot, Problems and Quick Insert say the same words.
* **The editor's exports** (`b2c-core-wasm`, on the main instance, with no
  document): `slot_parse` reads `{"tokens", "names", "draft"}` (each `ref`
  token's display name, in token order, for the messages) and answers
  `{"ok": true, "tree"}`, the parsed tree with each node's kind (`num`,
  `str`, `chr`, `bool`, `ref`, `call`, `unary`, `binary`, `cond`, `index`,
  `member`, `method`, `lib`, `cast`, `list`), operator and token range, which
  *Expand into blocks* builds from; or `{"ok": false, "code", "start",
  "end", "message"}`, the first problem as the analysis reports it.
  `quick_line` reads `{"tokens", "names", "std"}` (`std`: whether
  unqualified standard names are visible where the block goes) and parses
  one statement over the line's tokens, every expression in it with the
  slot parser, answering `{"ok": true, "stmt"}` with the catalog block, its
  dropdown, checkbox and type values, the token index of each reference
  field's `ref`, each new name, each value input's slot as a token range
  and the count of a repeated input, or a refusal of the same shape
  ([03 §3.14](03-block-language.md#314-quick-insert-type-to-block)). Both
  read their request with the loader's strict parser and hand-written
  readers, bounded to 256 KiB before parsing, refuse unknown and repeated
  keys and a `ref` that is no symbol ID, and never repeat a refused input.
* **Library-pack blocks** lower to `Template` nodes that hold the parsed
  template and their argument `Expr`s ([03 §3.11.2](03-block-language.md#3112-template-lowering-library-blocks)).
* **Typed blocks.** A block whose signature has patterns is typed in one
  pass ([ADR-0018](../adr/0018-slot-typing.md), §6.6 *Inference*): its
  fields are read and its value inputs lowered in catalog order, then its
  type variables are bound and each part is checked against what it
  expects, with the existing messages. `create`, `set`, call arguments and
  `return` have no other rule. An argument for an editable (`&`) parameter
  keeps its own rule (a changeable variable of exactly the parameter's type,
  `E0307`), and a call inside a typed expression keeps its conversion check.
  A value input that holds a *place-typed* block (one whose type comes from
  where it is) is lowered after its siblings, with the type the input
  expects passed down as its place; without a place it is `B2C-E0315`, and
  with a place outside its class `E0301`. Lowering it later moves no
  position in the scope index.
* **Blocks the catalog kept unchecked** (`E0601`–`E0603`, `E0620`) are
  lowered too, but check nothing at their parts, and their value has type
  `Error`, so neither they nor their parents report their parts again.
* **Catalog headers.** Each item collects the catalog headers of the blocks
  lowered into it (enabled and attached), with the chosen options' headers,
  split by where the block's code is printed: the declaration (a signature,
  a default argument) or the definition (a body, an initialiser) (§6.10).
* **Disabled blocks** are dropped here, though their symbols are still
  declared for diagnostics.
* **Parked blocks** (top-level statements, reporters and predicates with
  their stacks, [05 §5.4](05-project-format.md#54-block-nodes)) are not
  part of the program. The analyser reports `W0505` on each enabled parked
  head (warning by default; a project can raise it to an error from M5) and
  records the parked scope (§6.5). For the editor's questions only, each
  parked stack is then lowered in a **sandbox** (M3-4): from the parked
  scope, as a statement list of its own. The sandbox records scope
  positions like any body; its diagnostics are dropped, its declarations
  are kept in a table of their own beside the program's, and its lowered
  statements serve `block_types()` alone, so the program, its C++ and its
  diagnostics are the same with or without parked blocks.

## 6.5 Stage ④ Names and scopes

* Builds a **scope tree**: project → module → namespace → class → function →
  block statement lists → loop/catch headers.
* Declares each symbol with its kind, visibility (module-local or *shared*),
  and declaration position. In statement lists, a symbol is visible only
  *after* its declaration.
* Binds every `SymbolRef` and verifies it is visible at the reference point
  (`B2C-E0201` not declared, `E0202` used before declaration, `E0203` out of
  scope).
* Checks for duplicate declarations (`E0210`), shadowing (`W0501`), and
  identifier rules ([08 §8.4.1](08-security.md#841-identifiers)).
* **W2's declarations** (M3). A *for each* item, key or value and a file
  loop's line are declared in a pseudo-list joined to the loop's body, so
  they are visible in the body only; a caught error only in its own catch
  part (`CATCH0`, `CATCH1`, …); an opened file after its block in its list
  and in its *if it can't be opened* part, until the end of that list.
  *with arguments*' list encloses `main`'s body as a function's parameters
  enclose its body, so a local of its name at the body's top level is
  `E0210`. A module's globals lie beneath every scope of the module, off
  the statement lists: every function, default value and body sees them,
  and a local, parameter or caught error of their name hides them (`W0501`,
  with its own message); a block that still refers to such a global there
  is written `::count` or `geo::count` (§6.14.2). A struct's fields and an enum's values are
  declared in their definition, and two of one name are `E0210`. The
  generated C++ names a struct or an enum unqualified, so a local, a
  parameter, `main`'s arguments or a field with the name of a struct or enum
  of the program is `E0210` too: C++ would find it instead of the type.
* **Modules and namespaces** (M3, wave W3). A module sees its own
  definitions, shared or not, then the definitions other modules share
  whose names it has none of in the same namespaces: a module's own
  definition hides another module's shared one of that name in the same
  namespaces, and a local name hides both. Names in different namespaces
  never clash (§6.14.7), so a module's own `::count` hides no shared
  `geo::count`, nor its own `geo::count` a shared `::count`. A
  reference to another module's definition that it does not share is
  `E0206`. Definitions are unique per namespace (`geo::count` and a global
  `count` never clash); two modules sharing one name are `E0211` for
  functions and `E0210` otherwise, and a definition that is not shared may
  not have the name of any module's shared definition in its namespace
  (`E0213`, §6.14.7). A namespace's members are definitions of their
  module, and a namespace opened in several blocks or modules is one.
* Exposes a **scope query API** to the editor:
  `symbols_in_scope(block_id, input) -> Vec<SymbolInfo>`. It feeds variable
  dropdowns, Quick Insert and the member block.

**Scope query.** `b2c_lang::Analysis` answers from an index recorded while
lowering, from the same scope stack the analyser resolves names with, so a
dropdown on an attached block never offers a symbol that is out of scope
there. A parked block's dropdowns offer the parked scope, the field's filter
leaves out symbols the block can never accept, and other type mismatches are
left to the analyser
([03 §3.6](03-block-language.md#36-symbols-and-scoping)):

* `symbols_in_scope(block, None)`, or with the name of a value input or
  field, gives what is visible **at the block**: declarations before it in the
  same and the enclosing statement lists, a loop's counter inside its body,
  the parameters inside their function, and every function (definition order
  never matters).
* `symbols_in_scope(block, Some(statement input))` gives what is visible at
  the **start of that statement list**, including the loop counter and
  parameters that the block itself declares.
* Declarations in disabled blocks are left out. A disabled statement in a
  statement list that the analyser reaches (or a disabled value block in an
  input it reaches) answers for its position, like an enabled block there
  (for its own dropdowns and for a paste directly after it); since a
  disabled declaration declares nothing, the same symbols are visible at it
  and after it. A block nested in a disabled statement answers like that
  statement.
* A parked block (loose, in a parked stack, or nested in one) answers as if
  its stack were a statement list starting with the **parked scope**: what
  is visible at the end of its module's `main` body, or the module's
  functions alone when there is no `main`. A parked `create` is visible
  below it in its stack (and in the lists nested there), never in `main`, a
  function, another stack or the parked scope itself (§6.4's sandbox, M3-4).
  A block in a namespace's mouth that is not a definition is not parked: it
  answers with the module's definitions. That `main` is the one
  the analyser lowers first: the enabled one with the smallest block ID (a
  disabled one is skipped, and a second enabled one is `E0406`). The
  editor's own fallback picks the same one. A `when program
  starts` or function definition that the analyser skips (a disabled one),
  and every block in it, answers with the module's functions.
* Every answer lists the module's globals, functions, structs and enums
  (a local name hides a global); in a project with several modules also the
  definitions other modules share, under the precedence above (an own
  `::count` and another module's shared `geo::count` are both listed), and the
  top-level namespaces of the module and those of other modules that hold
  a shared definition. A namespace's members are listed by their own name,
  so a local hides them in the answer as it hides a global (a block that
  still refers to one there is written `geo::area`, §6.14.2). A struct or enum
  definition, like a
  function, is an item of its own: it sees the module, not the parked
  scope. An answer that lists a struct or enum also lists its fields or its
  enumerators, each with its `owner`. No local name hides a member and a
  member hides nothing, so a field may share a name with a variable. Paste
  binds a copied member through its owner
  ([05 §5.12](05-project-format.md#512-clipboard-format)).
* An unknown block, or one nested too deeply, gives an empty list. The
  result is sorted by name, then by ID. Every walk that records these
  answers is iterative and stops at the analyser's depth limit, and the
  index keeps one position per block, so it grows linearly with the
  document.
* `scope_at(block, input)` is the same query, but gives no answer (`None`;
  `null` from the WASM core) instead of an empty list for a block the
  analysis has no position for: one added since (for the editor) or nested
  too deeply. The editor resolves such a block from its place: the
  statement before it, the list or input around it, or, on the canvas, the
  parked scope ([03 §3.6](03-block-language.md#36-symbols-and-scoping)).
  `scope_after(block)` is what a block inserted directly after `block` sees
  (the variable `block` creates, if the analyser accepted it, is added and
  hides any other symbol with its name; a *try*'s caught errors, like a
  `for` loop's counter, are not), and `parked_scope(module)` is what
  a block placed on the module's canvas sees. Paste re-binding uses them
  ([05 §5.12](05-project-format.md#512-clipboard-format)).
* `symbol_infos()` lists every symbol, the parked stacks' declarations
  among them, `block_types()` gives the static type of each value block,
  parked ones included, and `slot_types()` the static type of each
  expression slot that was lowered (the sandbox's too), by block and input. `update()` returns
  them as `blockTypes` and `slotTypes` (always present; `{}` when nothing
  loads). The editor's connection checker uses them together with
  `conversion(from, to)`, the analyser's own conversion rule (`same`,
  `widening`, `narrowing`, `boolNumber` or `invalid`), which the WASM core
  exports as a table over a fixed list of sample types: M2's seven, then
  library and user types. That rule covers initialising a variable, passing
  an argument and returning a value, and a library or user type converts
  only to the same type. An input the catalog marks `assign` (`set`'s value)
  also accepts a `char` for a `std::string`, as C++ does, although
  `conversion` calls that `invalid`; `change by` has rules of its own; and an
  input with a catalog check class (such as `ask`'s `text` prompt) follows
  that class.

`SymbolInfo` lives in `b2c-ir`, and its JSON is the same everywhere (WASM, IPC
and tests):

```json
{ "id": "s_guess", "name": "guess", "kind": "variable", "isConst": false,
  "type": "int", "module": "mod_main", "declBlock": "b003" }
```

`kind` is `variable` (with `isConst`), `parameter` (with `mode`: `copy`,
`editable` or `read_only`), `loopVariable`, `global` (with `isConst`),
`function` (with `params`, the parameter symbol IDs, `returns`, a type, and
`optional`, how many of its last parameters have a default value, left out
when 0), `struct` (with `fields`, the
field symbol IDs, and `comparable` and `printable`: ticked, and every
field's type is comparable or printable), `enum` (with `values`, the
enumerator symbol IDs), `field` or `enumerator` (each with `owner`, its
struct's or enum's symbol ID), or `namespace` (with `parent`, the namespace
it is nested in, left out at global scope). `shared` is written, as `true`,
only for a shared definition of a project with several modules. A type is
written as its type term
([02 §2.5.1](02-architecture.md#251-requests-and-responses)): `"int"`,
`"std::string"`, `{"std::vector": "int"}`, `{"ref": "sym_x"}`, or
`"error"`. A struct's or enum's type is the type itself, an enumerator's is
its enum, and a field's is its declared type. The editor answers scope
queries on the main thread from the **scope index** of its applied preview
([ADR-0016](../adr/0016-preview-in-a-web-worker.md) §4): a compact copy of
the analyser's own index (the trail of declarations and hidden names, each
recorded block's positions, each module's functions and parked point, and
the definitions the modules share), which the preview worker makes after
each `update()` (`scope_index()`) and the page reads with a lookup that
mirrors the analyser's, checked against the preview's content hash. While
the worker previews and no index fits the document shown, the query answers
nothing and the menus fall back to the block's place. Before the worker has
started, and once it has failed, the core's main-thread instance answers
from the analysis kept by its last preview.

## 6.6 Stage ⑤ Types, flow checks and lints

* **Types** ([ADR-0017](../adr/0017-open-type-representation.md)):

  ```rust
  enum Type {
      Void, Bool, Char, Int, Double, String,
      Lib(LibApp),      // a standard-library type and its arguments: std::vector<int>, std::map<K, V>
      Named(SymbolId),  // a user struct or enum, by the symbol of its definition
      Error,            // an expression that already has an error; fits everything
  }
  ```

  A type is at most 24 bytes and a clone never copies its arguments; at most
  8 levels and 32 names. Type parameters, pointers, references, function
  types and the opaque type of Raw C++ (`Param`, `Pointer`, `Ref`,
  `Function`, `Opaque`) come with the blocks that need them (M4).
* **Classes** name sets of types for catalog patterns and checks: M2's
  `any`, `number`, `integer`, `bool` and `text`, and `value` (what a
  variable can hold), `collection`, `sequence`, `indexable`, `insertable`,
  `searchable`, `keyed`, `adaptor`, `listable`, `sortable`, `iterable`,
  `switchable`, `comparable`, `printable`, `struct`, `enum`, `input_file`,
  `output_file` and `exception`. `Error` is in every class; a user type the
  analysis does not know is neither in nor out, so nothing is reported.
* **Inference:** `auto` declarations take the initialiser type. A block with
  a signature is typed in one pass
  ([ADR-0018](../adr/0018-slot-typing.md)): each type variable is bound by
  the first part, in catalog order, whose type is known; a later part that
  disagrees is the mismatch, never the earlier one; a place-typed block
  takes the type its place expects. A part whose type is unknown or
  `Error` binds its variable to `Error`, so nothing that depends on it is
  reported. There is no backtracking, and the work is linear in the block's
  parts.
* **Conversions:** follow the C++ standard conversion rules for built-ins.
  A library or user type converts only to the same type. User conversions
  (constructors / conversion operators) are considered when known. `Opaque`
  is compatible with everything (deferring to g++).
* **Operators.** Comparisons of numbers and `bool`s follow M2's rules
  (`W0519` for a `bool` with a number, `W0511` for `==` on decimals), text
  compares with text, and text with anything else is `E0302`; any other two
  operands must have one type, and that type must be comparable, else
  `E0302`. Arithmetic, the signs and *change by* take numbers (a `bool`
  counts as one, with a warning); `+` also joins text with text or a
  character, in either order, giving text, as C++'s `std::string` does, and
  text with anything else is `E0303`. `and`, `or` and `not` take `bool`s or
  numbers. The bitwise operators, the shifts and `~` of a slot take whole
  numbers and characters. Any other operand, such as a list or a struct, is
  `E0302`.
* **Requirements.** The items of a set or priority queue and the keys of a
  map must be comparable: `B2C-E0313` where the type is written, and so
  must the items of a list *contains* searches. *print*, *join*, *as text*
  and *write … to file* need printable values (`B2C-E0314`), and *join* and
  *as text* refuse a struct even when it is printable (join its fields
  instead). A struct ticked *comparable*
  or *printable* with a field that is not is `E0313` or `E0314` at the tick,
  naming the field, and counts as neither.
* **Constant folding** runs on each item after the flow checks: the
  analyser works out every expression built from literals, `const`
  variables whose starting value it knows, the signs, `not`, arithmetic,
  comparisons, `and`, `or`, the conditional value and *convert*, with C++'s
  semantics on every supported target (32-bit `int`, IEEE 754 `double`). A
  whole-number division or `mod` by a constant 0 is `B2C-E0316`, a constant
  `int` calculation or a *convert* to `int` that does not fit is `E0517`
  (the code of a literal that does not fit), and a decimal division by a
  constant 0 or a constant decimal result too large is `W0506` (`E0517`
  when the division's infinity or NaN goes straight into an `int` or
  `char`, which C++ leaves undefined). A shift by a negative amount or by
  32 or more is `E0517` under every standard; a negative number shifted
  left, or a shift whose result needs more than 32 bits, only under C++17
  (C++20 defines both). The slots and *change* of a block
  the catalog kept unchecked report nothing. An operand
  that C++ does not evaluate (after a constant left side of `&&` or `||`
  that decides, the branch of `?:` a constant condition does not choose) is
  not checked, and a part that was reported is no constant further up.
  `Analysis::constants()` gives the value of each `const` variable that
  folds, with whether C++ counts its starting value as a constant
  expression, and `constant_value()` evaluates any expression. The same
  walk checks what must be fixed when the program is built: a `case` label
  must be an enum value or a constant expression of whole numbers and
  characters (a literal, a `const` with a constant value, a global constant,
  or a calculation of them), and so must the condition of *check at compile
  time* (`B2C-E0424` otherwise); two labels of one switch with the same
  value are `B2C-E0425` (`'A'` and `65` too, enum labels compared by
  symbol); and a *check at compile time* whose condition folds to `false`
  is `B2C-E0428`. A label that is no number at all (text, a list) is
  refused once, as `B2C-E0301`.
* **Overloads:** simplified resolution (exact → promotion → conversion). When
  the result is ambiguous, we emit nothing and let g++ decide. **In M3**
  (wave W2) a call names its function by symbol ID, so the analyser never
  resolves an overload by name: two functions of one module share a name
  only when no list of argument types, of a length from the larger number
  of required parameters to the smaller full count, fits both (ignoring
  pass modes), otherwise `B2C-E0211`. Since wave W3, functions of
  different modules may have one name unless both are shared (`B2C-E0211`,
  with its own message: an overload set lives in one module). The
  arguments' casts count only the functions the calling module can call. Code
  generation then makes g++ pick the same function: on a call to a function
  whose name another function of the module shares, each argument is cast
  to its parameter's type, quoted text becomes `std::string("…")` and a
  *list of* is printed with its type.
* **Flow checks:** missing `return` on some path (`E0410`), `break`/`continue`
  outside a loop (`E0401`), unreachable statements after
  `return`/`break`/`throw` (`W0502`), use before initialisation for scalars
  (`W0503`), use after `move` (`W0504`), `rethrow` outside a catch (`E0402`).
  **In M3** (wave W2): *leave loop* whose nearest enclosing loop or switch
  is a switch is `E0401` (in C++ it would leave only the switch); *throw the
  error again* outside a catch part is `E0402`; *go on into the next case*
  that is not the last block of its case, or is in the switch's last part,
  is `E0427`; *throw* and *throw the error again* end their path, as
  *return* does. A switch goes on past itself when it has no default part
  (on an enum too: the value may be none of its values) or when one of its
  parts goes on (a part ending in *go on into the next case* goes on into
  the next one); a *do … then repeat* body runs at least once; a *try* goes
  on when its try part or one of its catch parts does. A catch part that an
  earlier part hides (the same error, or `std::exception` first) warns
  `W0507`, and a switch on an enum without a default part that misses some
  of its values warns `W0508`, naming them.
* **Lints:** a parked block (`W0505`, §6.4), integer division into a
  floating-point context (`W0510`; a math call is such a context when it
  converts its values to decimals: always for `math.fn` and `math.fn_two`,
  and for *absolute value*, *larger or smaller* and *kept between* when one
  of their values is a decimal, the same for a block and its slot form, so
  `std::sqrt(a / 2)` warns and `std::max(a / 2, 1)` does not), `==` on floating-point values (`W0511`),
  signed/unsigned comparison (`W0512`), `forever` without an exit (`I0513`),
  raw `new` without a matching owner (`W0515`), capturing locals by
  reference in a detached context (`W0516`), and the name-spelling notes of
  [§6.14](#614-standard-names-and-using-namespace) (`I0523`, `I0524`,
  `W0525`), and a decimal result that is infinity or NaN (`W0506`). Literal
  and constant overflow (`E0517`) and whole-number division by a constant
  zero (`E0316`) are errors. The diagnostics
  reference in `docs/reference/diagnostics/` is the normative list of the
  codes that are reported (§6.12).
* **Lint levels.** Every analyser warning and info code (`W05xx` and
  `I05xx`, including the flow checks above) can be set to `off`, `info`,
  `warning` or `error`:
  * in the project file (`project.lints`,
    [05 §5.3](05-project-format.md#53-top-level-structure)), for everyone who
    opens the project;
  * in the machine settings (`settings.json`,
    [05 §5.9](05-project-format.md#59-machine-local-data)), for every project
    on that computer.

  The machine value wins when both are set, and a code set in neither keeps
  its default level. The project file cannot lower `W0520` (hidden characters
  in Raw C++), because that warning defends against the file itself
  ([05 §5.3](05-project-format.md#53-top-level-structure)). A code at `error`
  blocks Run and makes `b2c check` fail like any other error; a code at `off`
  is not reported. The analyser takes the effective levels as an input and
  never reads either file itself. Levels never change the generated code, so
  they are not part of the project hash
  ([05 §5.11](05-project-format.md#511-content-hash)).
* **Errors (`E` codes) cannot be turned off or lowered.** An `E` code means
  that g++ would reject the generated code or that the code would not mean
  what the blocks say. That includes literal and constant overflow
  (`E0517`), whole-number division by a constant zero (`E0316`) and the
  name-spelling errors of [§6.14](#614-standard-names-and-using-namespace)
  (`E0213`, `E0215`–`E0218` and `E0514`). A `W` or `I` code raised to `error`
  can be lowered again, and the machine value still wins.

## 6.7 Ordering and declarations

Users never have to think about declaration order. Per translation unit:

1. **Includes** (sorted: standard headers, then library-pack headers, then
   project headers).
2. **Support helpers** used by this TU (inline section or `#include
   "b2c_support.hpp"`), then the file's `using namespace` directives, if any
   ([§6.14.3](#6143-where-directives-go)).
3. **Declarations**, in one topological order over: forward declarations of
   classes that are only referenced indirectly, type definitions, declarations
   of all free functions and function templates (so call order never matters),
   global variable and constant definitions, and top-level Raw C++
   declarations blocks.
   * A type definition depends on the complete types of its by-value fields,
     base classes and `std::array<T, N>` elements (pointers, references and
     smart pointers need only a forward declaration). It also depends on the
     declaration of every function, variable and constant that its default
     member initialisers, in-class static member initialisers, array bounds,
     template arguments and its methods' default arguments use.
   * A function declaration depends on what its default arguments use; its
     parameter and return types need only forward declarations.
   * A global variable or constant depends on its complete type and on
     everything its initialiser uses.
   * A top-level Raw C++ declarations block depends on every user type,
     function, variable and constant whose name occurs in it as an identifier
     token. A user declaration that uses an external function or type
     (*Declare external …*) depends on the raw blocks that declare that name
     ([§6.14.9](#6149-raw-c)).
   * A by-value cycle produces error `E0420` (*"`Player` holds a `Team` in
     its field `team`, which holds a `Player` in its field `captain`, …"*);
     any other cycle produces `E0421`.
   * When several declarations are ready, raw blocks come first (by block
     `id`), so a specialisation such as `std::hash<Point>` directly follows
     `Point`. Then come class forward declarations, constants, types,
     functions and variables, each sorted by name.
4. **Function and method definitions.** Methods are defined inside the class
   body when every type they use is complete at that point and every free
   function and global variable they refer to is already declared
   ([§6.14.4](#6144-emission-order-for-qualified-names)). Otherwise they are
   emitted **out of line** after all declarations
   (`void Player::attack(Team& t) { … }`). A method of a shared non-template class whose body contains a
   `use namespace … here` block is always emitted out of line in the module's
   `.cpp` ([§6.14.3](#6143-where-directives-go)). Free functions are sorted by
   name, and `main` comes last.

Top-level Raw C++ declarations are always emitted at global scope. In a
multi-module `.cpp` the anonymous namespace is closed before a raw block and
reopened after it. When the file has directives, its code always opens with
the anonymous-namespace block that holds them
([§6.14.3](#6143-where-directives-go)), and later blocks still see them.

Ordering never depends on canvas position, so moving blocks around never
changes the generated code.

**Header split (multi-module projects).** A definition marked *shared* (on its
`⚙`) goes into `module.hpp`:

| Construct | `module.hpp` | `module.cpp` |
| ----------- | -------------- | -------------- |
| Shared struct/class/enum/alias | full definition | out-of-line non-template method bodies |
| Shared function | declaration | definition |
| Shared template function / class | full definition | — |
| Shared global | `extern` declaration (or `inline constexpr` for constants) | definition |
| Non-shared anything | — | inside an anonymous `namespace { }` (internal linkage, preventing cross-module name clashes); non-shared members of a user namespace go in `namespace geo { namespace { … } }` |

Headers use `#pragma once`. Single-module projects emit only `main.cpp`
without an anonymous namespace, to keep student code simple.

**In M3** (wave W3) the header split is built for functions, structs,
enums, globals and constants, as
[modules.md §3](../plans/m3-contracts/modules.md#3-what-each-file-contains)
lays the files out (the *shared* option is a checkbox on the block, not on
`⚙`). Files are named by the layout's stem: the module's name, or
`module<N>` for a name that is refused, taken or starts with `b2c`. A
shared function's declaration, with its default values, is in `<stem>.hpp`
and its definition, without them, in `<stem>.cpp`; a shared enum's
`operator<<` and `b2c::to_text` are declared in the header right after it
and defined once in the `.cpp`, not `inline`; a shared variable is
`extern` in the header; a shared constant is `inline constexpr` there, or
`extern const` when its value names something its module does not share
(no `E0214` then). Each file and each source-map entry names its module.
One declaration graph orders every unit, and each file prints its own
declarations in that order, so circles across files are reported once. A
header includes another module's header when a header part needs that
module's definition complete: a default value, a field's default value, a
constant's type or `constexpr` value, a shared variable's type, and a field
naming another module's struct (also one inside lists, because the
generated `{}` initialiser needs the struct complete). Only a function's
inputs and result forward-declare. A forward declaration of a module's own
struct is printed just before the declaration that needs it, in the
`.hpp` as in the `.cpp` and in the struct's namespaces; a `.cpp` leaves it
out when its header defines the struct. A header part that names a
definition its module does not share is `E0214`, headers that would include
each other are `E0422` (on each shared function whose default value makes a
header need inside the circle), and a global set from another module's
global is `E0423`. A header depends only on what its module shares, so an
edit that keeps each shared definition's header part, and each shared
constant's form, never changes a header. Non-shared code of a multi-module
`.cpp` is in the anonymous namespace, while `b2c::to_text` and `main` stay
at global scope. Code generation never writes `::name` for a function of
the anonymous namespace that an included header also declares, so C++
refuses an ambiguous call rather than call the other module's function.
When a project gains its second module, the first module's `main.cpp`
changes: its helpers move to `b2c_support.hpp` and its functions into the
anonymous namespace, and a function nothing calls then draws
`-Wunused-function`; deleting back to one module restores the
single-module text.

**In M3** (wave W2) step 3 is built for structs, enums, globals and function
declarations, through the declaration graph of
[modules.md §4](../plans/m3-contracts/modules.md#4-the-declaration-graph):
types, globals and function declarations are printed interleaved in its
order (`ModuleFiles::source_order`), enums and structs before the functions
that use them, a struct after the types it holds by value, and `struct B;`
before a struct that holds a later struct inside a list. A global follows
every global its starting value reads, through the functions it calls (their
bodies and their parameters' default values) and the structs it builds
(their fields' default values); a function's declaration follows every
function its default values call and every user type their values have, and
a forward declaration of a struct comes before a function whose parameters
or result name a struct printed after it. Default values are printed in the
declaration only. Structs that hold each other by value are `E0420`, and any
other cycle, such as two globals set from each other or a global that needs
its own value, `E0421`. A program with only functions keeps M2's order, so
every earlier golden file is unchanged.

## 6.8 Stage ⑥–⑦ Desugaring and emission

### 6.8.1 Desugaring SAST → CAST

The CAST is a **syntax-level** C++ AST: declarations, statements, expressions,
types, and the typed text leaves below. Desugaring makes every language-level
construct concrete. For example:

* `Repeat(n, body)` → `for (int <fresh> = 0; <fresh> < n; ++<fresh>)`, where
  `<fresh>` is the first of `i`, `j`, `k`, `i2`, `i3`, … that nothing
  visible, nothing in the count and nothing in the body uses.
* `Print` → a chain of `<<` with per-type adjustments (bool, 8-bit integers,
  enums with auto-generated `operator<<`).
* `ForEachLine` → a block of its own: `std::ifstream` declaration + `if
  (!stream)` branch + `std::string line;` + `while (b2c::read_line(stream,
  line))` (`std::getline` without a final `'\r'`). The stream's hidden name (`b2c_file`, `b2c_file2`, …) is made
  with `Ident::generated` and chosen against the names visible where it is
  declared; user names cannot start with `b2c`, so only an enclosing file
  loop's stream can take a candidate.
* A count, end or step that could change while the loop runs is evaluated
  once (03 §3.7.5). Calls count as changing, and so do a random decimal, a
  line read from a file and text read as a number; a collection change
  (*add*, *set item*, *sort*, *remove*, an *editable* *for each*) counts as
  a write to the collection.
* Sizes and indexes are `int` in blocks, so the generated code casts them
  and compiles clean at every warning level: a size is
  `static_cast<int>(c.size())`, and an `int` index into a vector, deque or
  text is `c.at(static_cast<std::size_t>(i))` (a non-negative literal index
  stays as written; a map's key is never cast). *for each* is a range-`for`
  over `const auto&` (*copy*: `auto`, *editable*: `auto&`), and
  `const auto& [key, value]` over a map, with `[[maybe_unused]]` before the
  declaration when the body mentions none of the loop's names.
* A struct definition gets the operators its ticks promise: a comparable
  struct the defaulted `auto operator<=>(const S&) const = default;` in
  C++20 and six hidden-friend comparisons built on `std::tie` in C++17; a
  printable struct a hidden-friend `operator<<` that prints
  `Point{x: 1, y: 2}` (a `bool` field as `true` or `false`). An enum that is
  printed, written to a file or a field of a printable struct gets an
  `operator<<` (a `switch` over its values), and one that is joined or
  turned into text `b2c::to_text(E)`, an inline function in `namespace b2c`
  right after the enum, so a user function `to_string(Color)` compiles
  beside it. *new … with* is `Student{.name = n, .mark = m}` in C++20
  (an empty part left out) and `Student{n, m}` in C++17 (`{}` for an empty
  part before a filled one), each part cast as a value converted to its
  field's type is.
* **W2's other forms** (M3): `switch (v) { case 1: { … break; } default:
  { … } }`, the `break;` left out after a statement that leaves the case,
  case labels of an enum in full (`case Action::Deposit:`) and
  `default: { break; }` for a switch on an enum that misses values without
  a default part; `[[fallthrough]];`; `do { … } while (c);`;
  `try { … } catch (const std::invalid_argument& e) { … }`, `throw
  std::runtime_error(m);` and `throw;`; `static_assert(c, "message");`; a
  stream as `std::ifstream file("x");` (`std::ofstream file("x",
  std::ios::app);` for adding), *read line* as the bare `b2c::read_line(f,
  l)` where it is a condition of its own and `static_cast<bool>(…)`
  elsewhere; *list of* as `{a, b}`, with its type where C++ cannot tell it
  (`std::vector<int>{1, 2}`); `std::max<T>(a, b)`, `std::min<T>` and
  `std::clamp<T>` with `T` the result's type; a map's *set item* as
  `object[key] = x;`; *clear* of an adaptor as `c = {};`; `main(int argc,
  char* argv[])` with `const std::vector<std::string> args(argv, argv +
  argc);`; globals with `const` or `constexpr`, and a global of type
  `auto` as `auto` (quoted text as `std::string("…")`, as for *create*);
  and on every call to a
  user function, overloaded or not, each argument whose type is not its
  parameter's cast to that type and quoted text as `std::string("…")`. A
  text operation's result
  (`b2c::to_lower(s)`, `s.substr(…)`) is a `std::string` object and is used
  as it is.
* A read-only parameter of any type that is not a scalar (text, a library
  type, a struct) is `const T&`; numbers, characters, `bool`s and enums are
  passed by value.
* Precedence is resolved here. `Binary` nodes get parentheses only where C++
  precedence/associativity requires them, plus a short whitelist of clarity
  parentheses (`a & b == c` style traps, mixed `&&`/`||`).
* Control-flow bodies **always** get braces.

### 6.8.2 Typed text: parse, don't validate

```rust
/// A C++ identifier that passed every rule in docs/spec/08-security.md §8.4.1.
/// The only constructor is `Ident::new`; there is no `From<String>`.
pub struct Ident(Box<str>);

/// Arbitrary validated text, escaped by the emitter (§8.4.2).
pub struct StrLit(Box<str>);
pub struct CharLit(char);

/// A numeric literal matching the C++ literal grammar, range-checked for its type.
pub struct NumLit { repr: Box<str>, ty: NumType }

/// Comment text; sanitised by the emitter (§8.4.3).
pub struct Comment(Box<str>);

/// Unchecked code. Constructed only by lowering a Raw C++ block or expanding a
/// catalog template; carries its origin so the source map can flag it.
pub struct RawCode { text: Box<str>, origin: Origin, provenance: RawProvenance }
```

Types reach the output the same way: a C++ type (`CType`) is composed only
of the generator's own tables (the primitives, `std::size_t`, the library
types such as `std::vector` and `std::map`) and the `Ident`s of user structs
and enums, and every header is a `Header` from the closed header table
(§6.10). A type term from a file never becomes text: its names are looked up
in those tables first, and a reference resolves to a declared symbol.

The emitter's write functions accept only these types or `&'static str`
text chosen by the generator, so no runtime string reaches the output except
through a typed leaf. The one function that appends raw text is private to
the printer module, so the compiler enforces this; code review covers the
printer module itself.

### 6.8.3 Pretty-printer

* A Wadler-style document algebra (groups, nesting, soft line breaks) with a
  configurable line width (default 100). In M2 only stream statements are
  broken (each continuation starts with `<<`); the document algebra comes
  with the code style options (M5). Since M3's wave W2 a `case` or
  `default` whose body is one `{ … }` block keeps the brace on the label's
  line (`case 1: {`), `do { … } while (c);` closes on the brace's line, and
  a range-`for` and `try … catch (const E& e)` are laid out as `if` is.
* Style options: indent width (2/4/tab, default 4), brace style (attached
  default, or Allman), pointer alignment (`int* p` default), spaces in
  template brackets (never).
* Output always ends with exactly one newline and has no trailing whitespace.
* A `:` is always followed by a space when the next token begins with `::`
  (conditional operator, range-`for`, `case` labels, base clauses, bit-field
  widths, member initialiser lists): `c ? 1 : ::count`, `for (int v : ::data)`,
  because `:::` lexes as `::` `:`. `<::` needs no space, because C++11 lexes it
  as `<` `::`.
* File header comment (the second line is omitted in *Export*). There are no
  timestamps.

  ```cpp
  // Generated by Blocks2Cpp <version> from project "<name>", module "<module>".
  // Edit the blocks, not this file – changes here are overwritten.
  ```

## 6.9 Source maps

Every emitted CAST node with an `origin` records its output range
(`b2c_ir::source_map`; written next to the build as `sourcemap.json`):

```json
{
  "version": 1,
  "files": [
    { "path": "main.cpp",
      "ranges": [
        { "start": { "line": 3, "column": 1 }, "end": { "line": 18, "column": 2 },
          "module": "mod_main", "block": "b001", "part": { "kind": "whole" } },
        { "start": { "line": 9, "column": 13 }, "end": { "line": 9, "column": 27 },
          "module": "mod_main", "block": "b004", "part": { "kind": "input", "name": "COND0" } }
      ] }
  ]
}
```

Positions are 1-based; columns count UTF-8 bytes to match GCC's column units
(the frontend converts them for display). `end` is exclusive. Within a file,
ranges are sorted by start and properly nested: every item, parameter,
statement (with its comment lines and nested bodies) and expression has one.

* **Diagnostic lookup:** find the **innermost** range containing the location.
  Because ranges nest, the ranges containing a position form a chain, and the
  innermost is the one that starts last. When only a line is known (linker
  errors, stack traces), the outermost range starting on that line (usually
  the statement) is used, or the innermost range covering a continuation
  line. An unmapped location (e.g. inside a support helper) attaches to the
  module.
* **Raw code:** ranges inside Raw C++ blocks map to the raw block plus a line
  offset, so the Raw editor can underline the exact line.
* The editor uses the same map for hover highlighting and click-to-block.
  (M3) The editor receives the source map in a compact form.
* Each range names its `module`, also in a header, so a message g++ reports
  in `geometry.hpp` maps to the block of module `geometry` that the line
  came from; an unmapped place maps to its file's module, and a place in
  `b2c_support.hpp` to the project ([07 §7.5.3](07-toolchain-build-run.md#753-diagnostics-capture-and-mapping)).

## 6.10 Includes and support helpers

* Every header is a `Header` from one closed table: the C++ standard
  library's headers from C++17 to C++26 in their `<cxxx>` forms, each with
  the first standard that has it. Headers come from three places:
  * **the catalog:** the `headers` of each block, of a dropdown's chosen
    option, and the value of a `header` field
    ([03 §3.11.1](03-block-language.md#3111-catalog-format)), checked
    against the table when the catalog loads. A block lists only the headers
    every form of it needs. The analyser records the headers of the enabled,
    attached blocks it lowers into an item by where their code is printed
    (`ItemHeaders`): `decl` for blocks printed with the declaration (a
    signature, a default argument), `body` for blocks printed only with the
    definition (a function body, an initialiser), so a header the body alone
    needs never reaches `decl`;
  * **the types the code names:** `std::vector` → `<vector>`, `std::string`
    → `<string>`, and those of a value whose library members or operators
    are used;
  * **the forms codegen chooses:** `<cstddef>` for an index cast,
    `<cstdlib>` for `std::exit` outside `main`, `<limits>` for the simple
    *ask* of a number and `<string>` for one of text, `<compare>` (C++20)
    or `<tuple>` (C++17) for a comparable struct, `<ostream>` for a
    generated `operator<<`, `<string>` for an enum's `b2c::to_text` and for
    `+` joining text, and the helpers' own headers. Since M3's wave W2 also
    `<cstdlib>` for `std::abs` of a whole number and `<cmath>` of a decimal
    one, `<algorithm>` for `std::max`, `std::min`, `std::clamp`, the sorts
    and C++17's `std::find`, `<functional>` for `std::greater`, `<ostream>`
    for *write … to file* and `<ios>` for a file opened for adding to its
    end.

  A *use header* block adds its header to its module's include list once,
  merged with the headers the blocks bring.

  The emitter collects the headers of all **used** constructs, then
  deduplicates and sorts them. An item's `decl` headers go into the file
  that prints its declaration and its `body` headers into the file that
  prints its definition: in a single-module project, both are the module's
  `.cpp`. In a project with several modules, a `.cpp` includes its own
  header and the header of each module whose shared definitions its code
  uses, and a header the headers its header parts need complete
  ([modules.md §3.3](../plans/m3-contracts/modules.md#33-header-parts-and-include-or-forward-declare));
  a `.cpp` still lists the standard headers its own code needs, also when an
  included project header brings them. Project headers are found with
  `-iquote`, so a module named `string` cannot shadow `<string>`. A *use
  namespace* naming a namespace whose shared members only another module's
  header declares adds that header. A *use header of module* block adds
  the header of the module it names to its own module's `.cpp` when that
  module has a header, once, merged with the project headers computed
  here, and nothing otherwise; it never adds to a header, so it cannot
  close a circle of headers (`B2C-E0422`;
  [modules.md §7.3](../plans/m3-contracts/modules.md#7-editor)).
  Library-pack types declare their headers in the pack's metadata.
  There are no transitive-include assumptions: if `std::string` is used,
  `<string>` is included even when `<iostream>` happens to pull it in.
* Helpers are selected by usage, together with their own header dependencies,
  and emitted per [03 §3.9](03-block-language.md#39-support-helpers): inline
  in a single-module `main.cpp`, and in `b2c_support.hpp` from two modules
  on, decided by the module count alone, for the preview and the build
  alike.
* Feature gating: constructs that need a newer standard or library feature
  (e.g. `std::format`, `std::print`, `contains`) check the project's standard
  **and** the selected toolchain's probed capabilities
  ([07 §7.3](07-toolchain-build-run.md#73-capability-probing)), and fall back
  to an equivalent older form when one exists. Otherwise they report
  `E0703`, which names the needed standard or GCC version. **In M3** (wave
  W2) the generator chooses its C++17 or C++20 form by the project's
  standard alone: *contains*, *starts with* and *ends with*, *sort*
  (`std::ranges::sort` or `std::sort`), *new … with* (designated
  initialisers or positional ones) and a comparable struct's operators.
  Every block W2 added has a form for both standards, so none reports
  `E0703`. Since wave W4 the editor's gating service hides, from the same
  catalog requirements, what the standard or the toolchain cannot compile
  ([04 §4.2](04-user-interface.md#42-toolbox)). Wave W4's *format … with* is
  `std::format` under C++20 and the `b2c::format` helper under C++17
  ([03 §3.7.4](03-block-language.md#374-text)), chosen by the standard
  alone too, so it does not report `E0703` either; a C++20 project on a
  toolchain without `std::format` (GCC 11 and 12) gets g++'s error, which
  the editor explains. The first `E0703` is the analyser's, for a *use
  namespace* block that names `std::numbers`, `std::ranges` or `std::views`
  in a C++17 project (§6.14.3 rule 6), which the editor's menu no longer
  offers there. (`E0701` and
  `E0702` are the generator's own errors: a placeholder in generated code,
  and libraries not yet supported; see the
  [diagnostics reference](../reference/diagnostics/generator.md).)

## 6.11 Export

*Export as C++ project* (UI and `b2c generate --export`) writes:

```text
<chosen folder>/<project-slug>/
├── src/                 # generated .cpp / .hpp (no "do not edit" banner)
├── CMakeLists.txt       # cmake ≥ 3.20, CXX_STANDARD from project, warnings, link libs by name
├── Makefile             # plain g++ build for environments without CMake
└── README.md            # build instructions, required libraries, generated-by note
```

* The exported code is identical to what the IDE builds, minus the IDE-only
  init unit ([07 §7.6](07-toolchain-build-run.md#76-running-programs)).
* The `Makefile` compiles and links every source in one g++ command. When
  that line passes 8,000 characters (more than about 100 modules with long
  names), the README says that the project needs the MSYS2 shell or CMake,
  since cmd.exe takes at most 8,191. When an exported `.cpp` holds a
  `using namespace` directive, the README says so, that headers never do,
  and which GCC versions the names were checked against.
* The manifest (format 3) records each written file's SHA-256. *Replace*
  deletes or overwrites a file the earlier manifest lists only while its
  content still has the recorded hash; a file changed since, or one whose
  hash an older manifest does not record, is kept, named in the result and
  kept in the manifest with its earlier hash, and the rest of the export
  goes on. An export first writes a manifest that accepts what each file it
  touches holds before and after (an entry's optional `previous` hash, only
  beside `sha256`), then removes and writes the files, then writes the final
  manifest with one hash a file, so an interrupted *Replace* leaves a folder
  that a later *Replace* accepts. The manifest's read limits are in
  [08 §8.6](08-security.md#86-filesystem-safety).
* Library profile paths are machine-specific and are **not** exported by
  default. An opt-in checkbox adds them to `CMakeLists.txt` as cache
  variables, with a warning.
* Export writes into a new subfolder and refuses to overwrite non-empty
  folders unless *Replace* is confirmed (and then only replaces files it
  previously generated and nobody changed since, recorded in a
  `.b2c-export.json` manifest).

## 6.12 Diagnostics model

```rust
pub struct Diagnostic {
    pub code: DiagCode,             // e.g. B2C-E0201, or GCC-mapped "C:<option or hash>"
    pub severity: Severity,         // Error | Warning | Info, after lint levels (§6.6)
    pub message: MessageKey,        // (M5) i18n key + typed args; plain English text until then
    pub primary: Location,          // block + part (+ token range)
    pub related: Vec<(Location, MessageKey)>,
    pub fixes: Vec<QuickFix>,       // (M3) structured BDM edits, applied via the editor's undo stack
    pub source: DiagSource,         // Analyser | Compiler | Linker | Runtime
    pub raw: Option<String>,        // original compiler text when source != Analyser
}
```

| Code range | Area |
| ------------ | ------ |
| `E01xx` | Loading / format / migration |
| `E02xx` | Names and scopes |
| `E03xx` | Types and conversions, and division by a constant zero (`E0316`) |
| `E04xx` | Structure and flow |
| `E05xx`, `W05xx`, `I05xx` | Flow checks and lints |
| `E06xx` | Catalog and packs |
| `E07xx` | Feature gating / codegen limits |
| `T1xxx` | Toolchain problems (not found, too old, broken install) |
| `C:*` | Compiler and linker diagnostics mapped from GCC ([07 §7.5.3](07-toolchain-build-run.md#753-diagnostics-capture-and-mapping)) |
| `R:*` | Runtime events (crash, uncaught exception) |

Every code has an entry in `docs/reference/diagnostics/` (generated from the
message catalog plus hand-written explanations). CI fails if a code lacks
documentation. A code keeps its letter when a lint level changes its
severity: `W0510` set to `error` is still `W0510`.

## 6.13 Performance in the editor

* Analysis and codegen run per **module** on a debounced change (50 ms).
  Lowered SAST is cached per top-level block by structural hash, so editing
  one function re-lowers only that function. Name resolution, type checking
  and emission run per module. The target is p95 < 50 ms at 1,000 blocks
  ([N4](01-overview.md#non-functional-goals)).
* The WASM module (~1–2 MB, optimised with `wasm-opt -Oz`) is loaded once.
  Data crosses the JS ↔ WASM boundary as compact JSON. If profiling shows
  boundary costs dominate, it can switch to a binary format (`postcard`).
* **Delivery under the CSP** ([ADR-0010](../adr/0010-wasm-delivery-under-the-csp.md)):
  `connect-src` forbids fetching the `.wasm` file, so the build embeds the
  optimised bytes as base64 in a separate JavaScript chunk that the app
  imports lazily from `'self'`. The bytes are instantiated asynchronously
  (`WebAssembly.instantiate` through wasm-bindgen's init), which
  `'wasm-unsafe-eval'` allows; they are never fetched and never put in a
  `data:` URL. After a WebAssembly trap the module is instantiated afresh.
  The page compiles the bytes once (`coreModule()`) and posts the compiled
  `WebAssembly.Module` to the preview worker in its `start` message; the
  worker instantiates it with its own glue and never imports the embedded
  bytes (a build test checks that nothing the worker loads holds them). A
  webview that cannot post a `Module` previews on the main thread. The
  worker's script, under `workers/`, is served with its own policy, which
  allows compiling WebAssembly and nothing else
  ([08 §8.8](08-security.md#88-webview-and-ipc-hardening)).
* **Size budget:** at most 1,950,000 bytes after `wasm-opt -Oz` (ADR-0003, as
  amended), checked in CI; the gzip size is reported only.
* **Freshness:** the core is built from source, not committed, so its build
  records a SHA-256 of its inputs in `pkg/build-info.json` (the crates
  compiled into it and their `Cargo.lock` entries, the workspace manifest,
  the catalog, the toolchain file and the build scripts). A production build
  of the editor fails when the core is missing, has no build info, or its
  inputs changed since, naming what changed; the dev server warns, and a
  development build compares the core's catalog version with the backend's
  at start-up ([02 §2.5.7](02-architecture.md#257-versioning)).
* **The preview worker** ([ADR-0016](../adr/0016-preview-in-a-web-worker.md)):
  every module, whatever its size, previews in a dedicated Web Worker, which
  runs `update()` and then `scope_index()` and keeps the analysis; the main
  thread stays free while it runs. The core's main-thread instance runs the
  first preview, before the worker has started, and every preview once the
  worker has failed for good
  ([02 §2.6](02-architecture.md#26-process-model-and-concurrency)). Messages
  carry protocol version 1 and are checked on both sides, the worker's core
  must be the main instance's version, and the core's JSON crosses unparsed
  and is parsed once on the page with the same checks. The answer also says
  when `update()` started and how long it and `scope_index()` took, which
  the pipeline's spans record
  ([09 §9.2](09-quality-and-delivery.md#92-testing-strategy)). An answer is
  applied only when the same project is open, nothing invalidated the run,
  no later run's answer was applied, and the project's document is still
  the one the run read or the one the pipeline's own last commit wrote;
  otherwise it is dropped, and when it was the latest run's, the canvas is
  read again. So the C++ follows the edits while a newer run waits, and an
  answer read before a rename or a save never commits after it. While a
  block is dragged, an answer is held (the newest only) and applied by the
  same rule when the drag ends. After a trap the run is retried once, while
  it is still the latest, on a fresh instance: the worker makes one itself,
  and the main thread's is restarted.
* **In M2** each debounced change runs one `update()` in WebAssembly: the
  document is loaded and hashed once, and the preview and hash are
  returned; the canonical text is produced on demand (save, build, autosave,
  recovery), and the dirty flag compares hashes. The hash the dirty flag
  compares is the SHA-256 of the canonical text, not the content hash of
  [05 §5.11](05-project-format.md#511-content-hash), so moving a block, which
  changes only the layout, is still an unsaved change. A document that does
  not load keeps the analysis of the last one that did, which the editor
  still shows. N4 covers the compiler core; what the user waits for also
  includes Blockly's rendering, which N12 bounds and the edit benchmark
  measures.
* **Since M3** the analysis runs in the preview worker, for the whole module
  on each debounced change; until the worker has started, and in its
  fallback, it runs on the main thread behind the same asynchronous API, as
  in M2. The per-block cache comes in M5.

## 6.14 Standard names and `using namespace`

Generated C++ normally writes every standard-library name in full
(`std::cout`, `std::string`). Two features let a project use `using namespace`
instead, for the look that many courses and textbooks use (decision Q4: off by
default; [ADR-0006](../adr/0006-using-namespace.md)):

* **Textbook style**, a project setting (`options.usingNamespaceStd`,
  [05 §5.3](05-project-format.md#53-top-level-structure)), writes
  `using namespace std;` in every generated `.cpp` file that includes a
  standard header (§6.14.3 rule 2).
* The **`use namespace` block** ([03 §3.7.13](03-block-language.md#3713-organisation))
  does the same for one module (`use namespace [N] in this file`, at the
  module's top level) or from its position to the end of its statement list
  (`use namespace [N] here`, inside a function).

Both change only how names are *spelled*, never what the program does: with or
without them, generated code calls the same functions and prints the same
output. Raw C++ is opaque text, so it is checked (§6.14.9) rather than
rewritten. Every rule below was established with compiled test programs on
g++ 11–14 and clang 18 (with libstdc++ and libc++), C++17/20/23, in three
independent design studies and two rounds of adversarial review (§6.14.13).

**In M3** (wave W3) the *namespace* block, *use namespace … in this file*
and Textbook style are built, with the part of the lookup model that M3's
blocks need: the scopes are blocks, functions, the enclosing user
namespaces, the module's anonymous namespace, the global namespace,
the nominated namespaces and, for calls, argument-dependent lookup through
user namespaces (`std` as an argument's associated namespace qualifies no
call yet). The analyser records each reference's spelling (`Plain`,
`Global` for `::n`, `Qualified` for `geo::n`, `GlobalQualified` for
`::geo::n` when `geo` is contested, `Full` for a standard name in full) in `Program::spellings`, beside the SAST and keyed by the referring
block and the symbol, with each `.cpp`'s directives and empty namespace
declarations, and the generator prints them. Textbook style nominates
`std` only in a `.cpp` where it writes its directive, one that includes a
standard header (§6.14.3 rule 2): the analyser works out which files
those are (`b2c_ir::standard_headers`) and records it with each file's
directives, and the generator follows that record. *use namespace …
here* and the standard sub-namespaces (with `E0703`) are built too: the
analyser keeps one set of nominated namespaces per file and per written
statement region, and records which blocks write a directive, the
namespaces only statement blocks name (declared empty as file blocks'
are) and, per directive, the names it lets the code write short. A global or function that a local,
parameter, loop variable, caught error or opened file hides is written
`::name` or `geo::name`; `E0205` remains for a hidden local or parameter,
and, since class scopes wait for M4, for a struct field's default value
that names a global or function called like a field of its struct. What M3
does not build waits for M4: the rules for classes, Raw C++ (§6.14.9:
`E0217`, `E0218`, `W0525`) and library packs (§6.14.10), which have no
blocks yet; `E0514`, since M3 emits no function body into a header (it has
no templates and no lambdas); the `I0524` rename offer; the
background probe of a newer toolchain (§6.14.8); and Textbook style's
preview (§6.14.12). Typed names in slots and `E0216` (§6.14.11) are built
with typing in slots (R13, R13g).

### 6.14.1 Terms

* A **directive** is a `using namespace N;` line the generator writes. N is
  `std`, a standard sub-namespace from a closed list (`std::chrono`,
  `std::this_thread`, `std::filesystem`; from C++20 also `std::numbers`,
  `std::ranges`, `std::views`), or a top-level user namespace. (`std::literals`
  is not offered: `std` already brings every literal suffix, and blocks have
  none.)
* A **region** is the part of a file where a directive is in effect. A *file
  region* (Textbook style or a file block) covers the module's `.cpp` after its
  directives. A *statement region* runs from a `use namespace … here` block to
  the end of its statement list, including nested blocks and lambdas written
  after it.
* The **nominated names** at a point are the names that the namespaces whose
  directives are in effect there declare: from the standard-name table
  (§6.14.8) for standard namespaces, and for user namespaces from the symbol
  table plus every identifier token of a Raw C++ block placed inside one of the
  namespace's blocks (such a block can declare members that the analyser cannot
  see).

### 6.14.2 One lookup model decides every spelling

The analyser decides how every reference to a namespace-scope entity
(function, variable, constant, enumerator, type, namespace) is written, using
one model of C++ unqualified lookup at the position where the reference is
emitted: block scopes, the enclosing class and all its bases (except bases that
depend on a template parameter, which C++ never searches), enclosing user
namespaces, the module's anonymous namespace, the global namespace, the
nominated namespaces and, for calls, argument-dependent lookup (§6.14.6). A
reference is written plainly only when this lookup finds exactly the intended
entity (for a function, exactly its overload set). Otherwise it is written:

* `::name` for an entity declared directly in the global namespace or in the
  module's anonymous namespace;
* `geo::name` for a member of user namespace `geo`, with `::geo::name` when
  `geo` itself is contested;
* `Side::left` for an unscoped enumerator;
* for a member inherited from a base class that depends on a template
  parameter, always, because lookup never searches such a base (with a
  directive, a plain `max(a, b)` there silently means `std::max`):
  * `this->m` for a non-static member used in a non-static member function,
    constructor or destructor, or in a lambda that captures `this`;
  * `D::m` otherwise, where `D` is the class being defined (static members,
    static member functions, static data member initialisers, lambdas that do
    not capture `this`);
  * with explicit template arguments, `this->template m<…>(…)` or
    `D::template m<…>(…)`.

**Functions are never left to overload resolution.** A reference to a user,
external or library-pack function whose name is also a nominated name at that
point, or is declared by an associated namespace of an argument (§6.14.6), is
written `::f(…)` or `geo::f(…)`, even when overload resolution would pick the
user's function today: with `using namespace std;`, `max(1.5, 2.5)` calls
`std::max<double>` instead of the user's `int max(int, int)`.

**Classes the analyser cannot see into.** Library-pack metadata lists the
methods and fields a pack class exposes to blocks, not every member it has
([03 §3.11.2](03-block-language.md#3112-template-lowering-library-blocks)
rule 4), and external and opaque types have no member list at all. So a
reference to a namespace-scope function or variable from inside a class that
has, directly or indirectly, a library-pack, external or opaque base is always
written `::f` or `geo::f`, with or without directives. This covers its member
bodies (also out of line), default member initialisers, and lambdas and nested
classes inside it.

The spelling is recorded in the typed SAST and printed by the generator.
Because the same model runs with and without directives, turning Textbook style
off never removes a qualification that is still needed: a global `max` called
from a method of a class that has its own `max` member is `::max(…)` either way.
Locals, parameters, members and template parameters are found before nominated
names and are written plainly. A namespace-scope entity hidden by a local,
parameter or member is written `::name` or `geo::name`, so `E0205` remains only
for a hidden local, parameter or member, which C++ cannot qualify (in M3,
which has no class scopes, also for a struct field's default value naming
a global or function called like a field). Info `I0524` explains a
`::` once per declaration and offers an optional rename.

In an out-of-line member definition the class name in the declarator is
written plainly unless it is contested. When it needs `::`, the definition
uses a trailing return type (`auto ::Point::mirror() const -> ::Point`),
because `::Point ::Point::mirror()` parses as one qualified name.

### 6.14.3 Where directives go

1. **Never in a header.** No generated `.hpp` and not `b2c_support.hpp`
   contains a directive, and code emitted into a header is in no region (it
   spells every standard name in full). A `use namespace … here` block in any
   body that is emitted into a header is error `E0514`: shared function
   templates (including functions with `auto` parameters), every member of a
   shared class template, and lambdas in initialisers of shared constants, in
   default member initialisers of shared classes or in default arguments of
   shared functions. A method of a shared non-template class whose body
   contains such a block is defined out of line in the module's `.cpp`
   ([§6.7](#67-ordering-and-declarations) step 4), so it is not `E0514`. A
   library pack can put a directive in front of header code, which §6.14.10
   covers.
2. **File directives** (Textbook style and file blocks) are written once per
   namespace per `.cpp`, after every `#include`, after the inline
   support-helper section and after any top-level Raw C++ `#include` block
   (§6.14.9), in a fixed order: `std`, then standard sub-namespaces in list
   order, then user namespaces by name. A file region therefore always covers
   all of the file's code after the helpers.
   * Single-module `main.cpp`: at global scope.
   * Multi-module `.cpp`: never at global scope, but as the first lines of an
     anonymous-namespace block that opens the file's code (`namespace {` then
     `using namespace std;` …). Later code (the module's non-shared
     definitions, its shared definitions and `main`) sees the nominated names,
     because using-directives are transitive. Yet `::name` still reaches the
     module's own non-shared names exactly: qualified lookup stops at the
     anonymous namespace, which declares the name, before following its
     directive (and that is exact only because of `E0213`, §6.14.7). With the
     directive at global scope, `::name` would also find the nominated
     namespace's names for non-shared names (which is why §6.14.10 restricts
     packs that nominate a namespace).
   * Every user namespace that a `use namespace` block of the module names
     (file or statement block) and that no included header declares is first
     declared empty (`namespace geo {}`) right after the helpers, so its
     directive can join the others and a statement directive never precedes
     its namespace. A block naming a namespace declared in another module's
     header adds that header's `#include`.
   * Non-shared members of a user namespace are emitted as
     `namespace geo { namespace { … } }`, never as `namespace { namespace geo
     { … } }`, which would make `geo` ambiguous whenever `geo` also has shared
     members. Anonymous-namespace blocks at global scope hold only the
     module's non-shared global-namespace definitions; they are closed around
     Raw C++ declarations ([§6.7](#67-ordering-and-declarations)).
   * Textbook style writes the directive only in `.cpp` files that include a
     standard header (directly, through `b2c_support.hpp` or through a project
     header, not counting the `<cstddef>` below), and nominates `std` only
     there: lookup, the spellings, `E0215` and `I0523` count it in those
     files and in no other. An explicit
     `use namespace [std]` block (`in this file` or `here`) in a file with none
     adds `#include <cstddef>`, so the namespace is declared. The IDE init unit
     ([07 §7.6.3](07-toolchain-build-run.md#763-ide-init-unit)) never has one.
3. **Statement directives** are written at the block's position. Every
   control-flow body is braced, so the C++ scope is exactly the block's
   statement list. The namespace a statement block names is always declared
   before any function body (rule 2).
4. **Placement.** `use namespace … in this file` sits directly on the canvas
   (a module's top level), and `use namespace … here` is a statement block, so
   it can only be in the statement list of a function, method, constructor,
   destructor, operator, `main` or lambda. Neither can be in a class or
   namespace block, where a directive would leak into every later reopening of
   the namespace. The block shapes enforce this, and a hand-edited file gets the
   catalog's `E0604` (block in the wrong place).
5. **Redundant blocks.** A `use namespace` block is redundant when, at its own
   position, it is inside that namespace or another source's directive already
   covers it. Sources count in this order: Textbook style (only in files where
   it writes the directive), then the file block with the smallest block `id`,
   then the outermost earlier statement block whose region contains the
   position. A redundant block emits nothing and gets
   info `I0523` (already in use); it takes effect again when its source goes
   away. Examples are a duplicate file block, a statement block inside the
   region of another statement block or of a file directive, and a
   `use namespace [geo] here` block in a function inside namespace `geo`. In
   the source map, the directive line belongs to the source in effect: the
   block, or the project setting (clicking it opens Project settings).
6. **What can be nominated.** Only top-level user namespaces (nominating a
   nested one can silently replace a global during lookup). Library-pack
   namespaces are not offered. `std::numbers`, `std::ranges` and `std::views`
   need C++20 (`E0703` otherwise). A standard sub-namespace adds its header:
   `<chrono>`, `<thread>`, `<filesystem>`, `<numbers>`, `<ranges>`. The block's
   field stores either one of these closed names or the symbol ID of a user
   namespace, never free text; a missing, invisible or nested namespace is
   `E0201`, `E0203` or `E0207`.

### 6.14.4 Emission order for qualified names

A qualified name (`::name`, `geo::name`, `Side::left`) in a template is bound
where the template is defined, and in a region an undeclared `::name` silently
means `std::name`. So every qualified reference is emitted after a declaration
of its entity. Declarations follow the dependency order of
[§6.7](#67-ordering-and-declarations) step 3, which covers function templates,
default arguments, default member initialisers, in-class initialisers and array
bounds. The bodies of in-class methods and class-template members that refer to
a user function or global variable are emitted out of line after all
declarations (§6.7 step 4). The generator checks this and refuses to emit a
qualified reference that precedes its entity's declaration (an internal error,
reported like a placeholder).

### 6.14.5 Spelling standard names

Outside every region, and in all header and helper code, standard names are
written in full. Inside a region that nominates N, the generator writes
`N::A::…::n` as the shortest remaining suffix only when lookup provably finds
the standard entity. For the first component of the shortened name:

1. No declaration in the translation unit other than the entity referred to is
   spelled like it. That covers user declarations of any kind and scope
   (including generator-chosen locals and names declared by included project
   headers), library-pack globals, members of library-pack classes that are
   bases of user classes, and identifiers in Raw C++ blocks of the translation
   unit.
2. If N is not `std` itself, it is not a name that the standard headers declare
   in the global namespace (`GLOBAL_NAMES`, for example `remove`, `rename`,
   `abs`, `floor`). Such a C function joins overload resolution: under
   `using namespace std::filesystem`, a shortened `remove("x")` would call C's
   `remove`, which returns 0 on success and never throws. For N = `std` these
   names are the same entities and are safe.
3. No other namespace nominated at that point declares it.
4. For a call, every argument's associated namespaces (§6.14.6) are `std`, its
   inline and implementation namespaces, or user namespaces: never a pack
   namespace, an opaque type, or a type that depends on a template parameter
   (including `auto` parameters).
5. The name is not used as a value (a function passed by name), is not
   `std::move` or `std::forward`, and the position is not in the body, an
   out-of-line member, a default member initialiser, or a lambda or nested
   class of a class that has, directly or indirectly, a base class not declared
   by user blocks (a standard-library or library-pack class).

Otherwise the full name is written. `std::…` is always valid, because no
declaration, generated or Raw C++, may introduce another namespace named `std`
(§6.14.9).

Library-pack template text ([03 §3.11.2](03-block-language.md#3112-template-lowering-library-blocks))
inside a region is spelled like generated code: identifiers that name pack
globals follow §6.14.2, and `std::` qualified-ids are shortened only for the
built-in `std` pack. A pack template that contains any other unqualified
identifier from the standard-name table fails at pack load unless the pack lists
it as an ADL customisation point.

### 6.14.6 Argument-dependent lookup, with or without directives

An argument's associated namespaces are computed as in C++
([basic.lookup.argdep]), after resolving type aliases: the namespace of its
class, of all direct and indirect base classes and enclosing classes, of the
template arguments of the class and its bases (recursively), and of the
parameter and return types of function types. A call to a user function `f` is
written `::f(…)` or `geo::f(…)`:

* when an associated namespace of an argument, other than `f`'s own, declares a
  function named `f`, including a hidden friend of one of its classes (a friend
  function defined in a class, which only argument-dependent lookup finds):
  standard namespaces, including sub-namespaces and `__gnu_cxx`, per the
  standard-name table; library packs per their metadata, which lists the
  function names and hidden friends of each pack namespace (§6.14.10); user
  namespaces per the symbol table; or
* when an argument's type depends on a template parameter or is `auto`.

This applies whatever the settings, and a call spelled `geo::f(…)` this way
is never shortened. It replaces the `stoi`/`stod` part of `E0220`: functions may
then use those names, and their calls are written `::stoi(…)`. Without it, a
class derived from
`std::vector<std::string>` passed to a user function `data` silently calls
`std::data`, and a user `draw(const lib::Sprite&)` silently loses to the pack's
`lib::draw`.

### 6.14.7 Names that must change

* Error **`E0215`**: a type declared at namespace scope (global, anonymous or a
  user namespace) whose name is a nominated name at a point where it is
  referred to (for example `list`, `pair`, `byte`), and a user namespace whose
  name a nominated namespace declares as a namespace or a type (a class,
  enumeration or type alias, or a class or alias template; for example
  `chrono`, `string`, `byte`), because a name before `::` is looked up among
  namespaces and types. Qualifying type names would need fragile spellings
  (out-of-line definitions such as `auto ::array::origin() -> Point`), and GCC
  silently resolves some of them to the standard entity: class template
  argument deduction picks `std::pair` for the user's global `pair`, and a user
  type named like a standard namespace is taken as that namespace before `::`.
  Member types and user namespaces named like standard functions (`count`,
  `sort`) are never contested, and `E0215` uses only the names that exist in
  the project's standard (so a C++17 project may keep a type named `span`;
  changing the standard re-runs the check and is previewed). The quick fix
  capitalises the name (`List`, `Pair`): apart from `std::FILE`, which user
  code cannot use anyway (`E0220`), and `std::chrono`'s month and weekday
  names, the standard library has no capitalised names. If the name is already
  capitalised or the new name is taken, the fix appends `2`, `3`, … and
  re-validates; when the clash is with a nominated user namespace, the first
  fix offered is *Remove this `use namespace` block*.
* Error **`E0213`**, needed with or without directives: a name that user
  blocks define at namespace scope (not with *Declare external …*) must not
  also be declared by anything else that its spelling `::name` or `geo::name`
  would reach. Those declarations are:
  * for every name in the global namespace or a module's anonymous namespace:
    library-pack globals and the declared names of top-level Raw C++
    declarations blocks (§6.14.9), whatever their signatures (`::draw(depth)`
    cannot separate the user's `draw(int)` from a pack's `draw(double)`), and
    the standard headers' C globals (`GLOBAL_NAMES`; the
    `Ident::check_namespace_scope` rule applies to anonymous-namespace names
    too);
  * for a module's non-shared name, also the shared names of every module
    in the same namespace, its own included (an overload set may not be
    split between shared and non-shared), whether or not its `.cpp`
    includes their headers (program-wide, so the error never appears as a
    side effect of another edit that adds an include). In a translation unit that includes a library pack that
    nominates a namespace (§6.14.10), the global namespace nominates it too, so
    a non-shared function, variable or constant must also not be named like
    anything that namespace declares (for `std`, the names of the project's
    standard);
  * for a non-shared member of user namespace `geo` (emitted in
    `namespace geo { namespace { … } }`): `geo`'s shared members, in any
    module;
  * when building, the names that a header included by a Raw C++ block, or a
    library pack without a complete list of its global names, puts into the
    global namespace (found by the probe of §6.14.9).

  `::name` and `geo::name` reach a user entity exactly only because of this
  rule. Names in different namespaces never clash: a non-shared `geo::count`
  next to a global `count` is fine. Quick fixes: share all overloads (for a
  non-shared name), or rename.
* Names that cannot be renamed never get `E0215`: library-pack globals of every
  kind and types declared with *Declare external type*. When contested they are
  written `::name`, also as the first component of a qualified name (`::byte`,
  `::ranges::sort` for a pack namespace named `ranges`), and class templates
  among them always get explicit template arguments.
* `E0213` replaces the cross-module part of `E0211` once projects have several
  modules (M3): two non-shared functions in different modules may share a
  name. Its message names the cause when the module's `.cpp` does include
  the other header (the use, and each header on the way as related
  locations); otherwise it names the header that would bring the clash
  (*"once this file includes `convert.hpp`, C++ could not tell the two
  apart"*), and in the module that shares the name it says *"Rename one of
  them, or share this one too."* It is computed with the layout (§6.1).
  Owner decision W3M-D10 chose this program-wide rule over one that follows
  the includes, which ADR-0019 point 6 first described.

### 6.14.8 The standard-name table

`crates/b2c-ir/src/std_names.rs`, generated by `tools/gen-std-names.py` like
`reserved_names.rs`, lists every name that each listed standard namespace
declares: the union over GCC 11–15, C++17 to C++26, strict and GNU modes, and
all standard headers, not just the included ones (which names clash depends on
transitive includes, and those differ between GCC versions). Each entry records
its kind (namespace, type, class template, function, object) and the first
standard that has it, for messages. Names are found by compile probes
(`namespace p { using std::NAME; }`, `namespace a = std::NAME;`), never by
parsing headers; probes are run in chunks, and a probe that crashes the
compiler counts as "no". Hidden friends cannot be probed, so the table also
lists, as functions, every identifier that follows `friend` in the
preprocessed headers (a superset, which can only add a harmless `::`). A CI
job per GCC version fails when the probed names are not all in the checked-in
table. Spelling decisions for functions, variables, enumerators and standard
names (§6.14.2, §6.14.5, §6.14.6) use the union over all standards, which can
only add a harmless `std::` or `::`. Type and namespace names, like `E0215`,
use the names of the project's standard, so a type that keeps its name in a
C++17 project (`span`) is written plainly.

When the selected toolchain is newer than the table, a background job (not one
of the 10-second probes of [07 §7.3](07-toolchain-build-run.md#73-capability-probing))
preprocesses that toolchain's standard headers and probes only identifiers not
yet in the table, with its own time limit; the result is cached by toolchain
fingerprint and becomes one of the toolchain capabilities. Until it has
finished, the table counts as incomplete: no standard name is shortened, every
reference to a user namespace-scope name in a region is qualified as in
§6.14.2, and `E0215` uses the built-in table.

**In M3** the table names the GCCs it came from (`STD_NAMES_GCC`,
`NEWEST_GCC_MAJOR`) and is the union of every local g++ (11 to 14) and of
GCC 15's list, which the GCC 15 step of CI's `gcc` job prints for
`gen-std-names.py --merge` and which fails while the table lacks a name GCC
15 declares. The tool probes each g++ under C++17 to C++26, strict and GNU
modes; a probe that crashes the compiler counts as refused, and the probes
after it run again (GCC 13 crashes on a concept given as a template template
argument). b2c-codegen's `std_names` test runs the tool in check mode with
the g++ on `PATH` when it is not newer than the table. The background probe
is not built: a toolchain newer than the table's newest GCC counts as an
incomplete table, so nothing is shortened (M4 builds the probe).

### 6.14.9 Raw C++

Raw C++ is emitted verbatim in the region of its position and may rely on the
directive (`cout << …` in a raw statement compiles inside a region). Because the
analyser cannot see into it, these rules apply:

* **Declared names.** The analyser recognises the names a raw block declares
  from its tokens:
  * an identifier at bracket depth 0 of the block (the body of
    `extern "C" { … }` counts as depth 0), not after `::`, `.` or `->`,
    that directly follows an identifier, a type keyword, `using`, `namespace`,
    `>`, `*`, `&` or `,` and is directly followed by `(`, `[`, `=`, `;`, `,` or
    `{`;
  * a name after `struct`, `class`, `union` or `enum`, unless it is only
    forward-declared (`struct Point;`);
  * every macro name of `#define`.

  Recognition errs towards finding too many names, which can only cause an
  `E0213` that a rename resolves.
* Error **`E0217`**: Raw C++ must not produce a using-directive, a
  using-enum-declaration or a using-declaration at namespace or block scope.
  Member using-declarations in a class body (`using Base::Base;`), alias
  declarations (`using T = …;`) and namespace aliases
  (`namespace fs = std::filesystem;`) are allowed. Raw C++ also must not
  declare a namespace named `std` except at global scope (a `std::hash`
  specialisation), and must not reopen a namespace that a `use namespace` block
  nominates. (A raw block placed inside one of that namespace's own blocks is
  allowed; its identifiers count as nominated names, §6.14.1.) The check runs
  on the macro-expanded output when building: the generator preprocesses each
  `.cpp` with the selected g++ and maps line markers back to the raw block. The
  editor checks raw tokens beforehand, including `#define` replacement lists
  and the joined text of adjacent raw blocks.
* **`#include`** is allowed only in a top-level Raw C++ declarations block that
  contains nothing but preprocessor lines (`#include`, `#define`, `#undef`,
  `#pragma` and conditional directives) and comments. Anywhere else it is
  `E0217`, with the quick fix *Move the `#include` lines into a C++
  declarations block of their own*. Such a block is emitted right after the
  generated `#include` lines, before the helpers and the directives, so the
  included file is never inside a region. The analyser cannot see what the
  header declares; it may even contain `using namespace std;`, as many course
  headers do. So in a translation unit with such a block:
  * no standard name is shortened, and every reference to a user
    namespace-scope name is qualified as in §6.14.2, with or without a
    directive (`W0525` explains this on the block);
  * when building, the generator compiles one probe made of the file's
    `#include` lines (generated and raw) followed by
    `namespace b2c_probe { using ::N; }` for each of the module's non-shared
    namespace-scope names N, and by `char N;` for each name the module
    declares directly in the global namespace, in chunks as in §6.14.8. A
    non-shared name whose probe compiles, or a global name whose probe fails,
    is declared or made visible at global scope by an included file. That is
    `E0213`, reported on the declaration and on the raw block (*"`legacy.h`
    also declares `count`"*).

  A translation unit that includes a library pack without a complete list of
  its global names is treated the same way (§6.14.10).
* Error **`E0218`**: a raw identifier (not after `::`, `.` or `->`, and not
  declared in the same raw block) that names a function, called or used as a
  value, whose meaning a directive can change. Inside a region, that is a
  nominated name that is also declared at namespace scope by a user function,
  a library-pack function, a function declared by another Raw C++ block, or a
  C global (`GLOBAL_NAMES`). In a translation unit whose region the analyser
  cannot know (one with a raw `#include` or a pack without a complete list of
  global names), the same applies everywhere to every name in the
  standard-name table. Examples:
  * raw `max(price, cost)` calls the user's function without the directive and
    `std::max<double>` with it;
  * raw `abs(-2.5)` returns 2 without it and 2.5 with it on libstdc++;
  * `transform(…, toupper)` stops compiling.

  Quick fixes insert `::` or `std::`, each shown as a diff and applied after
  confirmation. For a C global only `std::` is offered, because `::abs` names
  different overloads in libstdc++ and libc++.
* Identifiers in raw text count as declarations for §6.14.5 (1), so generated
  code next to them keeps `std::`.
* Top-level Raw C++ declarations are emitted at global scope, never inside an
  anonymous namespace, in the dependency order of
  [§6.7](#67-ordering-and-declarations) step 3.
* Warning `W0525`: raw code inside a region that mentions any other contested
  user name (suggesting `::name`), and raw code outside every region that uses
  a standard function or object name unqualified and does not declare it.

### 6.14.10 Library packs

* Pack metadata lists the pack's global names, the function names in each of
  its namespaces, and the hidden friends of its classes (every identifier that
  follows `friend` in its preprocessed headers). It is generated by compile
  probes when the pack is built and checked when the pack is loaded. Without
  that list, a translation unit that includes the pack is treated like one with
  a raw `#include` (§6.14.9).
* A pack whose headers nominate a namespace (for example a header that contains
  `using namespace std;`, as some course libraries do) is detected at pack load
  and must declare `nominates = ["std"]`. A pack whose headers nominate any
  other namespace is rejected. A translation unit that includes such a pack has
  a std file region from the `#include` on, whatever the settings. That
  directive is at global scope, so:
  * in a multi-module project, a non-shared name in that translation unit must
    not be a standard name (`E0213`, §6.14.7), because `::name` would also find
    the standard entity;
  * project headers are included after pack headers (§6.7 step 1). So when any
    module includes such a pack, the code of every generated header is
    analysed as if it were in a std region: contested references are written
    `::f(…)`, `geo::f(…)` and `Side::left`, and `E0215` applies to the types
    they name. Standard names in headers are still written in full.

### 6.14.11 Names typed in slots

Inside a region, an unqualified identifier typed in an expression slot is
resolved by the same lookup model. If two or more candidates remain where
lookup stops (user or nominated, from any namespaces), it is error `E0216`,
with one quick fix per candidate (`::name`, `geo::name`, `std::name`,
`std::chrono::name`). Explicit `::x`, `std::x` and `geo::x` resolve directly and
are kept. `E0216` is reported only while typed text is being resolved: stored
tokens, and tokens of a slot that the user did not edit, keep their symbol IDs
and are never re-resolved. Re-resolution by name (paste, snippets, Quick
Insert) uses the target's qualified name recorded in the payload (`::count`,
`geo::area`, `std::max`), never its shortened spelling. It binds to an entity
with that qualified name, of the same kind, that is visible at the new
position (for a module's non-shared name, the target module's own entity),
and to the original entity when it is one of them. When no visible entity
has that name, a reference whose original entity (the same symbol ID) is
visible there with the same kind keeps it, even when it was renamed since
the reference was recorded: the analyser accepts that reference, so copy,
rename and paste within one project needs no fix. Symbol IDs are stable but
not unique across projects (projects made from the same example or template
share them), so a paste between such projects binds that way too, silently,
to whatever the entity with that ID is called in the target. Otherwise (no
match, or several) the reference is `E0201`, naming the original.

**In M3** (wave W3) re-resolution follows the precedence of §6.5: a
module's own definition before another module's shared one of that name in
the same namespaces.
A recorded name is matched with its namespaces (`geo::area`), and of the
visible entities of that name and kind the paste binds the only one of the
target module, else the only one
([05 §5.12](05-project-format.md#512-clipboard-format)).

**In M3** (R13, R13g) the editor's lexer resolves a plain name typed in a
slot or a Quick Insert line by this lookup over the symbols the scope index
lists at that place (hidden names left out), knowing the namespace the
slot is in and the user namespaces nominated there: a local of the name
hides every definition; otherwise the enclosing user namespaces are
searched from the innermost out, then the global namespace together with
the nominated user namespaces and, where `std` is visible
([03 §3.4](03-block-language.md#34-expression-slots)), the library
table's `std::` name, and lookup stops at the first that has the name. A
function with its overloads is one candidate. One candidate binds the
name; two or more keep it as a `text` token, so the slot is a draft, and
the analysis, which runs the same lookup with the lookup model's regions,
reports `E0216` at that token instead of `E0441`, naming the candidates by
the spellings that pick them (`::max`, user namespaces in order, then
`std::max`); the slot's own message and Quick Insert say the same. Each
candidate is a quick fix, *Use “::max”*, in Problems and the block's menu,
one undo step. A name that lookup finds nowhere but that several
namespaces' members visible there share (`geo::area` and `shapes::area`,
typed outside both) is `E0216` too; one such member alone is bound, as a
block's menu lists it, and its reference is written `geo::area`. Textbook
style counts as nominating `std` in every file here, since which files
include a standard header is not known while a name is typed. A reference
is shown in a slot's text in the spelling that finds it again. Not built:
argument-dependent lookup of a typed call (its candidates are not counted;
the generated call is qualified as §6.14.6 says), ambiguity of a qualified
name's first part (`Color::red` with two enums `Color`), and namespaces
and types of the name as rivals of a value.

### 6.14.12 Turning Textbook style on and off; export

**In M3** (wave W3, owner decision W3M-D13) the switch on the project
settings page applies as one project edit with the other settings, without
the preview below: the problems it causes (`E0215`, `E0213`) appear in
Problems, the note under the switch says that a rename fixes them, and
turning it off again removes them. The preview, *Rename all and turn on*
and the hovers move to M4; M3 has no Raw C++, so the `E0218` and `W0525`
parts have nothing to list yet.

* Turning it on runs the analyser with the option set before applying it (in
  WASM, per module) and previews the effect: names that must change (`E0215`,
  `E0213`) with suggested names, names that will be written with `::`, and Raw
  C++ blocks whose meaning or compilation depends on the setting (`E0218`,
  `W0525`). *Rename all and turn on* applies the renames, the confirmed Raw C++
  insertions and the option as one undo step.
* Turning it off never creates an error in blocks, unless `W0525` is set to
  `error`. Raw C++ that relies on the directive is listed (`W0525`), with
  *Insert `std::`* (confirmed per match) or *Keep a `use namespace std here`
  block* in each affected function; turning it off without fixing them is
  allowed but shown as breaking the build. Changing the project's C++ standard
  is previewed the same way.
* These previews ignore lint levels ([§6.6](06-compiler-pipeline.md#66-stage--types-flow-checks-and-lints)):
  they list every `E0218` and `W0525` match, even when `W0525` is set to
  `off`.
* Export writes exactly what the build compiles. When any exported `.cpp`
  contains a directive, the README says so, says that headers never contain
  one, and says that names were checked against the standard library of GCC
  11–15 (other standard libraries may declare more names, which can make the
  code fail to compile). The generated `CMakeLists.txt` adds
  `/permissive- /Zc:__cplusplus` for MSVC, whose default mode skips the
  two-phase lookup this code relies on.
* The code view explains on hover why a `std::` was kept (the program also
  declares `count`), why a name has `::`, and why a multi-module file opens
  `namespace { using namespace std; }`. With Textbook style on, block labels in
  C++ mode drop `std::` as the generated code does, while the plain-text
  clipboard rendering ([05 §5.12](05-project-format.md#512-clipboard-format))
  spells names in full so that it compiles on its own.

### 6.14.13 Tests

**In M3** (wave W3) the tests are: golden files for every example, with
`textbook_grades` saved with Textbook style on; a differential test that
builds and runs each example with Textbook style the other way round from
its file and checks it against the example's golden run data, and compiles
the catalog blocks' default cases with it on; and, since the design
studies' case programs were never committed, those cases rebuilt from
blocks (`crates/b2c-build/tests/textbook_style.rs`: a user `max` and a
global `count` beside `std::max` and `std::count`; `size`, `left`, `next`,
`distance` and `sort` as globals and functions; argument-dependent lookup
into a user namespace; a global hidden in a namespace; *use namespace*
before its namespace, in one module and in two; a module whose `.cpp`
includes no standard header beside one whose `.cpp` does), each built and
run under C++17 and C++20 without a directive, with Textbook style and
with a *use namespace std in this file* block. Those tests, the catalog
cases and code generation's tests also check that the analyser's answer to
which `.cpp` files include a standard header, which Textbook style's
directive and nomination follow, is what the generated `#include` lines
say. The differential test also builds and runs every example under
C++17 and C++20, with Textbook style off and on, with every standard
namespace the standard lets a block name opened by a *use namespace …
here* block of its own at the top of each function body, against the
example's golden run data, and compiles the catalog blocks' cases so too (`namespace_regions.rs`,
`catalog_syntax.rs`); the analyser's and code generation's tests cover
regions, nested regions, `I0523` inside another region and against a file
block, Textbook style and the enclosing namespace, `E0703`, and names short
inside a region and in full outside it.

* Golden files for every example with Textbook style off and on.
* A differential test: every example and every catalog block's default C++,
  generated with the option off and on, and with each nominable standard
  namespace opened by a statement block at the top of each function body,
  compiles with every supported GCC and standard and prints the same output.
  Projects with Raw C++ must also have every raw block whose output differs
  listed by the preview of §6.14.12.
* The compiled cases of the design studies and the two adversarial review
  rounds (about 500 programs: placement, layouts, every kind of name,
  argument-dependent lookup, emission order, Raw C++, library packs,
  multi-module projects) as regression tests on GCC 11–15, with clang and
  libc++ for exported code.
* The build probe of §6.14.9 against headers that declare a module's names,
  that contain `using namespace std;` and that contain `using std::max;`, in
  single-module and multi-module projects.
* A torture test per GCC and standard: every table name that is a valid user
  name (passes `Ident::new` and `check_namespace_scope`) is declared as a user
  global variable, function and enumerator, at global scope and in the
  anonymous namespace of the multi-module layout, and referenced with the
  §6.14.2 spelling from inside and outside the anonymous namespace under each
  directive; everything compiles.
