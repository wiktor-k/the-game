# script-lsp

A language server for the game's scripts, the `.lisp` files under `game/`
(not scripts inside `.tmx` maps):

- Errors as you type: the open file compiled as `game/build.rs` would, with
  the game's data (items, skills, cards, party, consts, monsters) as it is
  in the editor, or on disk; on the word the error's at (`line 3:5: …`), a
  form's command. A broken data file shows in what's open too, named.
- Errors, as the build has them, for flags read (`when`, `unless`, `if`,
  `not`…) that nothing sets: no `(set …)` or `(tomorrow …)` anywhere, no monster's `defeated` or
  `away` in a map; not the game's own (`raining`, `chest:`, `plot:`), nor
  what `world.lisp` allows, `(allow unset flag)`.
- The compiler's warnings (`script/src/compile/habits.rs`), which the build
  prints too, for monsters and the scripts inside maps as well. Those marked * have a
  quick fix, the light bulb:
  - text that leaves a word or two of a sentence alone in its last text
    box, on a 120-pixel screen; a choice too long to show, or there twice;
  - * a space too many or missing in a text, or a small word twice, "the
    the";
  - * something said between what's taken or set and what's given for it,
    or something given and the flag that keeps it from being given again:
    walking away from the text ends the script there, so it's lost, or got
    again. Not after `(lock)`, nor in a `(once …)`;
  - * something taken, or gold, without a look whether there's enough; a
    card given without a look whether there are the Cards;
  - * commands after `(end)`, `(break)` or `(warp …)`, after an `if` that
    ends so both ways, a loop without `(break)`, or a monster's move, which
    never run; a section, `when` or `do` with nothing in it;
  - conditions that come out the same whatever happens: asked just before
    (`(when met … (unless met …))`), a number that never gets so high,
    `(success)` without a fight, `(picked …)` of what isn't offered; * an `if`
    that does the same either way, a `one-of` of one;
  - * a loop without anything that takes time, or that asks again and again
    without a way out; a flag another script sets, asked about in a loop at
    the start, where an event would do;
  - * the screen darkened and left so; a monster's own flag set and never
    asked about (the other way round is an error);
  - * a question that doesn't fit with its choices in the four lines of its
    box: the fix says its first sentences before;
  - * a question whose last choice, which B picks, does something;
  - * `(on start (when flag (hide)))` and no more: the object's `unless`
    property does that at any time (`when` for `unless`), and the fix puts
    it in the map. Not for what a script hides before the flag's set, like
    a scene's zone;
  - * a `(const …)` no text names; a test that expects nothing.
- Names only other files know: a map, a point, line or person on one, a
  track or a favour that isn't there; an event nobody acts on, or that
  nobody triggers.
- Names and their numbers in saves, `saved.lisp`: a flag set, or an item in
  `items.lisp`, that isn't listed there, with "Did you mean …?" and "Add
  flag … to saved.lisp"; one that was removed, an error, crossed out; and in
  the list itself, those marked as removed crossed out, and those nothing
  uses any more, with "Mark as removed".
- "Did you mean …?" for an unknown item, monster, character, sound, card,
  skill or command, a flag never set, or a name from elsewhere: the
  nearest real ones of its kind.
- Extract const, on something said or a choice: `(const id "Text")` at
  the top of the script (the one including the file, for a test file),
  after its other consts, and `"{id}"` for that text wherever it's said,
  a choice or answered in the script and what it includes; the id from
  the text's first words, the const already there if one has that text.
- Completion: commands where a form starts (from `script/README.md`'s
  sections, shown alongside), and the game's ids where commands take them:
  items after `(give `, flags after `(set `, monsters in `(fight npc `,
  music in `(music `…
- Hover: a command's section of `script/README.md`; an item's name,
  description, price and what it teaches; a monster's, skill's,
  character's or card's name and numbers, by its id or its name where
  it's defined; for a monster a card calls, how at home it is in each
  element, by the card new and at its last level. Over what's said, asked,
  thought or on a page: a picture of it as the game shows it, all its boxes
  one under another, with the names, icons and highlights in it; a question
  with its choices, the arrow on the one hovered; money or an item at the usual
  amount (made up if it's only known as the game's played); a code half entered, at
  random. Editors that show no pictures in hovers show nothing for it. Not
  for what monsters say in battle. Then the form from `cast.lisp` of
  whoever says it, by the name
  before it (`Rin: …`), else by the name of the script's object on a map.
  `just who-said-it` asks about such lines without their names.
  A flag shows what it means, from `saved.lisp`; completion does too.
- Rename (F2), for flags: in the scripts, the maps and the scripts inside
  them, `saved.lisp`, where it keeps its number, and comments (a name with
  a `-` in it; others are words too). Not those the game names itself
  (`chest:…`), nor the snake's rows, written `snake-row-{row}`.
- Signature help: a command's forms from the code block opening its
  section of `script/README.md`, `(fight npc monster)`, the argument
  being written marked.
- Go to definition: an id where its data file defines it (`items.lisp`,
  `monsters.lisp`…), a flag where it's first set, a command's section of
  `script/README.md`.
- References: everywhere an id or flag is used, whole, in the scripts and
  maps (`.tmx` too), open files as they're being written.
- Names in text, `{rin}`: go to their definition (the script's own
  `(const …)`, in what it includes too, and in the script including a test
  file; `consts.lisp`, else a character in `party.lisp`, as the compiler
  looks), what they say on hover, their uses as references, and
  completion after a `{`. An inlay hint after a const's name shows its
  text, cut short.
- Outline: a file's forms, `on start`, `on event chase`, or the id each
  defines (`apple`, `kagemaru`), a monster's `on` sections inside it,
  tests by name (a wrench); down to every command, its icon saying what
  it is: a branch or loop, its condition, a question and its answers by
  their text, a `pick-item` and its branches by their items, what's said,
  an `expect`. An `(include "file")` has the file's outline in it, up to
  4 deep; an outline only points into its own file, so those all go to
  the include, and Ctrl+click on it opens the file.
- Workspace symbols (Ctrl+T in VS Code): what's at the top of every
  `.lisp` file in the workspace, and a monster's `on` sections, each in
  its own file; open files as they're being written.
- "▶ Run Test" over each `(test …)`: the command `gameScript.runTest`
  with the file and the test's name, which the VS Code extension runs, as
  `just script-test file name` does. "▶ Play" beside it, `gameScript.playTest`,
  is for the scene set up as the test does, to play, as `just play file
  name` and `just debug file name` do.
- Formatting, as `cargo run -p script --bin fmt`.

It speaks LSP over standard input and output. What's wrong is looked for
once the typing pauses, so formatting and the rest don't wait for it. The
files not open are read once and kept, till the editor says one changed on
disk (`workspace/didChangeWatchedFiles`), or for ten seconds.

## Helix

`.helix/languages.toml` sets it up for the repository: open Helix in its
folder. It runs the server with `cargo run`, so it's always the current
one (the first start builds it).

## VS Code

`editors/vscode/install.sh`: see [its README](../editors/vscode/README.md).

## Elsewhere

`cargo install --path lsp` puts `script-lsp` on the `PATH`; point the
editor at it for `.lisp` files under `game/`.
