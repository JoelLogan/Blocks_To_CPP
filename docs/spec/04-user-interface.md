# 4. User Interface

> Status: **Draft v0.1**

## 4.1 Main window layout

```text
┌──────────────────────────────────────────────────────────────────────────────────────────────┐
│ ≡  Guessing Game ▼  │ main × │ player × │ + │   [Debug ▼]  ► Run  ■ Stop  Build  Settings    │  ← toolbar
├──────────┬───────────────────────────────────────────────────────────┬───────────────────────┤
│ ● Program│  Find   tidy   collapse all     zoom − + 100% show all    │  C++   Outline   Help │
│ ● Vars   │                                                           │ ───────────────────── │
│ ● Math   │                                                           │ 1 #include <iostream> │
│ ● Logic  │            Blockly workspace (Zelos renderer)             │ 2                     │
│ ● Text   │                                                           │ 3 int main() {        │
│ ● Control│                                                           │ 4     int secret = …  │
│ ● Loops  │                                                           │   ▲ hover ↔ highlight │
│ ● I/O    │                                                           │                       │
│ ● Funcs  │                                                           │                       │
│ ● Collect│                                                [minimap]  │                       │
│ ● Types  │                                                           │                       │
│ …        │                                                           │                       │
├──────────┴───────────────────────────────────────────────────────────┴───────────────────────┤
│  Console  │  Problems (2)  │  Build output  │                                   □ ↕ ×        │  ← dock
│  Guess a number from 1 to 100!                                                               │
│  Your guess: 50_                                                                             │
├──────────────────────────────────────────────────────────────────────────────────────────────┤
│ √ g++ 15.2.0 (MSYS2 UCRT64)  │  C++20  │  Debug  │  ! Contains Raw C++ (1)  │  Saved 10:42   │  ← status bar
└──────────────────────────────────────────────────────────────────────────────────────────────┘
```

* All docks are resizable, collapsible and remembered per user. The right dock
  and bottom dock can be swapped or undocked into a split.
* **Focus mode** (`F11`) hides everything except the canvas and toolbox.
* **Presentation mode** enlarges blocks and fonts for teaching on a projector.

**In M2** (see §4.13 for everything that comes later):

