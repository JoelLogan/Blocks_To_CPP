# ADR-0020: Classes and class scopes in the lookup model

* Status: Proposed (M4 wave W0; the points marked *owner to confirm* are
  still open)
* Date: 2027-01-01
* Builds on [ADR-0006](0006-using-namespace.md) (one lookup model decides
  every spelling; its class rules land here),
  [ADR-0014](0014-extending-blockly.md) (the seams a class block may use),
  [ADR-0017](0017-open-type-representation.md) and
  [ADR-0018](0018-slot-typing.md) (types, patterns and typed blocks) and
  [ADR-0019](0019-multi-module-header-split.md) (its M4 part: classes in
  headers, members defined out of line). The types of classes, pointers,
  references and smart pointers are the types ADR of M4 (`ADR-0022`,
  written beside this one); library packs are `ADR-0021`. The exact
  blocks, rules, C++, packages and tests are in
  [the W2 contract](../plans/m4-contracts/classes.md).

## Context

M4 makes the coverage matrix green for 1.0 rows
([m4-plan §1](../plans/m4-plan.md#1-goal-and-exit)). Seven of its 21
programs need classes or the Memory blocks: `bank_account`,
`shape_hierarchy`, `vector2d`, `custom_exceptions`, `linked_list`,
`manual_memory` and `modules_classes`
([`tests/matrix/`](../../tests/matrix/README.md)), and `pointer_operators`
(W3) needs classes with bases. Classes and C++'s lookup in class scopes
are M4's critical path
([m4-plan §5](../plans/m4-plan.md#5-critical-path-and-risks)): every later
row (exceptions, operators, templates of classes, `->`, packs that name
classes) stands on them, and hiding, base classes and `using` are where a
silent mistake would hide.

What the specification says:

* [03 §3.7.9](../spec/03-block-language.md#379-types-structs-classes-enums)
  sketches the blocks: `class [Player] inherits [public ▾] [Entity] ⊕ {
  members }`, with member blocks for fields, methods (with a `⚙` of
  `const`, `static`, `virtual`, `override`, `final`, `= 0`, `noexcept`,
  `[[nodiscard]]`), constructors with a member-initialiser list (`⚙`:
  `explicit`, `= default`, `= delete`), a destructor and operators; `this
  object`; `.` written `->` automatically; members grouped into access
  sections in their order; and the safety default, a virtual destructor
  for a class with a virtual method, with copy and move special members
  set from the class `⚙`.
* [03 §3.7.12](../spec/03-block-language.md#3712-memory-concurrency-generics-advanced)
  lists the Memory blocks, the moved-from warning of *move* and raw
  `new`/`delete` behind *manual memory*, "each use" with "a lint suggesting
  smart pointers"; [03 §3.7.7](../spec/03-block-language.md#377-functions)
  the *moved* (`&&`) parameter mode;
  [03 §3.7.11](../spec/03-block-language.md#3711-errors) user exception
  classes in *catch*.
* [06 §6.14.2](../spec/06-compiler-pipeline.md#6142-one-lookup-model-decides-every-spelling)
  already names "the enclosing class and all its bases" among the scopes
  of the one lookup model, and the spellings `this->m` and `D::m` for
  dependent bases; [06 §6.7](../spec/06-compiler-pipeline.md#67-ordering-and-declarations)
  says when a method is defined inside its class and when out of line, and
  puts a shared class's out-of-line bodies in its module's `.cpp`.
* M3 left these to M4: "the rules for classes" of the lookup model
  ([w3-modules §1.8](../plans/m3-contracts/w3-modules.md#18-not-in-w3)),
  and `E0205` for a struct field's default value that names a global
  called like a field, because M3 had no class scopes.

What the code has (at `c23a020`): structs and enums as definitions with
*rows* (`type.struct`'s `fields` extra, `crates/b2c-lang/src/lower/types.rs`),
declared before any function by `declare_user_types`; a scope stack of
blocks, functions and namespaces (`crates/b2c-lang/src/scope.rs`) whose
trail feeds the scope index (`query.rs`, `crates/b2c-core-wasm/src/scope_index.rs`,
version 1) and the editor's mirror (`packages/b2c-core-wasm/src/scopeIndex.ts`);
the lookup model's M3 subset (`lower/lookup.rs`); the declaration graph
(`order.rs`); the namespace block's mouth, whose definitions have a
previous and a next connection (`packages/blockly-ext/src/blocks/namespace.ts`);
the `⚙` popover of *create* (`blocks/gear.ts`). Nothing knows classes,
pointers or members other than struct fields.

Three facts of g++ shape the rules. The strict warning level has
`-Wshadow`, `-Wnon-virtual-dtor` and `-Woverloaded-virtual`, and the
helpful one (`-Wall -Wextra`) `-Wreorder`, `-Wpessimizing-move` and
`-Wredundant-move`
([07 §7.4.2](../spec/07-toolchain-build-run.md#742-warning-levels)), so the
generated code must not draw them and the analyser should say first what
they would. An acceptance program must build free of diagnostics, notes
included, before it becomes an example
(`crates/b2c-build/tests/common/acceptance.rs`, `not_ready_for_examples`),
and the *manual memory* note of every `new` contradicts that for
`manual_memory` ([its README](../../tests/matrix/manual_memory/README.md)).

## Options considered

**Where members live.** *Rows on the class block*, as a struct's fields
are: one mutator, no new shape, but a method has a body, a constructor has
inputs, rows and a body, and rows cannot hold statement lists. *Member
blocks in a mouth* (chosen): the class is a definition with a statement-like
mouth `MEMBERS`, as a namespace has `DEFINITIONS`, holding blocks of a new
shape, *member*, which fit only there. Each member carries its own access,
`⚙` and body; reordering, copying and disabling a member work as they do
for statements; the namespace mouth's renderer seam (ADR-0014) already
draws such blocks.

**Access sections.** *Section blocks* (`public:` as a block, members below
it), which reads like C++ but makes a member's access depend on its place,
so a drag can silently publish a field; or *an access menu on each member*
(chosen; 03 §3.7.9's sketch), with the generator grouping members into
`public:`, `protected:` and `private:` in that order, each keeping the
members' order.

**Which constructor a block calls.** By *overload resolution on the
arguments*, as C++ does: the block need not name one, but its parts cannot
be labelled until its arguments are typed, and a change of argument type
silently calls another constructor. By *symbol ID* (chosen), as calls name
functions since M3's W2: each constructor declares a symbol; *new … with*,
*make unique … with* and *new* name it, the mutator labels their parts
from its inputs, and the generator casts arguments so that g++ picks
exactly that constructor. A constructor has no name of its own, so it
declares its symbol with a `symbol_decl` field that the catalog marks
anonymous: the name is always `constructor`, declared in no scope, and the
format needs no new value shape (*owner to confirm*, point 2). A new value
shape without a name would need a format version for no other gain.

**Base initialisers.** *A block per base* in a second mouth, or *a kind of
initialiser row* (chosen): each row of *when created with* sets a field or
a direct base; for a base, its value is a *new Base with …* (or text for a
standard error), which the generator prints as the base's initialiser,
`: Shape("circle")`. One mutator, and the row reads *set [Shape part] to
(new Shape with "circle")* (*owner to confirm*, point 4).

**Lookup in class scopes.** *Refuse every hidden name* (an error whenever a
local, member or base member shares a name): simple, but course code names
constructor inputs after fields and overrides after base methods. *Qualify
everything* (`this->` before every member, `::` before every global):
never wrong, but the code stops looking like a textbook's. *Model C++'s
member lookup and write plainly what it finds* (chosen, as ADR-0006 chose
for namespaces): a reference is written plainly when lookup at its
position finds exactly the intended entity, otherwise `this->m`, `C::m`,
`Base::m` or `::f`, and `E0205` remains only for what C++ cannot qualify.

**Overrides.** *Override automatically* whatever matches a base's virtual
method: fewer ticks, but the student never learns the word and a typo in
a name silently makes a new method. *The student ticks `override`*
(chosen, the spec's `⚙`), the analyser checks it (`E0451` when it overrides
nothing) and warns on a method that overrides without it (`W0530`, with a
quick fix that ticks it).

**Classes in headers.** *Members inline in the header*: one file to read,
but every body edit changes a header and recompiles every module that
includes it. *The class definition in the header, every non-template
body out of line in the module's `.cpp`* (chosen; 06 §6.7's table,
ADR-0019's invariant that a body edit never changes a header): what
courses teach, and `modules_classes`'s layout.

**The *manual memory* note in an example.** *Silence it in the project*
with `project.lints`, which is M5 and format version 3 (05 §5.3), so it
would move into M4; *one note per project* instead of per use, or *off by
default*, each a change to 03 §3.7.12's "each use"; or *counted* (chosen,
*owner to confirm*, point 1): the note stays on each `new` as the spec
says, at info level, and an acceptance program may record the diagnostics
it is expected to show, which its tests then require exactly: no more, no
fewer.

## Decision

### 1. The class model

* **The class block** `class.define` is a definition of its module, like a
  struct (`namespace_member`, canvas order never matters), with a name, 0
  to 8 base rows (`inherits [public ▾] [Shape] and …`, ⊕ and ⊖), a mouth of
  members, *share with other modules* and a class `⚙`: *final*, *virtual
  destructor*, *can't be copied* and *keeps its moves*. It declares a
  `SymbolKind::Class`, a user type named by its symbol ID like a struct
  (`{"ref": id}`, `Type::Named`, `UserKind::Class`).
* **Members** are blocks of the shape *member*, only in a class's mouth
  (anywhere else a member block is parked, `W0505`, and a hand-edited one
  is the catalog's `E0604`): *field* (`⚙` *static*, *constant*), *method*
  (inputs and result as *define* has them; `⚙` as 03 §3.7.9 lists), *when
  created with* (inputs, initialiser rows, a body; `⚙` *explicit*, *=
  default*, *= delete*), *when destroyed*, *operator* (a closed list; `⚙`
  *const*, *friend*, *= default*) and *when printed* (a friend
  `operator<<` to an output stream, with `return out;` written for the
  student). Fields, methods and constructors declare symbols with their
  class as `owner`; destructors and operators declare none.
* **Access** is a menu on each field, method and constructor, `private`
  for a new field and `public` for the rest; destructors, operators and
  *when printed* are public. The generator prints `public:`, `protected:`
  and `private:` sections in that order, each keeping the members' block
  order, the automatic members (below) after the public constructors.
* **Creating objects** names a constructor by symbol (*new Account with
  (name) (100)*, `Account(name, 100)`), offered in the Types category for
  each constructor as a call is for each function. A *create* whose value
  is a *new … with* of its own class is printed as a direct initialisation,
  `Account account(name, opening);`, and one without a value as `Account
  account{};`. A field without a default value is printed `T name{};`, as
  a struct's is, so no member starts with an indeterminate value (*owner
  to confirm*, point 3); a field, base or variable whose class has no
  constructor without inputs must be given one (`E0455`).
* **Safety defaults** (03 §3.7.9). A class that is polymorphic (it
  declares or inherits a virtual method) and whose bases have no virtual
  destructor gets `virtual ~C() = default;`, shown ticked and fixed in the
  class `⚙` with the reason, and its own *when destroyed* is printed
  `virtual`; the student may tick *virtual destructor* on any other class
  (a base meant to be deleted through a pointer). *Can't be copied* prints
  the copy constructor and copy assignment `= delete`; *keeps its moves*
  prints the move constructor and move assignment `= default`, with the
  copies `= default` unless *can't be copied* is ticked, since declaring a
  move deletes the implicit copies; a class that gains one of these and has
  no *when created with* also gets `C() = default;`, since any declared
  constructor removes the implicit default one.

### 2. Members and their `⚙`

* **Methods.** *static* excludes *const*, *virtual*, *override*, *final*
  and *abstract*; *abstract* prints `virtual … = 0`, needs an empty body
  and makes its class abstract; *override* and *final* print only those
  words (never `virtual` beside them); a ticked *virtual* next to
  *override* is redundant and printed as `override`. Ticks that cannot go
  together are `E0453`, and the popover shows them disabled, with the
  reason. In a *const* method a field cannot be changed and a non-const
  method of the object cannot be called (`E0308`, new texts), as on a
  read-only object anywhere.
* **Fields.** *static* prints `static inline T x = v;` (C++17's inline
  variables, so no out-of-line definition is needed), `static constexpr`
  for a constant whose value is a constant expression; *constant* prints
  `const`.
* **Constructors.** Initialiser rows name a field of the class or a direct
  base, each at most once (`E0454`). The generator prints them in the order
  C++ initialises them, bases in base order then fields in declaration
  order, whatever the rows' order, so `-Wreorder` never fires; a row, or a
  field's default value, that reads a member C++ sets after it is `W0532`.
  *= default* needs no inputs, rows or body; *= delete* no body (`E0453`).
* **Operators.** The menu is closed: `+ - * / %`, the comparisons, `<=>`
  (C++20), the compound assignments, unary `-` and `!`, and `[]`. A binary
  member operator takes one input, a *friend* one two; `== != <=>` may be
  *= default* (C++20; the catalog's `requires` refuses it in C++17,
  `E0703`). The Math and Logic blocks and typed slots accept class values
  for which the class or a friend declares the operator, typed by its
  result (`E0302` with a new text otherwise).
* **Friends** are *friend* operators and *when printed*, printed as hidden
  friends defined in the class; a friend's body sees the class's private
  members through its inputs. Friend declarations of other classes or free
  functions are not offered (§Consequences).

### 3. Inheritance and polymorphism

* A base is a user class or one of the standard errors (`std::exception`,
  `std::runtime_error`, `std::invalid_argument`, `std::out_of_range`,
  `std::logic_error`), with *public*, *protected* or *private* inheritance.
  A class may not inherit one class twice, directly or through its bases
  (`E0231`), so no diamond exists and every inherited member has one base
  subobject; virtual bases are not offered (*owner to confirm*, point 5). A
  cycle of bases is `E0420`; a *final* class as a base, or a method that
  overrides a *final* one, is `E0452`.
* **Overriding** follows C++: a method overrides a base's virtual method
  of the same name, inputs (types and pass modes) and constness; its result
  must be the same type (covariant results are not offered). *override* on
  a method that overrides nothing is `E0451`; a method that overrides
  without *override* or *final* is `W0530`; a method named like a base's
  virtual method with other inputs, which hides it, is `W0531`
  (`-Woverloaded-virtual`).
* **Abstract classes.** A class is abstract when it declares or inherits an
  abstract method that no class on the way overrides. Creating one (a
  variable, a by-value field, input or result, *new … with*, *make … with*,
  *new*) is `E0450`, naming the methods left abstract. Pointers and
  references to it are fine.
* **Slicing.** A derived class's value converted to a base class's value
  (not a pointer or a reference) keeps only the base part: `W0534`.

### 4. `this` and `.` written `->`

* *this object* is `this`, a pointer to the class, usable in a non-static
  method, constructor, destructor or operator body (`E0232` elsewhere).
  A non-static member used where there is no object (a static method, a
  static field's value) is `E0233`.
* Inside a member body, fields and methods are named directly (*set
  [balance] to …*, a call of `deposit`), as C++ writes them. Outside, *…
  of*, *set … of* and the method call block take an object: a value of a
  struct or class, or a raw, unique or shared pointer to one, which is
  written `obj.m` or `p->m` from its static type. Nothing the student does
  chooses `->`.

### 5. User exception classes

A class whose bases reach a standard error is an exception class: it is in
the pattern class `exception`, so *catch* offers it after the standard
errors, *message of* reads its `what()`, and the new *throw (value)* block
throws an object of it (`throw InvalidAmount(amount);`). A catch part that
an earlier part's class or one of its bases hides is `W0507`. Its
constructor passes the message to its base through an initialiser row
whose value is text.

### 6. Lookup in class scopes

This completes 06 §6.14.2 for classes. At a position inside class `C` (a
member body, an initialiser row, a field's default value, a member's
default input value), C++'s unqualified lookup searches the block scopes,
then `C`'s scope, then its bases' scopes by member name lookup (a
declaration in a class hides every declaration of that name in its bases;
one found in two bases is ambiguous), then the enclosing namespaces as in
M3. The analyser runs the same lookup, over every member, accessible or
not (a base's private member still hides a global of its name), and
writes:

* a member hidden by a local or input: `this->m` (non-static), `C::m`
  (static);
* a base member that `C` or a class between hides, or one found in two
  bases: `Base::m`, which for a method is a non-virtual call of that
  version, the *call the base version* of an override;
* on an object, `obj.Base::m()` or `p->Base::m()` in those cases;
* a namespace-scope function, variable or constant whose name a member of
  `C` or of a base declares: `::f` or `geo::f`; inside a class with a
  standard-library base (the standard errors), always, with or without
  directives, as 06 §6.14.2 already says for pack and opaque bases, since
  the analyser does not model the standard classes' members.

A member may not be named like its class, like another member of it
(`E0210`; methods overload as functions do, `E0211`) or like a type of the
program (`E0210`: C++ would find the member where the blocks name the type).
So `E0205` stays only for a hidden local or input, which C++ cannot
qualify; a struct field's default value naming a global called like a field
is now written `::count`. Accessibility is checked separately: a private
member outside its class and its friends, or a protected member outside the
class and its derived classes or through an object of another class, is
`E0230`; effective access follows the inheritance path. The lookup is
checked against g++ on generated cases (the contract's differential test).

### 7. The scope query, the index and paste

* **At a position inside `C`** the scope query lists the locals and inputs,
  then the members that `C`'s scope lookup makes visible and accessible
  (own, then inherited; in a static context only static ones), then the
  module's definitions, leaving out every name a local or a member hides,
  as locals hide globals today. A base member hidden by a member of `C`, or
  found in two bases, stays listed under its class (so *call the base
  version* is a menu entry) and is written `Base::m`. Every answer also
  lists each visible class's members with `owner`, `access` and `static`,
  for the member menus of *… of* and the method call, which filter them by
  what is accessible at the position. Public static members are reached
  from outside through their class (`Vector2::count`) and never hidden by a
  local.
* **The scope index** becomes version 2: each class with its bases and
  members, and each position with its class and its context (ordinary,
  static or const). The editor's lookup mirrors the analyser's, checked by
  the property test that already compares them.
* **Paste** records a member with its owner's qualified name
  (`::Account::deposit`, `geo::Shape::area`) and binds it through its
  owner, as fields are bound today; in another class it binds to the member
  of that name and kind that member lookup finds there, own or inherited,
  else it is unresolved (`E0201`). A constructor is recorded as
  `::Account::Account`, kind `constructor`, and binds to its owner's
  constructor with as many inputs when the owner is another class. The
  clipboard's `refs` gain the kinds `class`, `method` and `constructor`,
  and a payload with one is clipboard format version 3.

### 8. Classes across modules

ADR-0019's M4 part. A shared class's header holds its full definition:
bases, fields with their default values, the declarations of its methods,
constructors and operators (default input values there only), the
automatic and defaulted members, static fields as `static inline`. Its
module's `.cpp` holds every non-template body out of line, at the class's
namespace scope, never in the anonymous namespace:
`void Inventory::add(const std::string& item, int count) { … }`, without
`virtual`, `override`, `final`, `static`, `explicit` or default values,
with `const` and `noexcept`; a friend's body likewise, at the class's
namespace scope. A non-shared class follows 06 §6.7 step 4: bodies inside
the class unless they use a user function, a global or a type printed
later, else out of line after all declarations. The header needs complete
its bases and by-value fields (an include of their module's header) and
forward-declares classes named only through pointers, references, smart
pointers or in member signatures. A header part that names a non-shared
definition is `E0214`; headers that need each other, `E0422`. The
declaration graph gains a class node with complete edges to its bases.

### 9. The Memory blocks and *moved* parameters

The Memory category (advanced) has *address of*, *value at*, *set value
at*, *make [unique ▾] … with*, *plain pointer of* (`.get()`), *number of
owners of* (`.use_count()`), *move*, *null* and *(p) [is ▾] null*; the
types are ADR-0022's. *moved* joins the input modes (`T&&`): its argument
must be a *move (x)* or a new value (`E0459`). After *move (x)*, reading
`x` again on a path that does not first give it a new value is `W0504`
(the reserved "use after `move`"); a *move* of a constant or read-only
value, which copies, or of a local in its own *return*, which stops C++'s
own move (`-Wpessimizing-move`), is `W0533`.

### 10. *Manual memory* and its lint

*new … with*, *new array of* and *delete [the value ▾]* are offered only
with the project's *manual memory* option ticked (`options.manualMemory`,
already a version 1 key; the project settings page shows it); in a project
without it they are `E0458`. *new array of* value-initialises (`new
int[size]()`). Each *new* and *new array of* gets the info `I0535`
(*"Prefer make unique … with: …"*), as 03 §3.7.12 says; a *new* whose
pointer is not kept in a variable that a *delete* in the same function
frees, or a field that the class's *when destroyed* frees, is `W0515`; a
*delete* of the wrong form for what its variable holds is `E0457`. An
acceptance program may record the diagnostics it is expected to show, one
per line with its block, and its tests require exactly those; only
`manual_memory` uses this, and `examples/README.md` says why (*owner to
confirm*, point 1).

### 11. Formats, versions and codes

No project format key is added and `formatVersion` does not change for
classes: the class, member and Memory blocks are catalog blocks (catalog
1.4.0, with W1's changes), a class type is `{"ref": id}` like a struct,
the mouth is a statement list, and `moved` is a new value of the catalog's
`params` mode, which an older catalog reports as a newer block (`E0602`).
The format version of ADR-0022's pointer and reference terms is that ADR's.
The clipboard gains version 3 (§7) and the scope index version 2. New
codes: `E0230`–`E0233`, `E0450`–`E0460`, `W0530`–`W0534` and `I0535`; first
emitted: `W0504`, `W0515`; reused with new texts: `E0205`, `E0207`, `E0210`,
`E0211`, `E0214`, `E0301`, `E0302`, `E0306`, `E0308`, `E0420`, `W0501`,
`W0507`. The contract lists each with its message.

## Consequences

* **What gets easier.** The seven matrix programs have blocks; the lookup
  model covers C++'s scopes for everything but templates, so W3's
  generics add only dependent bases (`this->m`, `D::m`, already in 06
  §6.14.2) and W4's packs only their bases' member lists. Warnings that
  g++'s strict level would give (`-Wshadow` for an input named like a
  field, `-Woverloaded-virtual`, `-Wnon-virtual-dtor`, `-Wreorder`) are
  said first by the analyser, in the blocks' words.
* **What gets harder.** A fourth kind of scope for the scope query, the
  index and paste; the index grows by each class's member list once, not
  per position. Two catalog shapes (*member*, and the class mouth) and a
  `⚙` with ticks that exclude each other. The WebAssembly budget (M4-D6)
  takes the class analysis; W0 measures it.
* **Not offered, with where it goes.** Virtual bases, nested classes,
  friend declarations of classes and free functions, conversion operators,
  `operator()`, `++`, `--`, `->`, `=` as an operator block, `using`
  declarations in a class (`using Base::m`, inheriting constructors),
  `mutable`, covariant results and a member block of Raw C++: a class that
  needs them is written whole in a top-level Raw C++ block (W5, 03 §3.10);
  the spec's coverage row says so. Class templates are W3's (*for any type*
  on a class), and their dependent bases with them. Copy and move special
  members from the class `⚙` are if-time (M4-D10), moving to M5 without
  sign-off if the budget is spent.
* **Compatibility.** Every M3 project generates what it did, except a
  struct whose field default names a global called like a field, which no
  longer fails with `E0205` and prints `::count`. Block files with classes
  need the M4 catalog.
* **Security** ([08](../spec/08-security.md)). No new input reaches the
  build: class, member and operator names are identifiers checked as any
  symbol's, the operator menu is closed, and the headers a class needs come
  from its types. The clipboard version 3 payload is read by the same
  strict loader. M4's threat-model review records this ADR as reviewed.

## Tests

The full list is in the
[contract](../plans/m4-contracts/classes.md#5-tests-and-checks). In short:
the seven matrix programs turned green as examples, with golden run data
under C++17 and C++20; unit tests for every rule and code; codegen
snapshots for every form of every block in both standards; a differential
test that compiles generated lookup cases (hiding by locals, members and
bases, two bases, static contexts, a standard base, Textbook style on and
off) with every g++ the CI has and checks that each reference reaches the
entity the analyser meant; ADR-0006's case programs rebuilt for classes;
the scope index's property test over class programs; friendly-message
fixtures for the new g++ rules; E2E flows for classes, inheritance,
operators, the Memory blocks and a shared class.

## Owner to confirm

1. *Manual memory*'s note stays on each *new*, and `manual_memory`
   becomes an example whose run data records the notes it shows, which its
   tests require exactly (alternatives: `project.lints` brought into M4, one
   note per project, or the note off by default).
2. A constructor declares its symbol with an anonymous `symbol_decl`
   (named `constructor`, declared in no scope), so no format change is
   needed; the alternative is a new unnamed value shape and a format
   version.
3. Fields without a default value are value-initialised (`int balance{};`)
   in classes as in structs, rather than left as textbooks write them.
4. A base is initialised by a row of *when created with* whose value is a
   *new Base with …* (text for a standard error), rather than by a block of
   its own.
5. Virtual bases are not offered, and inheriting one class twice is
   `E0231`; a class that needs a diamond is written in Raw C++.
