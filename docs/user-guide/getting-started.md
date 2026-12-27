# Getting started

This page takes you from the first start of Blocks2Cpp to a number-guessing
game you built from blocks and played in the app's console, and then shows
the tools for bigger programs: lists, structs and files, modules, run
options and export. It describes the desktop editor as milestone M3 delivers
it: what is not in this version is listed [at the end](#what-is-not-here-yet).

## What you need

- **Windows** 10 (version 1809 or later) or 11, or **Linux** on a 64-bit PC
  (Ubuntu 22.04, Fedora 39, Debian 12 or newer).
- **g++ 11 or newer**, the free C++ compiler of GCC. If you do not have it
  yet, Blocks2Cpp shows you how to install it (see
  [Setting up a compiler](#setting-up-a-compiler)). Blocks2Cpp never downloads
  a compiler for you.
- **Blocks2Cpp itself.** There are no installers yet; they come with the 1.0
  release work. Until then you build the app from its source code with
  [`BUILDING.md`](../../BUILDING.md) and start it as its section
  [Run Blocks2Cpp](../../BUILDING.md#run-blocks2cpp) describes.

## The first start

The app opens on the **Start** page:

- **New project** offers two templates: _Empty project_ (a _when program
  starts_ block, ready for your own program) and _Hello World_ (a small
  program that prints a greeting).
- **Open a project** has an _Open…_ button, which shows your system's file
  dialog.
- **Recent projects** lists up to ten projects you opened or saved, newest
  first. The button next to each one removes it from the list.

While the start page is shown, Blocks2Cpp looks for g++ on your computer in
the background. When it finds one, the status bar at the bottom of the window
names it (for example _g++ 13.3.0_) and nothing else happens. When it finds
none, the **Set up a C++ compiler** page opens by itself.

## Setting up a compiler

The setup page explains what a compiler is and shows the steps for your
system. Each command has a button that copies it.

On **Windows** there are two ways:

1. **MSYS2** (recommended): install MSYS2 from its website (_Open msys2.org_
   opens it in your web browser), open the **MSYS2 UCRT64** shell from the
   Start menu, and run:

   ```sh
   pacman -S mingw-w64-ucrt-x86_64-gcc
   ```

2. **WinLibs**: in a Command Prompt or PowerShell window, run:

   ```sh
   winget install BrechtSanders.WinLibs.POSIX.UCRT
   ```

On **Linux** the page shows the command for your distribution, read from
`/etc/os-release` (all three when it cannot tell):

```sh
sudo apt install g++        # Debian, Ubuntu and their relatives
sudo dnf install gcc-c++    # Fedora, RHEL, CentOS and their relatives
sudo pacman -S gcc          # Arch Linux and its relatives
```

Then come back and press **I installed it → Rescan**. If your g++ is in a
folder Blocks2Cpp does not search, press **Choose g++ manually…** and pick the
program yourself (on Windows, a file named `g++.exe`).

Once a compiler works, the same page lists every compiler found, with its
version, target, location, the C++ standards it supports and its health
checks, and **Select as default** chooses the one to build with. You can come
back to this page at any time by clicking the compiler's name in the status
bar.

## A tour of the window

Open a project (for example _New project → Empty project_) to see the editor:

- **The toolbar** at the top: the **≡** main menu (_New project…_, _Open…_,
  _Save_, _Save as…_, _Rename project…_, _Project settings…_, _Export as C++
  project…_, _Undo_, _Redo_ and _Close project_), the project's name with a
  **•** while there are unsaved changes, the **Debug / Release** choice,
  **► Run**, **■ Stop**, **Build** and **Settings**.
- **The toolbox** on the left: the categories Program, Variables, Math,
  Logic, Text, Control, Loops, Input / Output, Functions, Collections, Types,
  Files and Errors. Click a category to scroll the list of blocks beside it
  to that category, then drag a block onto the canvas. To find a block by
  name, see [Find blocks faster](#find-blocks-faster).
- **The module strip** above the canvas shows the project's modules (see
  [Modules and the project settings](#modules-and-the-project-settings)).
- **The canvas** in the middle, where you snap blocks together: drag a block
  until a grey shadow shows where it will go, then let go. An empty C-block
  (such as _if_ or a loop) dropped on a block wraps that block and the blocks
  below it. Drag empty canvas or turn the mouse wheel to move around. The
  buttons at its top right zoom out (**−**) and in (**+**), go back to 100 %
  (the button that shows the zoom), and **Show all** scrolls to your blocks
  without zooming; `Ctrl` + the mouse wheel zooms too.
- **The C++ panel** on the right shows the C++ your blocks become, updated as
  you edit; the editor works it out in the background, so editing does not
  wait for it. Click a line of code to select the block it came from; select
  a block to highlight its code. Its file list starts with the module's
  `.cpp` file; a module that shares something with other modules also has a
  header (`.hpp`), and a project with several modules lists the other
  modules' files and `b2c_support.hpp` after it.
- **The bottom panel** has three tabs: **Problems** (what is wrong, and
  where), **Console** (where your program runs) and **Build output** (what
  the compiler said).
- **The status bar** says whether the project is saved, shows the build
  configuration and the C++ standard, and names the compiler.

## Build a guessing game

The game: the computer picks a random whole number from 1 to 100, you type
guesses, and it answers _Too low!_, _Too high!_ or _Correct!_ until you find
it. When you are done, your blocks read:

```text
when program starts
│ create int variable secret = random integer from 1 to 100
│ create int variable guess = 0
│ print "Guess a number from 1 to 100!"
│ repeat until (guess = secret)
│ │ ask "Your guess: " and save answer in guess (keep asking until valid)
│ │ if (guess < secret) then
│ │ │ print "Too low!"
│ │ else if (guess > secret)
│ │ │ print "Too high!"
│ │ else
│ │ │ print "Correct!"
```

1. **Start a project.** On the start page, choose _New project → Empty
   project_. The canvas shows a _when program starts_ block: everything
   attached below it runs when the program starts.
2. **Make the secret number.** In **Variables**, press _Make a variable_,
   type `secret` and press **Next**, then choose `int` (a whole number). A
   _create int variable secret = 0_ block appears under _when program
   starts_. From **Math**, drag _random integer from 1 to 6_ onto the `0`, so
   it replaces it, then click the `6` and type `100`.
3. **Make the guess.** From **Variables**, drag _create int variable value =
   0_ below the first one. Click the name _value_ and type `guess`. Leave its
   value at `0`.
4. **Say hello.** From **Input / Output**, drag a _print_ block below the
   variables. Click its text and type `Guess a number from 1 to 100!`. The
   quotes around it stay: they are what make the words text.
5. **Repeat until the guess is right.** From **Loops**, drag _repeat while_
   below the print, then click _while_ and choose _until_ in its menu. From
   **Math**, drag the comparison block (`0 < 0`) into the loop's condition
   and choose `=` in its middle. Then open **Variables**, which has a block
   for each of your variables, and drag `guess` into the left side of the
   comparison and `secret` into the right side.
6. **Ask for a guess.** From **Input / Output**, drag _ask "Your answer: "
   and save answer in …_ into the loop. Change the question to _Your guess:_
   (with a space after the colon) and choose `guess` in the variable menu. Until you do, the block shows an
   error badge and Problems explains it: that is how Blocks2Cpp shows a
   mistake on the block that has it.
7. **Answer the guess.** From **Control**, drag _if_ below the ask, inside the
   loop. Press the **⊕** after _else if_ to add an _else if_ part, and the
   **⊕** after _else_ to add the _else_ part (a **⊖** takes a part away
   again). Put a comparison `guess < secret` into the first condition and
   `guess > secret` into the second, and a _print_ into each of the three
   parts: `Too low!`, `Too high!` and `Correct!`.

Watch the C++ panel while you build: every block you add appears there as
C++, and clicking a line selects its block. The connection checker helps
too: a block that does not fit a slot (text where a number must go, for
example) does not snap into it.

**Typing into a slot.** Instead of a block, you can type C++ into any value
or condition slot: click it (or reach it with the keyboard and press
**Enter**, or just start typing) and write, say, `guess - secret` or
`score * 2 + bonus`. The text is coloured as you type (numbers, text,
variables, functions and operators each have their own colour), and names
are looked up among the variables and functions that exist there. **Enter**,
**Tab** or a click elsewhere keeps what you typed, as one step that
**Ctrl+Z** takes back; **Escape** puts the slot back as it was. In a slot
that holds text, what you type replaces the words inside the quotes; press
**Ctrl+A** first to replace the quotes too. On a slot
that shows a variable menu, choose _Type an expression…_ at the top of the
menu. Something the editor cannot understand yet, such as a misspelt name,
is kept as you typed it and underlined with a wavy line; its message is in
the slot's tooltip and in Problems, and for a name that is one or two
letters off Problems offers a fix such as _Fix: Use “score”_. A name that
could mean two things, such as your own function `max` and the standard
`std::max` with _Textbook style_ on, is kept as typed too: write it in full
(`::max` or `std::max`), or choose _Fix: Use “::max”_ or _Fix: Use
“std::max”_.

**Blocks and text, both ways.** Right-click a slot (or reach it with the
keyboard and press **Ctrl+Enter**) and choose _Expand into blocks_: what it
holds becomes blocks, so `a * (b + 1)` becomes a _×_ block with a _+_ block
in it, and the numbers and variables stay in their slots. The other way, a
block's _Collapse to text_ turns it and the blocks in it into C++ in the slot
it sits in, with only the brackets it needs. The program stays the same,
and one **Ctrl+Z** takes either back. _Collapse to text_ is offered only
when nothing would be lost: not for a block with a comment, a disabled or
collapsed block, an enum value, a _join_ of text with a number, or a block
that typed C++ cannot write yet.

## Run it

Press **► Run** (or **F5**). Blocks2Cpp builds the program first (the
**Build output** tab shows how it goes), then runs it in the **Console**:

```text
Guess a number from 1 to 100!
Your guess: 50
Too high!
Your guess: 25
Too low!
…
Correct!
```

Click into the console and type each guess followed by **Enter**. When the
program ends, the console's header says **Finished (exit code 0)**.

- **■ Stop** (or **Shift+F5**) stops a running program; the header then says
  _Stopped_.
- **⟲ Run again** runs it once more; **Clear** empties the console.
- **Build** (or **Ctrl+B**) only builds. When nothing changed since the
  last build, the Build output just says _Up to date_.

**When Run is held back.** While the project has errors, ► Run is disabled
and its hint says how many (_2 errors – click to see the first_); clicking it
shows the first one in Problems. Each problem has a _Learn more_ link to the
diagnostics reference. Settings can make Run open Problems instead (see
[Settings](#settings)); either way, a project with errors is never built.

**Blocks left loose.** A block you leave on the canvas, outside _when
program starts_ or a function, is kept but does not run. It shows a ⚠
warning (_This block isn't attached to 'when program starts' or a
function_), and ► Run still works: the program runs without it, also when
you have not chosen its variable yet. Attach the block to run it, delete it,
or disable it (_Disable Block_ in its right-click menu) to keep it without
the warning. A variable created in a loose stack can be chosen in the blocks
below it in that stack, so you can build a stack on the side and attach it
when it is ready.

## Save it

Press **Ctrl+S** (or **≡ → Save**). A new project has no file yet, so your
system's save dialog asks where to put it; projects are saved as `.b2c`
files. The **•** after the name disappears, and the status bar says _Saved_.
Closing the window, opening another project or quitting with unsaved
changes asks whether to save them first.

**If the app crashes**, your work is not lost: while a project has unsaved
changes, Blocks2Cpp keeps a copy every 30 seconds and whenever the window
loses focus. The next time it starts, the start page offers to **Restore** or
**Discard** that copy.

**If the file changes outside the app** (another program edits or deletes
it), a dialog asks whether to **Reload** it, **Keep mine (save as…)** to save
your version elsewhere, or decide **Not now**. Blocks2Cpp never overwrites a
file that changed on disk.

## Projects from somewhere else: Restricted Mode

A project you did not create on this computer (downloaded, copied from a
friend, or one of the examples in the repository's `examples/` folder) opens
in **Restricted Mode**. A banner under the toolbar says why. You can look at
and edit its blocks and read its C++, but **Build and Run stay off**, because
building and running a program lets it do anything you can do on your
computer.

When you know where the project comes from, press **Trust…** in the banner.
Your system's dialog lists what in the project is worth a second look and
offers three choices:

- **Trust this project**: build and run this project.
- **Trust everything in this folder**: build and run every project in this
  folder and the folders below it.
- **Stay in Restricted Mode**: keep editing and reading the C++ without
  building or running it. Escape and closing the dialog do the same.

On Windows, a file downloaded from the Internet gets a stronger warning.
Projects you create in the app are trusted from the start. If a trusted
project's Raw C++ code, libraries or defines change outside the app, it opens
in Restricted Mode again. To take trust back, open **Settings**: its _This
project_ section says why the open project is trusted and offers **Revoke
trust**.

## Find blocks faster

- **Search the toolbox.** Press **Ctrl+F** on the canvas, or choose _Search
  blocks…_ in the canvas's right-click menu. A search field opens over the
  top of the toolbox: type a few letters, and a _Search results_ category
  shows the matching blocks, best first, to drag out as from their own
  category. C++ words work too: `cout` finds _print_, `vector` the list
  blocks. **Escape** gives the categories back.
- **Quick Insert.** Press **Ctrl+Space** on the canvas, or choose _Insert a
  block…_ in its right-click menu. Type a block's name and press **Enter**
  to insert the block that is chosen in the list, or type a line of C++ and
  Quick Insert makes its block, read by the same parser as the slots:
  - variables: `int total = 5`, `const double rate = 0.5`,
    `std::vector<int> scores`, `auto half = total / 2`, `x = y + 1`,
    `p.x = 3`, `v[i] = 0`, `x += 2` (and `-=`, `*=`, `/=`, `%=`), `x++`,
    `--x`;
  - printing: `print "hi", x` or `std::cout << "hi" << x << std::endl`
    (`endl` or a last `"\n"` ends the line);
  - control: `if x > 3`, `while running`, `repeat 10`,
    `for (int i = 0; i < 10; ++i)` or `for i = 0 to 10`,
    `for (auto& p : players)` or `for p in players`, `return x`, `break`,
    `continue` (brackets around a condition and a last `{` are fine);
  - calls: `greet("Ada", 3)`, `v.push_back(3)`, `v.clear()`, `s.erase(3)`,
    `std::ranges::sort(v)`.

  A last `;` is fine too. The block goes where the keyboard cursor is when it
  fits there, otherwise after the selected block (or loose on the canvas);
  one Undo takes it away again, and after an _if_ or a loop the keyboard
  cursor is in its body. A name in the line must be a variable or function
  that exists there (a new one only after its type, as in `int total`).
  When a line gives no block, Quick Insert says why above the results, with
  the part it is about underlined, and the results stay. **Escape** closes
  Quick Insert.

## Types, lists and structs

Click a block's type (such as `int` on a _create … variable_ block) to open
the **type picker**. It has a search box and three groups: _Common_ (the
types the block takes, such as `int`, `double` and `string`), _My types_
(your structs and enums) and _Collections_ (list, deque, set, map,
queue, stack and priority queue). Choosing a collection asks for the type of
what it holds, step by step, so _map from ▸ string to ▸ int_ is three
choices. You can also type the type, in words or in C++: `list of int`,
`map from string to list of int`, `vector<int>`. **Enter** chooses (for a
collection, it goes on to the next step), **Escape** closes without a
change.

The **Collections** category holds the blocks that work on any collection
(_add_, _item_, _length of_, _sort_, …), and **Loops** has _for each_ over
a collection. **Types** defines a _struct_ (a record of named fields, such
as a `Student` with a `name` and a `mark`) or an _enum_ (a list of named
values); once a struct exists, Types offers a _new Student with …_ block
for it. **Files** reads and writes text files, and **Errors** throws and
catches errors. The [block reference](../reference/blocks/README.md) lists
every block with the C++ it becomes.

The example projects show these blocks at work: `grade_average.b2c` (a
list), `student_records.b2c` (a struct and sorting), `word_count.b2c` (a
file), `dice_statistics.b2c` (a map), `bank_menu.b2c` (an enum and _switch
on_) and `input_validation.b2c` (errors), in the repository's
[`examples/`](../../examples/README.md) folder.

## Problems and quick fixes

Problems lists every message about your blocks; clicking one selects its
block. Some problems come with a fix, offered as a **Fix: …** button in the
problem's row and in the block's right-click menu: _Create variable
“score”_ for a variable that does not exist yet, _Add a “return” block at
the end_, _Add cases for …_ for a _switch on_ an enum that leaves some of
its values out, _Add “when program starts”_, and _Give back a value_ for a
_return_ block that needs one. A fix is one change: one Undo takes it back.

The common messages of g++ itself are shown in plain words; **Show C++
compiler message** shows what g++ wrote. If g++ fails on C++ that
Blocks2Cpp made from blocks without a problem, the message says _This looks
like a bug in Blocks2Cpp_ and offers **Copy bug report…**: a dialog shows
the report before anything is copied, and your blocks and the generated C++
are only included when you tick _Include my blocks and the generated C++_.
_Copy_ puts the report on the clipboard; Blocks2Cpp sends nothing anywhere.

## Settings

**Settings** in the toolbar opens a page whose changes are saved at once and
apply to every project on this computer:

- **Appearance**: the colours, _Follow the system_ (light or dark as your
  computer is set), _Light_ or _Dark_.
- **Blocks**: **Expert mode** turns both of the settings below it on or off:
  _Block labels_, _Friendly_ (plain words, such as “add (x) to [scores]”)
  or _C++_ (such as `scores.push_back(x)`), and _Show advanced blocks_,
  which adds the blocks most programs do not need to the toolbox. Both labels give the same
  C++, and blocks already in a project stay as they are.
- **Code style**: indent the C++ by 2 or 4 spaces. The C++ panel and your
  builds use the same code.
- **Run on errors**: _Disable Run_ (the default) or _Show problems_.
- **Where programs run**: _In the console_ (the default) or _In a separate
  terminal window_, which opens a terminal window for each run while the
  Console tab says how it ended. On Linux this needs one of `xterm`,
  Konsole, Xfce Terminal, kitty, Alacritty or foot; GNOME Terminal is not
  used, as _Stop_ could not end a program running in it.
- **Console**: how many lines the console keeps (1,000 to 100,000).
- **Toolchain**: a link to the compiler page.
- **Build cache**: **Clear build cache** asks first, then deletes the
  programs Blocks2Cpp built and kept, except those in use, and says how much
  space it freed.

_Back to the editor_ returns to your project.

## Modules and the project settings

A bigger program can be split into **modules**, one canvas each, which
become one `.cpp` file each. The strip above the canvas shows a button per
module: click one (or use the arrow keys in the strip) to show it, **⊕** to
add a module, and **⋯** (or a right click on a module) to rename, delete or
move it; the first module names the program. Deleting a module can be
undone with _Undo delete module_ in **≡** until the next module change.
Tick _share with other modules_ on a _define_, _struct_, _enum_ or _global_
to use it from the other modules: Blocks2Cpp writes its declaration into the
module's header (`<module>.hpp`) and includes that header where it is used.

**≡ → Project settings…** edits what is stored in the project, in five
sections: _Project_ (its name), _Language_, _Blocks_ (the project's own _Show
advanced blocks_, for everyone who opens it), _Build_ (the Debug and
Release configurations: optimisation, warnings, debug information, the
sanitizers and hardening, and the project's defines) and _Run_ (see
[Program input and arguments](#program-input-and-arguments)). Compiler flags
are never stored: Blocks2Cpp makes them from these choices. Under
_Language_ are the C++ standard (C++17 to C++26), GNU extensions and
**Textbook style**, which writes `using namespace std;` in every `.cpp`
that uses the standard library (one that includes a standard header), so
the code says `cout` instead of `std::cout`, as many textbooks do. A
struct, enum or namespace named like a part of `std` (such as `list`) then
shows a problem until you rename it, in a module whose `.cpp` has the line;
turning Textbook style off removes those problems. _Save changes_ applies
the page as one change, and _Cancel_ leaves everything as it was.

## Program input and arguments

The _Run_ section of the project settings says how a program starts:

- **Arguments**: the words the program gets on its command line, one per
  row, which _with arguments_ on _when program starts_ reads.
- **Working folder**: _The project's folder_ (where the `.b2c` file is) or
  _A sandbox folder for this project_, an empty folder of its own. A file
  block with a relative path, such as `poem.txt`, finds its file there. A
  project that has never been saved runs in its sandbox folder.
- **On this computer** (applied at once, never saved in the project):
  _Choose an input file…_ makes the program read its input from a file
  instead of the console, and _Type input in the console_ goes back. The
  console's header then says _Input from “answers.txt”_. _Run programs in
  a separate terminal window_ is the same setting as on the Settings page;
  a program with an input file always runs in the console.

While a program runs and reads typed input, **End input** in the console's
header ends its input, as if a file had ended there: a program that reads
until there is no more input can then finish.

## Export a C++ project

**≡ → Export as C++ project…** writes your project as an ordinary C++
project, to build without Blocks2Cpp: the C++ files in `src/`, a
`CMakeLists.txt`, a `Makefile` and a `README.md` that says how to build it,
in a folder named after the project inside the folder you choose. When
that folder holds an earlier export of the project, a dialog asks first:
_Replace_ rewrites only the files the earlier export wrote and nobody
changed since, and keeps every other file. Export writes only code, so it
works in Restricted Mode too.

## Keyboard

| Keys       | What they do                                 |
| ---------- | -------------------------------------------- |
| F5         | Run (building first when needed)             |
| Shift+F5   | Stop the running program or build            |
| Ctrl+B     | Build                                        |
| Ctrl+S     | Save                                         |
| Ctrl+C / X | Copy or cut the selected blocks              |
| Ctrl+V     | Paste                                        |
| Ctrl+D     | Duplicate the selected block                 |
| Ctrl+Z / Y | Undo or redo                                 |
| Ctrl+F     | Search the toolbox (on the canvas)           |
| Ctrl+Space | Quick Insert (on the canvas)                 |
| Ctrl+Tab   | Leave the console while a program is running |

The canvas works with the keyboard alone, too: Tab moves through the
toolbar, the toolbox, its blocks and the canvas; on the canvas the arrow keys
move from block to block, **Enter** edits a field, **M** moves the block (the
arrow keys choose where, Enter puts it there), **T** opens the toolbox to add
a block, and **Ctrl+Enter** opens the block's menu (on a slot, the menu of
the block it is in, with _Expand into blocks_).

## What is not here yet

This version of the editor has the blocks of
[the block reference](../reference/blocks/README.md) and nothing that a later
milestone adds. Quick Insert reads the lines above, not _Insert as Raw
C++_ (Raw C++ blocks come in M4). There are
no blocks for classes, lambdas, pointers and memory, templates or threads, no
library packs or Raw C++ blocks, no blocks that delete files or list a
folder, and no random seed or clock (milestone M4); no debugger, outline, rename or
search across the project (M5); and no installers (M6). The app has no
buttons or menus for those yet; the
[roadmap](../spec/10-roadmap.md#101-milestones) lists what comes in which
milestone.

## Where to go next

- [The block reference](../reference/blocks/README.md): every block, its C++
  and its options.
- [The diagnostics reference](../reference/diagnostics/README.md): every
  message Blocks2Cpp can show, with examples and fixes.
- [The command-line tool](../reference/cli.md): build and run projects
  without the editor.
- [The example projects](../../examples/README.md), to open (and trust) in
  the editor.