* The `≡` main menu at the left of the top bar has *New project…*, *Open…*,
  *Save* (`Ctrl+S`), *Save as…*, *Rename project…*, *Undo* (`Ctrl+Z`),
  *Redo* (`Ctrl+Y`) and *Close project*; the items about the open project
  appear only while one is open. *Undo* and *Redo* are for the block editor
  while it is shown, and work wherever the focus is except in text fields,
  dialogs, the open menu and a running program's console (`Ctrl+Shift+Z`
  also redoes); in the menu they are greyed out while there is nothing to
  undo or redo. *Open…* starts in the documents folder (or the home folder),
  and *Save as…* in the project's own folder (for a project without a file,
  as *Open…* does); neither ever starts in the app's working folder
  ([07 §7.2](07-toolchain-build-run.md#72-discovery)).
* The top bar shows the project name, followed by `•` while there are unsaved
  changes; a name too long for the bar is cut off with `…` before the `•`,
  which stays in view. Clicking the name (or *Rename project…*) edits it in
  place: Enter or moving the focus away keeps it, Escape cancels, and
  `Ctrl+S`, `Ctrl+B` and `F5` keep it before they save, build or run. A name
  has 1–100 characters on one line, without control or bidirectional-override
  characters, and spaces at either end are removed. Enter (or one of those
  keys) on a name that breaks these rules says why and keeps the field open,
  and the key does nothing else; moving the focus away then keeps the old
  name. Renaming is an unsaved change, is saved as
  `project.name` and never renames the file; *Save as…* suggests the name as
  the file name while the project has no file yet. Undo does not undo a
  rename: rename the project again instead. The window title does not change:
  the webview has no window permission
  ([08 §8.8](08-security.md#88-webview-and-ipc-hardening)).
* The **Debug / Release** dropdown in the toolbar lasts for the session,
  starts at *Debug* and is never saved in the project. The project settings
  dialog comes in M3.
* A project with several modules gets a simple module switcher, one canvas per
  module, without adding, renaming or deleting modules (M3). A switch asked
  for while a block is dragged (a problem in another module chosen, or another
  module) is made once the block is dropped. Frames and notes are not drawn
  yet, and are kept unchanged on save.
* A block's menu offers Cut, Copy, Paste, Duplicate, Add comment,
  Collapse/Expand, Disable/Enable and Delete; the canvas menu offers Undo,
  Redo, Paste, *Clean up blocks* (lines the top-level blocks up in a column),
  Collapse/Expand blocks and *Delete N blocks*, which counts the blocks it
  deletes (not their expression slots) and asks with *Cancel* as the default.
  One Undo brings all of them back.
* Dropping a block on the trash can deletes it; the trash can keeps nothing,
  and Undo brings deleted blocks back.
* The canvas has *Zoom out*, *Zoom in*, *Reset zoom* (back to 100 % around
  the centre; it shows the zoom now) and *Show all blocks*, which scrolls to
  the blocks without changing the zoom: it centres them where they fit, and
  otherwise shows their top-left corner. `Ctrl` + wheel or a pinch zooms
  around the pointer; `Ctrl+=`, `Ctrl+-` and `Ctrl+0` zoom from the keyboard,
  on the canvas and on the controls. The controls are named buttons at the
  top right of the canvas, never over the toolbox, and reachable with Tab
  after the canvas.
* On first start the window opens at 1280 × 800, made smaller when the
  screen's work area is smaller (where the system names no primary monitor
  and knows no work area, as under Wayland, the app fits it to the monitor it
  opens on, less 64 × 100 px for panels and the title bar). The C++ dock
  starts at 30 % of the window's width (280–480 px) and the bottom dock at
  28 % of its height (120–280 px); each follows the window's size until it
  is resized. Each dock takes at most 65 % of the editor's area (the window
  less the toolbar, any banner and the status bar), and the C++ dock never
  leaves the canvas less than 200 px beside the toolbox's flyout at its
  narrowest; resizing the window keeps these limits. The toolbox's flyout and
  the docks are resizable by pointer and keyboard, and the docks are
  collapsible. When less than 200 px of canvas would remain, the flyout
  narrows first, then the C++ dock, which is hidden when even its narrowest
  width does not fit and shown again when it fits. The flyout's width, the
  docks' sizes and whether each dock is hidden are remembered on this
  computer ([05 §5.9](05-project-format.md#59-machine-local-data)); a dock
  hidden only because it did not fit is remembered as shown. Swapping and
  splitting docks, Focus mode and Presentation mode come in M5.
* A canvas opens with the view it was saved with; one saved without a view
  (a template) shows its blocks in the middle of the canvas, or their
  top-left corner when they do not fit, clear of the toolbox.
* The status bar says *Saved* (with the time after a save in this session)
  or *Unsaved* while there are unsaved changes or the project has no file
  yet. It names the toolchain a build will use, with the compiler's full
  path in its tooltip and accessible name
  ([08 §8.5](08-security.md#85-compiler-invocation-safety)). It holds the
  window's status region, one polite live region for the whole app: a
  feature says there what an action just did (the module edits, below),
  with at most one button beside the message (*Undo delete*); a new
  message replaces the last, and a long one is cut off, its tooltip
  holding all of it.
* The *Build output* tab shows the last build's progress, toolchain notes and
  the compiler's own text. It follows new output while it is scrolled to the
  end and stays put while the user reads further up; each new build is
  followed from its start again.
* Menus, hints and dialogs are always drawn above the canvas, the toolbox and
  dragged blocks; opening a dialog (the console's link dialog included) or a
  full-window page such as Settings first closes the block editor's
  drop-downs and field editors.

**In M3** (wave W3):

* The **module strip** above the canvas replaces the module switcher. It is
  shown from one module on, so that a second module can be added. Its
  module buttons are one toolbar, *Modules*, with a roving tab index: one
  Tab stop, `←`/`→`, `Home` and `End` move between modules, and `Enter` or
  `Space` shows one (the shown module's button is `aria-pressed`). ⊕ *Add
  module* is a Tab stop of its own, and so is the *Module actions* menu
  button (⋯) for the shown module; each module's own actions open with
  `Shift+F10`, the context-menu key or a right click on its button:
  *Rename…*, *Delete…*, *Move left* and *Move right*. The moves' tooltip
  says that the first module names the program. A disabled item keeps the
  focus and gives its reason: ⊕ at 256 modules, *Delete…* on the only
  module, a move past either end. When the buttons do not fit, the strip
  scrolls inside itself, keeps the shown module in view and offers *All
  modules…*, a list with type-ahead. A module whose name cannot be a file
  name is shown as `module<N>.cpp` with an error mark, its name in the
  button's accessible name and tooltip.
* Adding, renaming, deleting, moving and *Undo delete* are edits of the
  project: they mark it unsaved and are not on the canvas's Undo, which a
  module switch clears. Each is refused, in a dialog with the banner's
  text, while the canvas holds a change that could not be checked (§4.4).
  A new module is shown at once, named `module2`, `module3`, … by default.
  The add and rename dialogs check a name with the project loader's rules
  (`B2C-E0117`, `B2C-E0118`, `B2C-E0119`, with their messages), refuse a
  name starting with `b2c` with `B2C-E0221`'s words, and suggest the
  lower-case form when capitals are the only problem. Deleting a module
  that holds blocks asks first, saying how many and whether it holds *when
  program starts*, with *Cancel* as the default. The deleted module is kept
  for *Undo delete* (beside its message in the status bar and as ≡ *Undo
  delete module*) until the next module edit, another project or a reload
  of this one; undoing puts it back at its place with its IDs, so
  references to it bind again. The window's status region (above) says
  each edit's outcome; for the second module it says that the other
  module's C++ changed (its helpers
  move to `b2c_support.hpp` and its functions into an anonymous namespace,
  [06 §6.7](06-compiler-pipeline.md#67-ordering-and-declarations)).
* The project settings page (≡ → *Project settings…*) starts with a
  *Project* section whose *Name* field is checked as the top bar's rename
  is. *Save changes* applies the name with the other settings as one edit;
  the name is written only when the field was edited, so a rename made in
  the top bar meanwhile is kept, and *Cancel* discards it. The *Language*
  section has the *Textbook style* switch (*write `using namespace std;`*),
  applied with the other settings as one edit, without a preview
  ([06 §6.14.12](06-compiler-pipeline.md#61412-turning-textbook-style-on-and-off-export)).
  The note under it says that a struct, enum or namespace named like a part
  of `std` then shows a problem until it is renamed, and that turning the
  switch off removes those problems. A *Blocks* section after it has the
  project's *Show advanced blocks* switch (`options.showAdvanced`, §4.2),
  applied with the other settings as one edit; its note says that the
  toolbox then shows the advanced blocks whenever the project is open, on
  any computer, and also when the Settings page's setting is on.

## 4.2 Toolbox

* **Scratch-style continuous toolbox.** Category bubbles on the left; the
  flyout scrolls continuously through all categories, and its blocks always
  show current names. Choosing a category scrolls the flyout to it, and that
  category stays selected at every zoom level; scrolling by hand selects the
  category at the top. The flyout shows its blocks at one size whatever the
  canvas zoom (three quarters of their size at 100 %), is as wide as the user
  drags its edge with the *Resize the toolbox* splitter (from 160 px; by
  default as wide as its widest block, up to 320 px), is opaque, and cuts off
  a block wider than itself (which can still be dragged out). When less than
  200 px of canvas would remain beside it, the flyout narrows, down to
  160 px. Rebuilding a dynamic category never moves what the flyout shows:
  the category in view stays in view.
* **Dynamic categories.** *Program* offers *when program starts* only while
  the project has none; otherwise it says where the program starts.
  *Variables* offers *Make a variable* (name and type), the `create` block,
  the *global* block, one `set`, one `change` when a variable of a number,
  character or text type exists, and one *flip* when a true/false variable
  that may change exists, then a getter for each variable of the module, the
  globals first under *Everywhere*, then grouped by the function that
  declares it (at most 50, then a note of how many more there are). It does
  not depend on the selection. A *set* or *change* block dragged from the
  toolbox comes with a variable already chosen; if that variable is not
  visible where the block is dropped, the block takes the first fitting
  variable visible there, as part of the same drop (one Undo removes it). A
  getter keeps its variable: if the variable is not visible where it is
  dropped, the block shows `B2C-E0203` and its menu offers the variables
  that are. A block still in the toolbox lists every variable of the module
  in its menu, grouped like the category. *Functions* lists *define* and
  *return*, then, under *Your functions*, a call block for each function of
  the module shown, or a short hint when there is none; module headings
  appear only when the project has more than one module. Functions that
  share a name (overloads, [03 §3.7.7](03-block-language.md#377-functions))
  are each labelled with their parameter types (*area (int, int)*), here, in
  a call's function menu and on the call block. A call
  block of a known function has as many arguments as the function has
  parameters: it shows no ⊖/⊕ while they match, and only the one that brings
  it back in line when the definition changes. *Libraries* lists installed
  packs.
* **Rebuilds.** The flyout is rebuilt only when what the dynamic categories
  show changes (the module's variables and functions, the structs and
  enums with their names and fields, whether the project has *when program starts*,
  the modules), never while a block is dragged, a field is edited, a menu
  is open or a category scroll runs; the selected category stays selected.
  Showing the flyout again keeps every block and label whose item is
  unchanged and moves it where the new contents put it; it builds only the
  blocks whose items changed, every block that declares something (an
  item's declaration, or one the block makes itself, such as *try*'s catch
  variable: each showing gives them new symbol IDs), every block the user
  changed in the flyout (told by its serialised state) and a block the
  canvas's block limits disabled. A flyout shown again while it is
  displayed is not hidden around the showing, and its showing runs with
  Blockly's events off. A block taken out of the flyout gets IDs of its
  own, for itself and every block and shadow in it.
* **Beginner / Advanced.** Advanced categories and rarely used blocks are
  hidden until *Show advanced blocks* is on: the machine setting on the
  Settings page (§4.12) or the project's `options.showAdvanced`
  ([05 §5.3](05-project-format.md#53-top-level-structure)), the project
  settings page's *Blocks* switch (§4.1), turns it on. The
  gating service that decides this also hides what the project's C++
  standard or the selected toolchain cannot compile: a category, block,
  dropdown option or type whose catalog `requires` names a newer standard,
  or a capability the toolchain was probed not to have
  ([06 §6.10](06-compiler-pipeline.md#610-includes-and-support-helpers)).
  Something with a fallback, which the generator writes in an older form,
  is never hidden for the standard or the toolchain, and while no toolchain
  is known nothing is hidden for it. A change of mode, standard or toolchain rebuilds the toolbox once,
  outside a drag. Its first gated options are *change*'s bitwise forms,
  which its menu lists only with *Show advanced blocks*. Gating decides only
  what is offered: a block or option already in a project is kept, shown and
  generated as it is, and the build reports what the standard or the
  compiler cannot do (`E0703`).
* Toolbox search filters the flyout live (the same fuzzy index as Quick
  Insert). **In M3** (wave W4) `Ctrl+F` on the canvas, or *Search blocks…*
  in its menu, opens a search field (*Search blocks*) over the top of the
  toolbox. Typing shows one category, *Search results*, with the matching
  blocks best first (or *No block matches.*), taken from the toolbox's own
  entries with their presets, so a result is dragged out as from its
  category; Escape gives the categories back, and Down or Enter goes into
  the results. The index holds every block the mode offers, with its
  Friendly and C++ labels, its help text's first sentence, its category and
  synonyms (`cout` finds *print*, `vector` the list blocks), and the
  module's variables and functions; a whole word scores most, then a word
  prefix, then the letters in order.
* The categories, their order, icons, colours and entries come from
  `catalog/toolbox.toml` ([03 §3.11.1](03-block-language.md#3111-catalog-format)).
  Entries can carry **presets** that fill in values (a new `int` starting at
  `0`; *ask* with `"Your answer: "`). A new variable's start value follows
  its type (`0`, `0.0`, `true`, `'a'`, `""`; a list, map, struct or enum has
  none, so its value input stays empty). Start values follow the type each
  value input expects ([ADR-0018](../adr/0018-slot-typing.md)): when a type
  or reference field of a block is changed, in the toolbox as on the
  canvas, each value input whose expected type changed and that still holds
  the old type's start value gets the new type's, in the same undo step
  (the value of *set* when another variable is chosen in it, a call's
  arguments when another function is chosen); a type without one leaves the
  input empty, and a value the user typed, a block and an unknown type are
  left alone. A *set* taken out after its variable was chosen in the toolbox
  keeps that variable and its value. A call from *Your functions* comes
  with a default argument of each parameter's type. A block that lands from
  the toolbox with an empty value input gets the start value of the type
  its place expects, when that is known, in the drop's undo step: a
  `return` gets `0` under *when program starts* and `0.0` in a function
  that returns `double`, and nothing in a function that returns nothing or
  on the canvas. A block whose forms differ only by a dropdown or ⊕ part
  appears once
  ([03 §3.1](03-block-language.md#31-design-philosophy-few-blocks-much-power)).

**In M2:** the toolbox shows Program, Variables, Math, Logic, Text, Control,
Loops, Input / Output and Functions (with *Your functions*). The `create`
block, the counted loop and *define* get the first default name that is free
where they are dropped, and *Your functions* follows the functions as they
are defined (default names in
[03 §3.6](03-block-language.md#36-symbols-and-scoping)). *Make a variable*
offers `int`, `double`, `bool`, `char` and `string`. The menus of *set*
and *change* on the canvas list what is visible where the block is
([03 §3.6](03-block-language.md#36-symbols-and-scoping)). The continuous
flyout is `@blockly/continuous-toolbox` 7.0.9, the Blockly team's plugin and
its last release for Blockly 12: it passes the dependency policy
([08 §8.9](08-security.md#89-supply-chain)) and shows the dynamic categories
in the same scrolling flyout, so M2 needs no fallback to Blockly's category
toolbox. *Libraries* comes with library packs (M4), *Show advanced blocks* and
toolbox search in M3.

**In M3** (wave W2) the toolbox also shows Collections, Types, Files and
Errors after Functions; a category without entries is not shown. Program
lists *use header* and *check at compile time* after *stop program*;
Variables gains *global* after `create`, and *flip* with *set* and *change*;
Math gains the function block (*round of*, *square root of*, and the other
rounding, root, power-of-e, logarithm and angle functions), *absolute
value*, *larger/smaller*, the functions of two numbers, *kept between* and
*random decimal* after *convert*; Text gains *length of*, *letter … of*,
*lowercase/uppercase*, *split*, *text … as number*, *as text*,
*contains/starts with/ends with*, *part of*, *trim* and *replace all*;
Control gains *switch on* (two cases and a default part), *go on into the
next case* and *wait*; Loops gains *do … then repeat* after *repeat while*,
and *for each* and *for each key, value* at its end; Input / Output gains
*show numbers with … decimal places*. Collections lists *add*, *item*, *set
item*, *length of*, *is empty*, *list of*, *contains*, *remove item at*,
*remove*, *clear*, *sort*, *next item* and *remove next*; Types lists
*struct*, *new … with* (with no parts: on the canvas ⊕ is offered until it
has one part per field of the chosen struct), *… of*, *set … of*, *enum* and
*enum value*, then a *new Student with …* for each struct of the module, by
name, with its struct chosen and a part for each field, labelled by the
field (`name:`) and holding its type's start value; it follows the structs
and their fields as *Your functions* follows the functions; Files lists *for each line* and *open file*, both with their
*if it can't be opened* part, *read line*, *write* and *file exists*; Errors
lists *try … catch*, *throw*, *message of* and *throw the error again*. The
type menus list the module's structs and enums and lists of them
([03 §3.5.2](03-block-language.md#352-friendly-and-c-display-modes)). The
toolbox takes about 45 ms to show its flyout again after a new variable on
the guessing game (225 ms before blocks were kept) and 52 ms at 1,000 blocks
(300 ms), and no longer grows with the number of catalog blocks.

**In M3** (wave W3) Program lists *namespace* and *use namespace … in this
file* after *check at compile time*, and then *use namespace … here* after
*use namespace … in this file*. In a project with several modules,
*Your functions* lists the shown module's functions, then each other
module's shared functions under a heading with its name (*Module: utils*),
and Types offers a *new … with* for each other module's shared struct in
the same way. Both list them as the scope query does at a definition of the
module ([06 §6.5](06-compiler-pipeline.md#65-stage--names-and-scopes)): one
is left out only when a definition of the module, of any kind, has its name
in the same namespaces, so an own `count` hides a shared `count` but not a
shared `geo::count` ([06 §6.14.7](06-compiler-pipeline.md#6147-names-that-must-change)); *define*,
*struct*, *enum* and *global* show *share with other modules*, and the
blocks are laid out again when the module count crosses one and two. The Types category follows the
module count in the same way, and the type menus and the type picker list
other modules' shared structs and enums as *new … with* does, the picker
under such headings after the module's own.

## 4.3 Code panel (live C++)

* A read-only CodeMirror 6 view of the generated C++ for the active module,
  with a file switcher (`main.cpp`, `main.hpp`, `b2c_support.hpp`). It shows
  the `.cpp` of the module on the canvas and follows the module switcher; a
  file chosen in its own switcher stays shown until another module is.
* **Two-way highlighting.** Hovering or selecting a block highlights its C++
  range. Clicking a line in the code selects and scrolls to the block that
  produced it (via the source map, [06 §6.9](06-compiler-pipeline.md#69-source-maps)).
* Diagnostics are shown as gutter markers in the code panel as well as on
  blocks.
* *Copy all*, *Copy selection* and *Export project…*.
* *Copy all*, *Copy selection*, the setup page's *Copy* (§4.6) and the link
  dialog (§4.5) confirm with *Copied* for 3 seconds and announce every copy;
  *Could not copy* stays until the next attempt. The confirmation never moves
  the code.
* The code panel follows the user's *code style* settings (indent width,
  brace style), which are generator options, not a post-formatter.
* **In M2** the code style is the indent width only, 2 or 4 spaces (default
  4); brace styles and the other options come in M5. The live preview and the
  build use the same value, and it is part of the build's configuration hash
  ([07 §7.5.1](07-toolchain-build-run.md#751-build-directory)), so the code
  that is shown is the code that is compiled. *Export project…* comes in M3.
* **In M3** (wave W3) the panel opens the shown module's `.cpp`, found by
  its module rather than by its file name. Its file list has the shown
  module's files first, then each other module's under a heading with its
  name, then `b2c_support.hpp`. A file picked there is kept per module and falls
  back to the module's `.cpp` when it goes. Clicking a declaration in a
  header selects its block, showing its module, and the header stays shown.
* Invisible and format characters (Unicode category Cf, such as U+200B) in
  block text are shown as visible placeholders (`⟨U+200B⟩`) in block fields,
  tooltips and the code panel. The stored text is unchanged.

## 4.4 Diagnostics UX

| Where | What |
| ------- | ------ |
| On the block | A badge (✖ error, ⚠ warning, ℹ info) at the block's top-right corner. The block outline is tinted. Hovering shows the friendly message. |
| On an expression slot | Squiggly underline under the offending tokens, each diagnostic's messages in the slot's tooltip; while typing, the parser's problem at once ([03 §3.4](03-block-language.md#34-expression-slots)) |
| Problems panel | A sortable list: severity, message, module, block path ("when program starts › repeat until › if"). Clicking selects the block. A block in a path is named by its friendly label with the current field values filled in; a type field reads as its menu shows it, a list or a struct or enum included ("when program starts › create list of Student variable"), and a type the document does not declare reads *unknown type*. |
| Code panel | Gutter marker and underline |
| Toolbar | ▶ Run is disabled with a tooltip ("2 errors – click to see the first") when analyser errors exist (configurable) |

Each diagnostic has:

* a **friendly message** (catalogued, localisable)
* an optional **quick fix** (e.g. *Declare `total`*, *Convert explicitly*,
  *Add `return`*)
* **Show C++ compiler message** to reveal the raw g++ text
* a **Learn more** link to the diagnostics reference (bundled offline docs)
* for an analyser warning or info code (`W05xx` or `I05xx`), at whatever
  level it is shown, **Change level…**: off, info, warning, error or *not set*,
  either *for this project* (a change to the project: one undo step, saved
  with it) or *on this computer* (saved at once in the machine settings, for
  every project; Undo does not reverse it). *Not set* removes the entry, so
  the project's level or the default applies again. When this computer
  already sets the code, choosing a level *for this project* says that this
  computer's level still applies here. g++ and toolchain messages have no
  level.

Project settings and the Settings page each list every lint with its default
level, and each entry can be set back to *not set*. When this computer
overrides a project's level, Project settings shows both (*"Project: error ·
This computer: off"*), because the machine value wins
([06 §6.6](06-compiler-pipeline.md#66-stage--types-flow-checks-and-lints)).

**Run on errors** (a machine setting, [05 §5.9](05-project-format.md#59-machine-local-data))
changes only what the toolbar does:

* *Disable Run* (the default): ▶ Run is disabled while the analyser reports
  errors, with the tooltip *"N errors – click to see the first"*.
* *Show problems*: ▶ Run stays enabled; pressing it opens the Problems panel
  at the first error instead of building.

Either way the backend refuses to build or run a project with analyser errors
([07 §7.6.1](07-toolchain-build-run.md#761-preconditions)).

**Parked blocks.** A block left loose on the canvas shows the ⚠ badge of
`B2C-W0505` and is listed in Problems, but ▶ Run stays enabled; the program
runs without it ([ADR-0012](../adr/0012-parked-blocks.md)).

**Compiler messages from the last build.** g++ and linker diagnostics stay on
their blocks and in Problems after the project changes, dimmed and marked
*from the last build*, for as long as the content hash differs from the
build's `projectHash`. A diagnostic is dropped when the block it points to is
deleted, and all of them are replaced by the next build.

**Block paths** in Problems name each level by a short label: the program
block's label (*when program starts*; `main()` with C++ labels, M3), the
function's name for a function definition, *struct Student* or *enum Level*
for a struct's or an enum's definition, and for other blocks the friendly
label up to its first placeholder, with the current dropdown text filled in
(*when program starts › repeat until › if*).

**In M3** (wave W4) five codes have a quick fix, offered as a *Fix: …*
button in the Problems panel's *Details* cell and in the block's context
menu, only while its precondition holds (checked when offered and again
when applied), applied as one undo step that selects the block it made:
`B2C-E0201` *Create variable “score”* (an `int` *create* at the start of
the body that holds every reference, when one body does), `B2C-E0410` *Add
a “return” block at the end* (for a result type with a start value),
`B2C-W0508` *Add cases for List, Quit* (up to the switch's 64 parts),
`B2C-E0405` *Add “when program starts”* and `B2C-E0403` *Give back a
value*. With expression slots (R13), `B2C-E0441` at a name typed in a slot
that is within two edits (letters inserted, removed, changed or swapped) of
exactly one symbol in scope offers *Use “score”*, which puts that symbol in
its place; none is offered when two names are as close. `B2C-E0216` at a
typed name that several entities share there (R13g,
[06 §6.14.11](06-compiler-pipeline.md#61411-names-typed-in-slots)) offers
one fix per candidate, *Use “::max”*, *Use “std::max”*, each putting that
one in its place; its row's *Details* cell shows each, the first as the
cell's button and the others as the cell's widgets (F2 reaches them from
it, the arrow keys move between them, Escape goes back), so the grid keeps
one Tab stop. No fix deletes blocks. A g++ error labelled as a bug in Blocks2Cpp
offers *Copy bug report…* in its row (not on a row from an older build),
which opens a dialog with the report as it will be copied and an unticked
*Include my blocks and the generated C++*; *Copy* puts it on the clipboard
and nothing is sent anywhere
([08 §8.11](08-security.md#811-privacy-and-logging)).

**In M2:** *Learn more* is one button in the Problems panel that opens the
published diagnostics reference in the web browser (`open_help_link`), and it
says so: its tooltip and accessible description say that it opens the web
browser, and `↗` marks it. Links to each code's entry and the bundled offline
pages come in M5. Quick fixes and squiggles under slot tokens came with
expression slots in M3 (above), and *Change level…* comes with lint levels
in M5.

**In M2** a canvas that cannot be read back as a project (a `B2C-E01xx`
problem, such as blocks nested too deeply) does not go unnoticed: a banner
says that the latest change was not checked, the code, Problems and Run keep
showing the last version that could be, and Build and Run refuse with a dialog
that names the problem until the change is undone; the banner's *Undo last
change* undoes it. Until then the editor also stays on that module: choosing
another module, or a problem in another one, does not switch, because a switch
would clear the undo history and keep a module that no save, build or recovery
snapshot can write. When the canvas went past a limit that editing can reach
(blocks nested too deeply, `B2C-E0104`; a project file over 32 MiB,
`B2C-E0101`; more than 100,000 blocks, `B2C-E0121`), the banner and a refused
Save name the limit and how to get back within it; any other such problem is
reported as a bug. When the compiler core was restarted after a crash, a
dismissible banner says so.

**In M3** (wave W3) choosing a problem of another module shows that module
first, and a problem about a module alone (such as `B2C-E0221`) shows the
module.

## 4.5 Console (integrated terminal)

* xterm.js connected to the program's pseudo-terminal: colours, cursor
  movement, line editing and `Ctrl+C` all behave like a real console.
* The console is never a keyboard trap (§4.8). With no program running,
  `Tab` and `Shift+Tab` move the focus as usual. While a program runs they go
  to the program, and `Ctrl+Tab` moves the focus to the header's first
  enabled button; the terminal's accessible description names that key.
* The header shows state (`Running`, then the exit text of
  [07 §7.6.4](07-toolchain-build-run.md#764-exit-decoding): *Finished (exit
  code 0)*, *Finished with exit code 3*, *Stopped*, *Crashed: the program
  tried to use memory it doesn't own (segmentation fault / access
  violation)*, …), elapsed time,
  **■ Stop**, **⟲ Run again** and **Clear**, and while a program runs with
  its input open **End input**, which then reads *Input ended*: the
  program's next read of its input gets the end of the input, as from a
  file that has ended ([07 §7.6.5](07-toolchain-build-run.md#765-run-limits)).
  In pipe mode, where the terminal cannot turn `Ctrl+D` into the end of the
  input, `Ctrl+D` typed in the console does the same; in a pseudo-terminal
  `Ctrl+D` (Linux) and `Ctrl+Z` then Enter (Windows) work as in a real
  terminal. It also says *Running with IDE
  helpers* for IDE runs, and *process group only* when Linux cannot contain
  the program in a cgroup ([08 §8.14](08-security.md#814-residual-risks-accepted-documented-to-users)).
* A program that reads an input file shows *Input from “answers.txt”* (the
  file's name, never its path), and one in a terminal window of its own
  *In a separate window*; the console then reports how it ended. When no
  terminal window can be had (`noExternalTerminal`: no terminal program was
  found, or Linux contains the program by its process group only, so Stop
  could not reach it in a terminal), no dialog opens: the console says why
  and offers **Run in the console**, which runs the program in the console
  and sets *Where programs run* (Settings) to *In the console*.
* **▶ Run while a program is running** stops it (the header shows
  *Stopped*), builds if needed and runs again, exactly like ⟲ Run again.
* **Run options**: command-line arguments (an argv list editor, never a
  shell string) and the working directory (the project's folder or a
  sandbox folder), saved in the project; and, on this computer only, stdin
  from a file and *Run in external terminal*. **In M3** (wave W3) they are
  the *Run* section of the project settings page (§4.1): the arguments and
  the working folder are saved with the project's other settings, and an
  *On this computer* group, which applies at once and is never saved in the
  project, shows the input file's name, *Choose an input file…* (a native
  dialog) and *Type input in the console*, and *Run programs in a separate
  terminal window* (the machine setting of §4.12). The input file is kept
  for the project until the app ends, and only its name ever reaches the
  page. A program with an input file always runs in the console. A project
  that has never been saved runs in its sandbox folder.
* Output is batched to at most 60 updates/s. Scrollback is capped (default
  10,000 lines; 1,000–100,000 in Settings). When the program writes faster
  than the console can show, older output is dropped and replaced by a
  *"… N lines skipped"* marker ([07 §7.6.5](07-toolchain-build-run.md#765-run-limits)),
  or *"… output skipped"* when only part of one very long line was dropped.
  Clipboard writes via escape sequences (OSC 52) are disabled.
  Hyperlinks (OSC 8) are shown but open only after confirmation and only for
  `http`/`https`. **In M2** activating a link shows the full URL with a *Copy
  link* button and opens nothing.
* **In M2** opening or creating another project resets the console: output
  still queued from the old program is dropped and the terminal is fully
  reset.
* **Between runs** the console keeps earlier output as scrollback and never
  writes over it. Every run starts with the terminal's modes reset (the
  alternate screen left, colours, cursor visibility, scroll region) without
  moving the cursor, below a dim *── New run ──* line when there is output
  since the last Clear, and the view scrolls to the end. On Windows, whose
  pseudoconsole clears the screen and paints each new program from the
  top-left corner, the console first scrolls everything it shows, that line
  included, into the scrollback.
* **Clear** empties the screen and the scrollback; while a program runs, the
  line with the cursor (such as a prompt waiting for input) stays.
* The console scrolls by itself, never the panel around it, at any display
  scale and while a program writes; output arriving while the user has
  scrolled up does not move the view (a new run does). The mouse wheel
  scrolls the scrollback by whole lines; on a program's full screen it sends
  arrow keys, and a program that asks for mouse events gets it. The terminal
  is fitted to whole rows and columns inside its padding; while the console
  is resized, rows follow at once and columns once the width has settled
  ([07 §7.6.2](07-toolchain-build-run.md#762-spawning)).
* Program output is available to screen readers: the rows on screen are read
  line by line, moving past the first or last row scrolls through the
  scrollback, and new output is announced in batches, at most once a second.
  Output that pours in faster than anyone can listen to (more than 16 KiB
  given to the terminal at once) is not announced; a second after such a
  flood the rows on screen are offered again. Clear, opening another project
  and each run start the screen reader's view afresh, so a run's output is
  announced however much the run before printed.

## 4.6 Toolchain setup experience

* **First launch.** Toolchain discovery runs in the background. If a
  compatible g++ is found, the status bar shows it and nothing else happens.
* **No g++ found.** A friendly setup page explains what a compiler is and
  shows step-by-step instructions for the platform:
  * **Windows:** MSYS2 (recommended): install it, then run `pacman -S
    mingw-w64-ucrt-x86_64-gcc` in the *MSYS2 UCRT64* shell. Alternatively
    WinLibs via `winget install BrechtSanders.WinLibs.POSIX.UCRT`. *I installed
    it → Rescan* is available.
  * **Linux:** distro-specific commands (`sudo apt install g++`, `sudo dnf
    install gcc-c++`, `sudo pacman -S gcc`), detected from `/etc/os-release`.
  * *Choose g++ manually…* opens a native file dialog.
* **Toolchain settings page.** Lists all discovered toolchains with version,
  target, location, capabilities (C++ standards, `std::format`, sanitizers,
  SARIF diagnostics) and health checks. The user can select the default.

**In M2** the setup page and the toolchain list are one page:

* The page asks the backend for `toolchain_setup_info`
  ([02 §2.5](02-architecture.md#25-ipc-surface)): the platform, whether any
  usable toolchain exists, and the Linux distribution's `ID` and `ID_LIKE`
  (read from `/etc/os-release`, or `/usr/lib/os-release`, at most 64 KiB,
  with a strict parser). `debian` and `ubuntu` show the `apt` command;
  `fedora`, `rhel` and `centos` show `dnf`; `arch` shows `pacman`; anything
  else shows all three.
* The MSYS2 and WinLibs links open the fixed help links `msys2Install` and
  `winlibs` in the system browser ([08 §8.8](08-security.md#88-webview-and-ipc-hardening)).
* The list shows each toolchain's version, target, flavour (such as *MSYS2
  UCRT64*), location, capabilities and problems, marks the selected one, and
  offers *Select as default*, *Rescan* and *Choose g++ manually…*. While
  background discovery runs, the list says so and updates when it finishes.
* When the selected toolchain is missing or unusable, a build falls back to
  the first usable one in discovery order and says so with the warning
  `B2C-T1022` ([07 §7.2](07-toolchain-build-run.md#72-discovery)), never
  silently.
* Each install command has a *Copy* button, which confirms like the code
  panel's (§4.3).
* While the first discovery runs and no usable toolchain is known yet,
  ▶ Run stays enabled: the build waits for the discovery (at most 30 s,
  [07 §7.2](07-toolchain-build-run.md#72-discovery)) and the build output
  says so. Only when discovery has finished without a usable g++ does Run
  open the setup page.

## 4.7 Command palette and keyboard

* `Ctrl+Shift+P` opens the command palette (all commands, fuzzy searchable).
* `Ctrl+Space` opens Quick Insert ([03 §3.14](03-block-language.md#314-quick-insert-type-to-block)).
* **Full keyboard navigation** of the workspace, built on Blockly's keyboard
  navigation work: move between blocks and connections with the arrow keys,
  `Enter` to edit a field, `Ctrl+C`/`Ctrl+V`/`Delete`/`Ctrl+Z`/`Ctrl+Y` as
  usual.
* Default shortcuts: `F5` Run, `Shift+F5` Stop, `Ctrl+B` Build, `Ctrl+S` Save,
  `Ctrl+F` Find, `F12` Go to definition, `Shift+F12` Find references, `F2`
  Rename. All are remappable. **In M3** `Ctrl+F` on the canvas opens
  toolbox search (§4.2) until Find lands in M5.

**In M2:** keyboard navigation is the app's own editor plugin on Blockly 12's
core focus manager, cursor and shortcut registry (the maintained
`@blockly/keyboard-navigation` plugin would replace the validated clipboard,
drag blocks past the editing session and write HTML with `innerHTML`). The
arrow keys move between blocks and their fields and inputs, `Enter` edits a
field, `M` picks a block up so the arrow keys choose where it goes (the
places a pointer drag could drop it, type rule included, with the block
typed as if it were already in each place and counted as absent from the
input it leaves, so a place it cannot fit is never offered,
[03 §3.3](03-block-language.md#33-block-shapes); `Enter` puts it there,
`Escape` cancels; an empty C-block goes between two statements
where a pointer drag would wrap them, since wrapping
([03 §3.3](03-block-language.md#33-block-shapes)) comes to the keyboard
with the non-drag alternatives in M5), `T` opens the toolbox, whose
categories and blocks are reached with the arrow keys (adding a block from
it is one undo step; `↓`/`↑` also stop on its buttons, such as *Make a
variable*, its headings and its notes, and a getter is announced with the
group it is listed in), and copy, paste, duplicate, delete, undo and the
block menu (`Ctrl+Enter`)
act on the keyboard focus. `Ctrl+=` / `Ctrl+-` zoom the canvas around its
centre and `Ctrl+0` resets the zoom to 100 %, and the new zoom is announced;
`Ctrl` + wheel and a pinch zoom around the pointer, and the plain wheel
scrolls. The shortcuts `F5`, `Shift+F5`, `Ctrl+B` and `Ctrl+S` work, and
`Ctrl+Z` and `Ctrl+Y` undo and redo the block editor's changes also while the
focus is outside the canvas (§4.1); the command palette, remapping, Find, Go
to definition, Find references and Rename come in M5, and
Quick Insert in M3. A checkbox is announced by its words and its state
(*checkbox “share with other modules”, ticked*) in both label modes.
**In M3** (R13) `Enter` on an expression slot, or a printable key but `M`
and `T`, opens its editor; `Enter` or `Tab` ends the edit and `Escape`
restores the slot ([03 §3.4](03-block-language.md#34-expression-slots)).
The block menu key `Ctrl+Enter` on a slot opens the menu of the block it is
in for that slot (with *Expand into blocks*), its first item highlighted; on any
other block it is the block's own menu, with *Collapse to text* when it
applies.
Full screen-reader announcements for the workspace and
the accessibility audit are M5 work. Copy, cut, paste and duplicate
(`Ctrl+D`) use the validated clipboard format
([05 §5.12](05-project-format.md#512-clipboard-format)). `Ctrl+R`,
`Ctrl+Shift+R` and `Ctrl+F5` never reload the window, and the webview's own
context menu (which offers *Reload*) appears only over editable text, the
console and selected text.

## 4.8 Accessibility

* WCAG 2.2 AA for all app chrome: contrast, focus visibility, target sizes and
  reflow.
* Screen-reader support: ARIA roles and labels for panels. Blocks are
  announced with their full textual form ("if guess less than secret, then, 1
  statement"); a type field is read as its menu shows it, a list or a
  struct or enum included ("create Action variable action").
* Colour is never the only signal. Categories have icons, diagnostics have
  icons and text, and Raw C++ has a pattern and a badge.
* Themes: Light, Dark, High Contrast (light and dark), and a colour-blind-safe
  category palette. UI scale is adjustable from 75% to 200% independently of
  block zoom.
* Reduced motion is respected (no animated glow when the OS setting is on).
* Blockly's built-in prompt, confirm and alert boxes (for example when
  renaming) are replaced by the app's accessible dialogs, which use Radix UI
  primitives.
* **In M2** every panel and dialog is checked with axe-core in the component
  tests and reachable by keyboard, and the Tab order runs toolbar, toolbox,
  the toolbox's blocks, canvas, the canvas's zoom controls, the *Resize the
  toolbox* separator, then the docks. The canvas and the toolbox's blocks
  have names and describe their keys; a polite live region announces the
  block or place the keyboard reaches; Blockly's own animations, and the
  toolbox's scroll to a category, follow the reduced-motion setting; focus
  returns where it was when a dialog closes, the block canvas included; and
  it stays in the editor when the focused block is deleted or the toolbox's
  blocks are rebuilt.
  The manual screen-reader pass (NVDA, Orca) follows
  [the M2 accessibility checklist](../manual-tests/m2-accessibility.md). The
  High Contrast themes, the checked colour-blind-safe palette, UI scaling,
  24 px splitter targets and non-drag alternatives come in M5.
* **In M3** (R13) a slot's editor is labelled *Expression for A in
  “add”* (the input's label and the block's friendly name, as the Problems
  path names it), has `aria-invalid` while the slot has a problem and
  `aria-describedby` pointing to its first message, and the editor's live
  region says *Expression has an error: …* once per new message, when
  typing pauses, not per keystroke. The token colours are at a contrast of
  4.5:1 or more on the slot in both themes, and a problem is also
  underlined and named. *Expand into blocks* and *Collapse to text* are
  announced (*Expanded into 4 blocks*, *Collapsed to text*). Slot text is
  C++ in both label modes, since it is C++
  ([03 §3.4](03-block-language.md#34-expression-slots)).
* **In M3** (wave W4) the *Appearance* setting (§4.12) chooses *Follow the
  system*, *Light* or *Dark*, and the whole window changes at once: the
  app, the blocks and the console, which is light in the light theme and
  keeps every text colour at a contrast of at least 4.5:1 in both. The
  window's title bar follows the system.
* **In M2** the app and the blocks follow the system's light or dark setting;
  the console is dark in both. Controls the webview draws itself, such as the
  Debug/Release drop-down, are styled explicitly, so their contrast holds in
  both themes; this is checked in the running app on both systems. A page's
  heading takes the focus when the page opens, and shows its focus ring once
  the keyboard is in use (after Tab).

## 4.9 Localisation

* UI strings live in ICU MessageFormat catalogs (`src/i18n/<locale>.json`).
  Block labels live in catalog TOML under per-locale label tables.
* The generated C++ is always the same regardless of UI language. User
  identifiers are the user's own, and support helper names are English.
* Friendly diagnostics are localised. The raw g++ text is shown as produced
  (g++ runs with `LC_ALL=C.UTF-8` for parsing stability; see [07 §7.5](07-toolchain-build-run.md#75-compiling)).

## 4.10 Project lifecycle UX

* **Start page.** New project (templates: *Empty*, *Hello World*, *Guessing
  Game*, *Text Adventure*, *Class Example*, …), *Open…*, recent projects,
  example gallery.
* **Autosave.** A recovery snapshot is written every 30 s and on blur. After a
  crash, the start page offers to restore it.
* **Save.** Explicit `Ctrl+S`; the top bar shows `•` after the project name
  when there are unsaved changes (§4.1); closing with unsaved changes prompts.
  A save asked for while another is still running is not dropped: once that
  one has saved, it runs and writes what the editor shows then. After a
  cancelled *Save as…* or a failed save it does nothing more (it was the same
  request), and it never saves a project opened after it was asked for.
* **Untrusted project.** The open flow shows the Restricted Mode banner
  ([08 §8.3](08-security.md#83-workspace-trust-and-restricted-mode)).
* **Export.** *Export as C++ project…* (in the ≡ menu) writes `src/`,
  `CMakeLists.txt`, `Makefile`, `README.md` and `.b2c-export.json` into a
  folder named after the project in a folder chosen in a native dialog
  ([06 §6.11](06-compiler-pipeline.md#611-export)). When that folder holds
  an earlier export of this project, a native dialog asks whether to
  replace it (*Cancel* by default); *Replace* rewrites or removes only the
  files the earlier export wrote and that are unchanged since, and keeps
  every other file. A folder that holds anything else, or another
  project's export, is refused before any question, and so is a define
  that CMake or make cannot pass. Export writes only code, as the code
  panel shows it, so it is allowed in Restricted Mode.

**In M2:**

* **Templates** are a closed set bundled in the app: *Empty* (one module
  `main` with an empty *when program starts* block) and *Hello World*. The
  other templates and the example gallery come with the full set in M5; the
  guessing game is built from *Empty*. A new project gets a fresh project ID
  and the default C++ standard from the settings, and it is trusted, so it can
  be built and run before its first save
  ([08 §8.3](08-security.md#83-workspace-trust-and-restricted-mode)).
* **Recent projects** lists up to 10 entries, newest first, with the project
  name and where it is. An entry whose file is gone stays in the list; opening
  it says so and offers to remove it.
* **One project per window.** Opening or creating another project first asks
  about unsaved changes and then closes the current one. The current project
  is closed only once the other one is shown, so a cancelled dialog or a file
  that does not load leaves it open. A new project that has not been edited
  has no unsaved changes.
* **Unsaved changes.** Moving blocks counts as a change, because block
  positions are saved; scrolling and zooming do not, but the current viewport
  is written into the file whenever it is saved. Closing the window, opening
  another project and quitting all ask *Save*, *Don't save* or *Cancel*
  ([02 §2.6](02-architecture.md#26-process-model-and-concurrency)).
* **Recovery.** While the project has unsaved changes, a snapshot is written
  every 30 s and when the window loses focus ([05 §5.10](05-project-format.md#510-saving-and-recovery)).
  After a crash, the start page lists the snapshots of app instances that are
  no longer running and offers *Restore* or *Discard*. Several instances of
  the app can run at once without offering each other's snapshots. Restoring
  waits for, and holds back, New, Open and Save like they hold back each
  other: it asks about the open project's unsaved changes first and closes
  that project only once the restored one is shown. *Discard* asks for
  confirmation, because discarded work cannot be recovered. Autosave pauses
  while a save runs, and a save waits for a snapshot being written.
* **Changed on disk.** When the open file changes outside the app, a dialog
  offers *Reload* or *Keep mine (save as…)*. When the file was deleted or
  renamed, only *Keep mine* is offered. Saving never overwrites a file that
  changed on disk. *Not now* (or closing the dialog) changes nothing; the
  next save is refused again and asks again. When there are unsaved changes,
  *Keep mine* is the suggested answer and *Reload* says that it discards them.
  Reload waits for a save in progress, deletes the recovery snapshot of the
  changes it replaces, and checks trust again.
* **Untrusted project.** The Restricted Mode banner explains why Build and Run
  are disabled and offers *Trust…*, which opens the backend's native trust
  dialog, whose default button is *Stay in Restricted Mode*. The banner stays
  under the toolbar while the project is restricted. *Revoke trust* is on the
  Settings page, in a *This project* section that says why the open project
  is trusted (its own record, its folder, or created here); it is offered
  only for a project's own record.
* *Export* came in M3 (wave W3).

## 4.11 Debugger (later phase)

* Click a statement block's left edge to toggle a **breakpoint** (red dot).
* **Debug ▶** runs under GDB (MI mode). The executing block glows, and *Step
  over / Step into / Step out / Continue* work at **block granularity**
  (stepping until the source map points to a different block).
* The **Variables panel** shows in-scope symbols with their block-level names
  and values. The **Call stack** shows function blocks.
* **Trace run** (no debugger needed) instruments the build to report the
  current block through the event side channel, giving Scratch-like "glow"
  while the program runs, throttled to 60 Hz ([07 §7.7](07-toolchain-build-run.md#77-runtime-event-side-channel)).

## 4.12 Settings page

The Settings page edits the machine settings
([05 §5.9](05-project-format.md#59-machine-local-data)). A change is saved at
once and applies to every project on this computer; nothing on the page is
stored in a project.

* **Appearance:** the colours, *Follow the system* (light or dark as the
  computer is set, and changing when it does), *Light* or *Dark* (§4.8).
* **Blocks:** the *Expert mode* switch, *Block labels* (*Friendly* or *C++*,
  [03 §3.5.2](03-block-language.md#352-friendly-and-c-display-modes)) and
  *Show advanced blocks* (§4.2; a project can also ask for the advanced
  blocks on its project settings page, §4.1). Blocks already in a project
  stay as they are.
* **Code style:** the indent width of the generated C++, 2 or 4 spaces (§4.3).
* **Run on errors:** *Disable Run* or *Show problems* (§4.4).
* **Where programs run** (M3): *In the console* or *In a separate terminal
  window*, which opens a terminal window of its own for each run while the
  Console tab says how it ended (§4.5,
  [07 §7.6.2](07-toolchain-build-run.md#762-spawning)). A program that reads
  its input from a file always runs in the console.
* **Console:** the scrollback, 1,000 to 100,000 lines.
* **Toolchain:** a link to the toolchain page (§4.6), where the default
  compiler is selected.
* **Build cache:** *Clear build cache* deletes every cached build that is not
  in use and reports the space freed
  ([07 §7.5.1](07-toolchain-build-run.md#751-build-directory)). It asks for
  confirmation inside the app; it is not a security decision, so there is no
  native dialog.
* When `settings.json` held an invalid value, was corrupt or came from a newer
  version, the page says which settings were reset or left as they were.
  When the app starts with such notices, a banner under the toolbar says so
  until the Settings page is opened or the banner is dismissed.

Lint levels, the build and run settings (M5) and the machine-local extra
flags and environment pass-through list (M4) join the page later.

## 4.13 What the M2 editor includes

M2, the desktop editor MVP ([10 §10.1](10-roadmap.md#101-milestones)),
implements the parts of this chapter marked *In M2* above. Everything below
arrives in a later milestone, and **M2 has no UI entry point for it**: no
greyed-out menu items, buttons or shortcuts that lead nowhere.

| Milestone | Not in M2 |
| --- | --- |
| M3 | Typing in expression slots, *Expand* / *Collapse* and Quick Insert (`Ctrl+Space`); the type picker popover; collection, string, struct, enum, file, error, random and time blocks; multi-module projects and headers (the module strip with adding, renaming, deleting and moving modules, built in wave W3); *Export* (`project_export_dialog`); the friendly g++ message catalog; globals, constants, math functions, conversions and organisation blocks; Textbook style; the Friendly / C++ label switch and *Show advanced blocks*; toolbox search; the project settings dialog (standard, options, configurations, defines); run options (arguments, working directory, stdin file, external terminal); quick fixes and *Copy bug report*; feature gating in the UI |
| M4 | Classes, lambdas, memory, templates and concurrency blocks; library packs and the *Libraries* category; Raw C++ blocks and the *Contains Raw C++ (n)* indicator; the extra-flags and environment pass-through settings |
| M5 | Outline, frames, search, rename (`F2`), go to definition (`F12`), find references (`Shift+F12`), snippets, minimap, tidy-up beyond *Clean up blocks*, collapse to signatures, back/forward and bookmarks; the debugger, breakpoints, trace glow and runtime errors on blocks (§4.11); localisation; the command palette and remappable shortcuts; Focus and Presentation modes; swapping and splitting docks; High Contrast themes and the checked colour-blind-safe palette; lint levels (*Change level…*, lint lists); build and run settings (timeouts, cache size, link mode, caps); the example gallery and the full template set; *Export diagnostics bundle* |
| M6 | The updater and the first-run update question, sandboxed runs, installers |
