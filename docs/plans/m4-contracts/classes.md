# M4 contracts: W2, classes and memory

What wave W2 builds ([M4 plan §4](../m4-plan.md#4-waves)): the class
blocks and their members, inheritance, operators, static members and
friends, user exception classes, classes in headers, class scopes in the
lookup model, the Memory blocks, *moved* parameters with *move* and its
lint, and *manual memory*. It gives the blocks, the rules, the C++ in
C++17 and C++20, the editor's behaviour, the packages that build them in
parallel worktrees, the matrix programs they turn green, and the tests.
It follows [ADR-0020](../../adr/0020-classes-and-class-scopes.md); if
this file and the ADR disagree, the ADR wins. It builds on M3's contracts
([w2.md](../m3-contracts/w2.md), [w3-modules.md](../m3-contracts/w3-modules.md),
[modules.md](../m3-contracts/modules.md)) and on W1's types contract
(`docs/plans/m4-contracts/types2.md`, ADR-0022), written beside this one,
whose assumptions §0 lists.

**Status (2027-01-01): draft for review.** Checked against the code at
`c23a020`; W1 has not started, so the names this file takes from W1 are
the assumptions of §0.

The owner's decisions it follows
([M4 plan §3](../m4-plan.md#3-decisions-before-m4-starts)): M4-D1, a
matrix program turns green when its block project passes; M4-D6, the
WebAssembly budget holds, and W0 measures what the class analysis costs;
M4-D10, must-have is what the matrix programs need, the rest is if-time
and moves to M5 without sign-off when the budget is spent.

## 0. Interface with types2

This contract assumes from W1 (types2.md, ADR-0022). The integrator
reconciles any difference before P0 starts, and the docs step records it.

* **Class types.** A class is a user type named by its definition's symbol,
  as a struct is: `Type::Named(id)`, the term `{"ref": id}`, a version 1
  value. `UserKind` gains `Class` here (P0-R), with the class facts W1's
  conversion rule needs (`TypeFacts::bases(id)`, the class's direct bases
  as types, and `TypeFacts::is_polymorphic(id)`).
* **Pointers and references.** W1 has a raw pointer type (`T*`, with
  `const T*`), a reference type for variables (`T&`, `const T&`),
  `std::unique_ptr<T>` and `std::shared_ptr<T>` as library types, and
  `std::ostream` (class `output_file`). Its conversion rule lets a pointer,
  reference or smart pointer to a derived class convert to one to its
  public base (`Circle*` to `Shape*`, `std::unique_ptr<Circle>` to
  `std::unique_ptr<Shape>`), the constness of a smart pointer stays shallow
  (a `const std::unique_ptr<Shape>&` calls non-const methods of its
  `Shape`), and a value of a derived class convert to a value of its base
  (the slicing this contract warns about, `W0534`).
* **Patterns and classes.** W1's pattern grammar has `object:S` (a value of
  the struct or class `S`, or a raw, unique or shared pointer to one; `S`
  binds the class) and `pointee:P` (what the pointer `P` points to); its
  type classes have `pointer` (raw and smart), `record` (a struct or a
  class), `class` and `base` (a user class or a standard error a class may
  inherit). This contract defines what is in `exception` for user classes
  (§2.6) and `base`'s members. If W1 does not add `object:`, `record`,
  `class` or `base`, P0-R adds them.
* **Indexing a raw pointer.** *item of* and *set item* take a raw pointer
  that *new array of* made, printed with the unchecked `[]` only; W1's
  `indexable` holds raw pointers, and the analyser reports `E0458` for one
  in a project without *manual memory* (§2.9).
* **The declaration graph.** A pointer, reference or smart pointer to a
  class needs it only forward-declared; a by-value field or a base needs it
  complete (§2.10).
* **Versions.** This contract adds no project format key (§2.12). Which
  `formatVersion` W1's new type terms take is W1's; catalog 1.4.0 holds both
  waves' changes.
* **Not this contract's:** the *type alias* block (`grid_alias` is W2 in the
  matrix index, but aliases are Types II, M4 plan §2: W1's), the type
  picker's rows, the numeric types, C arrays and the wrappers.

## 1. Scope

### 1.1 How to read the tables

As [w2.md §1.1](../m3-contracts/w2.md#11-how-to-read-the-tables):
**Block** is the catalog ID and the Friendly label (`%NAME` a part);
**Parts** are in catalog order, `decl`, `ref`, `type`, `drop`, `tick`,
`in`, `stmt` as there, `rep` a repeated part, `opt` an optional input, `⚙`
a checkbox set from the block's popover (`popover` and `mark` in the
catalog); **C++** is one line as codegen prints it; **Rules** are what the
analyser reports beyond the pattern checks; **Editor** the mutator, start
values and toolbox category; **Pkg** the package (§3.2). Every new block
has `version = 1`, `lowering = "builtin"`, and is in catalog 1.4.0.
New shapes and keys are in §2.1: `shape = "member"`, a statement input
with `members = true` (a class's mouth), a `symbol_decl` with `anonymous =
true`, the field kind `member_init`, a block's `requires = { option =
"manualMemory" }`, and a tick's `conflicts` and `automatic`.

### 1.2 The class and its members (`catalog/core/classes.toml`)

Category *Types*. Member blocks (`shape = "member"`) fit only a class's
`MEMBERS` mouth (§2.13). Every ⚙ tick has `default = false` and
`omit_default = true`.

| Block | Parts | C++ | Rules | Editor | Pkg |
| --- | --- | --- | --- | --- | --- |
| `class.define` (definition) *class %NAME inherits %ACCESS %BASE and … %MEMBERS share with other modules %SHARED* | `NAME` decl (the class); extra `baseCount` (count 0 to 8, default 0); `ACCESS` rep drop `public`/`protected`/`private` = `public`; `BASE` rep type: `B` (`where = { B = "base" }`, `types = []`); `MEMBERS` stmt, `members = true`; `SHARED` tick; ⚙ `FINAL` (*final: no class can inherit from it*, mark `final`), `VIRTUAL_DTOR` (*virtual destructor: it can be deleted through a pointer to it*, mark `virtual destructor`, `automatic = "polymorphic"`), `NO_COPY` (*can't be copied*, mark `no copies`, advanced), `KEEP_MOVES` (*keeps its moves*, mark `moves`, advanced) | `class Square final : public Rectangle { public: … private: … };` (§2.11) | `E0210`, `E0220`, `E0231`, `E0420`, `E0421`, `E0452`, `E0207` (a base that is not a class or standard error), `E0214` (§2.10) | *groups* mutator over `ACCESS`/`BASE` (⊕ adds `public` and the first class the menu offers, ⊖ removes the last); the words *inherits* are hidden while `baseCount` is 0 (§2.13); default name `MyClass` | K1 (K2: bases) |
| `class.field` (member) *field %ACCESS %TYPE %NAME = %VALUE* | `where = { T = "value" }`; `ACCESS` drop = `private`; `TYPE` type: `T`, `types` M2's five, = `int`; `NAME` decl: `T`; `VALUE` opt in `any`: `T`; ⚙ `STATIC` (*static: one value for the whole class*, mark `static`), `CONST` (*constant: set once, never changed*, mark `constant`) | `int balance{};`, `std::string owner = "none";`, `static inline int created = 0;`, `static constexpr int kMax = 10;`, `const int id{};` | `E0210`, `E0455` (a field of a class without a constructor that takes no inputs, or a constant without a value, that a constructor leaves out), `W0532` (a default value that reads a later field) | default name `field`, `field2`; start value of its type | K1 (K3: `STATIC`) |
| `class.method` (member) *method %ACCESS %NAME with … returns %RETURNS %BODY* | `where = { R = "value" }`; `ACCESS` drop = `public`; `NAME` decl; `RETURNS` type: `R`, as `func.define`'s; extra `params` (as `func.define`'s, max 16, modes with `moved`); `DEFAULT` rep opt in `any`: `param:NAME`; `BODY` stmt; ⚙ `CONST` (*const: does not change its object*, mark `const`), `STATIC` (*static: belongs to the class, not an object*, mark `static`, `conflicts = ["CONST", "VIRTUAL", "OVERRIDE", "FINAL", "ABSTRACT"]`), `VIRTUAL` (*virtual: classes that inherit it can override it*, mark `virtual`), `OVERRIDE` (*override: replaces a virtual method of a base*, mark `override`), `FINAL` (*final: no class can override it again*, mark `final`), `ABSTRACT` (*abstract (= 0): it has no blocks here; each class that inherits it gives it some*, mark `abstract`), `NOEXCEPT` (*noexcept: never throws*, mark `noexcept`, advanced), `NODISCARD` (*nodiscard: its result must be used*, mark `nodiscard`, advanced) | `int current_balance() const { return balance; }`; `virtual double area() const = 0;`; `double area() const override { … }`; `static int count() { … }` | `E0210`, `E0211`, `E0453`, `E0451`, `E0452`, `W0530`, `W0531`, `E0410`, `E0308` (a field changed, or a non-const method called, in a const method) | *params* mutator, as `func.define`'s; default name `myMethod`; a *return* inside takes its result | K1 (K2: `VIRTUAL`, `OVERRIDE`, `FINAL`, `ABSTRACT`; K3: `STATIC`) |
| `class.constructor` (member) *when created with … set %INIT to %INITVALUE and … %BODY* | `ACCESS` drop = `public`; `CTOR` decl, `anonymous = true` (its symbol; the name is `constructor`, §2.2); extra `params` (max 16); `DEFAULT` rep opt in `any`: `param:CTOR`; extra `initCount` (count 0 to 64, default 0); `INIT` rep `member_init`; `INITVALUE` rep in `any`: `init:INIT`; `BODY` stmt; ⚙ `EXPLICIT` (*explicit: never used to convert a value silently*, mark `explicit`), `DEFAULTED` (*= default: C++ writes it*, mark `= default`, `conflicts = ["DELETED"]`), `DELETED` (*= delete: it can't be used*, mark `= delete`, advanced) | `Account(const std::string& name, int opening) : owner(name), balance(opening) {}`; `explicit Circle(double r) : Shape("circle"), radius(r) {}` | `E0211` (two with the same input types), `E0453`, `E0454`, `E0455`, `W0532`, `W0501` (an input named like a field) | *params* mutator for the inputs, then the *groups* mutator for the rows (⊕ adds a row for the first field or base no row sets yet); `INIT` lists the class's fields and direct bases; start value of the target's type | K1 (K2: base rows) |
| `class.destructor` (member) *when destroyed %BODY* | `BODY` stmt | `~Account() { … }`, `virtual ~Shape() { … }` when polymorphic | `E0460` (two in one class) | — | K1 |
| `class.operator` (member) *operator %OP with … returns %RETURNS %BODY* | `where = { R = "value" }`; `OP` drop: `+ - * / %`, `== != < <= > >=`, `<=>` (`requires = { standard = "c++20" }`), `+= -= *= /= %=`, `neg` (*− (negate)*), `not` (*!*), `index` (*[ ]*); extra `params` (max 2); `RETURNS` type: `R` = `bool` (hidden for the compound assignments); `BODY` stmt; ⚙ `CONST` (*const*), `FRIEND` (*friend: not a member; both values are inputs*, mark `friend`, `conflicts = ["CONST"]`), `DEFAULTED` (*= default: compares every field*, `requires = { standard = "c++20" }`, only `==` and `<=>`) | `Vector2 operator+(const Vector2& other) const { … }`; `friend bool operator==(const Vector2& a, const Vector2& b) { … }`; `auto operator<=>(const Version&) const = default;`; `Vector2& operator+=(const Vector2& other) { …; return *this; }` | `E0306` (the inputs its form needs, §2.8), `E0453`, `E0211` (the same operator with the same input types), `E0703` (C++20 forms in C++17, from the catalog) | *params* mutator, fixed at the count its form needs; a new one is `+` with one read-only input `other` of the class and returns the class, `CONST` ticked (the toolbox preset) | K3 |
| `class.print` (member) *when printed to %OUT as %OBJ %BODY* | `OUT` decl (an editable `std::ostream`), `OBJ` decl (a read-only value of the class); `BODY` stmt | `friend std::ostream& operator<<(std::ostream& out, const Vector2& v) { …; return out; }` | `E0460` (two in one class); `E0314` is not reported for the class once it has one | default names `out` and `value` | K3 |

### 1.3 Using objects (`classes.toml`, `types.toml`)

| Block | Parts | Output | C++ | Rules | Editor | Pkg |
| --- | --- | --- | --- | --- | --- | --- |
| `class.new` *new %CLASS with %ARG …* | `where = { C = "class" }`; `CLASS` type: `C`, `types = []`; `CTOR` ref, `members = "C"`, `constructors = true` (hidden: the constructor; none while the class has no *when created with*); extra `argCount` (0 to 16); `ARG` rep in `any`: `param:CTOR` | `C` | `Account(name, 100)`; `Inventory()`; as the value of a *create* of its class, `Account account(name, opening);` (§2.7) | `E0306`, `E0450`, `E0455`, `E0456`, `E0230` (a private constructor) | *call arguments* mutator labelled by the constructor's inputs; the Types category offers one for each constructor, labelled by its input types when the class has several (*new Account (string, int) with …*), and one *new C* for a class without constructors | K1 |
| `class.call` *%METHOD of %OBJ with %ARG …* | `O`: `record`; `OBJ` in `any`: `object:O`; `METHOD` ref, `members = "O"`, `methods = true`; extra `argCount`; `ARG` rep in `any`: `param:METHOD` | `symbol:METHOD` | `account.current_balance()`, `shape->describe()`, `sign.Labelled::label_text()` (§2.4) | `E0207`, `E0230`, `E0233`, `E0308` (a non-const method on a read-only object), `E0306` | *call arguments* mutator labelled by the method's inputs; `METHOD` lists the methods the object's class has that are accessible here, inherited ones labelled with their class | K1 |
| `class.call_stmt` *%METHOD of %OBJ with %ARG …* (statement) | as `class.call` | — | `account.deposit(amount);` | as `class.call` | as `class.call` | K1 |
| `class.this` *this object* | — | the pointer to the class whose body holds the block | `this` | `E0232` | in *Types*, offered inside class bodies | K1 |
| `type.field` *%MEMBER of %OBJ* (changed) | `S`: `record` (was `struct`); `OBJ` in `any`: `object:S` (was `S`) | `symbol:MEMBER` | `obj.mark`, `node->value`, `this->x` | `E0207`, `E0230`, `E0233` | `MEMBER` lists the fields accessible here (own and inherited) | K1 |
| `type.set_field` *set %MEMBER of %VAR to %VALUE* (changed) | `S`: `record`; `VAR` ref: `object:S` | — | `s.mark = x;`, `node->next = std::move(head);` | `E0207`, `E0230`, `E0308` | as `type.field` | K1 |

Both changes are compatible (ADR-0015): every value an M3 block holds
still fits, so `version` stays 1.

### 1.4 Errors (`catalog/core/errors.toml`, package K2)

| Block | Change or parts | C++ | Rules |
| --- | --- | --- | --- |
| `error.try` (changed) | `ERROR` gains `type = "X"` with `where = { X = "exception" }`; `types` keeps the four standard errors first; the menu then lists the module's exception classes (§2.6) | `catch (const InsufficientFunds& error) { … }` | `W0507` over the class hierarchy; `E0301` for a class that is not an exception |
| `error.message` | unchanged; its `exception` pattern now holds user exception classes | `error.what()` | — |
| `error.throw_value` (new) *throw %VALUE* | `VALUE` in `exception`: any | `throw InvalidAmount(amount);` | `E0301` (not an exception class, with the message *"Only an error can be thrown: … Make `Fault` inherit a standard error, or throw a standard error with a message."*), `E0456` (a class that can't be copied, which C++ cannot throw) |

*throw (value)* ends its path as *throw* does (`W0502` after it, no
`E0410`). Its toolbox entry is *throw (new … with)* with an empty class.

### 1.5 Memory (`catalog/core/memory.toml`, package M)

Category *Memory* (`memory`, icon ➚, advanced: shown with *Show advanced
blocks*), new in `Category` and `catalog/toolbox.toml` where 03 §3.7's
table puts it (after *Time & Random*, before *Concurrency*). Types are W1's (§0).

| Block | Parts | Output | C++ | Rules |
| --- | --- | --- | --- | --- |
| `mem.address_of` *address of %VAR* | `VAR` ref: `T` (a variable, input or field that may be named here) | pointer to `T` (to a constant `T` for a constant) | `&alias` | `E0203` |
| `mem.value_at` *value at %PTR* | `PTR` in `pointer`: `P` | `pointee:P` | `*target` | `E0301` |
| `mem.set_value_at` *set value at %PTR to %VALUE* | `PTR` in `pointer`: `P`; `VALUE` in `any`: `pointee:P`, `assign` | — | `*target = *target * 2;` | `E0308` (a pointer to a constant) |
| `mem.make` *make %KIND %TYPE with %ARG …* | `KIND` drop `unique`/`shared` = `unique`; `TYPE` type: `T` (`where = { T = "value" }`); `CTOR` ref (hidden, as `class.new`'s, when `T` is a class); extra `argCount`; `ARG` rep in `any`: `make:TYPE` (§2.1) | `std::unique_ptr<T>` / `std::shared_ptr<T>` | `std::make_unique<Circle>(2.0)`; `std::make_shared<int>(5)`; a struct: C++20 `std::make_unique<Point>(Point{.x = 1, .y = 2})`, C++17 `std::make_unique<Point>(Point{1, 2})`; no parts `std::make_unique<Node>()` | `E0450`, `E0455`, `E0456`, `E0306` |
| `mem.raw_pointer` *plain pointer of %PTR* | `PTR` in `pointer`: a smart pointer | raw pointer to its type | `head.get()` | `E0301` (a raw pointer: it is one already) |
| `mem.owners` *number of owners of %PTR* | `PTR`: `std::shared_ptr` | `int` | `static_cast<int>(shared.use_count())` | `E0301` |
| `mem.move` *move %VALUE* | `VALUE` in `any`: `T` | `T` (an rvalue) | `std::move(words)` | `W0533`; the later use is `W0504` |
| `mem.null` *null* | place-typed: takes the pointer type its place expects | — | `nullptr` | `E0315` without a place |
| `mem.is_null` *%PTR %TEST null* (predicate) | `PTR` in `pointer`; `TEST` drop `is`/`is not` = `is` | `bool` | `node == nullptr`, `node != nullptr` | — |
| `mem.new` *new %TYPE with %ARG …* | `requires = { option = "manualMemory" }`; parts as `mem.make` without `KIND` | raw pointer to `T` | `new Counter()`, `new Account(name, 100)`, `new Point{1, 2}` | `E0458`, `E0450`, `E0455`, `W0515`, `I0535` |
| `mem.new_array` *new array of %COUNT %TYPE* | `requires` as `mem.new`; `COUNT` in `integer`: `int` = `10`; `TYPE` type: `T` | raw pointer to `T` | `new int[size]()` | `E0458`, `E0455` (a class with no constructor without inputs), `W0515`, `I0535` |
| `mem.delete` *delete %FORM %PTR* | `requires` as `mem.new`; `FORM` drop *the value* `one` / *the array* `array` = `one`; `PTR` in `pointer`: a raw pointer | — | `delete counter;`, `delete[] squares;` | `E0458`, `E0457`, `E0301` (a smart pointer: it frees itself) |

*Plain pointer of*, *number of owners of* and *set value at* are not in
03 §3.7.12's table, which shows "representative blocks"; `linked_list`
needs them, and without them it would wait for W4's generic member block.
The docs step adds them to the table (§6).

### 1.6 Other changed blocks

* **`func.define`, `class.method`, `class.constructor`: the *moved* mode.**
  `PARAM_MODES` (`crates/b2c-catalog/src/resolve.rs`) gains `moved`,
  `PassMode::Moved` (`crates/b2c-ir/src/sast.rs`), JSON `"moved"`. Its menu
  entry *moved* is offered with *Show advanced blocks*. C++ `T&& name`.
  A *moved* input may change (it is the function's own), so *set* lists it.
  Its argument must be a *move (x)* or a new value: a call, *new … with*,
  *list of*, a literal or a calculation (`E0459` otherwise). A call's
  argument casts (w2.md §2.8) cast to `T`, never to `T&&`. (Pkg M.)
* **`var.declare`.** A *create* whose value is a *new … with* of exactly
  its type is printed as a direct initialisation (`const Vector2 a(ax,
  ay);`, `Inventory shelf{};` without arguments); without a value, a
  variable of a class type is `Account account{};` and needs a constructor
  without inputs (`E0455`). A class that is abstract is `E0450`. (K1.)
* **`var.get`, `var.set`, `var.change`, `var.flip`, the collection blocks'
  `LIST`.** In a member body they name the class's fields, own and
  inherited, as they name variables (§2.5). (K1.)
* **`func.call`, `func.call_stmt`.** In a member body `FUNC` names the
  class's methods, own and inherited, and hidden base versions (`Shape::area`);
  anywhere, a public static method, listed and written `Vector2::count`.
  (K1, K3 for static.)
* **`math.arithmetic`, `math.compare`, `logic.not`.** Their value inputs
  take the new check class `operand` (their current class, plus user
  classes), so a class value plugs in; the analyser decides whether an
  operator fits (§2.8). (P0-R changes the check; K3 the rule.)
* **`file.write`.** `FILE` takes *when printed*'s stream (W1: `std::ostream`
  is in `output_file`). (K3.)
* **`coll.item`, `coll.set_item`.** A raw pointer from *new array of* (§0),
  always with `[]`. (M.)

### 1.7 Not in W2

Each item says where it goes. The docs step records them in the spec (§6)
so none drops out unseen.

* **If-time in W2 (M4-D10), to M5 without sign-off when the budget is
  spent:** the class ⚙'s *can't be copied* and *keeps its moves*
  (03 §3.7.9's "Copy/move special members"); `NOEXCEPT`, `NODISCARD` and
  `DELETED`; the quick fixes of `W0530` (*Tick override*), `E0230` (*Make it
  public*) and `W0501`'s member form (*Rename the input*). Package S
  (§3.2).
* **To W3**, with generics and the slot forms: *for any type* on a class
  (class templates) and the dependent-base spellings of 06 §6.14.2 that
  come with them (`this->m`, `D::m` for a base that depends on a template
  parameter); `->`, `this`, `nullptr`, `dynamic_cast` and `const_cast`
  typed in slots (EXP-5; `pointer_operators`), with this contract's rules
  for what they name; lambdas that capture `this`.
* **To W4:** classes of library packs as bases, and their member lists
  (06 §6.14.2 already qualifies every namespace-scope name inside such a
  class); *declare external type* as a base.
* **To W5 (Raw C++):** everything a class needs beyond these blocks is a
  class written whole in a top-level Raw C++ block: virtual bases,
  nested classes, friend declarations of classes and free functions,
  conversion operators, `operator()`, `++`, `--`, `->`, `=` and
  `new`/`delete` as operators, `using` declarations in a class (`using
  Base::m`, inheriting constructors), `mutable`, covariant results, bit-field
  members. The coverage matrix's row keeps ✅ for what it lists; the
  docs step adds these to 03 §3.10's list of what Raw C++ is for.
* **Not planned for 1.0:** a member block of Raw C++ inside a class
  (03 §3.10 has statement, expression and top-level forms only); a warning
  for a virtual call in a constructor; rule-of-three checks for a class that
  owns a raw pointer field (W0515 covers the field's *delete*).

### 1.8 Diagnostics

New codes take their own decades so that W0's three contracts cannot
collide (types2 and the packs contract allocate elsewhere; the integrator
checks the three tables against each other and against
`crates/b2c-lang/src/codes.rs`). P0-R adds each constant to `codes.rs`
under `#[cfg_attr(not(test), allow(dead_code, reason = "emitted by W2's …"))]`
and its entry to `docs/reference/diagnostics/analyser.md`; each package
writes the *Message* lines of the codes it emits, and the integration step
removes the `allow`.

| Code | New or reused | When | Message (first form) | Pkg |
| --- | --- | --- | --- | --- |
| `B2C-E0230` | new | a member used where its access does not allow it: private outside its class and its friends; protected outside the class and the classes that inherit it, or through an object of another class; effective access follows the inheritance path | *"`balance` is private in `Account`: only the blocks inside `Account` can use it. Use one of its public methods, or make the field public."* | K1 (K2: through bases) |
| `B2C-E0231` | new | a class that inherits one class twice, directly or through its bases (no diamonds) | *"`Sign` would inherit `Shape` twice, through `Rectangle` and through `Labelled`. A class inherits each class at most once here: remove one of the bases."* | K2 |
| `B2C-E0232` | new | *this object* outside a non-static member body | *"'this object' is only in the blocks of a class's methods, constructors, destructor and operators, and not in a static method."* | K1 |
| `B2C-E0233` | new | a non-static member used where there is no object: in a static method, a static field's value, or outside the class without an object | *"`x` belongs to each object of `Vector2`, but the static method `count` has no object. Tick static on `x`, or untick it on `count`."* | K1, K3 |
| `B2C-E0450` | new | an abstract class created: a variable, a by-value field, input or result, *new … with*, *make … with*, *new* | *"`Shape` is abstract: its method `area` has no blocks. Create a class that inherits from `Shape` and gives `area` its blocks, or keep a `Shape` behind a pointer (make unique … with)."* | K2 |
| `B2C-E0451` | new | *override* on a method that overrides no virtual method of a base | *"`area` is ticked override, but no base of `Circle` has a virtual method `area` with these inputs that is const too."* | K2 |
| `B2C-E0452` | new | a *final* class as a base, or a method that overrides a *final* one | *"`Square` is final, so no class can inherit from it."* | K2 |
| `B2C-E0453` | new | ⚙ ticks that cannot go together, or do not fit the member: *static* with *const*, *virtual*, *override*, *final* or *abstract*; *abstract* with blocks in its body; *= default* on a constructor with inputs, rows or blocks; *= delete* with rows or blocks; *friend* on a unary operator or `[]`; *= default* on an operator other than `==` and `<=>` | *"A static method has no object, so it can't be const, virtual, override, final or abstract."* | K1, K2, K3 |
| `B2C-E0454` | new | an initialiser row that names something other than a non-static field of this class or a direct base, or names one twice | *"`Shape` is not a direct base of `Square`: set its `Rectangle` part instead."* | K1, K2 |
| `B2C-E0455` | new | an object that must start with values starts without: a field or base a constructor leaves out whose class has no constructor without inputs (or a constant field without a default value); a variable, *new … with*, *make … with* or *new array of* of such a class without values | *"`engine` starts without a value, but `Engine` can't be created without values. Set it in each 'when created with' block of `Car`, or give it a default value."* | K1 |
| `B2C-E0456` | new | a constructor ticked *= delete* used, or an object of a class ticked *can't be copied* copied (a copy input, a *create* or *set* from a variable, a return of something other than a local, a throw) | *"`Token` can't be copied (its ⚙), but this block copies it. Use move (…), a read-only input, or a pointer."* | K1, S |
| `B2C-E0457` | new | *delete* of the other form than the *new* its variable was last set from in the same function | *"`squares` holds an array made by 'new array of', so delete the array: choose 'the array' in this block."* | M |
| `B2C-E0458` | new | *new*, *new array of*, *delete*, or indexing a raw pointer, in a project without *manual memory* | *"'new' needs the project's manual memory option: tick it in the project settings, or use make unique … with."* | M |
| `B2C-E0459` | new | an argument for a *moved* input that is a variable, field or item, not *move (x)* or a new value | *"The input `words` of `keep` is moved: give it move (words), or a new value."* | M |
| `B2C-E0460` | new | two *when destroyed* or two *when printed* blocks in one class | *"`Account` has two 'when destroyed' blocks; a class has at most one."* | K1, K3 |
| `B2C-W0530` | new | a method that overrides a base's virtual method without *override* or *final* | *"`area` overrides the virtual method of `Shape`. Tick override, so that a mistake in its name or inputs is reported."* | K2 |
| `B2C-W0531` | new | a method named like a base's virtual method, with other inputs or constness, which hides it (`-Woverloaded-virtual`) | *"`area` hides `Shape`'s virtual method `area (int)`, which has other inputs. Give it the same inputs and tick override, or rename it."* | K2 |
| `B2C-W0532` | new | an initialiser row, or a field's default value, that reads a field or base C++ sets after it | *"This row reads `balance`, which C++ sets after `limit` (fields are set in the order the class lists them, whatever the rows' order), so it has no value yet."* | K1 |
| `B2C-W0533` | new | a *move* that has no effect or undoes one: of a constant or read-only value (it copies), or of a local in its own *return* (`-Wpessimizing-move`, `-Wredundant-move`) | *"Leave out move here: C++ already moves a local it returns, and move stops it from skipping the copy."* | M |
| `B2C-W0534` | new | a value of a derived class converted to a value of a base class (slicing) | *"Only the `Shape` part of this `Circle` is kept in `s`. Keep a pointer to it instead (make unique … with)."* | K2 |
| `B2C-I0535` | new | each *new* and *new array of* (03 §3.7.12) | *"Prefer make unique … with: a unique pointer frees its memory itself, while 'new' needs a 'delete' on every path."* | M |
| `B2C-W0504` | reserved by 06 §6.6, first emitted | a variable read after *move (x)* on a path that does not give it a value first; *set*, *clear* and *is null* on a smart pointer are not reads | *"`words` was moved away by move (words) before this block, so it may be empty. Give it a new value first."* | M |
| `B2C-W0515` | reserved by 06 §6.6, first emitted | a *new* whose pointer is not kept in a variable that a *delete* in the same function frees on every path, nor in a field that the class's *when destroyed* frees | *"The memory this 'new' takes is never freed: keep it in a variable and delete it in this function, or use make unique … with."* | M |
| `B2C-E0205` | reused, narrowed | only a hidden local or input, which C++ cannot qualify; a member hidden by a local is `this->m`, and a struct field's default value naming a global called like a field is `::count` (§2.4) | — | L |
| `B2C-E0207` | reused, new texts | a base that is not a class or standard error; *new … with* of a struct (`class.new`) or of a class (`type.new`); a member of another kind | — | K1, K2 |
| `B2C-E0210` | reused | a member named twice in a class, like its class, or like a type of the program; a class named like another definition | — | K1 |
| `B2C-E0211` | reused, new texts | two methods, constructors or operators of one class that a call cannot tell apart | — | K1, K3 |
| `B2C-E0214` | reused, new texts | a shared class's header part naming a non-shared definition: a base, a field's type or default value, a member's signature or default value | — | X |
| `B2C-E0301` | reused, new texts | a class that is not an exception in *catch* or *throw (value)*; *value at* of a non-pointer | — | K2, M |
| `B2C-E0302` | reused, new text | an operator on class values that neither the class nor a friend declares: *"`Vector2` has no `-` operator for an `int`. Add an 'operator' block to `Vector2`, or use its fields."* | — | K3 |
| `B2C-E0306` | reused, new texts | a constructor's or method's argument count; an operator block with other inputs than its form needs | — | K1, K3 |
| `B2C-E0308` | reused, new texts | a field changed in a const method or on a read-only object; a non-const method called there: *"`withdraw` changes its `Account`, but `account` is read-only here. Tick const on `withdraw` if it changes nothing, or use an editable input."* | — | K1 |
| `B2C-E0420` | reused, new text | classes that hold each other by value, or inherit in a circle | — | K2 |
| `B2C-W0501` | reused, new text | an input or local named like a member of its class (`-Wshadow`): *"The input `owner` hides the field `owner` of `Account`: the blocks here that name owner read the input, and the field is written this->owner."* | — | K1 |
| `B2C-W0507` | reused | a catch part for a class after a part for one of its bases | — | K2 |
| `B2C-E0604` | reused (catalog) | a member block in a hand-edited file outside a class's mouth, or a definition in one | — | P0-R |
| `B2C-E0703` | reused (catalog) | `<=>` and *= default* on an operator in a C++17 project | — | K3 |

### 1.9 The matrix programs, block by block

Every line of each `reference.cpp` maps to these blocks; lines not listed
are M2 and M3 blocks. The block project is compared by what it prints
(`tests/matrix/README.md`), so where the generated C++ differs from the
reference the row says how.

* **`bank_account`** (K1): *class* `Account` with two private *field*s
  (no default values: `std::string owner{}; int balance{};`), *when created
  with* (`name` and `opening` read-only; rows `owner` ← `name`, `balance` ←
  `opening`), *when destroyed*, *method*s `deposit`, `withdraw`, and
  `owner_name`, `current_balance` ⚙ *const*; `create [Account] account =
  (new Account with (name) (opening))` (direct initialisation); *call
  method* for the rest.
* **`shape_hierarchy`** (K2, after M): `Shape` with a private `name`, an
  *explicit* constructor, `area` ⚙ *const*, *abstract*, `describe` ⚙
  *const* (its text through *format … with*, `{:.2f}`); `Circle`,
  `Rectangle` *inherit* `Shape` (rows `Shape` ← *new Shape with ("circle")*
  and the fields); `Square` ⚙ *final*, inheriting `Rectangle`; `Labelled`
  (the reference's `virtual ~Labelled() = default;` comes only with its ⚙
  *virtual destructor* ticked, which the project ticks to match); `Sign`
  *inherits* `Rectangle` and `Labelled`; a list of unique pointers to
  `Shape`, *add (make unique Circle with (2.0)) to [shapes]*; *for each
  [shape] (read-only)*, *describe of (shape)* written `shape->describe()`;
  `const Sign sign(1.5, 0.5, "EXIT")` (a constant *create*).
* **`vector2d`** (K3): private `x`, `y`; a static field `created`; the
  constructor's body *change [created] by 1*; *operator* `+` and `*`
  (⚙ *const*; `*` takes an `int`), `==`; *method* `dot` ⚙ *const*, `count`
  ⚙ *static*; *when printed to [out] as [v]* with *write … to [out]* (new
  line ☐); `Vector2::count()` through *Your functions*.
* **`custom_exceptions`** (K2): `InvalidAmount` *inherits*
  `std::invalid_argument` (row: the base ← *join* of text and *as text*),
  `InsufficientFunds` *inherits* `std::runtime_error` with a field
  `missing` and a *const* method `shortfall`; `take` with an editable
  `balance`; *throw (new InvalidAmount with (amount))*; *try* with parts
  `InsufficientFunds` then `std::invalid_argument`; *shortfall of [error]*.
* **`linked_list`** (M): `struct Node` with `value` and `next` (a unique
  pointer to `Node`, default *null*); `push_front` (editable unique
  pointer, `create [auto] node = make unique Node with ()`, *set [value] of
  [node]*, *set [next] of [node] to (move (head))*, *set [head] to (move
  (node))*); `sum` (a copy input, a pointer to a constant `Node`, W1's type; *repeat
  while ((node) is not null)*; *set [node] to (plain pointer of (next of (node)))*);
  `double_it` (*set value at (target) to (value at (target) × 2)*); `keep`
  (a *moved* list of text; `create … kept = move (words)`, constant);
  `alias` a reference variable (W1); *address of [alias]*; *make shared int
  with (5)*; *number of owners of (shared)*; `keep(move (words))`.
* **`manual_memory`** (M): project option *manual memory* ☑; `struct
  Counter`; *create [pointer to int] squares = new array of (size) int*
  (printed `new int[size]()`); *set item* and *item of* on `squares`
  (`squares[i]`); *delete the array (squares)*; *new Counter with ()*;
  *set [hits] of [counter] to (hits of counter + total)*; *delete the
  value (counter)*. Its run data records its two `I0535` notes (§4.2).
* **`modules_classes`** (X): module *inventory* with `Inventory` shared
  (two private list fields; `add`, `total` ⚙ *const*, `summary` ⚙
  *const*); module *main* with `create [Inventory] shelf` (no value:
  `Inventory shelf{};`) and calls. Its header and `.cpp` are §2.11's.

`pointer_operators` (W3) needs K2's classes, with *value at*, *address
of* and *null* from M; its slot forms are W3's. `grid_alias` is W1's (§0).

## 2. Cross-cutting rules

### 2.1 Catalog schema additions (P0-R, P0-T)

* **`Shape::Member`** (`crates/b2c-catalog/src/schema.rs`): a block that
  fits only a statement list marked `members = true`, with the members
  before and after it there; not top level (`is_top_level` is false), not a
  value. In the editor it has a previous and a next connection
  (`packages/blockly-ext/src/blocks/shape.ts`), which only a class's mouth
  and the members in one accept (the connection checker, as for namespace
  members). A member block on the canvas, or stacked under one there, is
  parked (ADR-0012, `W0505`), and its code is not generated. In a file, a
  member block outside a class's mouth, or any other block inside one, is
  the catalog's `E0604`.
* **`StatementDef::members`**: `members = true` marks a class's mouth,
  which holds member blocks and nothing else. `catalog.json` writes
  `members`, only when set.
* **`FieldDef::anonymous`** on a `symbol_decl`: the field declares its
  symbol in no scope, is never drawn, and its `name` is always
  `constructor`, which the editor writes and the loader accepts as any
  valid name (a file with another valid name keeps it; the analyser uses
  the class's name). A test checks that no other field has it.
* **`FieldKind::MemberInit`** (`member_init`): an initialiser row's target,
  stored as a type field's value is: a reference `{"ref": id}` to a field of
  the class or to a user base class, or the text of a standard error base
  (`"std::invalid_argument"`). No new value shape: the loader reads both as
  it reads a type field's; the resolve stage checks the text against the
  standard errors, the analyser the reference.
* **Repeated fields.** `symbol_ref` and `member_init` fields may repeat
  (w2.md §2.1), and a repeated `type` field may have a pattern that is a
  bare type variable whose `where` class holds its choices: each part binds
  a variable of its own (`B0`, `B1`, …), as a repeated input's pattern
  binds per part (`crates/b2c-ir/src/sig.rs`,
  `packages/blockly-ext/src/types/pattern.ts`). `class.define`'s `BASE` and
  `error.try`'s `ERROR` use it.
* **`symbol_ref` lists.** Beside `members = "S"`, a reference field may say
  what kind of member it lists: `constructors = true` (the constructors of
  `S`), `methods = true` (its methods); without either, its fields (the
  struct rule of w2.md). `INIT` (`member_init`) lists the fields and direct
  bases of the class whose mouth holds the block.
* **Patterns.** `init:F` is the type of what the `member_init` part `F`
  names: the field's type, the base class, or `std::string` for a standard
  error base. `make:T`, for part `i` of *make … with* and *new … with*, is
  the type of input `i` of the constructor `CTOR` names when the type field
  `T` holds a class, of field `i` when it holds a struct, and `T` itself
  (one part at most) for any other type.
* **`Requires::option`**: `requires = { option = "manualMemory" }` on a
  block: the editor offers it only while the project option is on; a block
  that holds it in a project without it is the analyser's `E0458`, not the
  resolve stage's (so a file opens and the option can be ticked).
* **Popover ticks.** `conflicts = ["A", …]` on a ⚙ checkbox: while it is
  ticked, the popover shows those ticks disabled with the text *"not with
  static"* (the tick's `mark`), and the reverse. `automatic = "polymorphic"`
  on `VIRTUAL_DTOR`: while the class's `SymbolInfo` says `polymorphic`, the
  tick is shown ticked and disabled, with *"added: `area` is virtual"* (the
  first virtual method, own or inherited), and the block shows its mark; the
  stored value is not changed.
* **Categories.** `Category::Memory`, where 03 §3.7's table puts Memory
  (after Time & Random, before Concurrency, whichever of them exist); `catalog/toolbox.toml` gets it with icon ➚ and a
  colour token from P0-T (the contrast and OKLab distance checks of 03 §3.7
  apply).
* **Labels.** Words before a repeated group are hidden while the group has
  no copy (*inherits* on a class without bases), as *SHARED*'s words are
  hidden (w2.md §2.1); a block with two repeated groups (the constructor's
  inputs and rows) joins each group's copies with its own words.

### 2.2 The SAST and the symbol table (P0-R)

In `crates/b2c-ir/src/sast.rs`:

```rust
ItemKind::Class(ClassDef)

pub struct ClassDef {
    pub symbol: SymbolId,
    pub bases: Vec<BaseSpec>,          // in row order
    pub members: Vec<Member>,          // in block order
    pub options: ClassOptions,         // the class ⚙, effective
}
pub struct BaseSpec { pub access: Access, pub ty: Type, pub origin: Origin }
pub enum Access { Public, Protected, Private }
pub struct ClassOptions {
    pub is_final: bool,
    pub virtual_destructor: bool,      // ticked, or automatic (polymorphic, no virtual base destructor)
    pub automatic_destructor: bool,    // printed `virtual ~C() = default;` by the generator
    pub no_copy: bool,
    pub keep_moves: bool,
}
pub struct Member { pub access: Access, pub kind: MemberKind, pub origin: Origin, pub comment: Option<Comment> }
pub enum MemberKind {
    Field(FieldMember),                // symbol, default: Option<Expr>, is_static, is_const, constexpr
    Method(MethodDef),                 // symbol, params, ret, body, flags: MethodFlags
    Constructor(ConstructorDef),       // symbol, params, inits: Vec<MemberInit>, body, form, explicit
    Destructor(Block),
    Operator(OperatorDef),             // op: OverloadOp, params, ret, body, is_const, friend, defaulted
    Print(PrintDef),                   // out: SymbolId, object: SymbolId, body
}
pub struct MethodFlags {               // effective: `is_virtual` set when it overrides
    pub is_const: bool, pub is_static: bool, pub is_virtual: bool, pub overrides: bool,
    pub is_final: bool, pub is_abstract: bool, pub noexcept: bool, pub nodiscard: bool,
    pub written_override: bool,        // ticked override: printed `override`
}
pub enum ConstructorForm { Body, Default, Delete }
pub struct MemberInit { pub target: InitTarget, pub value: Expr, pub origin: Origin }
pub enum InitTarget { Field(SymbolId), Base(usize) }  // index into `bases`
pub enum OverloadOp { Add, Sub, Mul, Div, Mod, Eq, Ne, Lt, Le, Gt, Ge, Spaceship,
                      AddAssign, SubAssign, MulAssign, DivAssign, ModAssign, Neg, Not, Index }
```

Statements: `ThrowValue(Expr)`, `SetPointee { ptr: Expr, value: Expr }`,
`Delete { ptr: Expr, array: bool }`, `MethodCallStmt(MethodCall)`.
Expressions: `This`, `MethodCall(MethodCall)` (`object: Option<Box<Expr>>`,
`None` for the implicit object; `method`; `args`), `Construct { class,
ctor: Option<SymbolId>, args }`, `AddressOf(SymbolId)`, `Deref(Box<Expr>)`,
`MakeSmart { shared: bool, ty: Type, ctor: Option<SymbolId>, args }`,
`Move(Box<Expr>)`, `Null`, `IsNull { ptr, negated }`, `RawPointer(Box<Expr>)`,
`OwnerCount(Box<Expr>)`, `New { ty, ctor, args }`, `NewArray { ty, count }`.
`Field` and `SetField` keep their shape; whether they print `.` or `->`
comes from the object's type (§2.11). `PassMode::Moved`.

`SymbolKind` gains, and its JSON (`SymbolInfoKind`,
`crates/b2c-ir/src/scope_info.rs`, the IPC mirrors regenerated):

* `Class { members, bases, is_final, abstract_methods, polymorphic,
  exception }`: `members` the symbols of its fields, methods and
  constructors in block order; `bases` its base types in row order;
  `abstract_methods` the abstract methods no class on the way overrides
  (empty: not abstract); `exception`, whether a base chain reaches a
  standard error. JSON `{"kind": "class", "members": […], "bases": […],
  "final": true, "abstract": true, "polymorphic": true}` (each flag written
  only when `true`).
* `Field { owner }` gains `access` (written only when not `public`, so a
  struct's fields read as before) and `is_static` (written only when
  `true`).
* `Method { owner, params, optional, access, is_static, is_const,
  is_virtual }`; JSON adds `returns`, as a function's.
* `Constructor { owner, params, optional, access, explicit, deleted }`; its
  `name` in `SymbolInfo` is the class's.

`UserKind::Class`; `TypeFacts::user_type` answers for classes, with
`comparable` when the class or a friend declares `==` and `<` (or `<=>`)
and `printable` when it has *when printed*. No command DTO carries these
types, so `IPC_VERSION` does not change.

### 2.3 Declarations and the class scope

* `declare_user_types` (`crates/b2c-lang/src/lower/user_types.rs`)
  declares every class with its members before any function, as it does
  structs: the class, then each field, method and constructor with its
  owner, in block order; bases are resolved after every class is declared,
  so a class may inherit one defined later on the canvas.
* **The class frame.** `Scopes` (`crates/b2c-lang/src/scope.rs`) gains a
  class frame between the module's definitions and a member's inputs:
  `push_class(class, context)` with `context` one of ordinary, static
  (a static method, a static field's value) or const (a const method); the
  frame answers a name from the class's member lookup (§2.4), not from
  declarations in order, since a class scope is complete inside every
  member body. A member's inputs and body are frames above it, as a
  function's are.
* **What each position sees.** A method's, operator's or constructor's
  inputs, its default values (which see the class frame, not the inputs),
  initialiser rows (which see the inputs and the class frame), a field's
  default value, *when printed*'s body (which sees the class frame as a
  friend's body does, with no implicit object: `E0233` for a bare field).
* **Names.** A member named like another member of its class, like its
  class or like a struct, enum or class of the program is `E0210`; methods
  overload within their class as functions do within a module (`E0211`),
  and constructors too; a member never clashes with a member of another
  class, nor with a global or a function (it hides them, §2.4). A class
  named like a struct, enum, class, function or global is `E0210`, as for
  structs.

### 2.4 Lookup in class scopes and spellings (package L)

This is 06 §6.14.2's class part, in `crates/b2c-lang/src/lower/lookup.rs`.

* **Member name lookup** in class `C` for name `n`: if `C` declares `n`
  (any member, of any access, static or not), that is the result; else the
  results of the direct bases, in base order, each looked up the same way,
  merged: one entity (a static member found through two bases counts once),
  or an ambiguous set. No base is virtual (`E0231` rules out reaching one
  class twice), so two results are always two entities.
* **Unqualified lookup** at a position inside `C`: block scopes (locals and
  inputs), then `C`'s member name lookup, then the enclosing namespaces as
  in M3. A reference is written plainly only when this finds exactly the
  intended entity. Otherwise:

| The block names | Found first | Written |
| --- | --- | --- |
| a non-static member `m` of `C` or a base | a local or input `m` | `this->m` |
| a static member `m` | a local or input `m` | `C::m` (`B::m` when declared in `B`) |
| an inherited member `m` of `B` | a member `m` of `C` or of a class between | `B::m`; for a method, a non-virtual call of `B`'s version |
| a member `m` of `A` | `m` in two bases | `A::m` |
| a namespace-scope function, variable or constant `f` | a member `f` of `C` or a base (any access) | `::f`, `geo::f` |
| any namespace-scope function, variable or constant, inside a class with a standard-error base, directly or through its bases | — | `::f`, `geo::f` always, as 06 §6.14.2 says for pack and opaque bases |

* **On an object** (`obj.m`, `p->m`): member name lookup in the object's
  class; a method or field that is not what it finds (a hidden base member,
  or one of an ambiguous set) is written `obj.B::m` or `p->B::m`.
* **Types** inside a class need no spelling: `E0210` keeps members from
  being named like types, and the injected class name `C` inside `C` is `C`.
* **Textbook style and directives** change nothing here: a member is found
  before any nominated name, so no member is spelled otherwise; a namespace
  -scope name already qualified because a member hides it stays so (the
  model runs the same with and without directives, ADR-0006).
* **Out-of-line definitions.** The class name in the declarator is plain
  unless contested, and then uses a trailing return type (06 §6.14.2); the
  body's lookup is the class's, as inside the class.
* **`E0205`** remains only for a hidden local or input. The M3 case of a
  struct field's default value that names a global or function called like
  a field is now `::count` (a struct is a class scope too), so L removes that
  `E0205` and its tests become spelling tests.
* **Spellings.** `b2c_ir::spelling::Spelling` gains `ThisMember`
  (`this->m`) and `ClassQualified(SymbolId)` (`B::m`, with the class whose
  name qualifies), recorded in `Program::spellings` as the other spellings
  are, keyed by the referring block and the symbol; codegen prints them
  (`crates/b2c-codegen/src/lower/names.rs`).
* **Access** (`E0230`) is checked in K1's lowering, not in lookup: lookup
  sees every member, since C++ does.

### 2.5 The scope query, the scope index v2 and paste (package L)

* **At a position inside `C`** (`crates/b2c-lang/src/query.rs`): the trail
  (locals and inputs, innermost first), then `C`'s members that member
  lookup makes visible and that are accessible from `C`, own first, then
  inherited in base order (in a static context only static members), then
  the module's definitions and the shared ones, as today. A name that a
  local or input has hides members and definitions of that name; a name
  that any member of `C`'s scope has, accessible or not, hides definitions
  of that name. A block that still names a hidden symbol is written as
  §2.4 says. A base member that a member of `C` hides, or one found in two
  bases, stays listed, with its `owner`, so a menu can offer *area
  (Shape)*.
* **Every answer** lists, with each visible class, its members with
  `owner`, `access` and `isStatic`, as it lists a struct's fields today; a
  member menu (*… of*, *call method*) filters them by what is accessible at
  the position: private ones in the class, protected ones in the class and
  its derived classes. Public static members are reached through their
  class, never hidden by a local, and written `Vector2::count` outside it.
* **Parked blocks** inside a class's member body are parked as in a
  function body (the parked scope is `main`'s end, as today); a member
  block parked on the canvas answers with the module's definitions.
* **The scope index** (`crates/b2c-core-wasm/src/scope_index.rs`,
  `SCOPE_INDEX_VERSION` 2; `packages/b2c-core-wasm/src/scopeIndex.ts`):
  * `classes`: one entry per class, `[symbol, [base class index, …],
    [member symbol, name, flags, …]]`, flags bit 0 static, bits 1–2 the
    access (0 public, 1 protected, 2 private); a standard-error base is −1;
  * each position of `blocks` gains two numbers after its module: its class
    (an index into `classes`, −1 outside) and its context (0 ordinary, 1
    static, 2 const);
  * the lookup after the trail runs the class's member lookup over
    `classes`, then the module's `functions` and the `shared` definitions as
    in version 1, leaving out names the trail or the class scope has.

  The index still grows with the declarations: each class's members are
  listed once, not per position. The property test
  (`crates/b2c-core-wasm/tests/scope_index.rs`) gains class programs.
* **Paste** (`crates/b2c-core-wasm/src/clipboard.rs`, 05 §5.12): a member
  is recorded with its owner's qualified name in front of its own
  (`::Account::deposit`, `geo::Shape::area`); a constructor as
  `::Account::Account`. `refs` kinds gain `class`, `method` and
  `constructor` (a class's field stays `field`). The owner binds by name
  and kind as a struct does; when it is the member's own owner at the
  target, the member keeps its ID; when it bound to another class, the
  member binds to what member name lookup finds of that name and kind in
  that class (own or inherited, one entity), and a constructor to that
  class's only constructor with as many inputs; otherwise the reference is
  unresolved (`E0201`). A payload with a `class`, `method` or `constructor`
  entry is clipboard `formatVersion` 3, which `load_clipboard` accepts
  (`crates/b2c-model`), and an older app refuses with `E0108`.

### 2.6 Inheritance, overriding and abstract classes (package K2)

* **Bases.** `BASE` holds a user class's `{"ref": id}` or a standard
  error's name (`std::exception`, `std::runtime_error`,
  `std::invalid_argument`, `std::out_of_range`, `std::logic_error`; W1's
  `LibType` has the last if it does not yet). A struct, enum, the class
  itself or a *final* class is not offered; in a file, a struct or another
  type is `E0207`, a final class `E0452`, a circle of bases `E0420`. The
  base menu leaves out the class's derived classes, so no circle can be
  chosen.
* **Effective access** of an inherited member: the most restrictive of its
  own access and each inheritance's on the path (private inheritance makes
  every inherited member private in the derived class, protected makes
  public ones protected). A base's private members are never accessible in
  a derived class, though lookup finds them (§2.4).
* **Overriding.** A method `m` of `C` overrides a base's virtual method of
  the same name whose inputs have the same types and pass modes and whose
  constness is the same; it is then virtual itself. Its result must be the
  same type (`E0451` names the difference otherwise, with the message
  *"… `Shape`'s `area` gives a `double`, and this one an `int`."*).
  *override* or *final* without such a method is `E0451`; a method that
  overrides without them is `W0530`; a method named like a base's virtual
  method that does not override it (other inputs or constness) is `W0531`.
  A *final* method overridden is `E0452`.
* **Polymorphic and abstract.** A class is polymorphic when it has a
  virtual method, own or inherited. Its abstract methods are those it
  declares abstract and those it inherits that neither it nor a class
  between overrides; with any, it is abstract, and creating it is `E0450`.
* **The automatic destructor.** A polymorphic class none of whose bases has
  a virtual destructor, and that has no *when destroyed*, gets `virtual
  ~C() = default;`; with *when destroyed*, that is printed `virtual ~C()`.
  `VIRTUAL_DTOR` ticked on any class does the same. A class whose base has
  a virtual destructor prints none (C++'s own is virtual).
* **Exception classes.** `TypeClass::Exception` holds a user class whose
  base chain reaches a standard error (public inheritance all the way; a
  private one is `E0301` at the catch with *"… inherits `std::runtime_error`
  privately, so a catch can't see it as an error"*). The try's `ERROR` menu
  lists them after the standard errors, in name order. `W0507` compares
  parts by the hierarchy: a part is never reached when an earlier part's
  class is the same, a base of it, or `std::exception`.
* **Slicing** (`W0534`): an initialisation, assignment, copy argument or
  return whose source is a derived class's value and whose target is a base
  class's value. Pointers, references and smart pointers never slice.

### 2.7 Constructors, initialisers and object creation (package K1)

* **Inputs** are rows as a function's, with their modes and default values;
  a constructor with one input that is not ticked *explicit* is a converting
  constructor, as in C++ (no lint).
* **Rows.** Each row's target is a non-static field of this class or a
  direct base, at most once (`E0454`). A base row's value for a user base is
  any value of the base class; when it is a *new Base with …*, the generator
  prints its arguments as the base's initialiser (`: Shape("circle")`), and
  otherwise `: Shape(value)`. For a standard-error base the value is text
  (`: std::invalid_argument("…")`). The rows are printed in C++'s order:
  bases in base order, then fields in block order. A row or a field's
  default value that reads a field or base set after it is `W0532`.
* **Starting without a value.** A field not set by a row starts from its
  default value, or value-initialised (`T name{}`); a base not set by a row
  is default-constructed. A field or base whose class has no constructor
  without inputs (or all such are *= delete*), or a constant field without a
  default value, must be set by every constructor's rows, and a class with
  such a field and no constructor at all is `E0455` on the field.
* **Object creation** names a constructor by its symbol (`CTOR`). The
  arguments are cast to their inputs' types as a call's are (w2.md §2.8),
  so g++ picks exactly that constructor. A class without *when created
  with* has C++'s default constructor, which `class.new` calls with no
  parts. Forms: `Account(name, 100)` in an expression; `Account
  account(name, opening);` and `const Vector2 a(ax, ay);` for a *create*
  of the same class; `Inventory shelf{};` for a *create* without a value or
  with *new Inventory* without parts.
* **The class ⚙ special members** (package S, if-time): `NO_COPY` prints
  `C(const C&) = delete;` and `C& operator=(const C&) = delete;`;
  `KEEP_MOVES` prints `C(C&&) noexcept = default;` and `C& operator=(C&&)
  noexcept = default;`, and with it, unless `NO_COPY`, `C(const C&) =
  default;` and `C& operator=(const C&) = default;`. A class that gets any
  of these and has no *when created with* also gets `C() = default;`.

### 2.8 Operators, static members and friends (package K3)

* **Operator forms.** A binary operator as a member takes one input (the
  right value; the left is the object), as a *friend* two (left, right); a
  unary operator (`neg`, `not`) takes none and cannot be a friend; `index`
  takes one and cannot be a friend; a compound assignment takes one,
  returns the object (`C& operator+=(…) { …; return *this; }`, `RETURNS`
  hidden) and cannot be const. Other counts are `E0306` (*"operator +
  takes one input here: the value on its right."*).
* **Use.** `math.arithmetic`, `math.compare`, `logic.not`, *change … by*
  (compound) and typed slots resolve an operator on a class value to the
  class's member operators and its friends' whose inputs fit the operand
  types (exact or by M2's conversions, no user conversions), typed by the
  operator's result; none fitting is `E0302` with the new text; two fitting
  equally is `E0302` too (*"… both `+ (int)` and `+ (double)` fit …"*). A
  comparison defaulted by *= default* (`==`, `<=>`) fits its class with
  itself; `!=` comes from `==`, and `< <= > >=` from `<=>` (C++20).
* **Static fields** print `static inline T x = v;` (C++17 and C++20; an
  inline variable needs no definition outside the class), `static
  constexpr T x = v;` for a constant whose value L10 folds, `static inline
  const T x = v;` for another constant. A static field's value sees the
  class frame in a static context. In a shared class, a static field's
  value counts as a global's for `E0423`.
* **Static methods** have no object (`E0233` for a non-static member,
  `E0232` for *this object*), are called plainly inside the class and
  `C::m()` outside it, through *Your functions*, which lists each class's
  public static methods under the class's name.
* **Friends.** A *friend* operator and *when printed* are printed as hidden
  friends, defined inside the class (in a shared class, declared there and
  defined in the `.cpp`, §2.10); they see the class's private and
  protected members through their inputs (`v.x`), and have no implicit
  object. C++ finds a hidden friend only by argument-dependent lookup, which
  06 §6.14.6 already counts when it decides whether a user function's call
  needs `::` (its list of functions each class's namespace declares gains
  the class's friends).

### 2.9 Memory, moves and manual memory (package M)

* **The `->` rule** is §2.11's; M's blocks give the types.
* **`W0504`** (`crates/b2c-lang/src/moves.rs`, new, run with the flow
  checks): for each local variable and input of a function, method or
  `main`, the paths after a *move* of it (the *move* block's value being
  exactly that variable) until a *set*, *clear*, or a call that takes it as
  an editable argument; a read on such a path is `W0504`, once per read
  block. *(p) is null* and *set* on a smart pointer are not reads (a
  moved-from unique pointer is null). A loop counts its body's moves on the
  next round. Fields and globals are not tracked.
* **`W0533`**: *move* of a constant, a read-only input, a read-only loop
  item or a calculation; *return (move (x))* of a local or copy input.
* **`E0459`**: §1.6.
* **Manual memory.** The project option `options.manualMemory` (a version 1
  key, 05 §5.3) appears on the project settings page under *Advanced*
  (`apps/desktop/src/features/project-settings/ProjectSettingsPage.tsx`),
  as a checkbox with the note *"Lets the blocks use new and delete. Prefer
  make unique … with."*; it is content, in the project hash. `E0458`,
  `E0457`, `W0515` and `I0535` as §1.8 says. `W0515`'s walk: the value of
  *new* must go straight into a *create*, a *set* of a local raw pointer,
  or a *set … of* a field; a local must reach a *delete* of it on every path
  to the end of its function that does not return it; a field must be
  freed by the class's *when destroyed*.
* **The expected-diagnostics file.** A matrix program or assignment may
  have `expected_diagnostics.txt` in its folder (and, once green, in
  `tests/golden/<name>/`): one line per diagnostic its block project is
  expected to report, `CODE block-id`, sorted. `not_ready_for_examples`
  (`crates/b2c-build/tests/common/acceptance.rs`) compares the reported
  diagnostics, notes included, with it exactly: a missing, extra or moved
  one fails. The golden test (`crates/b2c-build/tests/golden.rs`), which
  ignores notes today, requires the file's warnings and errors, if it has
  any, and no others. A program without the file keeps today's checks. Only
  `manual_memory` has one (its two `I0535`); `examples/README.md` and
  `tests/matrix/README.md` say what the file is for.

### 2.10 Classes across modules (package X)

* **The header** of a shared class's module holds the class's full
  definition: bases; sections; fields with their default values; the
  declarations of methods, constructors, operators and *when printed*
  (`friend std::ostream& operator<<(std::ostream& out, const Vector2& v);`),
  with their default input values there only; the automatic destructor and
  every *= default*, *= delete* and abstract member; static fields
  (`static inline`).
* **The `.cpp`** holds every other body out of line, at the class's
  namespace scope, outside the anonymous namespace (inside `namespace geo
  { … }` reopened for a class in `geo`): methods, constructors with their
  rows, *when destroyed*, operators and *when printed*. An out-of-line
  definition repeats `const` and `noexcept`, and leaves out `virtual`,
  `override`, `final`, `static`, `explicit`, `friend`, `[[nodiscard]]` and
  default values; a friend is defined as the free function it is
  (`std::ostream& operator<<(std::ostream& out, const Vector2& v) { … }`).
* **Non-shared classes** of a multi-module project are in the anonymous
  namespace, as non-shared structs are; their bodies follow 06 §6.7 step 4.
* **06 §6.7 step 4 for every non-shared class** (single-module projects
  too): a member body is printed inside the class when it uses no user
  function, global variable or constant and no class whose definition comes
  later; otherwise out of line after all declarations and before the free
  functions' definitions, classes in the declaration graph's order, members
  in block order. Every matrix program except `modules_classes` prints its
  bodies inside the class.
* **Includes and forward declarations** (`crates/b2c-lang/src/layout.rs`):
  a header includes another module's header for a base or a by-value field
  of its class, a default value or static field value that uses its
  definitions, and a field of a comparable or printable struct, as
  ADR-0019 §4 says for structs; a class named only through a pointer,
  reference or smart pointer, or in a member's signature, is forward
  declared (`class Inventory;`). A header part that names a non-shared
  definition is `E0214` (*"`Shelf` is shared, but its base `Box` is not.
  Share `Box` too."*); headers that would include each other are `E0422`.
* **The declaration graph** (`crates/b2c-lang/src/order.rs`): `NodeKind`
  gains `Class`, printed with the structs (by name when ready together);
  complete edges to its bases and by-value fields (as structs have), forward
  edges for pointers and smart pointers (which need only `class B;`) and for
  classes named in member signatures; a cycle of complete edges is `E0420`.

### 2.11 Generated C++, form by form

The same in C++17 and C++20 except where marked. Code spells standard
names in full unless a region shortens them (06 §6.14.5); sections are
printed in the order `public`, `protected`, `private`, with a blank line
before each section after the first; inside a section, members keep block
order, and the automatic members follow the public constructors.

```cpp
class Shape {
public:
    explicit Shape(const std::string& kind) : name(kind) {}
    virtual ~Shape() = default;           // automatic: `area` is virtual

    virtual double area() const = 0;      // ⚙ const, abstract
    std::string describe() const {
        return "Area: " + std::to_string(area());
    }

private:
    std::string name{};
};

class Square final : public Rectangle {   // class ⚙ final
public:
    explicit Square(double side) : Rectangle("square", side, side) {}
};
```

| Form | C++ |
| --- | --- |
| field, no value / value / static / static constant / constant | `int balance{};` / `std::string owner = "none";` / `static inline int created{};` / `static constexpr int kMax = 10;` / `const int id{};` |
| method, const / static / virtual / override / final / abstract / noexcept / nodiscard | `int current_balance() const { … }` / `static int count() { … }` / `virtual void speak() { … }` / `double area() const override { … }` / `double area() const final { … }` / `virtual double area() const = 0;` / `void reset() noexcept { … }` / `[[nodiscard]] int size() const { … }` |
| constructor, with rows / explicit / = default / = delete | `Account(const std::string& name, int opening) : owner(name), balance(opening) {}` / `explicit Circle(double r) : Shape("circle"), radius(r) {}` / `Point() = default;` / `Token(int) = delete;` |
| a standard-error base | `explicit InvalidAmount(int amount) : std::invalid_argument("an amount must be positive, not " + std::to_string(amount)) {}` |
| destructor | `~Account() { … }`; `virtual ~Shape() { … }` when polymorphic |
| operator, member / friend / compound / unary / index | `Vector2 operator+(const Vector2& other) const { … }` / `friend bool operator==(const Vector2& a, const Vector2& b) { … }` / `Vector2& operator+=(const Vector2& other) { …; return *this; }` / `Vector2 operator-() const { … }` / `int operator[](int i) const { … }` |
| `<=>` and defaulted comparisons (C++20 only; C++17 `E0703`) | `auto operator<=>(const Version&) const = default;`, `bool operator==(const Version&) const = default;`, `std::strong_ordering operator<=>(const Version& other) const { … }` |
| *when printed* | `friend std::ostream& operator<<(std::ostream& out, const Vector2& v) { out << "(" << v.x << ", " << v.y << ")"; return out; }` |
| *new … with*, *create* of its class | `Vector2(x + other.x, y + other.y)`; `Account account(name, opening);`; `const Sign sign(1.5, 0.5, "EXIT");`; `Inventory shelf{};` |
| method call, object / pointer / smart pointer / hidden base version | `account.deposit(amount);` / `node->value` / `shape->describe()` / `Shape::describe()` |
| *this object*, a hidden member | `this`; `this->owner = owner;` |
| static call outside | `Vector2::count()` |
| *throw (value)*, a catch of a user class | `throw InvalidAmount(amount);`; `catch (const InsufficientFunds& error) { … }` |
| *make … with*: a class / another type / a struct with parts | `std::make_unique<Circle>(2.0)` / `std::make_shared<int>(5)` / C++20 `std::make_unique<Point>(Point{.x = 1, .y = 2})`, C++17 `std::make_unique<Point>(Point{1, 2})` |
| *address of*, *value at*, *set value at* | `&alias`, `*target`, `*target = *target * 2;` |
| *plain pointer of*, *number of owners of*, *move* | `head.get()`, `static_cast<int>(shared.use_count())`, `std::move(words)` |
| *null*, *is null*, *is not null* | `nullptr`, `node == nullptr`, `node != nullptr` |
| *new*, *new array of*, *delete* | `new Counter()`, `new Point{1, 2}`; `new int[size]()`; `delete counter;`, `delete[] squares;` |
| *moved* input | `int keep(std::vector<std::string>&& words)` (sizes are `int`, types.md §1.5) |
| class ⚙ special members (if-time) | `Token(const Token&) = delete;`, `Token& operator=(const Token&) = delete;`; `Buffer(Buffer&&) noexcept = default;`, `Buffer& operator=(Buffer&&) noexcept = default;` |

**A shared class** (`modules_classes`, package X), in `inventory.hpp`:

```cpp
#pragma once

#include <string>
#include <vector>

class Inventory {
public:
    void add(const std::string& item, int count);
    int total() const;
    std::string summary() const;

private:
    std::vector<std::string> names{};
    std::vector<int> counts{};
};
```

and in `inventory.cpp`, after its includes (its own header last, as 06
§6.7 step 1 orders project headers):

```cpp
void Inventory::add(const std::string& item, int count) {
    names.push_back(item);
    counts.push_back(count);
}

int Inventory::total() const {
    int sum = 0;
    for (const int count : counts) {
        sum += count;
    }
    return sum;
}
```

`main.cpp` includes `"inventory.hpp"` and writes `Inventory shelf{};`.

**Headers.** `<memory>` for the smart pointers and *make*, `<utility>` for
*move*, `<ostream>` for *when printed*, `<stdexcept>` for a standard-error
base, `<compare>` for `<=>` with a result written `std::strong_ordering`
(the type table's entries, types.md §5.2; W1 adds those it lacks).

### 2.12 Project JSON and versions

* **A class** (`bank_account`, abridged):

  ```json
  {"id": "b001", "type": "class.define", "v": 1, "x": 40, "y": 40,
   "fields": {"NAME": {"sym": "s_Account", "name": "Account"}},
   "statements": {"MEMBERS": [
     {"id": "b002", "type": "class.field", "v": 1,
      "fields": {"ACCESS": "private", "NAME": {"sym": "s_Account_owner", "name": "owner"}, "TYPE": "std::string"}},
     {"id": "b004", "type": "class.constructor", "v": 1,
      "extra": {"params": [{"mode": "read_only", "name": "name", "sym": "s_ctor_name", "type": "std::string"},
                           {"mode": "read_only", "name": "opening", "sym": "s_ctor_opening", "type": "int"}],
                "initCount": 2},
      "fields": {"ACCESS": "public", "CTOR": {"sym": "s_Account_new", "name": "constructor"},
                 "INIT0": {"ref": "s_Account_owner"}, "INIT1": {"ref": "s_Account_balance"}},
      "inputs": {"INITVALUE0": {"expr": [{"ref": "s_ctor_name"}]}, "INITVALUE1": {"expr": [{"ref": "s_ctor_opening"}]}},
      "statements": {"BODY": []}}]}}
  ```

  A class type is `{"ref": "s_Account"}`; a base row is `"baseCount": 1`,
  `"ACCESS0": "public"`, `"BASE0": {"ref": "s_Shape"}` or `"BASE0":
  "std::runtime_error"`; a standard-error initialiser row is `"INIT0":
  "std::invalid_argument"`; a ⚙ tick is a checkbox written only when ticked
  (`"CONST": true`).
* **No format change.** Every value above is a version 1 value (symbol
  declarations and references, names, checkboxes, statement lists, counts,
  rows); `moved` is a value of the catalog's `params` mode, checked by the
  resolve stage, so an older catalog reports the block as newer (`E0602`).
  `required_format_version` (`crates/b2c-model/src/version.rs`) is not
  changed by this contract. ADR-0013 holds: a file with classes and no W1
  term is still version 1.
* **Catalog 1.4.0** with W1's changes; every block of this contract is new
  at `version = 1`, and the changed blocks stay at 1 (compatible changes,
  ADR-0015): `type.field`, `type.set_field`, `error.try`, `func.define`,
  `math.arithmetic`, `math.compare`, `logic.not`, `file.write`.
* **Other versions:** the clipboard `formatVersion` 3 (§2.5); the scope
  index version 2 (§2.5); the source map unchanged (a member's code maps to
  its block like a function's); `IPC_VERSION` unchanged (§2.2).

### 2.13 The editor

* **Shape and drawing** (`packages/blockly-ext/src/blocks/shape.ts`,
  `blocks/namespace.ts` generalised to every mouth, as a new
  `blocks/mouth.ts`): a class is a definition with a mouth, drawn as the
  namespace block is by the Zelos subclass already registered (ADR-0014's
  seam list gains no class: the subclass's one change, drawing a member's
  notches only inside a mouth, covers member blocks too). A member block
  has a previous and a next connection that only a class's mouth and other
  members accept; a definition never goes into a class's mouth, nor a
  member into a namespace's. No section dividers: each member shows its
  access menu, and the C++ label mode shows `public:` before it.
* **⚙ popovers** (`blocks/gear.ts`): the class's, the field's, the
  method's, the constructor's and the operator's, with each tick's words
  from the catalog, a tick in `conflicts` disabled with its reason while the
  other is ticked, `VIRTUAL_DTOR` shown ticked and disabled while the class
  is polymorphic (from the symbols service), and gated ticks (`advanced`,
  `requires`) left out unless the field holds them, as for *create*. Each
  change is one undo step. The block shows the marks of its ticked fields
  before the ⚙ (`const override`).
* **Menus** (`fields/symbol-ref.ts`, `fields/type.ts`,
  `apps/desktop/src/editor/services/symbols.ts`):
  * *… of*, *set … of* and *call method* list the members of the plugged
    object's class that are accessible at the block (own, then inherited
    labelled *deposit (Account)*), *choose an object first* while nothing is
    plugged;
  * inside a member body, *set*, *change*, *flip*, the getter and the
    collection blocks list the class's fields after the locals, and *Your
    functions* lists its methods, with *area (Shape)* for a base's version
    that the class hides;
  * a base's type menu lists the module's classes that may be bases (not
    final, not the class or one derived from it) and the standard errors;
  * `INIT` lists the class's non-static fields and direct bases, leaving
    out those another row sets;
  * *catch* lists the standard errors, then the exception classes;
  * *new … with*'s `CLASS` lists the module's classes that are not abstract;
    *make … with*'s `TYPE` the value types, classes first.
* **Default names** (`apps/desktop/src/editor/toolbox/names.ts`):
  `MyClass` (then `MyClass2`), `field`, `myMethod`, *when printed*'s `out`
  and `value`; a new initialiser row takes the first field or base no row
  sets.
* **The toolbox.** *Types*: *class*, *field*, *method*, *when created
  with*, *when destroyed*, *operator*, *when printed*, *this object*, *call
  method* (both shapes), then under *Your classes* a *new C with …* for each
  constructor of each class (grouped under module headings as *Your
  functions* is), kept up to date through `dynamicContentsKey`. *Errors*:
  *throw (value)* after *throw*. *Memory*: the blocks of §1.5 in that order,
  *new*, *new array of* and *delete* only while *manual memory* is on. Each
  package adds its entries at its anchors (§3.3).
* **Accessibility.** Each member block's accessible name reads its access,
  kind, name and ticks (*"public method area, const, abstract"*); the
  popover is a labelled group, as *create*'s is; the class block's mouth is
  a group named *"members of Shape"*.

### 2.14 Friendly g++ messages (package S)

Rules in `apps/desktop/src/features/build-run/friendly.ts`, each with a
fixture case in `crates/b2c-build/src/compile/friendly_fixtures.rs`, recorded
from GCC 13 and checked on 11 and 15 (M4 plan §5), and in the committed
fixture files per GCC. They matter for Raw C++ and generator bugs; the
analyser reports each case first for blocks.

| g++ says (first line, anchored) | Friendly text |
| --- | --- |
| `cannot declare variable ‘x’ to be of abstract type ‘Shape’`, `invalid new-expression of abstract class type ‘Shape’`, `invalid abstract return type ‘Shape’`, `cannot allocate an object of abstract type ‘Shape’` | *"`Shape` is abstract: it has methods without blocks (see the notes). Create a class that inherits from it and gives them blocks, or keep it behind a pointer."* |
| `‘…’ marked ‘override’, but does not override` | *"This method is marked override, but no base class has a virtual method with its name, inputs and constness."* |
| `virtual function ‘…’ overriding final function`, `cannot derive from ‘final’ base ‘…’` | *"`Square` is final: nothing can inherit from it or override its final methods."* |
| `‘…’ is private within this context`, `‘…’ is protected within this context` | *"`balance` is private: only the code of its class can use it."* (protected: *"… its class and the classes that inherit from it"*) |
| `no matching function for call to ‘Account::Account()’` | *"`Account` can't be created without values: give it a starting value, or add a 'when created with' without inputs."* |
| `use of deleted function ‘…’` | *"This copies something that can't be copied, such as a unique pointer. Use move (…), a reference or a pointer."* |
| `cannot bind rvalue reference of type ‘…&&’ to lvalue of type ‘…’` | *"This input is moved: give it move (…) or a new value."* |
| `no match for ‘operator…’ (operand types are ‘…’ and ‘…’)`, other than M3's printing rule | *"`Vector2` has no `+` operator for these values: add an 'operator' block, or use its fields."* |
| `request for member ‘…’ in ‘…’, which is of pointer type` | *"This is a pointer: use -> instead of . to reach its members."* |
| options `-Woverloaded-virtual`, `-Wnon-virtual-dtor`, `-Wdelete-non-virtual-dtor`, `-Wreorder`, `-Wpessimizing-move`, `-Wredundant-move`, `-Wmismatched-new-delete` | one text each, in the words of `W0531`, the virtual destructor, `W0532`, `W0533` and `E0457` |

### 2.15 Tables keyed by block type (P0)

As [w2.md §2.13](../m3-contracts/w2.md#213-tables-keyed-by-block-type-p0),
P0 fills every table for every block of this contract before any package
starts, so packages never edit them:

* **Rust:** `crates/b2c-lang/src/access.rs` (`statement_lists` and
  `is_statement_type`: the member bodies, `MEMBERS`); `collect.rs` (member
  declarations, `DeclKind::Member`, the class frame's scope paths);
  `query.rs` (`DEFINITION_TYPES` gains `class.define`; member block types
  are never parked inside a mouth and always parked outside); `flow.rs`
  (member bodies as function bodies; `ThrowValue` ends its path; `Delete`,
  `SetPointee` plain statements); `nesting.rs`; `consts.rs`; the dispatch
  arms in `lower/stmt.rs`, `lower/expr.rs` and `lower/mod.rs`, which call
  one module per family, each a stub: `lower/classes.rs` (K1),
  `lower/inheritance.rs` (K2), `lower/operators.rs` (K3), `lower/memory.rs`
  (M); `crates/b2c-core-wasm/src/clipboard.rs` (`declarations`: the class,
  its members, the constructor's anonymous symbol); the codegen scan
  (`crates/b2c-codegen/src/lower/scan.rs`): `Mentions` for the members'
  inputs and the *when printed* names, `Reads` for `MethodCall`, `New`,
  `NewArray`, `MakeSmart`, `Construct`, `Move`, `Writes` for `SetPointee`,
  `Delete`, `MethodCall` on a variable (it may change it), `Move` (it
  empties it, so no hoisting across it).
* **TypeScript:** `CATALOG_FIELD_OPTIONS`
  (`packages/blockly-ext/src/blocks/catalog.ts`) for every new reference
  field (`SymbolRefKinds` gains `members`, `methods`, `constructors`);
  `MUTATOR_FOR_BLOCK` and `TEST_MUTATOR_FOR_BLOCK` (`params` with rows for
  `class.method`, `class.constructor`, `class.operator`; `groups` for
  `class.define` and the constructor's rows; `callArgs` for `class.new`,
  `class.call`, `class.call_stmt`, `mem.make`, `mem.new`); default names
  (`names.ts`, `DEFAULT_NAME_KINDS`, `scope.ts`); `DECLARING` in
  `services/symbols.ts`. A test checks that every block with a
  `symbol_decl` field has a default name, except anonymous ones.

## 3. Packages

### 3.1 P0: the contracts step

After W1 has merged. Like M3's W2 P0, it keeps the workspace and every
test green and leaves each package only its own files.

* **P0-R (Rust, size L):**
  * `b2c-catalog`: §2.1's schema with load checks and tests; every catalog
    entry of §1.2 to §1.6, written in full here (`catalog/core/classes.toml`
    and `memory.toml` new, in `definitions.rs`'s list; the changes to
    `types.toml`, `errors.toml`, `functions.toml`, `math.toml`, `logic.toml`,
    `files.toml`), so no package edits a catalog file; `PARAM_MODES` with
    `moved`; `Category::Memory`.
  * `b2c-ir`: §2.2's SAST, symbol kinds and `SymbolInfoKind`, `UserKind::Class`,
    `TypeFacts::bases` and `is_polymorphic`, `Access`, `PassMode::Moved`, the
    new spellings (`ThisMember`, `ClassQualified`), `init:` in `sig.rs`, and
    `object:`, `record`, `class`, `base` if W1 has not (§0).
  * `b2c-model`: clipboard version 3 (`load_clipboard`, the `refs` kinds).
  * `b2c-lang`: §1.8's constants and reference entries; §2.15's tables and
    stubs; the class frame in `scope.rs` (§2.3) and the class declarations in
    `declare_user_types`, with members resolving by name inside bodies (no
    spelling yet: L), so K1 can lower bodies; `Point` gains the class
    context, recorded for every member block (`query.rs`).
  * `b2c-codegen`: `cast.rs` and `emit.rs` print every C++ node of §2.11,
    tested on hand-built trees (`printer.rs` needs no change); §2.15's scan
    arms; the family stubs in `lower/`.
  * `b2c-core-wasm`: the scope index version 2 with its new fields (empty
    until L fills them), the clipboard's `declarations`.
  * The catalog snapshot cases' new files
    (`crates/b2c-build/tests/catalog_syntax_cases/classes.rs`, `memory.rs`),
    empty.
* **P0-T (TypeScript, size M):**
  * `catalog-gen` for the new shape, keys, field kind and category; the
    Memory category's colour and icon (`theme/categories.ts`) and its
    empty entry in `catalog/toolbox.toml`.
  * `packages/blockly-ext/src/`: `blocks/shape.ts` (the member shape),
    `blocks/mouth.ts` (from `namespace.ts`: both mouths), the connection
    checker's member rule, `blocks/gear.ts` (`conflicts`, `automatic`),
    `fields/` (`member_init`; anonymous declarations not drawn), the
    mutator foundations (`mutators/spec.ts`, `variadic.ts`, `register.ts`:
    the *groups* mutator, words hidden at count 0, two groups in one block,
    call arguments named by a constructor or method), `types/pattern.ts`
    (`init:`, per-part variables of repeated type fields), `services.ts`
    (`classMembers(blockId, classId)`, `constructors(classId)`,
    `classFacts(classId)`).
  * `packages/b2c-core-wasm/src/scopeIndex.ts` reads version 2, the class
    fields unused until L.
  * The TypeScript tables of §2.15; the *manual memory* checkbox on the
    project settings page; the `moved` mode in the inputs' mode menu.

### 3.2 The packages

Each package owns the files listed and writes nothing else, except
`catalog/toolbox.toml` at its anchors, its own lines in the matrix status
files (§3.3) and its new test files. A file listed for two packages is
edited in different rounds.

| Package | Builds | Owns | Size | Needs | Turns green |
| --- | --- | --- | --- | --- | --- |
| **P0-R, P0-T** | §2.1, §2.2, §2.15, the catalog | §3.1 | L, M | W1 merged | — |
| **K1, classes and members** | §1.2 (but bases, the virtual ticks, static and operators), §1.3, §1.6's `var.declare`, the getters in bodies, §2.7 (but the special members), `E0230` (own class), `E0232`, `E0233`, `E0308`'s const rules, `E0453`–`E0456`, `E0460`, `W0532`, `W0501`'s member form | `crates/b2c-lang/src/lower/classes.rs`; the class part of `lower/user_types.rs`; `lower/types.rs` (`type.field`, `type.set_field` on classes and pointers); `crates/b2c-codegen/src/lower/classes.rs`, `lower/typedefs.rs` (class printing, §2.10's in-class rule), the `->` choice in `lower/expr.rs`; `packages/blockly-ext/src/mutators/params.ts` (constructor inputs and rows), `fields/symbol-ref.ts` (member menus); `apps/desktop/src/editor/services/symbols.ts` (members, constructors), `toolbox/contents.ts` (*Your classes*); `apps/desktop/e2e/specs/flows/classes.e2e.ts`; `catalog_syntax_cases/classes.rs`; `bank_account.b2c` | XL | P0 | bank_account |
| **L, lookup in class scopes** | §2.4, §2.5 | `crates/b2c-lang/src/lower/lookup.rs`; `query.rs`; the `E0205` part of `lower/resolve.rs`; `crates/b2c-ir/src/spelling.rs`; `crates/b2c-codegen/src/lower/names.rs`; `crates/b2c-core-wasm/src/scope_index.rs`, `clipboard.rs` (binding), `packages/b2c-core-wasm/src/scopeIndex.ts`; the editor's paste binding (`apps/desktop/src/editor/clipboard/`); `crates/b2c-lang/tests/class_scopes.rs`, `crates/b2c-core-wasm/tests/scope_index.rs`'s class cases, `crates/b2c-build/tests/class_lookup.rs`, the class cases of `crates/b2c-build/tests/textbook_style.rs`; `apps/desktop/e2e/specs/flows/clipboard.e2e.ts`'s class cases | L | P0 | — (K2's hiding and K3's statics rely on it) |
| **M, memory and moves** | §1.5, §1.6's *moved* and pointer indexing, §2.9 | `crates/b2c-lang/src/lower/memory.rs`, `moves.rs` (new); `crates/b2c-codegen/src/lower/memory.rs`; `crates/b2c-build/tests/common/acceptance.rs` and `crates/b2c-build/tests/golden.rs` (the expected-diagnostics file); `apps/desktop/e2e/specs/flows/memory.e2e.ts`; `catalog_syntax_cases/memory.rs`; `linked_list.b2c`, `manual_memory.b2c` with its `expected_diagnostics.txt` | L | P0 (W1's pointer types) | linked_list, manual_memory |
| **K2, inheritance, polymorphism, exceptions** | §1.2's bases and virtual ticks, §1.4, §2.6, base rows, `E0230` through bases, `E0231`, `E0450`–`E0452`, `W0530`, `W0531`, `W0534`, `W0507` by hierarchy | `crates/b2c-lang/src/lower/inheritance.rs`, `lower/errors.rs`; `crates/b2c-codegen/src/lower/inheritance.rs`, `lower/errors.rs`; `packages/blockly-ext/src/fields/type.ts` (base and catch menus); `apps/desktop/e2e/specs/flows/inheritance.e2e.ts`; `catalog_syntax_cases/errors.rs`'s new cases; `shape_hierarchy.b2c`, `custom_exceptions.b2c` | L | K1, L; M for shape_hierarchy | custom_exceptions, shape_hierarchy |
| **K3, operators, static members, friends** | §1.2's operator, *when printed*, `STATIC`; §1.6's operator inputs and static calls; §2.8 | `crates/b2c-lang/src/lower/operators.rs`, the operator resolution in `lower/expr.rs` (its arm calls `operators.rs`); `crates/b2c-codegen/src/lower/operators.rs`; the static entries of `toolbox/contents.ts` (*Your functions*); `apps/desktop/e2e/specs/flows/operators.e2e.ts`; `vector2d.b2c` | M | K1, L | vector2d |
| **X, classes across modules** | §2.10 | `crates/b2c-lang/src/layout.rs`, `order.rs` (class nodes); `crates/b2c-codegen/src/emit.rs`'s out-of-line printing into the `.cpp`, `lower/mod.rs`'s print order; `apps/desktop/e2e/specs/flows/modules-classes.e2e.ts`; `modules_classes.b2c` | M | K1, K3 | modules_classes |
| **S, if-time and friendly messages** | §2.14 (must); §1.7's if-time items (class ⚙ special members, `NOEXCEPT`, `NODISCARD`, `DELETED`, the quick fixes) | `apps/desktop/src/features/build-run/friendly.ts`, `friendly.test.ts`, the fixture files; `crates/b2c-build/src/compile/friendly_fixtures.rs`; after K1 merged, its files for the special members | M | K2, K3 | — |

### 3.3 Shared files

* **Generated: regenerate, never hand-merge.** `packages/catalog-gen/catalog.json`,
  `packages/blockly-ext/src/generated/catalog.ts`, `docs/reference/blocks/`,
  the type and slot fixtures, `packages/ipc-types/src/generated/`, as
  [w2.md §3.3](../m3-contracts/w2.md#33-shared-files) says.
* **Snapshots.** Each catalog case has its own snapshot files; the
  integrator reviews new ones with `cargo insta review`.
* **`catalog/toolbox.toml`.** Each package edits only its anchors: K1 in
  *Types* after `type.set_field` (the class, the members it builds, *this
  object*, *call method*); K2 in *Errors* after `error.throw`; K3 in
  *Types* after K1's *when destroyed*; M in *Memory*.
* **`lower/expr.rs`** (b2c-lang): P0-R's arms call `classes.rs`,
  `operators.rs` and `memory.rs`; K3's operator resolution is the one
  function it owns there (`operator_on_class`), written in a round without
  K1.
* **Matrix status.** The package that turns a program green flips it in one
  commit: it moves the project to `examples/`, adds the run data (and
  `expected_diagnostics.txt` for `manual_memory`) to `tests/golden/<name>/`
  with `main.cpp` (and the other files of `modules_classes`), and edits its
  own line of `tests/matrix/status.toml`, its row's status in
  `tests/matrix/README.md`'s index, the program's README status sentence
  and its row of `examples/README.md`. Adjacent lines conflict, so this is
  the one hand merge: the integrator keeps both sides' lines and runs the
  matrix test.
* **P0 only:** `sast.rs`, `scope_info.rs`, `types.rs`'s class facts,
  `codes.rs`, `analyser.md`, the catalog TOML files, `definitions.rs`, the
  tables of §2.15, the mutator foundations, `gear.ts`, `mouth.ts`,
  `cast.rs`, `emit.rs` (until X), `scope.rs`. A package that needs a change
  there asks the integrator, who lands it on the base branch first.
* **Spec, CHANGELOG, contracts, other READMEs**: the docs step only. Each
  package ends its last commit message with a *Spec changes* list.

### 3.4 Order

| Round | Packages | Merge order | Why |
| --- | --- | --- | --- |
| R0 | P0-R, P0-T | P0-R, P0-T | every package builds on them |
| R1 | K1, L, M | K1, M, L | disjoint files; K1 needs only P0's plain member resolution, L works on P0's declarations with hand-built programs, M on W1's types. bank_account, linked_list and manual_memory turn green |
| R2 | K2, K3 | K2, K3 | both need K1's classes and L's spellings (hiding, `B::m`, `C::m`). custom_exceptions, shape_hierarchy (with M's *make*) and vector2d turn green |
| R3 | X, S | X, S | X needs K3's friends and statics out of line; S's friendly rules need the forms K2 and K3 print. modules_classes turns green |

Then the integration step (§5.3), the docs step (§6), the review with
lenses and adversarial verification, and the fixer, as in every wave. W3's
class forms (`->`, `this`, `dynamic_cast` in slots) start after R2 has
merged (M4 plan §4).

## 4. The matrix programs turning green

### 4.1 Writing a block project

As [w2.md §4.1](../m3-contracts/w2.md#41-writing-a-block-project), with
`tests/matrix/` in place of `tests/assignments/`, `--test matrix` in place
of `--test assignments`, `generator.catalog` `"1.4.0"`, and
`required_format_version` giving the version (W1's terms decide it). Each
project must build and run under C++17 and C++20 (the matrix test builds
the project's standard; the differential test of §5.2 the other one).

### 4.2 The seven

| Program | Package | Round | Notes |
| --- | --- | --- | --- |
| bank_account | K1 | R1 | — |
| linked_list | M | R1 | its `Node` is a struct with a unique pointer field (W1's type) |
| manual_memory | M | R1 | *manual memory* on; `expected_diagnostics.txt` holds `B2C-I0535` on its *new array of* and its *new* |
| custom_exceptions | K2 | R2 | — |
| shape_hierarchy | K2 | R2 | after M merged (*make unique*) |
| vector2d | K3 | R2 | — |
| modules_classes | X | R3 | three generated files, in `tests/golden/modules_classes/` |

After R3, the matrix test prints `M4 matrix: 7 of 21 green` plus what W1
turned green. Each green program's README gets its *Blocks* table brought
up to date in the docs step.

## 5. Tests and checks

### 5.1 Every package

As [w2.md §5.1](../m3-contracts/w2.md#51-every-package): `cargo fmt`,
`clippy` with the workspace lints, `cargo test --workspace`, `pnpm -r
typecheck lint test`, the docs checks, the WebAssembly size check
(M4-D6: each package reports its growth; the integrator compares the sum
with W0's estimate), and the package's E2E flows on Linux. Every new
diagnostic has a unit test for each form of its message.

### 5.2 Per package

* **P0-R.** Catalog load checks for each new key (a member outside a
  mouth is `E0604`; `anonymous` only on `symbol_decl`; `member_init` values;
  `conflicts` naming fields of the block; `requires.option`); every
  §2.11 C++ node printed from a hand-built tree in both standards
  (`crates/b2c-codegen/src/lower/w4_classes_tests.rs`); the scan arms;
  clipboard version 3 round trips and refusals; `SymbolInfo` JSON of each
  new kind; the scope index version 2 encoding.
* **P0-T.** The member shape's connections (a member into a class mouth,
  not into a namespace's or a body; a definition not into a class mouth);
  the popover's `conflicts` and `automatic`; the *groups* mutator (add,
  remove, words hidden at 0, two groups); catalog-gen for the new keys.
* **K1.** `crates/b2c-lang/tests/classes.rs`: declarations, access,
  const methods, `this object`, object creation by constructor, casts of
  arguments, `E0453`–`E0456`, `E0460`, `W0532`, `W0501` (input named like a
  field); codegen snapshots for every form of §2.11 that K1 builds, C++17
  and C++20 (`crates/b2c-build/tests/snapshots/classes__*.snap`); catalog
  cases for each block, built with every g++ (`catalog_syntax_cases/classes.rs`);
  `classes.e2e.ts`: build a class from the toolbox, add a field and a
  method, set an access, tick const, create an object and call it, run it;
  the round trip of `bank_account.b2c` in
  `apps/desktop/src/editor/sync/roundTrip.test.ts`.
* **L.** `crates/b2c-lang/tests/class_scopes.rs`: each row of §2.4's table,
  on objects and in bodies, with and without Textbook style and *use
  namespace* blocks, the standard-error base rule, the struct default value
  that was `E0205`; the scope query at every kind of position (inputs,
  rows, field defaults, static and const contexts, parked member blocks);
  the scope index property test over generated class programs; paste
  binding (own owner, another class, a derived class, an ambiguous member,
  a constructor); **the differential lookup test**
  (`crates/b2c-build/tests/class_lookup.rs`): a seeded generator writes
  about 300 class programs from a small pool of names (`count`, `max`,
  `size`, `value`, `area`) given to globals, functions, namespace members,
  fields, methods, static members, inputs and locals, with up to three
  levels of bases and two bases, and one reference site per program naming
  one entity; every entity returns or holds a distinct number, and the
  program prints what the reference reaches; each program is built with
  every g++ the CI has, C++17 and C++20, Textbook style off and on, and
  must print the number of the entity the analyser meant; **ADR-0006's case
  programs** for classes in `textbook_style.rs` (a global `max` called from
  a method of a class with a `max` member; a global `count` read in a class
  whose base has a private `count`; a user `size` function called from a
  class derived from a standard error; a hidden friend found by
  argument-dependent lookup).
* **M.** `crates/b2c-lang/tests/memory.rs`: each block's typing and
  C++; `W0504` on straight paths, branches, loops and after *set*; `W0533`;
  `E0459`; `E0457`; `E0458`; `W0515`'s walk (kept and freed; not freed on
  one path; returned; a field freed by the destructor); `I0535` per *new*;
  the expected-diagnostics file (exact match, a missing and an extra code,
  a program without the file); snapshots in both standards (the struct form
  of *make*); catalog cases; `memory.e2e.ts`: tick *manual memory* in the
  project settings, see *new* and *delete* appear in *Memory*, see the note
  on *new*, run.
* **K2.** `crates/b2c-lang/tests/inheritance.rs`: bases and their menus'
  rules, `E0231` (diamond through two bases), `E0420` (circle), effective
  access through private and protected inheritance, `E0230` for a base's
  private member, overriding (name, inputs, constness, result), `E0451`,
  `E0452`, `W0530`, `W0531`, abstract through two levels, `E0450` at each
  creating form, the automatic destructor (own virtual method, inherited
  one, base with a virtual destructor, own *when destroyed*), `W0534`,
  exception classes in *catch* and `W0507` by hierarchy, *throw (value)*;
  snapshots; `inheritance.e2e.ts`: a class that inherits, tick abstract and
  see the error on *new*, tick override, run the shapes program.
* **K3.** `crates/b2c-lang/tests/operators.rs`: each operator form and its
  input count, resolution on class values in blocks and slots, `E0302`,
  defaulted comparisons and `E0703` in C++17, static fields (the three
  forms) and methods (`E0233`, `E0232`, calls outside), *when printed* and
  printing a class, friends reading private fields; snapshots;
  `operators.e2e.ts`.
* **X.** Codegen snapshots of each shared-class part (the header, the
  out-of-line bodies, a friend, a static field, a class in a namespace, a
  contested class name with a trailing return type); property tests that a
  body edit of a shared class never changes its header and that each header
  compiles alone; `E0214` and `E0422` for classes; the declaration graph
  with bases across modules; `modules-classes.e2e.ts`: share a class, use
  it from another module, see the header tab.
* **S.** A friendly fixture case for each rule of §2.14, recorded with every
  GCC; `friendly.test.ts` cases; for the if-time items, their snapshots and
  `E0456` on copying a class ticked *can't be copied*.

### 5.3 The integration step

As in M3: the packages merged in §3.4's order on one branch; the generated
files regenerated; the `allow(dead_code)` of §1.8 removed; every matrix
program green that this contract lists; the golden examples of M3 unchanged
byte for byte (the only change is the struct-default case of §2.4, which no
example has); the full E2E suite on Linux and, through CI, on Windows; the
WebAssembly size against M4-D6's budget with the numbers, for the owner if
it does not hold.

## 6. Spec changes (the docs step)

* **03 §3.6:** members are symbols with their class as owner; a member
  hides a global in a member body, and a local hides a member (written
  `this->m`); default names `MyClass`, `field`, `myMethod`, `out`, `value`;
  `E0205` only for a hidden local or input.
* **03 §3.7:** the *In M4* notes: the class, member, object, Errors and
  Memory blocks and the count of blocks; the Memory category.
* **03 §3.7.7:** *moved* built, with `E0459`.
* **03 §3.7.9:** the class rows as §1.2 to §1.3 have them, each ⚙ tick,
  the operator list, *when printed*, *new … with* for classes by
  constructor, the direct initialisation of *create*, value-initialised
  fields, the access sections' order, the safety defaults' exact rule, the
  removal of the struct-default `E0205`; what is not offered (§1.7).
* **03 §3.7.11:** user exception classes in *catch*, *throw (value)*.
* **03 §3.7.12:** the Memory rows as §1.5 has them (with *set value at*,
  *plain pointer of*, *number of owners of*, *new array of*, *delete*'s
  form), `W0504`, `W0515`, `I0535`, the project option.
* **03 §3.10:** what a class written in Raw C++ is for (§1.7).
* **03 §3.12:** the rows this wave turns green; the Inheritance row says
  that virtual bases are written in Raw C++.
* **03 §3.13.3:** unchanged text, checked against the generated C++.
* **04:** the project settings page's *manual memory*; the class blocks'
  ⚙ popovers and their disabled ticks; the *Your classes* group.
* **05 §5.4:** a class's mouth `MEMBERS`; the anonymous constructor
  declaration; the `member_init` field's two value forms.
* **05 §5.12:** the `refs` kinds `class`, `method`, `constructor`, a
  member's qualified name, clipboard version 3.
* **06 §6.4:** the SAST's class items and nodes (§2.2).
* **06 §6.5:** the class frame, the scope query in class scopes, the scope
  index version 2.
* **06 §6.6:** operators on class values; the lints of §1.8; `W0504` and
  `W0515` built.
* **06 §6.7:** classes in the declaration graph, §2.10's in-class rule, the
  header split's class row.
* **06 §6.14:** the *In M4* paragraph: the class part of the lookup model
  built (§2.4), `E0205` narrowed; §6.14.13's new tests.
* **07 §7.5.3:** the friendly rules of §2.14.
* **`docs/reference/diagnostics/analyser.md`:** the entries (P0 and the
  packages); **`tests/matrix/README.md`, `examples/README.md`:** the
  expected-diagnostics file.
* **ADR-0019:** its M4 part done, pointing to §2.10.

## 7. Risks

* **Lookup mistakes that compile.** A wrong plain spelling can call another
  function silently. The differential test (§5.2 L) checks each reference
  against g++'s own lookup, and ADR-0006's cases run again; a mismatch found
  in review becomes a fixed case of the generator.
* **The WebAssembly budget** (M4-D6, about 143 KB left). The class
  analysis adds lowering, lookup and checks; W0 measures an estimate, every
  package reports its growth, and the size check runs on every push. If it
  does not hold, the owner decides with the numbers.
* **W1's types.** M and K2 need W1's pointer, reference and smart-pointer
  types and its conversion rule (§0); a difference found at P0 is settled
  before packages start.
* **Two catalog shapes in Blockly.** The member shape and a second mouth
  reuse the namespace's Zelos subclass; Blockly 13 (M4-D7) may move it. The
  E2E and visual tests cover both mouths, and ADR-0014's seam list is
  checked.
* **g++'s special-member rules.** Declaring any special member changes
  which others C++ writes; §2.7's rule is exact and tested on every g++,
  and the special members are if-time.
* **`-Wshadow` and course code.** An input named like a field is common
  in course code and draws `W0501`; under *strict* warnings g++ fails the
  build on it. The warning's quick fix (S) renames the input.
* **The expected-diagnostics file** could hide a regression. It lists codes
  by block, compared exactly, and only `manual_memory` has one.

## 8. For the owner to confirm

ADR-0020's five points, with the recommendations as written there, and two
of this contract:

1. *Manual memory*'s note per use, counted in `manual_memory`'s run data
   (ADR-0020 point 1). Recommended.
2. The constructor's anonymous `symbol_decl`, no format change (point 2).
   Recommended.
3. Fields without a default value value-initialised, `int balance{};`
   (point 3). Recommended.
4. Base initialisers as rows of *when created with* (point 4). Recommended.
5. No virtual bases; inheriting one class twice is `E0231` (point 5).
   Recommended.
6. The three Memory blocks 03 §3.7.12 does not list (*set value at*,
   *plain pointer of*, *number of owners of*) and *new array of*, so that
   `linked_list` and `manual_memory` need no pack. Recommended; the
   alternative waits for W4's generic member block.
7. The class ⚙'s copy and move members (03 §3.7.9) are if-time in W2,
   moving to M5 without sign-off if the budget is spent (M4-D10), since no
   matrix program needs them. Recommended; the alternative makes them
   must-have in K1.
