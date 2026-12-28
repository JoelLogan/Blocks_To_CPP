# M3 contracts: R13, expression slots

Typing into value slots, *Expand into blocks* and *Collapse to text*, and
Quick Insert's statement parsing with the Rust parser
([03 §3.4](../../spec/03-block-language.md#34-expression-slots),
[§3.14](../../spec/03-block-language.md#314-quick-insert-type-to-block)).
The roadmap lists them in M3 ([10 §10.1](../../spec/10-roadmap.md#101-milestones):
*Expression slots and Quick Insert*), and so do 03 §3.4's *In M2*
paragraph and [04 §4.13](../../spec/04-user-interface.md#413-what-the-m2-editor-includes)'s
M3 row. Wave W4 did not build them: decision W4E-4
([w4-editor-tools.md §10](w4-editor-tools.md#10-decisions-for-the-owner))
left the slots read-only and Quick Insert reading a fixed set of one-liners
in TypeScript. The owner decided on 2026-12-21 to build them in M3 now
([next steps §3.10](../next-steps.md#310-what-remains-of-m3)), which
supersedes W4E-4. Written on 2026-12-21 from `475e9ac` on
`ccr-01f82d9b-v70u20`. Status: decided (§11) and built (§12); where the
two differ, §12 says what was built.

## 1. Scope

### 1.1 In R13

1. **Typing in slots** (03 §3.4): every value and boolean input that holds
   tokens takes typed text, lexed into the stored token list with names
   resolved to symbol IDs, parsed by the Rust parser, shown with syntax
   colouring, errors underlined with the message in the tooltip and in
   Problems, stored as a draft (`"draft": true`) while it does not parse.
2. ***Expand into blocks*** **and** ***Collapse to text*** (03 §3.4): a
   slot's parsed expression becomes nested blocks, and a block subtree that
   slot syntax can express becomes a slot, each one undo step.
3. **Quick Insert's statement parsing with the Rust parser** (03 §3.14
   items 2 and 3): every row of its table, loops with a counter, *for each*,
   calls and member calls included, and the explanation of why a line does
   not parse, with the same messages as the slots.
4. **The grammar forms and number forms that "come with typing in slots
   (M3)"** (03 §3.4, [08 §8.4.4](../../spec/08-security.md#844-numbers)),
   as far as M3's types and blocks reach (§2.5 says which and why).
5. **Squiggles under slot tokens** (04 §4.4's row *On an expression slot*,
   and its note that they "come with expression slots in M3"), and one
   quick fix for a misspelt name in a slot (§2.2).

### 1.2 Not in R13

* ***Insert as Raw C++*** (03 §3.14 item 3, §3.10's last bullet): Raw C++
  blocks are M4's ([10 §10.1](../../spec/10-roadmap.md#101-milestones) M4:
  *Library-pack system …, generic member block, Raw C++ blocks*; 04 §4.13's
  M4 row: *Raw C++ blocks and the Contains Raw C++ (n) indicator*; the
  Raw category is gated *advanced*, AWAITED M4, in
  w4-editor-tools.md §2.1). 04 §4.13 rules out UI that leads nowhere, so
  Quick Insert shows no disabled *Insert as Raw C++*: it explains the
  failure and keeps the search results (§2.4). 03 §3.14's *In M3*
  paragraph, which lists it with "the core's parser", is corrected (§10).
* **Slot forms whose meaning is M4's** (§2.5): `->`, unary `*` and `&`,
  `this`, `nullptr`, `const_cast`, `dynamic_cast` and template arguments
  (pointers, classes and templates are M4), `<=>` (decision EXP-5), and
  library members beyond the M3 blocks' (the generic member block and the
  `std` pack are M4).
* **Number suffixes as types** (EXP-6): no M3 type is `unsigned`, `long`,
  `float` or `std::size_t`, so a suffix is read and explained, not built.
* **Library packs' names** (M4): "a name declared by a loaded library pack"
  (03 §3.4) means the core catalog's names in M3 (§2.1).
* *Change level…*, per-code *Learn more* pages, rename (`F2`) and the
  module's Find: M5, unchanged.

## 2. Design

### 2.0 What exists

**Rust, the parser and the lowering** (`crates/b2c-lang`).

* `src/parser.rs` (791 lines): `parse(tokens, draft) -> Result<Syntax,
  ParseError>`, precedence climbing over the token list, *M1 subset*:

  ```ebnf
  expr    = logical_or [ "?" expr ":" expr ] ;
  ... equality, relational, additive, multiplicative as in 03 §3.4 ...
  unary   = ( "!" | "not" | "-" | "+" ) unary | primary ;
  primary = num | str | chr | "true" | "false" | ref [ call_args ] | "(" expr ")" ;
  ```

  Limits from `b2c-model::limits`: `MAX_EXPR_TOKENS` 512 and
  `MAX_EXPR_DEPTH` 64, for both the parser's nesting and the tree's
  operator levels. A `text` token or `draft: true` stops before parsing
  (`TextToken`, `Draft`). Fifteen `ParseErrorKind`s, among them
  `UnsupportedOp` and `UnsupportedKeyword`.
* `src/lower/expr.rs`: `slot()` parses and lowers a slot, records its type
  for the editor (`slot_types`, slots.md §3), and `report_parse_error`
  writes the messages: `B2C-E0440` (syntax), `E0441` (draft or text),
  `E0442` (too long), `E0443` (too deep); numbers are checked by
  `signed_number` with `NumLit` (`B2C-E0310`, a leading sign applied as a
  unary operator), names by `variable` and `resolve_function` (`E0201`,
  `E0203`), and every node keeps its token range (`Part::Tokens { input,
  start, end }`), so a diagnostic points at tokens.
* `b2c-ir/src/sast.rs`: `UnaryOp` is `Neg`, `Plus`, `Not`; `BinaryOp` the
  thirteen of the M1 grammar; the compound assignment has the bitwise
  operators (`BitAnd` … `Shr`, *change*'s advanced options) but no
  expression does. The expression kinds that the blocks lower to already
  exist: `Item` (with `checked`), `Size`, `IsEmpty`, `Contains`, `Next`,
  `ListOf`, `Field`, `Enumerator`, `Letter`, `TextLength`, `TextCall`,
  `ToNumber`, `AsText`, `Convert`, `MathCall`.
* `b2c-ir/src/text.rs`: `NumLit::parse(text, NumType)` takes decimal
  digits with fraction and exponent, `0x` and `0b`, and `'` separators; no
  suffix, no octal (a leading zero is refused). `NumType` is `Int`,
  `LongLong`, `Double`; `Type` has no unsigned, `long` or `float`.

**The format** (`b2c-model`): `Token` (`document.rs:580`) has the seven
kinds `num str chr ref op kw text`; `ExprInput { expr, draft }` exists and
is read, written and round-tripped (`tests/props.rs` generates drafts). A
`ref` holds a project ID only. So drafts need no format change.

**The core's exports** (`crates/b2c-core-wasm/src/lib.rs`,
`packages/b2c-core-wasm`): `version`, `load`, `canonical`, `update`,
`scope_index`, `conversion_table` and the clipboard pair
(`clipboard_make`, `paste_prepare`, with R11's hand-written readers in
`args.rs` over `b2c-model`'s strict parser, `json.rs`). None parses a
slot on its own; the parser runs only inside `update`. The module is
1,898,253 bytes of a 1,950,000-byte budget (`scripts/build.mjs`
`SIZE_BUDGET_BYTES`, ADR-0003 and ADR-0010 as amended): 51,747 bytes left.

**The frontend's read-only slots** (`packages/blockly-ext/src/shadows/`):
the internal shadow types of 03 §3.4's *In M2*: `b2c.expr.num`, `.str`,
`.chr`, `.kw` (editable one-token literals), `.ref` (a dropdown of the
symbols in scope) and `.tokens` (anything else and every draft: read-only
text from `tokensDisplay`, tokens kept unchanged, tooltip capped at 400
characters). `tokens.ts` checks token JSON (`isTokenJson`, `TOKEN_KINDS`,
`MAX_EXPR_TOKENS`), `state.ts` makes and reads the shadows
(`exprShadowState`, `readExprShadow`) and marks a token range
(`setTokenHighlight`, used by `icons/parts.ts` for a diagnostic's part).

**Quick Insert** (`apps/desktop/src/editor/quick-insert/`): `parseLine.ts`
(390 lines, pure TypeScript) reads `int|double|bool|char|string|auto x [=
…]`, `x = …`, `x op= …`, `x++`, `x--`, `print …`, `cout << …`, `repeat`,
`while`, `if`, `return [x]`, `break`, `continue`; a value becomes slot
tokens (numbers, quoted text and characters, `true`/`false`, operators,
names of the variables in scope). `insert.ts` places the block (one undo
step), `QuickInsert.tsx` is the combobox, and the search index is
`editor/search/`.

**Symbols** (`apps/desktop/src/editor/services/symbols.ts`, the scope
index of [worker.md §4](worker.md#4-the-scope-index)):
`SymbolProvider.symbolsAt(blockId, input)` answers synchronously with the
`SymbolInfo`s visible at a block or input (variables, parameters,
functions, types, and each struct's fields and enum's enumerators, with
`kind`, `type`, `owner`, `parent`, `params`, `returns`), and `nameOf(id)`.

**Grammar forms today and what "comes with typing in slots".** Of 03
§3.4's EBNF, the parser accepts `conditional`, `logical_or`/`and` (with
`or`, `and`), `equality`, `relational`, `additive`, `multiplicative`, the
unary `! not - +`, calls of a function `ref`, parentheses, the literals and
`true`/`false`. It does not accept `bit_or`, `bit_xor`, `bit_and`, `shift`,
`<=>`, unary `~ * &`, postfix `[ ]`, `.`, `->`, calls on a member,
`qualified_name` beyond a `ref`, `template_args`, `cast_keyword`,
`brace_list`, `this`, `nullptr`. Of 08 §8.4.4's numbers it lacks the
suffixes `u l ll z f` and octal "with an explicit dropdown".

### 2.1 Text to tokens: the lexer

**Where it runs: TypeScript, in the editor** (decision EXP-1). The lexer
turns text into the stored token list; the Rust parser then checks every
token and builds the tree, as it does for a file. 03 §3.4 asks that typed
text be *parsed* by the Rust parser, and 08 §8.4.5 that it be "tokenised
by our lexer and parsed by our grammar"; the trust boundary is the parser
and the lowering, which check every token whatever wrote it (a file, the
clipboard, the lexer). A TypeScript lexer costs no WebAssembly bytes, runs
synchronously on every keystroke for the colouring, and needs no scope
list sent across: the symbols in scope are already in the editor. A Rust
lexer (8–12 KB with its reader for the scope list, §5) would have to be
fed the same scope answer and would still need a second call per
keystroke.

**`packages/blockly-ext/src/slots/lex.ts`**, pure:

```ts
export interface LexScope {
  /** The symbols visible at the slot (`SymbolProvider.symbolsAt(block, input)`). */
  readonly symbols: readonly SymbolInfo[];
  /** Whether unqualified standard names are visible (Textbook style, or `use namespace std` here). */
  readonly stdVisible: boolean;
}
export interface Lexed {
  readonly tokens: TokenJson[];
  /** Per token, its character range in the text (for colouring and squiggles). */
  readonly spans: readonly (readonly [number, number])[];
  /** True when a token is `text` (unknown name, unterminated literal, stray character). */
  readonly draft: boolean;
}
export function lexSlot(text: string, scope: LexScope, mode: 'slot' | 'line'): Lexed;
```

Rules (normative for both callers):

* **Length.** At most 2,000 characters and 512 tokens
  (`MAX_EXPR_TOKENS`); past either, the rest is one `text` token and the
  slot is a draft (the analysis says `E0442`).
* **Names.** `^[A-Za-z][A-Za-z0-9_]{0,63}$` (08 §8.4.1); joined with `::`
  into one qualified name before lookup. Resolution is strict (03 §3.4):
  a name becomes `{"ref": id}` only for a symbol in `scope.symbols` with
  that name (a qualified name by its namespaces, `parent`; an enumerator as
  `Color::red`, or plain where C++ allows); a name with no symbol becomes
  a library `kw` when it is in the closed table below, else `{"text":
  name}` and the slot is a draft. A plain name is looked up as C++ would
  (06 §6.14.11, §12 R13g): a local first, then the namespaces around the
  slot from the innermost out, then the global namespace with the
  nominated user namespaces and the table's `std::` name where `stdVisible`;
  several candidates where lookup stops keep it `text` (`B2C-E0216`). A
  name after `.` is a member: a `ref` to the
  field of that name of the struct the left operand has (worked out from the
  `SymbolInfo` types of a chain of names, fields, `[ ]` and calls;
  `owner` picks the field), a member of the closed table, or `text`.
  `true`, `false` and the M3 cast keyword `static_cast` are `kw`; so are
  the built-in type names `int double bool char` inside a cast's `< >`
  and `std::string` (one `kw`, written `string` where `stdVisible`). Every
  other C++ keyword is a `kw` too, so the parser can explain it (§2.5).
* **The library table** (`slots/library.ts`, written by hand with the C++
  names of the M3 blocks, each entry naming the catalog block that writes
  the same C++, which a test checks against the generated catalog, §12
  R13a; a test holds it equal to the Rust table of §2.5, `library.rs`):
  free functions `std::sqrt cbrt exp log log10 sin cos tan
  asin acos atan abs floor ceil round pow atan2 hypot min max clamp
  to_string stoi stod`, members `size length empty at front top contains
  substr`. A library name is stored as one `kw` with its qualified C++
  spelling (`{"kw": "std::sqrt"}`); typed unqualified, it is found only
  where `stdVisible` holds, as C++'s lookup would (decision EXP-4).
* **Literals.** Numbers: the C++ pp-number shape (digits, `'`, `.`, an
  exponent with its sign, `0x`/`0b`, a suffix) as one `num`, checked later
  by `NumLit` (`E0310`). Text `"…"` and characters `'…'` with the escapes
  `\n \t \\ \" \'`: the token holds the value, unescaped. An unknown
  escape, `\r` (a project file holds no carriage return, 05 §5.6; §12
  R13a), `\0` (NUL is refused, 08 §8.4.2), a raw newline or an
  unterminated literal makes the rest of the literal one `text` token. Raw strings, prefixes (`u8"`, `L'`) and
  user-defined literals are `text`.
* **Operators.** The longest match among 03 §3.4's operators and
  punctuation; in the `line` mode also `= += -= *= /= %= &= |= ^= <<= >>=
  ++ -- ; { }` and `:` of a range-for (§2.4). In the `slot` mode, the
  statement operators are still `op` tokens, so the parser explains them
  (*Assignment is a statement: use a set block*), not the lexer.
* **Not tokens.** Whitespace is not stored; the field shows the tokens as
  `tokensDisplay` spaces them (decision EXP-12). `//` and `/*` start a
  `text` token to the end (*Comments can't go in a slot*). A character
  `sanitizeFieldText` refuses (NUL, C0 controls but tab) is refused at the
  input, as in every text field; a bidi or format character outside a
  literal is a `text` token, shown as its placeholder (04 §4.3).
* **Draft.** `draft` is set when a `text` token was made, or when the
  core's `slot_parse` (§2.2) refuses the token list (decision EXP-3).

### 2.2 The slot editor

**One editable shadow, with today's looks kept** (decision EXP-2). The
read-only `b2c.expr.tokens` shadow becomes editable with a new field,
`B2cExprField` (`packages/blockly-ext/src/fields/expr.ts`, on
`text-input-base.ts`). The one-token shadows keep their look and their
quick editors, and open the expression editor when the user types
something they cannot hold:

* `b2c.expr.num`, `.str`, `.chr`: their field's editor *is* the
  expression editor, seeded with the literal as the slot shows it (`5`,
  `"hi"`, `'a'`); text that lexes to one literal of the same kind keeps
  the shadow's type; anything else turns it into `b2c.expr.tokens`.
* `b2c.expr.ref` and `.kw`: the dropdown keeps its symbols and gains a
  first item *Type an expression…*; a printable key while the shadow is
  the keyboard cursor's opens the editor with that key typed.
* `exprShadowState` picks the shadow type from the tokens, as now, so a
  file's slot looks the same until it is edited.

**Editing.** The editor is an `<input type="text">` (as Blockly's text
fields) over a mirror `div` that holds the coloured tokens
(`aria-hidden`), so caret, selection, IME and the clipboard are the
browser's. Each input event lexes (§2.1) with the scope at the slot
(`symbolsAt(block, input)`), recolours, and sets the shadow's tokens and
`draft` as the field's value, so the preview runs on the debounced
pipeline and the analysis checks the slot as the user types (03 §3.4:
"type-checked as you type"). Enter, Tab or a click elsewhere ends the
edit; Escape restores the tokens the edit began with. The edit is one undo
step from opening to closing (one event group, as Blockly's text fields),
and an edit that ends with the tokens unchanged makes none.

**Colouring.** One CSS class per token kind and, for a `ref`, per symbol
kind: `b2c-tok-num`, `-str` (and `-chr`), `-var`, `-fn`, `-type`,
`-field`, `-enum`, `-lib`, `-op`, `-kw`, `-text` (draft, dotted underline).
The colours are theme tokens in `theme/themes.ts` for Light and Dark, each
at 4.5:1 or more on the slot's background (a test computes the ratios,
04 §4.8), and colour is never the only cue: errors are underlined and
named in the tooltip and Problems.

**Errors.** The field draws a wavy underline under the characters of each
token range that a diagnostic of the block names (`Part::Tokens`, the
spans of §2.1); the slot's tooltip lists their messages (the first one
first, capped at the shadow's 400 characters), and the Problems row is the
analysis's, unchanged. While the analysis has not answered for the text
shown, `slot_parse`'s message (below) is shown instead, so a syntax error
is underlined at once. `setTokenHighlight` keeps marking the range a
Problems row points at.

**`slot_parse`, a new core export** (on the main instance, synchronously,
like `canonical`; no document needed): it reads `{"tokens": [...],
"names": [...]}` (`names`: each `ref` token's display name, in token
order, for the messages) with the strict parser and an R11-style reader,
runs `parser::parse`, and answers

```ts
export type SlotParse =
  | { readonly ok: true; readonly tree: SlotNode }
  | { readonly ok: false; readonly code: string; readonly start: number; readonly end: number; readonly message: string };
export interface SlotNode {
  /** num str chr bool ref call unary binary cond index member method cast list lib */
  readonly k: string;
  /** The operator, the cast's type tokens' range, or the library name. */
  readonly op?: string;
  readonly start: number;
  readonly end: number;
  readonly kids?: readonly SlotNode[];
}
```

The messages are `report_parse_error`'s, moved into one function both
callers use (`b2c-lang/src/slot_messages.rs`), so the slot, Problems and
Quick Insert say the same words (03 §3.14). A draft is parsed too: its
first problem is reported at its tokens with that problem's code, and a
draft that parses is `E0441` over the whole slot (decision EXP-3).

**The quick fix** (04 §4.4, §4.13's note): a `text` token whose name is
within two edits of one symbol in scope (an edit distance in
`editor/slots/quickFix.ts`) offers
*Use `total`* in the Problems row and the block's menu, one undo step;
none is offered when two names are as close.

**Keyboard and screen readers** (04 §4.7, §4.8). The keyboard cursor
reaches a slot's shadow as any field's; Enter opens the editor (a printable
key too, above); the context-menu key opens the block's menu with
*Expand into blocks* (§2.3). The input is labelled *Expression for A in
“add”* (the input's label and the block's friendly name, as the Problems
path names it), has `aria-invalid` when the slot has an error and
`aria-describedby` pointing to its first message, and the announcer says
*Expression has an error: …* once per new message, not per keystroke.
Both label modes show slot text as C++, since slot text is C++ (03 §3.4).

### 2.3 *Expand into blocks* and *Collapse to text*

Both in `apps/desktop/src/editor/slots/expand.ts` and `collapse.ts`,
registered as context-menu items by `slots/plugin.ts`; each is one undo
step (one event group), keeps the keyboard cursor on the result and
announces it (*Expanded into 4 blocks*, *Collapsed to text*).

**Expand** is offered on a shadow whose slot is not a draft, parses
(`slot_parse`), and whose root node has a block. It builds the tree
`slot_parse` gave, node by node:

| Node | Block |
| --- | --- |
| `num`, `-num` | *number* (`math.number`), the text as stored |
| `str`, `chr` | `text.literal`, `text.char` |
| `bool` | `logic.boolean` |
| `ref` of a variable or parameter | `var.get` |
| `ref` of an enumerator | `type.enum_value` |
| `call` of a function | `func.call` |
| `+ - * / %` | `math.arithmetic`, or `text.join` for `+` when both operands are text (by literal kind or `SymbolInfo` type) |
| `< <= > >= == !=` | `math.compare` |
| `&& and`, `\|\| or` | `logic.operation` |
| `! not` | `logic.not` |
| `?:` | `logic.ternary` |
| `x[i]`, `x.at(i)` with a variable `x` | `coll.item` (`CHECKED` false for `[ ]`, true for `.at`), `text.letter` for text |
| `x.size()`, `.length()`, `.empty()` with a variable `x` | `coll.length` / `text.length`, `coll.is_empty` |
| `o.f` | `type.field` |
| `static_cast<T>(v)` | `math.convert` |
| `{a, b}` | `coll.list_of` |
| `std::sqrt(x)` and the library calls of §2.1 | `math.fn`, `math.abs`, `math.minmax`, `math.fn_two`, `math.clamp`, `text.as_text`, `text.to_number` |

A node with no block (a bitwise or shift operator, unary `-` or `~` on a
non-literal, a call on a non-variable) stays as tokens in its parent's
input: its range of the slot's tokens, with outer parentheses removed. The
new blocks are built through the catalog's presets (`toolbox/presets.ts`)
with new IDs; the input's shadow goes back to the catalog default under the
new block, as for any block dropped there. Blocks the mode's gate hides
from the toolbox may be made (as a file may hold them); they show normally.

**Collapse** is offered on a value block when its whole subtree is
expressible: every block in it is one of the table's, with its fields
mapping to a node (a *join* of text only; *item of* on a list, deque, map
or text; *convert* to `int`, `double`, `char` or `bool`), every input of it
holds a block of the table or a slot that is not a draft, and no block in
it has a comment, is disabled, or has a ⚙ setting other than the default
(decision EXP-11). It writes the tokens of the subtree into the parent's
input as a slot, with the parentheses precedence needs and no others, and
deletes the subtree's blocks.

**Round trip.** (1) *Collapse* then *Expand* gives the same block tree,
fields and slot contents, with new IDs. (2) *Expand* then *Collapse* gives
the slot's tokens without redundant parentheses and with `&&`, `||`, `!`
for `and`, `or`, `not` (decision EXP-12). (3) Either way the generated C++
of the module is unchanged, byte for byte, but for an expression whose
parentheses changed nothing (the printer parenthesises from the tree), and
the diagnostics are the same up to their parts.

### 2.4 Quick Insert's statement parsing

**`quick_line`, a new core export** (main instance, synchronous, no
document): the line lexed in the `line` mode (§2.1) with the scope at the
insertion point, its names, and the label mode, read as `slot_parse`'s
request. A new module, `crates/b2c-lang/src/line.rs`, parses one
statement over the token list and calls `parser.rs` for every expression
in it, so a line's expression errors are the slot's errors, word for word.
It answers `{ok: true, stmt}` with the statement's kind and the token
ranges of its parts (each later stored as a slot as it is), or `{ok:
false, start, end, message}`. A new name (`int total = 5`) is a `text`
token in a declaring position; `line.rs` checks it with `Ident::new` and
the analyser's rule for declared names. A type is read by a small grammar
over `kw` and `ref` tokens (`int`, `std::vector<int>`, `vector<int>` where
`std` is visible, `map<string, vector<Student>>`, a struct or enum `ref`)
and answered as the type term the type field stores (05 §5.4), written by
the core's type writer.

Every row of 03 §3.14's table, with the block each gives:

| Typed | Block | Notes |
| --- | --- | --- |
| `int x = 5`, `std::vector<int> v`, `auto x = y + 1` | `var.declare` | any M3 type of the picker; `const` sets the constant tick |
| `x = y + 1`, `p.x = 3`, `v[i] = 3` | `var.set`, `type.set_field`, `coll.set_item` | the last two beyond the table (EXP-8) |
| `x += 2`, `x -= 2`, `*=`, `/=`, `%=`; `&= \|= ^= <<= >>=` | `var.change` with its option | the bitwise ones only when the gate offers them (*Show advanced blocks*) |
| `x++`, `++x`, `x--`, `--x` | `var.change` by 1 | |
| `print "hi", x`; `cout << "hi" << x << endl` | `io.print` with its items | `endl` or a final `"\n"` sets *new line* |
| `if x > 3`, `while running`, `repeat 10` | `control.if`, `control.while`, `control.repeat` | parentheses around the condition and a final `{` are accepted (EXP-8); the keyboard cursor goes into the body |
| `for i = 0 to 10`, `for (int i = 0; i < n; ++i)` | `control.for_range` | `<` is *to*, `<=` *through*, `i >= 0; --i` *down to*; `i += k` is the step; any other loop header is explained |
| `for (auto& p : players)`, `for (const auto& p : players)`, `for (auto p : players)`, `for p in players` | `coll.for_each` | *editable*, *read-only*, *copy*; `for p in` gives *read-only* (the block's default); a map gives `coll.for_each_pair` for `auto& [k, v]` |
| `return x`, `return`, `break`, `continue` | `func.return`, `control.break`, `control.continue` | |
| `greet("Ada", 3)` | `func.call_stmt` | arguments as slots |
| `v.push_back(3)`, `v.clear()` and the other member calls the collection statement blocks write | `coll.add`, `coll.clear`, `coll.remove_at`, `coll.remove_value`, `coll.remove_next`, `coll.sort` | by the block's C++ form; another member is explained (*No block calls `v.reserve`; the generic member block comes with library packs*) |

A trailing `;` is accepted everywhere. The popup shows, above the search
results, the block the line gives (*Insert: create int total = 5*) or the
reason it gives none, with the offending part marked in the typed text and
the message read by the screen reader (`aria-describedby`); the search
results stay, so Enter on a result inserts it. Nothing typed is kept as
code: the block comes from the catalog's presets, its fields from the
answer, its slots from the line's tokens (03 §3.14, 08 §8.4.5). The block
is placed and announced as `insert.ts` does now. `parseLine.ts` and its
TypeScript tokenizer are removed; its tests are kept against `quick_line`.

### 2.5 The remaining grammar and number forms

M3's forms, in `parser.rs`, `lower/expr.rs` and the code generator, each
lowered to the SAST and printed from it (decision EXP-5):

* **Bitwise and shifts**: `| ^ & << >>` with 03 §3.4's precedence, unary
  `~`, on integers only (`E0302` otherwise). New `BinaryOp::{BitOr,
  BitXor, BitAnd, Shl, Shr}` and `UnaryOp::BitNot`; constant folding
  checks a shift by a negative amount or by 32 or more and a shifted
  value that overflows (`E0517`, 06 §6.6), as C++20 defines them. Offered
  in every mode: a slot takes C++ as typed; the gate hides only the
  advanced blocks.
* **`[ ]` and `.at( )`** on a list, deque, map or text: `Item` with
  `checked` false and true, `Letter` for text, as *item of* prints them.
* **`.` on a struct value**: `Field`; a member that the left operand's
  struct does not have is a new `B2C-E0444` (*Point has no field `z`*).
* **Member calls of the closed table** (§2.1): `.size()`, `.length()` →
  `Size`, `TextLength` (typed `int`, printed `static_cast<int>(…)` as
  *length of*, decision EXP-7); `.empty()` → `IsEmpty`; `.front()`,
  `.top()` → `Next`; `.contains(x)` → `Contains` (C++20, with its
  fallback); `.substr(a, n)` → `TextCall::Part`. A member call outside
  the table is `B2C-E0445` (*`reserve` can't be used in a slot yet; the
  generic member block comes with library packs*).
* **Library calls** by their `kw`: `MathCall`, `AsText` (`std::to_string`),
  `ToNumber` (`std::stoi`, `std::stod`), with the checks their blocks have.
* **`static_cast<T>(v)`** with `T` one of `int double char bool`:
  `Convert`; another type is `E0301`'s message for *convert*.
* **Brace lists** `{a, b, c}` where the expected type is a list, deque or
  set: `ListOf`; elsewhere `E0315` (no place type).
* **`::`**: the lexer folds a qualified name into one token, so a slot
  never holds `::`; an `op` `::` in a file is `E0440` (*write the name as
  one*). Template arguments on a name are M4's.
* **Explained, not built** (`E0440` with a message per form, from 03
  §3.4's *Deliberately not accepted* and the M4 list): assignment and
  compound assignment, `++`/`--`, `,`, `new`/`delete`, lambdas, `sizeof`,
  `reinterpret_cast`, `;`, `{ }` braces, `->`, unary `*`/`&`, `this`,
  `nullptr`, `const_cast`, `dynamic_cast`, `<=>` (EXP-5).

**Numbers** (08 §8.4.4). `NumLit`'s grammar gains the suffixes `u`, `l`,
`ll` and `z` (C++23) and their combinations (`ul`, `ull`, `uz`; either
case, but not `lL`), read and checked, then refused with `E0310` and a message that names the type C++
would make and the type to use (*`5u` is an unsigned number, which
Blocks2Cpp doesn't have yet: write 5*), because no M3 type is unsigned,
`long`, `float` or `std::size_t` (decision EXP-6); `f` likewise (*a
`float`; write 2.5 for a `double`*). Octal "with an explicit dropdown"
has no dropdown in M3 (*number* has only `VALUE`); a typed leading zero
stays `E0310` (*C++ reads 017 as octal; write 15 or 0b1111*).

### 2.6 Format version and migration (05 §5.7)

None. No key and no token kind is added: library names and members are
`kw` values, and new `op` and `kw` values are what 03 §3.4 already allows
("values are checked when the slot is parsed, not when the file loads").
A file saved with a bitwise operator or a library call opens in an earlier
M3 build and reports `E0440` there, which 03 §3.4 intends; `draft` was
read and written since M2. `formatVersion` stays 2, the clipboard format
(05 §5.12) carries slots as it does, and the catalog's version does not
change (no block changes). A new token kind, rejected in EXP-4, would have
needed version 3 and moved `project.lints` to 4.

### 2.7 Security (08 §8.4)

* **Re-printed, never copied.** Typed text reaches the file only as
  tokens, and the C++ only through the SAST and its encoders: `StrLit` and
  `CharLit` for literals (bidi, Cf and controls escaped), `NumLit` for
  numbers (normalised), the symbol table's checked identifiers for `ref`,
  the closed tables for `kw` and `op` (parser and library table). A `text`
  token never reaches the C++: a slot that holds one is a draft, an error,
  and a build stops on errors.
* **No smuggling.** Names resolve strictly (an unknown name is a draft);
  member names are checked against the left operand's struct or the closed
  table; a library `kw` outside the table is `E0440`; the lexer cannot make
  an `op` outside the operator list. Whatever the lexer does, the parser
  and the lowering check the token list as they check a file's, so the
  lexer is no trust boundary (08 §8.4.5's correction, §10).
* **Bounds.** 2,000 characters and 512 tokens per slot, 200 characters per
  Quick Insert line (`MAX_LINE_CHARS`), depth 64; the core's readers bound
  their input before parsing (256 KiB) and never echo what failed the ID
  rules, as R11's.
* **Fuzzing and properties.** `fuzz/fuzz_targets/slot_parse.rs` and
  `quick_line.rs` over the exports' JSON (`fuzz/b2c.dict` gains the
  operators and the library names); proptest: any token list parses or
  fails without panicking within the depth limit, and every accepted tree
  prints to C++ that `g++ -fsyntax-only` accepts under each supported
  standard (the existing compile harness).
* **Quick Insert** keeps no text and never inserts Raw C++ (M4).

## 3. Files

### 3.1 New (owned)

* `packages/blockly-ext/src/slots/` (`lex.ts`, `library.ts` written by
  hand and checked against the catalog, `spans.ts`, tests), `src/fields/expr.ts` and its test.
* `apps/desktop/src/editor/slots/` (`plugin.ts`, `expand.ts`,
  `collapse.ts`, `mapping.ts`, `quickFix.ts`, tests).
* `crates/b2c-lang/src/line.rs`, `src/slot_messages.rs`;
  `crates/b2c-core-wasm/src/slot.rs` (the two exports' readers and
  writers); tests `crates/b2c-lang/tests/slot_forms.rs`, `line.rs`.
* `fuzz/fuzz_targets/slot_parse.rs`, `quick_line.rs`.
* `apps/desktop/e2e/specs/flows/expr-slots.e2e.ts`.
* This contract.

### 3.2 Changed

* `crates/b2c-lang`: `parser.rs` (the forms of §2.5), `lower/expr.rs`
  (lowering them; messages moved), `codes.rs` (`E0444`, `E0445`),
  `consts.rs` (folding the bitwise operators).
* `crates/b2c-ir`: `sast.rs` (`BinaryOp`, `UnaryOp`), `text.rs` (suffixes
  read and refused). `crates/b2c-codegen`: `printer.rs` (precedence of the
  new operators). `crates/b2c-model/src/document.rs`: `Token`'s doc
  comments.
* `crates/b2c-core-wasm/src/lib.rs` (two exports);
  `packages/b2c-core-wasm`: `scripts/build.mjs` (`EXPECTED_EXPORTS`,
  `EXPORTED_FUNCTIONS`), `src/glue.d.ts`, `src/core.ts`, `src/api.ts`
  (`SlotParse`, `SlotNode`, `QuickLine`).
* `packages/blockly-ext`: `shadows/` (the editable shadow, the field on
  the one-token shadows), `theme/themes.ts` (token colours), `blocks/css.ts`,
  `index.ts`.
* `apps/desktop/src/editor/quick-insert/` (`parseLine.ts` removed,
  `QuickInsert.tsx`, `insert.ts`), `diagnostics/` (squiggles from token
  parts), `quick-fixes/` (registers *Use …*), `EditorWorkspace.tsx` and
  `app/editorPlugins.ts` (the slots plugin).
* `catalog/` is not changed. `docs/spec/` is the coordinator's (§10).

## 4. IPC and project format

No IPC: both exports run in the webview's core, the main instance, like
`canonical`; the worker loads the same module and does not call them. No
project format change (§2.6). No new dependency: property tests in Vitest
use the seeded generator the tests already have, not a new library.

## 5. WebAssembly size

Estimates from the module's growth for comparable work (the ⚙ popover
+3,228 bytes, the unchecked `[]` +4,158, *format … with* +6,060, R11's
hand-written readers against +80 KB with `serde` derives), after
`wasm-opt -Oz`:

| Piece | Estimate (bytes) |
| --- | --- |
| R13a: `slot_parse` (reader, tree writer, shared messages) | 4,000–7,000 |
| R13b, R13c: the field, *Expand*, *Collapse* (TypeScript) | 0 |
| R13e: bitwise and shifts (SAST, typing, folding, printing) | 6,000–9,000 |
| R13e: `[ ]`, `.`, member and library calls, casts, brace lists | 10,000–17,000 |
| R13e: number suffixes read and explained | 2,000–4,000 |
| R13d: `quick_line` (statement grammar, type grammar, writer) | 10,000–16,000 |
| **Total, lexer in TypeScript** | **32,000–53,000** |
| A Rust lexer instead (EXP-1's alternative) | +8,000–12,000 |

With the lexer in TypeScript the low end fits with ~20 KB to spare and the
high end is ~1 KB over the 51,747 bytes left; with a Rust lexer it does
not fit. So (decision EXP-9): each package measures the module and records
it; **R13s, a saving step**, runs before R13d if the core is over
1,915,000 bytes after R13e (leaving under 35 KB for R13d and later work).
It takes the cheapest items of the ledger in next-steps §3.10 item 4: the
stable sort's copies (~153 KB of shallow bytes, many from collecting into a
`BTreeMap` or `BTreeSet`: `sort_unstable` where keys are unique, and
building sorted `Vec`s), then small `BTreeMap`s of the lowering turned into
sorted `Vec`s (`BTreeMap` code for ~150 key and value types, ~335 KB),
aiming at 30 KB with the generated C++ and every snapshot unchanged. The
budget stays 1,950,000.

## 6. Accessibility, platforms, performance

* **Accessibility**: §2.2's keys, labels and announcements; Quick
  Insert's combobox as built (W4) with the answer row described; the
  menu items reachable from the keyboard; axe on the field and the popup;
  token colours checked in both themes.
* **Windows**: nothing system-specific; IME composition is the input's
  (the lexer runs on `input` events after `compositionend`).
* **Performance** (reported, not gated, as the owner chose for R10–R12):
  a keystroke lexes and recolours in under 4 ms at 2,000 characters;
  `slot_parse` and `quick_line` take under 2 ms at 512 tokens in Node;
  *Expand* and *Collapse* of a 64-node expression are one event group
  under N12's 100 ms; a new benchmark `webview.slot-typing-1000.max-task`
  types a 40-character expression into a slot at the end of `main` in the
  1,000-block module and reports the longest task per keystroke (the
  preview stays debounced).

## 7. Packages

One agent each, in this order; R13c and R13d may run side by side after
R13e (their files do not overlap). Each package's commit carries its tests,
which fail first, and records the module's size.

| Package | What | Files (owned) | Size |
| --- | --- | --- | --- |
| R13a | The lexer and `slot_parse` | `blockly-ext/src/slots/` (`lex.ts`, `library.ts`, `spans.ts`); `b2c-lang/src/slot_messages.rs`; `b2c-core-wasm/src/slot.rs`, `lib.rs`; the package's glue, `build.mjs`, `api.ts`; `fuzz/fuzz_targets/slot_parse.rs` | M: ~900 lines TS and Rust with tests; +4–7 KB |
| R13b | The slot editor | `blockly-ext/src/fields/expr.ts`, `shadows/`, `theme/themes.ts`, `blocks/css.ts`; `apps/desktop/src/editor/diagnostics/` (squiggles), `editor/slots/quickFix.ts`, `quick-fixes/`; `e2e/specs/flows/expr-slots.e2e.ts` (first part) | L: ~1,200 lines; 0 KB |
| R13e | The grammar and number forms | `b2c-lang` `parser.rs`, `lower/expr.rs`, `codes.rs`, `consts.rs`, `tests/slot_forms.rs`; `b2c-ir` `sast.rs`, `text.rs`; `b2c-codegen/src/printer.rs`; `lex.ts`'s operators and table | L: ~1,300 lines; +18–30 KB |
| R13s | The saving step, if §5's trigger holds | the files the ledger names; no behaviour change | M; −30 KB aimed |
| R13c | *Expand* and *Collapse* | `apps/desktop/src/editor/slots/` (`plugin.ts`, `expand.ts`, `collapse.ts`, `mapping.ts`); `app/editorPlugins.ts`; the flow's second part | M: ~800 lines; 0 KB |
| R13d | Quick Insert's statements | `b2c-lang/src/line.rs`, `tests/line.rs`; `b2c-core-wasm/src/slot.rs` (`quick_line`); `fuzz/fuzz_targets/quick_line.rs`; `editor/quick-insert/` | L: ~1,100 lines; +10–16 KB |
| R13f | The spec sections (§10) and the record | `docs/spec/` (the coordinator's), this contract's §12, next-steps §3.10 | S |

**Acceptance criteria and tests, per package.**

* **R13a.** Vitest: every token kind, escape, number shape, qualified
  name, member, enumerator, unknown name (a `text` token and `draft`), the
  length and token limits, invisible characters; a seeded property test:
  for random valid token lists, `lexSlot(tokensDisplay(t))` gives `t`
  again, and random strings never throw and give at most 512 tokens. Rust:
  `slot_parse` on every `ParseErrorKind`, its message equal to the
  analysis's for the same tokens (one test over all kinds); proptest
  (no panic, depth bounded); the fuzz target; the export lists in step.
  Met when 03 §3.4's "typed text is parsed by our own expression parser
  (Rust, also running as WASM in the editor)" holds through `slot_parse`
  and the stored form is 03 §3.4's token list, refs by ID.
* **R13b.** Vitest in happy-dom: the field's keys (Enter, Escape, Tab, a
  printable key on a ref shadow), one undo step per edit, the classes per
  token, the squiggle under a diagnostic's token range, the tooltip, ARIA
  and announcements, axe; a contrast test of the token colours. E2E (the
  default size, 1024 × 768, 800 × 560): type `score * 2 + bonus` into a
  *print*'s slot, the C++ panel shows `std::cout << score * 2 + bonus`;
  type `scroe * 2`, the slot is underlined, Problems lists `B2C-E0441`,
  *Use `score`* fixes it; one `Ctrl+Z` takes each edit away; save and
  reopen keeps a draft's text. Visual diff: the scenes that show a
  several-token slot change colour (the run names them; the coordinator
  rebaselines). Met when 03 §3.4's slot paragraph and 04 §4.4's *On an
  expression slot* row hold.
* **R13e.** Rust, per form: parse, lower, type, print, and compile with
  every installed g++ (the codegen harness), each error code and message;
  folding of shifts; the suffix messages; the golden C++ of the examples
  and every snapshot unchanged; the TypeScript and Rust library tables
  equal. Met when every form of §2.5 is accepted or explained as listed.
* **R13s.** The module's size before and after; every Rust test, snapshot
  and golden file unchanged.
* **R13c.** Vitest: each row of §2.3's table both ways; a node with no
  block left as tokens; Collapse not offered for each excluded case; one
  undo step; the round-trip property over random expressible trees
  (structure equal after Collapse then Expand; the real core's generated
  C++ equal before and after, in Node). E2E: *Expand* on `a * (b + 1)`
  gives two blocks, *Collapse* gives `a * (b + 1)` back, the C++ panel is
  unchanged throughout. Met when 03 §3.4's *Expand / collapse* paragraph
  holds.
* **R13d.** Rust: every row of §2.4's table, each refusal and its
  message, the type grammar, a new name's check; proptest and the fuzz
  target. Vitest: each answer built into its block with the right fields
  and slots; the explanation row; `parseLine.test.ts`'s cases passing
  against `quick_line`. E2E: `for (int i = 0; i < 10; ++i)` gives *for i
  from 0 to 10* with the cursor in its body; `v.push_back(3)` gives *add 3
  to v*; `x = = 1` explains itself and keeps the search results. Met when
  03 §3.14 items 2 and 3 (without *Insert as Raw C++*) and "Quick Insert
  uses the same Rust parser as expression slots" hold.

## 8. Coordination

* `apps/desktop/src/editor/quick-insert/` and `quick-fixes/` are W4's
  (built); this replaces W4E-4 and `parseLine.ts`. `editor/diagnostics/`
  and `blockly-ext/src/shadows/` are shared: R13b changes the shadows'
  editors and adds the squiggles, not their state format.
* The render patch (M3-2) changes Blockly's rendering: if it lands first,
  R13b's field draws within it; neither depends on the other.
* `slots/library.ts` is written by hand and checked against the
  generated catalog (§12 R13a); the catalog itself is not changed.

## 9. Not changed

The preview worker's protocol (the new exports are the main instance's),
the scope index, the clipboard arguments, the type picker, toolbox search,
and the gating table (no block is added).

## 10. Spec sections to change (`docs/spec/` is the coordinator's)

* **03 §3.4**: where the lexer runs (the editor) and that the parser
  checks every token; a qualified name is one token (a `ref`, or a `kw`
  for a library name), and a library member is a `kw`; the M3 forms of
  §2.5 and the M4 ones; what `draft` means (EXP-3) and that a draft's
  first problem is reported at its tokens; spacing is not stored; the
  *In M2* paragraph replaced by the slots as built.
* **03 §3.10**, last bullet, and **03 §3.14**'s *In M3* paragraph:
  *Insert as Raw C++* comes with Raw C++ in M4, not with "the core's
  parser"; the statement rows as built (EXP-8).
* **08 §8.4.4**: the suffixes are read and refused until their types
  exist (EXP-6); octal "with an explicit dropdown" has no dropdown yet.
  **08 §8.4.5**: the editor's lexer is no trust boundary.
* **04 §4.4**: the slot quick fix *Use …*; **04 §4.7, §4.8**: Enter on a
  slot, the field's labels.
* **06**'s diagnostic tables: `B2C-E0444`, `B2C-E0445`.
* **10 §10.1** M3: what landed.

## 11. Decisions for the owner

**Decided on 2026-12-21:** the owner accepted every recommendation below
(EXP-1 to EXP-13) as written. The forms EXP-5 leaves to M4 (`->`, unary
`*` and `&`, `this`, `nullptr`, template arguments, `<=>`), the number
suffixes' types (EXP-6) and *Insert as Raw C++* (EXP-10) go into the
roadmap's M4 list, each with its reason, in R13f.

| ID | Question | Recommendation |
| --- | --- | --- |
| EXP-1 | Where text is lexed into tokens | In TypeScript in the editor (`slots/lex.ts`), with the Rust parser checking every token, as for a file: 0 bytes, synchronous colouring, and 03 §3.4's "parsed by our own expression parser (Rust …)" holds. The alternative, a Rust lexer, costs 8–12 KB and does not fit §5 |
| EXP-2 | How the slot field meets today's shadows | Keep the one-token shadows' look and quick editors; their editor is the expression editor, the ref dropdown gains *Type an expression…*, and the read-only shadow becomes editable. The alternative, one expression field everywhere, changes every canvas scene |
| EXP-3 | When a slot is a draft | Whenever the committed text does not parse (a `text` token, or `slot_parse` refuses it); the analysis parses drafts too and reports the first problem at its tokens, and `E0441` over the slot only for a draft that parses |
| EXP-4 | How library names and members are stored | As one `kw` with the qualified C++ name from a closed table (`{"kw": "std::sqrt"}`, `{"kw": "size"}` after `.`), no new token kind and no format version; unqualified only where `std` is visible. A new kind would need format version 3 |
| EXP-5 | Which grammar forms are M3's | Bitwise, shifts and `~`; `[ ]` and `.at`; `.` on structs; the closed member and library calls; `static_cast` to the four basic types; brace lists. M4: `->`, unary `*`/`&`, `this`, `nullptr`, `const_cast`, `dynamic_cast`, template arguments, and `<=>`, whose `std::strong_ordering` no M3 block reads |
| EXP-6 | Number suffixes | Read and checked per 08 §8.4.4, then refused with `E0310` naming the type to use, until `unsigned`, `long`, `float` and `std::size_t` exist; a leading zero stays refused (no octal dropdown) |
| EXP-7 | The type of `v.size()` | `int`, printed `static_cast<int>(v.size())` as *length of* prints it, since the IR has no `std::size_t` |
| EXP-8 | How lenient Quick Insert is | Accept a trailing `;`, a final `{`, parentheses around a condition, `++x`, and `p.x = …` / `v[i] = …` (*set field*, *set item*) beyond the table |
| EXP-9 | The WebAssembly budget | Keep 1,950,000; measure per package; run R13s (sort copies and small `BTreeMap`s, ~30 KB) before R13d if the core is over 1,915,000 bytes after R13e. Not raising the budget first |
| EXP-10 | *Insert as Raw C++* | M4, with Raw C++ (10 §10.1, 04 §4.13); M3 shows no entry for it |
| EXP-11 | When *Collapse* is offered | Only for a subtree that loses nothing: no comment, disabled block or non-default ⚙ in it, and every block in §2.3's table |
| EXP-12 | What the round trip normalises | Spacing (never stored), redundant parentheses, and `and`/`or`/`not` written as `&&`/`\|\|`/`!` after *Expand* and *Collapse*; the generated C++ is unchanged |
| EXP-13 | Slot quick fixes | One: *Use `name`* for a name within two edits of exactly one symbol in scope |

## 12. Status

Agreed, 2026-12-21: the owner decided §11 as recommended.

* **R13a, the lexer and `slot_parse`: done on 2026-12-21** (`0136cfc`,
  `93f2c51`). The core is 1,904,076 bytes after wasm-opt -Oz (1,898,253
  before, +5,823; gzip -9 715,162), within §5's estimate. Lexing 2,000
  characters takes about 0.24 ms in Node and `slot_parse` of 511 tokens
  about 0.41 ms (reported, not gated). As built, beyond or short of §2:
  * `slot_parse` also reads `"draft"` (absent: `false`), so a draft's
    `B2C-E0441` can be asked; the tree nests two JSON levels per node, up
    to 131, which JavaScript reads and `serde_json` only without its
    default limit of 128 (the tests and the fuzz target lift it).
  * `\r` is not an escape the lexer accepts: a project file holds no
    carriage return (05 §5.6), so `"a\r"` is a `text` token, like `\0`.
  * `SymbolInfo` does not say which namespace a definition is in, so
    `LexScope` takes an optional `namespaceOf`; without it a name qualified
    by a user namespace (`geo::area`, `::count`) is `text`. R13b passes it
    from the workspace or asks for the scope query to carry it.
  * `slots/library.ts` is written by hand, each entry naming the catalog
    block (and option) that writes the same C++, which a test checks
    against the generated catalog; it is not generated by `catalog-gen`
    (§3.1, §8). The test that holds it equal to the Rust table comes with
    that table (R13e).
  * `spans.ts` gives `slotText`, the editable text of stored tokens with
    each token's range (escapes written, an enumerator as `Color::red`),
    and `tokenRangeSpan` for a diagnostic's token range.
  * The fuzz target uses `fuzz/b2c.dict`, which gained the request keys,
    the operators and the library names; CI's fuzz job runs it with no
    seeds.
* **R13b, the slot editor: done on 2026-12-21** (`27738fc`). No Rust: the
  core is unchanged by it (1,905,852 bytes after wasm-opt -Oz with
  `748b7e9`'s standard names). As built, beyond or short of §2:
  * After an edit a slot shows the shadow a project file with its tokens
    would show (`exprShadowState`): `"hi"` typed into a number slot gives
    the text shadow and a several-token slot edited to `5` the number
    shadow, not the several-token shadow §2.2 names. A reference or
    keyword slot shows the several-token shadow while its editor is open.
  * A number slot keeps a typed signed number as one `num` (`-1`), as its
    number field did (03 §3.4: a `num` may start with one sign).
  * A printable key opens the editor except the editor's one-key
    shortcuts (`M` moves the block a slot is in, `T` opens the toolbox),
    which keep their meaning there; Enter opens the editor.
  * A slot that holds one text or character literal opens with the
    characters inside its quotes selected, and a printable key that opens it
    types there, so typing `Hello` into `"hi"` gives `"Hello"` (added on
    2026-12-22 after the guessing-game exit test typed the words without
    quotes and got a draft; `getting-started.md` says so).
  * While the editor is open the slot's live tokens are what the canvas
    reads (`readExprShadow`), with an event Blockly does not record for
    undo; the commit is one `SlotEditEvent` in the editor's event group.
  * The slot is white in both themes, as Zelos draws every editable field,
    so the Dark token colours are the Light ones (each at 4.5:1 or more).
  * The squiggles are drawn by blockly-ext's `icons/parts.ts` (every token
    range of a slot, its messages in the tooltip), not in
    `editor/diagnostics/`; the app's half is `editor/services/slots.ts`
    (`slot_parse`, `std`, namespaces, label, announcements) and
    `editor/slots/quickFix.ts`.
  * The quick fix reads *Use “score”*, quoted as the other fixes are.
  * A problem is announced when typing pauses (700 ms), once per message.
  * The context-menu key's *Expand into blocks* is R13c's; the benchmark
    `webview.slot-typing-1000.max-task` of §6 is not built.
* **R13e, the grammar and number forms: done on 2026-12-22** (`41bbaf7`,
  `46f7a2a`, `821077c`, `4ad68a6`, `9768b4f`, `b453140`, `5d33828`). The
  core is 1,930,263 bytes after wasm-opt -Oz (1,905,852 before, +24,411),
  over EXP-9's trigger of 1,915,000, so R13s runs before R13d; it passed
  1,915,000 with the postfix forms (1,919,185). The benchmark
  `webview.slot-typing-1000.max-task` of §6, assigned to R13e by the
  coordinator, gave medians of 1,027.5 and 1,025 ms per keystroke in two
  runs here (reported, not gated); the preview's spans are ~77 ms of it,
  the rest Blockly re-rendering `main`, as for a paste. As built, beyond
  or short of §2.5:
  * The Rust table is `b2c-lang/src/library.rs`; a test there reads
    `slots/library.ts` and holds the two equal, name for name.
  * The bitwise operators and shifts take `int` and `char`; a `bool` is
    `B2C-E0302` too. The checks know the project's standard: a shift by a
    negative amount or by 32 or more is `B2C-E0517` in both; a negative
    number shifted left, or a result beyond 32 bits, only in C++17 (C++20
    defines both, and g++ warns about the first under C++17). The printer
    parenthesises every operand of a bitwise operator that is another
    operator, as `-Wparentheses` asks.
  * `s[i]` on text is *letter of*, written `s.at(i)`; `m[k]` on a map is
    written `m.at(k)`, as *item of* writes it. `std::to_string` is *as
    text* and written as it writes it (`b2c::to_text(d)` for a `double`).
  * `s.empty()` on text and `v.front()` on a list are refused (no block
    writes them); the message names what to use.
  * A brace list is taken where C++ takes one: a whole slot, a call's
    argument, an item of a list; elsewhere it is `B2C-E0440`. A slot that
    starts with `{` is put off as a place-typed block is, so `create`,
    `set`, `return`, calls and *add* give it their type.
  * The suffix message for a leading zero is the existing one ("Write
    `17`, not `017`").
  * `slot_parse`'s tree has the kinds `index`, `member`, `method` (`op`
    the member), `lib` (`op` the function), `cast` (`op` the type) and
    `list`.
* **R13s, the saving step: done on 2026-12-22** (`66adad6`, `33656a7`).
  The core is 1,764,929 bytes after wasm-opt -Oz (1,930,263 before,
  -165,334; gzip -9 684,320, from 726,234), well under the 1,900,000 aimed
  at, with the budget unchanged at 1,950,000. Every Rust test, snapshot
  and golden C++ file is unchanged. Each step, measured with
  `pnpm wasm:build`:

  | Step | Commit | Bytes after wasm-opt -Oz | Change |
  | --- | --- | --- | --- |
  | Before (R13e) | `33a5f12` | 1,930,263 | |
  | `collect()` into a `BTreeSet` or `BTreeMap` inserts one item at a time (66 places) | `66adad6` | 1,779,850 | -150,413 |
  | One copy of each sort comparator | `33656a7` | 1,767,776 | -12,074 |
  | The unstable sort for seven sorts of unique elements | `33656a7` | 1,764,929 | -2,847 |

  As built:
  * `collect()` into a `BTreeSet` or `BTreeMap` sorts the items with the
    stable sort and bulk-builds the tree, a copy of both for each element
    type, inlined into the callers. `b2c-ir`'s `CollectBTree`
    (`collect_set`, `collect_map`) inserts the items one at a time, as
    `Extend` does; the 66 such collects of the core crates (found in their
    MIR) use it. The set or map is the same; only which of several equal
    keys is kept differs (the first, not the last), and every key type
    collected is a string, number, ID, `StdNamespace`, `Header`,
    `TypeVar`, a tuple with a derived order or a reference to one, whose
    equal values cannot be told apart.
  * The sorts of top-level blocks by ID (seven copies, four of them from
    the generic `walk::document`) call `Block::sort_by_id`; the namespace
    and symbol-record sorts with the same comparator share a function. The
    comparators are unchanged and the sorts stay stable.
  * Seven sorts use `sort_unstable`, each with a comment saying why no two
    of its elements are equal (disjoint components, entries of a set or
    keys of a map, an index in each entry), so the order is the stable
    sort's.
  * A twiggy build with names: the stable sort's copies fell from
    ~175 KB to ~49 KB (the unstable sort's grew from ~19 KB to ~38 KB),
    and `BTreeMap` and `BTreeSet` code from ~335 KB to ~275 KB.
  * Not done, because not needed: the lowering's small `BTreeMap`s as
    sorted `Vec`s, and the unstable sort for the sorts whose elements are
    unique only by what their callers pass (the scope index's lists, the
    directives' blocks, a module's includes, the JSON parser's offsets,
    the printer's ranges, `main`'s functions). They stay in the ledger
    (next-steps §3.10 item 4).
* **R13c, *Expand into blocks* and *Collapse to text*: done on 2026-12-22**
  (TypeScript only: the core is unchanged). `editor/slots/mapping.ts` holds
  §2.3's table both ways over project data (`slot_parse`'s tree to a
  `BdmBlock` tree, a `BdmBlock` subtree to tokens), `expand.ts` and
  `collapse.ts` put the result on the canvas as one event group, `plugin.ts`
  registers the two block-menu items and the slot's menu key, and
  `app/editorPlugins.ts` attaches it after the quick fixes. As built, beyond
  or short of §2.3:
  * **Leaves stay slots.** Inside an expanded tree a literal, a signed number
    and a variable stay the one-token slot of their input (an editable literal
    or a variable menu), so *Expand* on `a * (b + 1)` gives two blocks, as
    §7's E2E says; only a whole slot that is one of them becomes its block
    (`5` gives *number*). The menu offers *Expand* on every slot whose root
    has a block, a one-token slot included.
  * **Which slot.** Blockly gives a shadow's right click to its block, so
    *Expand into blocks* is an item of the menu of the block the slot is in,
    acting on the slot right-clicked. From the keyboard, Blockly's block-menu
    key (`Ctrl+Enter`; the app has no other context-menu key on the canvas)
    on a slot or its field opens that same menu for that slot, with its first
    item highlighted; on any other block it stays Blockly's own.
  * **Collapse is checked by Expand** (EXP-11): besides the excluded cases
    (a comment, a disabled block, a non-default ⚙ setting, a block outside the
    table, a draft or a slot that does not parse), it is offered only when
    *Expand* of the tokens written gives the same expression. That excludes a
    *join* with a number, `bool` or character part (C++'s `+` does not convert
    them), arithmetic on text, *item of* on text or a set, and *convert* to
    `char` or `bool`; a collapsed block is excluded too (its `collapsed` would
    be lost). No block of the table has a ⚙ setting, so that check is the
    catalog's `popover` fields, tested on *create*.
  * **Enum values are expanded, not collapsed.** The core refuses an
    enumerator `ref` in a slot (`B2C-E0207`, *use the enum value block*), so
    `C::red` typed in a slot expands into *enum value* (fixing that error) but
    an *enum value* block is never collapsed.
  * ***convert* goes to `int` or `double`**: the block's `TO` offers only
    those, so a slot's `static_cast<char>` or `<bool>` has no block and stays
    as tokens.
  * **Chains.** `a && b && c` and `s + t + u` (text) expand into one variadic
    block; a *join*, *and* or *or* first in another of its kind collapses in
    parentheses (`(s + t) + u`), so *Expand* keeps both blocks. `+` with one
    text operand and one that is not (a character) has no block.
  * **Round trip (1)** holds for trees whose leaves are slots (the trees
    *Expand* builds); a nested one-token block (*number*, a variable) comes
    back as its slot, and a slot holding `b + 1` comes back as its block.
  * **Round trip (3), two differences of the core**, both of C++ text, not
    meaning, and both in Rust outside R13c's files: (a) a *join* whose first
    part is not a `std::string` object (quoted text, a field, *as text*) and
    whose second is writes `std::string("Hi ") + name`, the slot
    `"Hi " + name` (`b2c-codegen`'s `join` converts its first part, `+` only
    when neither side is an object); (b) a library call's slot form warns
    `B2C-W0510` about a division of whole numbers in an argument
    (`std::max(a / 2, 1)`), the block does not. Both are offered and listed
    here; §11 has no decision on them (see the R13c report). **Fixed by
    R13q** (below): both forms now print the same C++ and report the same
    diagnostics, and the property compares them for every tree.
  * The new blocks are built as project data by the loader's builder
    (`sync/bdmToWorkspace.ts`'s `buildBlockTree`, as a paste is) rather than
    `toolbox/presets.ts`: the same catalog blocks and defaults, with new
    `blk_` IDs, and a `BlockCreate` and a connection that undo and redo. The
    input's shadow goes back to the catalog default under them through a
    recorded `SlotShadowEvent` (in `expand.ts`), so one undo puts the slot
    back and redo the blocks.
  * Tests, all with the real core's `slot_parse`: `mapping` through
    `expand.test.ts` (54: every row, leaves, no-block nodes, not offered, IDs,
    undo and redo, the default shadow, focus and announcement),
    `collapse.test.ts` (53: every row, parentheses, each exclusion, undo and
    redo, focus and announcement), `roundTrip.test.ts` (5; 160 random trees
    with the real core's analysis: the same tree after *Collapse* then
    *Expand*, the same C++ and diagnostics but for the two differences; and
    *Expand* then *Collapse* normalising `and`, `not` and parentheses), and
    `plugin.test.ts` (6: the right click, `Ctrl+Enter`, choosing each item
    from the keyboard, registration, axe on the menu without Blockly's own
    `aria-selected` on `menuitem`); `app/features.test.ts` lists the plugin.
    The E2E flow's second part, at the default size and 800 × 560: *Expand* on
    `a * (b + 1)` from the menu a right click on the slot opens gives two
    blocks, *Collapse* from the block's menu opened by `Ctrl+Enter` gives the
    tokens back, one `Ctrl+Z` each, and the C++ stays the same. Both items are
    chosen with the arrow keys and Enter: Blockly's menu takes a click only
    from the pointer that opened it, and the test driver's clicks come from a
    new one.
* **R13d, Quick Insert's statements: done on 2026-12-23** (`008ae44`,
  `868af09`, `f814a5f`). The core is 1,794,334 bytes after wasm-opt -Oz
  (1,764,929 before, +29,405; gzip -9 696,110), over §5's estimate of
  10–16 KB and within the budget of 1,950,000 (155,666 bytes left): most
  of it is `line.rs`'s one statement function, with every form inlined
  (~16 KB of code before wasm-opt), and the ~45 explanations (~5 KB of
  data); keeping the 17 small helpers out of line saved ~2.5 KB.
  `quick_line` reads a line of 512 tokens in about 1 ms in Node (reported,
  not gated). As built, beyond or short of §2.4:
  * **The request** is `{tokens, names, std}`, read by `slot_parse`'s
    reader (now shared, its refusals unchanged): `std` says whether
    unqualified standard names are visible where the block goes (the slot
    services' answer), which the type grammar and the sorts need. It takes
    no label mode: the answer row's text (*Insert “create total”*, as W4's)
    is the editor's, built from the block and the names it answers.
  * **The answer** is the block itself: `{ok: true, stmt: {block, fields?,
    refs?, declare?, slots?, extra?}}`, the catalog block, its dropdown,
    checkbox and type values, the token index of each reference field's
    `ref`, each new name, each slot as a token range, and the count of a
    repeated input; a refusal carries a code as `slot_parse`'s does. No new
    code: a statement of another shape is `B2C-E0440`, an unknown name
    `B2C-E0441`, a new name the analysis refuses `B2C-E0220` with its words
    (`checked_name`, moved out of the lowering's `ident`, its messages
    unchanged), and a member call no block makes `B2C-E0445`.
  * **What the editor checks** (`quick-insert/line.ts`), which the core
    cannot know: that a reference names the right kind of symbol (a value
    to set, change or go through, a function to call, a field, a struct or
    enum as a type: *`area` is a function, not a variable.*); that the
    mode offers the block, its dropdown options and its type (*change*'s
    bitwise forms need *Show advanced blocks*, with `gateText`'s message);
    that a count is within the catalog's (*print* takes 32 items); and
    `s += "!"` on a text variable is *change … add to the end*, as C++'s
    `+=` on a `std::string`.
  * **Words.** `cout`, `cerr` and `endl` are read with or without `std::`,
    as W4's reader did (they name no symbol the block keeps), and
    `std::cerr` gives *print … to the error stream*. A type's library names
    (`vector`, `string`) and a sort's (`sort`, `ranges::sort`) are read
    unqualified only where `std` is visible, as C++ looks them up; else the
    message says to write `std::vector` or use the namespace. So
    `string name` needs `std` visible, and `int 9lives = 1`, which W4 let
    through to the block, is now explained, as §2.4 asks.
  * **Loops.** Besides the table's forms: `for i from 0 to 10` (the
    block's own words), `through`, `down to` and `step k`; `for each x in
    list`; W4's `repeat 3 times`. A counting loop's counter is an `int` and
    the same name in all three parts; a limit that C++ reads otherwise
    (`i < n && running`) is explained unless it is in brackets. A for-each
    loop names its item with `auto` (`for (int x : v)` is explained: the
    block has no type), `const auto x` is explained, and the map form takes
    `auto& [k, v]` or `const auto& [k, v]` over a map variable (*for each
    key … value …*'s map is a reference field).
  * **Collection calls.** `push_back`, `push` and `insert` give *add* (the
    three the block writes, by type), `erase(x)` *remove … from*, `pop()`
    *remove next from* and `clear()` *clear*. *remove item at* is
    `v.erase(v.begin() + i)`, its helper's own C++ (the block writes
    `b2c::remove_at`, a name the user cannot use), and *sort* is
    `std::ranges::sort(v)` or `std::sort(v.begin(), v.end())`, with
    `std::greater{}` (or `<>()`, `<int>()`) for *largest first*. A member
    of the slot table (`v.size()`) is a value, explained as one.
  * **Set item.** `v[i] = …` gives *set item* with *checked* off and
    `v.at(i) = …` with it on, as R13c's *Expand* reads `[ ]`; the advanced
    ⚙ field is not gated, as in R13c.
  * **The answer row.** A line that looks like a statement (an operator
    of one, or a statement's word followed by more) and gives no block is
    shown above the results, the typed text with its part marked (a wavy
    underline, colour not the only cue) and the message, which is the box's
    `aria-describedby`; a search such as `print` or `sqrt` shows only
    results. The keyboard cursor goes into the body of an inserted *if* or
    loop (the new block is rendered at once so its connection can take the
    focus). The symbols of a line include what the selected block
    declares, since the new block goes after it.
  * Tests: `crates/b2c-lang/tests/line.rs` (24: every row, each refusal and
    its message, the type grammar, a new name's check, the slot's words
    word for word, a proptest and a deep-type property), the export's unit
    tests (4), the package's Vitest (4 with the built core, 1 with a fake
    glue),
    `quick-insert/line.test.ts` (9: each answer built into its block, the
    editor's checks, W4's `parseLine.test.ts` cases against the core) and
    `quickInsert.test.tsx` (the answer row with axe, the body's cursor, a
    `cout` line), the fuzz target `quick_line` with 13 seeds (a 120 s run
    here: 1,887,813 runs, no crash), and the flow's third part (3 of 3).
* **R13q, the slot and block forms agree: done on 2026-12-23**
  (`cbd02c3`, `97443d0`, `9c169e9`). The core is 1,794,594 bytes after
  wasm-opt -Oz (1,794,334 before, +260; gzip -9 696,323), within the budget
  of 1,950,000 (155,406 bytes left). R13c's two differences are fixed in the
  core, each by the rule that already holds for the other form:
  * **A *join* converts its first part only when C++ needs it**
    (`b2c-codegen`'s `join`), by the rule of `+` (03 §3.4, types.md §11.1):
    text first stays as it is when the second part is a `std::string`
    object by `is_std_string` (a variable, a call, a *join*, an item, a
    text operation), and becomes one otherwise (`std::string("a") + "b"`),
    or when it is the only part. A number, character, true/false value or
    enum second still converts it, as *as text* does in a slot
    (`std::string("Score: ") + std::to_string(score)`), so the number and
    enum joins of the examples keep their C++. The block side changed: the
    slot prints the C++ the user typed, which needs no conversion. Three
    generated lines change, each reviewed and with the same output: the
    greeting example's `std::string("Hello, ") + name + "!"` is now
    `"Hello, " + name + "!"` (`tests/golden/greeting/main.cpp`), a prompt of
    `ask_variants` and `j8` of `join_variants`. 03 §3.7.4's table still says
    `std::string(a) + b` for *join*: R13f updates it.
  * **`B2C-W0510` for a library call's values follows the analyser
    reference's rule** (a whole-number division "converted to a decimal"),
    which neither form followed: the slot form checked every value of
    `std::sqrt`, `std::max`, `std::abs` and `std::clamp` as a decimal, also
    for `std::max<int>(a / 2, 1)`, which converts nothing, and the blocks
    never warned, also for `std::sqrt(a / 2)`, whose division C++ converts
    before the root. Both now share `warn_decimal_values`: a value of a math
    call warns when the call takes decimals, always for `math.fn` and
    `math.fn_two` and for *absolute value*, *larger or smaller* and *kept
    between* when one of their values is decimal
    (`std::max<double>(a / 2, d)`). The analyser reference says so; 06's
    lint list (§6.6) only names the warning, and R13f adds the sentence.
    No example changes: none divides whole numbers into a math block.
  * **The property.** `roundTrip.test.ts`'s property (3) compares the whole
    output, C++ and diagnostics, for every tree; its two exceptions are
    removed. Its decimal trees gain *larger or smaller* of a decimal and a
    whole number and *square root* or *floor* of a whole number, so a
    division converted by a library call is in the trees, and
    `B2C_ROUND_TRIP_SEED` and `B2C_ROUND_TRIP_TREES` change the seed and the
    count. Run with the suite's seed (0x5107: 160 trees, and 300) and the
    seeds 1, 2, 3, 0xbeef and 777 with 300 trees each: all pass, with 1 to 7
    trees in each run that the exceptions covered. On the core before R13q
    the suite's seed fails at tree 3.
  * Tests: `crates/b2c-lang/tests/slot_forms.rs` (2 new: nine library calls
    in both forms, whole-number calls without the warning and decimal calls
    and the functions with it; seven *joins* and their slot forms printing
    the same line, built with g++ under C++17 and C++20), the codegen
    snapshots and the greeting golden file above.
* **R13p, the cost of a keystroke: done on 2026-12-24** (`4c69b7b`). No
  Rust. Where the time went, measured in the E2E build here (Linux,
  WebKitGTK) with temporary wrappers on Blockly's drawing and the app's
  User Timing spans: each keystroke that changed the tokens ran two long
  tasks. The first, at the key (~700–850 ms), was Blockly drawing the
  slot again: `refreshEditor` queued the shadow, and Blockly 12 draws a
  block again with every block above it in its stack, 381 blocks at the
  end of the benchmark's `main` (~450–550 ms of script, the rest the
  browser's layout of the redrawn canvas). The second, ~1 s after the key,
  was the same drawing once more, when the preview's answer added or
  removed the print's badge or changed the slot's marks. The keystroke's
  own work (lexing, `slot_parse`, the mirror) took 1–9 ms and the preview
  ~60–140 ms, most of it in the worker. As built:
  * While the editor is open, the slot's shadow and its block hold their
    drawing (`shadows/live.ts`, `holdDrawing`): `renderTokens` changes the
    tooltip at once and keeps the drawing, and `setBlockDiagnostics`
    keeps the badge, outline and marks, the latest of each. The editor
    draws them, and sizes the field to the text, when typing pauses
    (`TYPING_PAUSE_MS`, the 700 ms after which a problem is announced,
    §12 R13b) and when it closes. Unchanged: the mirror's colours and
    `slot_parse`'s underline per keystroke, the document read from the
    canvas (so the debounced preview and Problems follow the typing), one
    `SlotEditEvent` per edit, Escape.
  * Beyond §2.2, so what is seen differs while typing: the input's box
    grows with the text per keystroke (`growEditor`) and reaches past the
    block's edge until the pause sizes the field and draws the block; the
    print's badge, the slot's squiggles under the input and a Problems
    row's highlight come at the pause (or the close), not ~1 s after each
    keystroke.
  * `webview.slot-typing-1000.max-task` with `B2C_BENCH_SAMPLES=5` (40
    keystrokes a run), the same debug E2E build before and after: before,
    medians of 748.5 and 798.5 ms (worst 1,475 and 1,131); after, medians
    of 25.5, 26 and 24 ms (worst 786, 779 and 999). Under N12's 100 ms per
    keystroke; 39 of each run's 40 keystrokes took 14–43 ms, and the one
    left over is the pause's drawing, when a key came more than 700 ms
    after the one before it. Two earlier runs before the change, while
    another agent loaded the machine (load ~10 on 4 cores), stopped with
    "the page was still busy 25 s after" a key.
  * Left: the pause's drawing is still one task of ~640–1,070 ms at the end
    of a 1,000-block `main` (the same drawing of the stack as any edit
    there), once per pause rather than twice per keystroke. Only drawing
    less of the stack shortens it: the render patch of M3-2
    (`docs/plans/upstream/blockly-render-management.md`: an edit at the end
    of the 1,000-block program drew in 20 ms instead of 440 ms with it).
    Drawing the slot's block alone here would bypass Blockly's render
    queue with its internal methods, which is that patch's change.
  * Tests: `slot-editor.test.ts`, 4 new (failed before the change): no
    block drawn per keystroke, the slot and its block drawn once at the
    pause and not at a pause with nothing typed, the box grown, the
    analysis's marks and badge held to the pause and shown at the close.
* **R13f, the specification and the record: done on 2026-12-27**
  (`4aad207`, `779a446`, `a73f781`, `683e4fe`, `acd2811`, `82d20bc`, and
  this entry). Docs only. §10's sections, written from the code where this
  section was not enough:
  * **03 §3.4**: M3's grammar as the parser has it (a brace list at a whole
    slot, a call's argument and a list's item; a qualified name as one
    token; the closed library table), each form with the block it lowers
    to and its checks, the forms left to M4, the lexer's rules (`\r`
    refused, `and`/`or`/`not` as `op` tokens), typing (which shadows open
    the editor and how, the colours, the drawing at the pause of R13p),
    drafts (EXP-3), the number suffixes refused, *Expand* and *Collapse* as
    R13c built them, and the shadows, the *In M2* paragraph cut to one
    sentence. **§3.7.4**: *join*'s row as R13q built it. **§3.10** and
    **§3.14**: *Insert as Raw C++* in M4 with Raw C++; §3.14's table and
    *In M3* paragraph as R13d built them.
  * **04 §4.4** the slot's underline and tooltip and *Use “score”*;
    **§4.7** `Enter` and `Ctrl+Enter` on a slot; **§4.8** the editor's
    label, ARIA, announcements and token contrast.
  * **06 §6.4** the forms' SAST nodes, `B2C-E0440`…`E0445`, and
    `slot_parse` and `quick_line` (requests, answers, bounds); **§6.6** the
    bitwise operands, the shift folding per standard, and `B2C-W0510`'s
    sentence for math calls (R13q); **§6.14.11** how typed names resolve.
    **02 §2.4.1, §2.6**: both exports on the main instance. 06 has no
    per-code table, so `E0444` and `E0445` are named in §6.4; the
    diagnostics reference already had them, and `check-diagnostics-docs.py`
    passes.
  * **08 §8.4.4** the suffixes refused until their types exist, no octal
    dropdown; **§8.4.5** the lexer is no trust boundary, with the bounds and
    the fuzz targets.
  * **09 §9.2** `webview.slot-typing-1000.max-task`, reported, with R13p's
    readings and the pause's drawing; the clipboard benchmarks' pointer to
    the render patch now says *after M3*.
  * **10 §10.1**: M3's *Expression slots and Quick Insert* marked done;
    M4 gains the forms of EXP-5, the suffix types of EXP-6 and *Insert as
    Raw C++* (EXP-10), each with what it needs, and the library names
    beyond the closed table; M3-3 (Blockly 13, continuous-toolbox 13,
    xterm.js 6.1) and M3-2 (the render patch and a linear
    `getDescendants`), which W0's spike moved after M3
    (w5-performance.md §1) but the roadmap still listed under M3, move to
    M4 with their conditions (M3-D7, ADR-0014, the measurement, and the
    patch made again if Blockly 13 comes first) and with R13p's pause
    drawing; M3's list keeps a line that says where they went, and §10.2's
    risk row follows.
  * This contract: §2.1's escapes (`\r`) and library table (written by
    hand), and §3.1 and §8 on the table, as R13a built them; the status
    line.

  **Not recorded before, found while writing:** 06 §6.14.11 said that
  `B2C-E0216` (a name that several visible entities share) "comes with
  typing in slots". It was not built: the lexer binds a typed name to the
  first symbol of that name the scope index lists (innermost first,
  hidden names left out), and a symbol before a library name of the same
  spelling, and reports nothing, so with *use namespace geo* in force a
  typed `area` binds `::area` or `geo::area`, whichever is listed first,
  and with `std` visible a typed `max` binds a user function `max`
  rather than `std::max`. Neither this contract nor §11 asked for it
  (§2.1 says only "resolution is strict"), so it is not a breach of the
  contract, but the spec promised it; 06 §6.14.11 now says it is not built.
  It needs the owner's decision: build `E0216` for typed names (with its
  quick fixes, one per candidate) or leave it to M4 with the lookup
  model's rules for classes and packs. **Decided on 2026-12-27:** build it
  before the M3 pull request (R13g, below).
* R13 is complete.
* **R13g, `B2C-E0216` for typed names: done on 2026-12-27** (`e62cd2e`,
  `dcd6e42`, `40a0e58`). The core is 1,806,732 bytes after wasm-opt -Oz (1,796,867
  before, +9,865; gzip -9 699,861; budget 1,950,000). As built:
  * **The rule** (06 §6.14.11, the lookup of §6.14.2): a local of the name
    hides every definition; else the enclosing user namespaces from the
    innermost out, then the global namespace with the nominated user
    namespaces and, where `std` is visible, the library table's `std::`
    name; lookup stops at the first that has the name, and a function
    with its overloads is one candidate. Ambiguous: a user `max` and
    `std::max` with Textbook style or *use namespace std* (also after a
    *use namespace std here* block, not before it); `::area` and
    `geo::area` with *use namespace geo*; `main`'s own `count` and another
    module's shared `geo::count` with *use namespace geo*. Not ambiguous:
    a local `max` (it hides them all); `max` inside namespace `geo`, which
    has its own (it hides `::max` and `std::max`); `area` with `::area`
    and `geo::area` but no directive (C++ finds `::area`).
  * **Draft, not a reference** (decision EXP-3): the lexer keeps an
    ambiguous name as a `text` token, so the slot is a draft and nothing
    is stored that C++ would read differently; a reference by symbol ID is
    never ambiguous, so the analysis cannot report a `ref`. The analysis
    runs the same lookup for a slot's first problem when it is a `text`
    token that no local or name being declared has, once the lookup
    model knows each place's regions (`lookup.rs` `typed_candidates`), and
    reports `B2C-E0216` in place of `B2C-E0441` at that token. The slot's
    own message (while the analysis has not answered) and Quick Insert's
    explanation are `B2C-E0216`'s, in the same words
    (`ambiguousNameMessage`, a test on each side holds them).
  * **Fixes:** one per candidate, *Use “::max”*, *Use “geo::max”*, *Use
    “std::max”*, in the message's order, in Problems and the block's menu
    (which shows up to three fixes of a block), each one undo step that
    puts the candidate's `ref` (or library `kw`) in. Problems showed one
    fix per row; its *Details* cell now shows each of a row's fixes
    (`e0ae296`), the first as the cell's button and the others as the
    cell's widgets, which F2 reaches, the arrow keys move between and
    Escape leaves, as the message cell's *Copy bug report…* is reached
    (04 §4.4). The slot then shows the reference in the spelling that finds it
    again (`slotText`), so editing the slot later keeps it.
  * **Beyond the brief:** a name that lookup finds nowhere but that several
    namespaces' members visible there share (`geo::area` and
    `shapes::area`, typed outside both) is ambiguous too, since nothing
    tells them apart; one alone is still bound, as before. And a name now
    binds what C++ finds: with `std` visible, a typed `max` outside `geo`
    whose only `max` is `geo::max` is `std::max` (it was `geo::max`), and
    `area` with `::area` and `geo::area` is `::area` (it was whichever was
    listed first). The scope index lists a namespace's members by their own
    name everywhere (06 §6.5), so the lexer needed the slot's namespace and
    the nominated ones: the slot services gain `namespaceAt` and
    `nominatedAt`, read from the canvas as `stdVisible` is. The scope lists
    each top-level namespace by one block and no nested one, so a third
    service, `namespaceNames` (`40a0e58`), gives a namespace block's path
    of names from the canvas or the document, and the lexer compares
    namespaces by those names, for qualified names (`geo::area`) too: a
    definition in a namespace opened again in a second block, or in a
    nested one, was not found by its qualified name before.
  * **Short of C++:** Textbook style counts as nominating `std` in every
    file, on both sides (the lexer cannot know which files include a
    standard header); argument-dependent lookup of a typed call adds no
    candidate (the generated call is still qualified, §6.14.6); a
    qualified name's first part (`Color::red` with two enums `Color`) and
    a namespace or type as the rival of a value are not checked. For the
    owner: whether M4 adds these with the class and pack rules.
  * No golden file or snapshot changed.
