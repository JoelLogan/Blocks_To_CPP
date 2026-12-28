# Manual test: M3 usability (assignments and the new tools)

Milestone M3 ends when "a typical intro-CS course's assignments (I/O, loops,
functions, vectors, structs, files) can be completed", each with a golden
test ([10 §10.1](../spec/10-roadmap.md#m3-language-breadth-i)). The owner
chose ten assignments for it (decision M3-D1,
[next steps §3.3](../plans/next-steps.md#33-decisions-before-m3-starts)),
and each one is an example project with a golden test
([`tests/assignments/`](../../tests/assignments/README.md)): CI builds and
runs every one with GCC 11, 13 and 15 on Linux and with MSYS2 UCRT64 on
Windows, and an end-to-end flow opens each one in the editor and checks its
C++. That proves that the blocks can express the assignments. It does not
prove that a learner who has never seen Blocks2Cpp finds the blocks, the
types and the tools to build them.

This protocol checks that, in two parts, with the same people:

- **Part A, assignments:** each participant builds two of the nine
  assignments that are new in M3 from an empty project (the tenth, the
  guessing game, is M2's [usability test](m2-usability.md)).
- **Part B, the new tools:** nine short tasks, one per tool that M3 adds to
  the editor: toolbox search, Quick Insert, the type picker, a quick fix,
  an input file, modules, export, expert mode and Appearance.

The third part of this page is the **exclusion review** of the milestone
demo: nothing that M4 to M6 add may have a button, menu item or shortcut in
M3.

The protocol is written; no session has been run. Its pass criteria are a
proposal of the close-out (wave W6) for the owner to confirm before the
first session.

## Who takes part

- **At least three participants**, and both systems: at least one session on
  Windows and at least one on Linux. Five participants cover all nine
  assignments of Part A (see [the rotation](#the-rotation)).
- **First-time users of Blocks2Cpp who know the assignments' ideas**:
  people taking or having taken an introductory programming course, who
  know what a loop, a list, a record (struct) and a file are, but have never
  used Blocks2Cpp, never seen its code or documentation, and did not take
  part in an earlier session (M2's included). People who work on Blocks2Cpp
  cannot take part.
- Each participant agrees to the session, knows what is written down and may
  stop at any time. Participants are named only by an ID (`P1`, `P2`, …):
  no names, contact details or recordings go into the repository. A screen
  recording, if the participant agrees to one, stays outside the repository
  and is deleted once the notes are written.

## What you need

1. A release build of the commit under test, made and started as
   [`BUILDING.md`](../../BUILDING.md#run-blocks2cpp) describes; never the
   development server (`pnpm desktop:dev`), which is slower and looks and
   behaves differently. Write the commit into each session record.
2. A computer with g++ 11 or newer installed and on the path, so the status
   bar names it when the app starts.
3. A fresh profile: no settings, recent projects, trust records or recovery
   snapshots from earlier runs. Delete these folders before each session
   ([02 §2.7](../spec/02-architecture.md#27-persistence-locations)):
   - Windows: `%APPDATA%\Blocks2Cpp\` and `%LOCALAPPDATA%\Blocks2Cpp\`;
   - Linux: `~/.config/blocks2cpp/`, `~/.cache/blocks2cpp/` and
     `~/.local/state/blocks2cpp/` (or their `$XDG_…_HOME` equivalents).
4. A session folder for the participant's projects, with what Part A and
   Part B use (prepare it before the participant sits down):
   - for the assignment `word_count`: a copy of
     [`tests/golden/word_count/poem.txt`](../../tests/golden/word_count/poem.txt),
     the file the program reads (the participant saves the project in this
     folder);
   - for Part B: `tools.b2c`, a copy of
     [`examples/guessing_game.b2c`](../../examples/guessing_game.b2c), opened
     once, trusted (_Trust…_, then _Trust this project_) and saved again;
     `fix-me.b2c`, the same with the _create int variable guess = 0_ block
     deleted (open `tools.b2c`, delete that block, _Save as…_
     `fix-me.b2c`; Problems then shows `B2C-E0201` on the blocks that use
     `guess`); and `guesses.txt`, the numbers 1 to 100, one per line.
5. A screen of at least 1280 × 800, a mouse and a keyboard, and the app
   started and showing its start page. No browser window, no documentation
   and no example projects open.
6. A clock, the task cards (below), the [hint list](#hints) and the
   [session record](#session-record) for notes.
7. For checking Part A afterwards: the repository at the commit under test,
   with the assignments' test data in `tests/golden/<name>/`.

## The rotation

Each participant does one assignment from each column, in this order. The
first five rows cover all nine; start again at the first row from the sixth
participant.

| Participant   | First assignment                                                           | Second assignment                                                        |
| ------------- | -------------------------------------------------------------------------- | ------------------------------------------------------------------------ |
| P1, P6, P11…  | [`temperature_table`](../../tests/assignments/temperature_table/README.md) | [`student_records`](../../tests/assignments/student_records/README.md)   |
| P2, P7, P12…  | [`grade_average`](../../tests/assignments/grade_average/README.md)         | [`word_count`](../../tests/assignments/word_count/README.md)             |
| P3, P8, P13…  | [`palindrome`](../../tests/assignments/palindrome/README.md)               | [`bank_menu`](../../tests/assignments/bank_menu/README.md)               |
| P4, P9, P14…  | [`matrix_sum`](../../tests/assignments/matrix_sum/README.md)               | [`dice_statistics`](../../tests/assignments/dice_statistics/README.md)   |
| P5, P10, P15… | [`temperature_table`](../../tests/assignments/temperature_table/README.md) | [`input_validation`](../../tests/assignments/input_validation/README.md) |

The first column uses loops, lists and text; the second adds a struct, a
file, an enum with _switch on_, a map or errors.

## Part A: the assignments

**The task card** for an assignment is the section _The assignment_ of its
README (`tests/assignments/<name>/README.md`), printed on its own: not the
README's _Concepts_, _Blocks_ or _Test data_, which say which blocks to use.
Give it to the participant with this sentence on top:

> **Build this program in Blocks2Cpp from an empty project, and run it.**

Read the card out loud too. Then say: "Please think aloud while you work:
say what you are looking for and what you expect to happen. I cannot help
you with the app, but I will answer questions about what the program should
do." For `word_count`, also say in which folder `poem.txt` is.

**Stop** after 40 minutes of work on an assignment, or when the participant
wants to stop. Offer a break between the two assignments and before Part B.

**Checking the result** (after the session, not in front of the
participant): save the participant's project, then run it on the
assignment's test data in a terminal in the repository folder, for example:

```sh
./target/release/b2c run <session folder>/temperature_table.b2c --stdin tests/golden/temperature_table/stdin.txt
```

Run `word_count` from the session folder, where `poem.txt` is. Compare what
it prints with `tests/golden/<name>/stdout.txt` (or the pattern in
`stdout.regex`) and its exit code with `exit_code.txt`. Prompts and wording
may differ from the expected text; the values, their order and their format
(the decimal places the assignment asks for) must be the same, and so must
the exit code.

**What counts as success:** an assignment is a **success without help**
when, within 40 minutes and without a hint, the participant's program builds
and runs from ► Run (or F5), the participant has run it once, and the check
above passes. One that needed hints is a **success with help**; one that
does not pass the check is **not a success**. Both still count, and their
stumbling points are the most useful result.

## Part B: the new tools

Open `tools.b2c` with _Open…_ before the first task (for task B4,
`fix-me.b2c`). Give each task as a card, read it out loud, and stop it after
5 minutes. A task is done however the participant gets there (dragging
instead of Quick Insert, for example), but note which way they took: the
point is whether they find the tool.

| Task | Card                                                                                                                               | Done when                                                                                                                                           |
| ---- | ---------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| B1   | "Find the block that turns a text into capital letters, and put it on the canvas."                                                 | The Text block _lowercase / uppercase_, set to _uppercase_, is on the canvas. Note whether the toolbox search (`Ctrl+F`, _Search blocks…_) was used |
| B2   | "Without dragging from the toolbox, add a whole-number variable `tries` that starts at 0, at the top of the program."              | A _create int variable tries = 0_ is in _when program starts_. Note whether Quick Insert (`Ctrl+Space`, _Insert a block…_) was used                 |
| B3   | "Make `tries` a list of texts instead."                                                                                            | `tries`'s type is _list of string_ (`std::vector<std::string>`). Note whether the type picker's search or its steps were used                       |
| B4   | (with `fix-me.b2c` open) "This program does not run. Make it run."                                                                 | ► Run builds and runs it. Note whether the _Fix: Create variable “guess”_ button (Problems or the block's menu) was used                            |
| B5   | "Make the game read its guesses from the file `guesses.txt` instead of the keyboard, and run it."                                  | The console's header says _Input from “guesses.txt”_ and _Finished (exit code 0)_ after _Correct!_                                                  |
| B6   | "Put a function that prints “Well done!” in a second part of the project, called `messages`, and call it when the guess is right." | A module `messages` holds the function, shared with other modules, `main` calls it, and the run prints _Well done!_                                 |
| B7   | "Save the program as an ordinary C++ project, with a CMake file, in a folder of your choice."                                      | The chosen folder holds a folder with `CMakeLists.txt`, `Makefile` and `src/`                                                                       |
| B8   | "Make the blocks show C++ code instead of words. Then switch back."                                                                | The blocks show C++ labels, then Friendly labels again (Settings, _Blocks_: _Expert mode_ or _Block labels_)                                        |
| B9   | "Make the app dark."                                                                                                               | The window is dark (Settings, _Appearance_: _Dark_)                                                                                                 |

_Copy bug report_, _End input_ and the separate terminal window are not
tasks: a participant cannot make a generator bug happen, and the other two
are checked by the end-to-end tests (`run-input`). Note any participant who
meets them anyway.

## Rules for the moderator

- **Do not explain the app.** Answer only questions about what the program
  or the task should do. To any other question say: "What would you try?"
- **No documentation**: no user guide, no block reference, no website, no
  web search, no help from anyone else.
- **Hints only when stuck.** When the participant has made no progress for
  5 minutes in Part A (2 minutes in Part B), or asks for help twice in a
  row, give the next hint from the list below and note the time and the
  hint. Never give more than one hint at a time.
- **Prompt thinking aloud** when the participant is silent for a while: "What
  are you looking at now?"
- Note everything that slows the participant down, even when they recover on
  their own.

### Hints

In Part A, give them in this order, each at most once per assignment:

1. "The blocks are in the categories on the left; lists and the other
   collections are in Collections, records in Types."
2. "A block can be dropped into the slot of another block."
3. "Clicking a block's type lets you choose another type."
4. "A block's small menus and the ⊕ buttons change what it does."
5. "Ctrl+F searches the blocks by name."
6. "The toolbar at the top runs the program; what the program prints
   appears at the bottom."

In Part B, one hint per task: B1 "Ctrl+F"; B2 "Ctrl+Space"; B3 "Click the
type"; B4 "Look at Problems"; B5 and B6 "Look in the ≡ menu"; B7 "Look in
the ≡ menu"; B8 and B9 "Look in Settings".

## Session record

Copy this block once per session into the [results](#results) section and
fill it in.

```text
Participant: P_    System: Windows 11 / Linux (distribution, desktop)
Build (commit): ________    g++: ________    Date: ________    Moderator: ________
Experience: course(s) taken, languages used (as the participant says)

Part A (one block per assignment)
  Assignment: ________
  Times (minutes from reading the card): first block ____  first run ____  done ____
  Hints given (number, time): ________
  Check on the test data: pass / fail (what differed)
  Result: success without help / success with help / not a success
  Ease (1 = very hard, 7 = very easy): ____

Part B
  Task  Time  Hint  Result (without help / with help / not done)  Way taken (tool used or not)
  B1
  …
  B9

Stumbling points (part, task, time, where, what the participant tried, what got them going again):
  1.
  2.

Messages and problems shown (codes or texts) and whether the participant understood them:

Quotes worth keeping:
```

Look out especially for:

- finding the collection blocks, _for each_, _struct_ and _new … with_, the
  file blocks and _try … catch_, and telling the list blocks from the text
  blocks of the same name (_length of_, _item_);
- choosing a type in the type picker: a list of a struct, a map's key and
  value, typing a type;
- formatting numbers (_show numbers with … decimal places_) and printing
  several values on one line;
- understanding a problem on a block and its _Fix: …_, and the friendly g++
  messages;
- where a program's files are (`poem.txt`, the working folder) and where its
  input comes from;
- the module strip, _share with other modules_ and the ≡ menu's items.

## After the sessions

1. File an issue for each stumbling point, quoting the session, the part and
   the time, with the labels `usability` and `M3`.
2. **Proposed pass criteria** (for the owner to confirm before the first
   session):
   - at least three sessions, on both systems together;
   - of Part A's assignment attempts, at least two thirds are a success
     without help, and every participant has at least one;
   - each Part B task is done without help by at least two thirds of the
     participants.
3. A stumbling point that two or more participants hit is fixed, or accepted
   by the owner with a reason, before M3 is declared done, even when the
   criteria pass. Sessions after a fix are run with people who have not
   taken part yet.
4. Write the outcome into the [sign-off](#sign-off) table and update the
   status note in [10 §10.1](../spec/10-roadmap.md#101-milestones).

## Results

No session has been run yet. Add one filled-in session record per session
here.

## Exclusion review

[10 §10.1](../spec/10-roadmap.md#101-milestones) lists what milestones M4 to
M6 add. M3 must have **no UI entry point** for any of it: no greyed-out menu
item, button or shortcut that leads nowhere. The milestone demo checks it in
the running app on both systems and ticks the last column. What the code
says (commit `1f2ba17`, 2026-12-21):

- **Commands.** The command registry is a closed list (`CommandId` in
  `apps/desktop/src/app/commands.ts`): `project.new`, `project.open`,
  `project.save`, `project.saveAs`, `project.close`, `project.rename`,
  `project.settings`, `project.export`, `module.add`, `module.rename`,
  `module.delete`, `module.undoDelete`, `module.moveLeft`,
  `module.moveRight`, `build.start`, `run.start`, `run.stop`, `run.again`,
  `run.endInput`, `run.inConsole`, `settings.open`,
  `problems.focusFirstError`, `edit.copy`, `edit.cut`, `edit.paste`,
  `edit.undo` and `edit.redo`.
- **The ≡ menu** (`apps/desktop/src/app/layout/MainMenu.tsx`): _New
  project…_, _Open…_, _Save_, _Save as…_, _Rename project…_, _Project
  settings…_, _Export as C++ project…_, _Undo delete module_, _Undo_, _Redo_
  and _Close project_.
- **Toolbox.** `catalog/toolbox.toml` has the 13 categories Program,
  Variables, Math, Logic, Text, Control, Loops, Input / Output, Functions,
  Collections, Types, Files and Errors; no _Libraries_, Memory, Concurrency,
  Generics or Raw C++ category. The gating table
  (`apps/desktop/src/editor/gating/table.ts`) holds `category:memory`,
  `concurrency`, `generics` and `raw` as M4's, offered nowhere.
- **Keys.** Besides M2's, `Ctrl+F` (toolbox search) and `Ctrl+Space` (Quick
  Insert) on the canvas. Nothing handles `Ctrl+Shift+P`, `F11`, `F12` or
  `Shift+F12`. `F2` is handled in one place: in the Problems list it moves
  the focus into a row's _Copy bug report…_ button (a grid's convention),
  not M5's rename.

| Milestone | Feature                                                                                                                  | Entry point in M3 (code review)                                                       | Confirmed at the demo |
| --------- | ------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------- | --------------------- |
| M4        | Classes, lambdas, memory and smart pointers, templates and concurrency blocks                                            | None: no such category or block in the toolbox                                        | [ ]                   |
| M4        | Library packs and the _Libraries_ category; library profiles; the generic member block                                   | None                                                                                  | [ ]                   |
| M4        | Raw C++ blocks and the _Contains Raw C++ (n)_ indicator                                                                  | None (the trust dialog lists the Raw C++ blocks a file holds, as 08 §8.3.1 specifies) | [ ]                   |
| M4        | The file blocks that act on files no block opened (_delete file_, _create folder_, _for each file in folder_)            | None                                                                                  | [ ]                   |
| M4        | A random seed, the clock and the stopwatch; _moved_ parameters                                                           | None                                                                                  | [ ]                   |
| M4        | Extra compiler flags and environment pass-through settings                                                               | None: the project settings page has no flags field                                    | [ ]                   |
| M4        | The type picker's numbers, wrappers, library types and modifiers                                                         | None: the picker has _Common_, _My types_ and _Collections_                           | [ ]                   |
| M5        | Outline, frames, search, rename (`F2`), go to definition (`F12`), find references (`Shift+F12`), back/forward, bookmarks | None (`F2` in Problems: see above)                                                    | [ ]                   |
| M5        | The debugger, breakpoints, trace glow and runtime errors on blocks                                                       | None                                                                                  | [ ]                   |
| M5        | Localisation; the command palette (`Ctrl+Shift+P`) and remappable shortcuts                                              | None                                                                                  | [ ]                   |
| M5        | Focus and Presentation modes; swapping, splitting and remembering docks                                                  | None                                                                                  | [ ]                   |
| M5        | High Contrast themes                                                                                                     | None: Appearance offers _Follow the system_, _Light_ and _Dark_                       | [ ]                   |
| M5        | Lint levels (_Change level…_); build and run settings (timeouts, cache size, link mode, caps)                            | None                                                                                  | [ ]                   |
| M5        | The example gallery and the full template set; _Help_, the offline help and _Export diagnostics bundle_                  | None: the start page offers _Empty project_ and _Hello World_                         | [ ]                   |
| M6        | The updater and the first-run update question; sandboxed runs; installers                                                | None                                                                                  | [ ]                   |

## Sign-off

| Check                                                 | Build (commit) | Date | Reviewer | Result | Issues |
| ----------------------------------------------------- | -------------- | ---- | -------- | ------ | ------ |
| Pass criteria confirmed by the owner                  |                |      |          |        |        |
| Part A and Part B sessions (at least 3, both systems) |                |      |          |        |        |
| Exclusion review at the milestone demo                |                |      |          |        |        |
