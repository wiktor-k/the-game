# Working on StarCube

Instructions for coding agents (and people) working in this repository.
What the code does is in the READMEs: [`README.md`](README.md) (layout,
simulator), [`game/README.md`](game/README.md) (rules and systems),
[`game/maps/README.md`](game/maps/README.md) and
[`game/maps/OVERVIEW.md`](game/maps/OVERVIEW.md) (maps),
[`script/README.md`](script/README.md) (the script language). How
scripts are written: [`script/STYLE.md`](script/STYLE.md); how the story
is told: [`STORY.md`](STORY.md); who's who, and how each of them talks:
[`game/cast.lisp`](game/cast.lisp). Known gaps and plans:
[`TODO.md`](TODO.md).

## Working with the owner

- Keep explanations brief and to the point.
- Small things can be done right away; bigger ones need clarifying
  first. Before extensive work, ask for confirmation.
- Story, scenes and new features the player sees: talk about them first,
  implement once agreed.
- Sometimes an 80% solution that's vastly simpler is better: suggest the
  best way forward and ask which to take.
- Don't do extra work nobody asked for. Mention it instead.
- New script commands, map properties and the like: point out every one
  in a proposal, and explain it: what it does, and why what's there won't
  do. This is a game and an engine for games: keep them few and general,
  not made for one scene.
- When asked for a mockup, make one. For UI changes, look at real
  screenshots of the game (see Screenshots below), not just the code.
- Commit and push after each step; the owner checks and reports back.
- Never commit what the owner attaches for reading, like books and PDFs,
  nor their text: they're personal copies, and the repository is public.

## Code

- Keep it as simple as possible, but no simpler: little code to
  maintain, but no code golf. Correctness first, then readability.
- Reuse existing libraries instead of writing things from scratch.
- Commands run more than once go in the `justfile` as tasks (`just
  --list`), not in shell scripts.
- `game/` is `no_std` with no allocator: `heapless` collections, fixed
  sizes. It runs on an RP2350 with 16 MB of flash, so keep an eye on
  memory.
- Content lives in data files the build compiles and checks:
  `game/*.lisp` (items, skills, habits, party, monsters, cards, songs, consts),
  maps in `game/maps/` (Tiled), NPC scripts in the maps or, when longer
  than three lines, in `.lisp` files beside them. Prefer data and scripts to special cases in Rust.
- Follow the style around you: a doc comment on every item, saying what
  it is or does in plain words; comments explain why.
- Saves: the format only grows at the end, so older saves still load. New
  flags and items need a number in `game/saved.lisp`: `just fix` adds
  them; write what a flag means beside it.
  When what's saved changes, convert what older saves have.
- Every change comes with tests; prefer ones that play the real maps and
  scripts. Tests of content go at the end of the NPC's script, `(test …)`
  (see Tests in `script/README.md`), where the owner can adjust them;
  Rust tests are for mechanics, on maps made in the test, drawn in
  letters, against monsters made for tests (`game/src/fixtures.rs`,
  `fixtures/monsters.lisp`), the LSP's on a small game of their own
  (`lsp/fixtures/game`); names and numbers they need of the game's
  own they read from its lists, so changing those breaks no test. Keep the
  READMEs in step with the code: they're technical only, no story or
  advertising. Deferred work goes in `TODO.md`.

## Before committing

Run `just check`: it formats the code, and fails on any clippy warning,
failing test, unformatted script or typo (`pipx install typos` if it's
missing; a word it's wrong about goes in `_typos.toml`). Never commit when
it fails. Then commit and push to `main`.

- Message: a short summary line, then what changed and why in plain
  sentences (see `git log`).
- End with an `Assisted-by:` trailer naming the agent and model, e.g.
  `Assisted-by: Claude Opus 5.5 <noreply@anthropic.com>`. Never use
  `Co-Authored-By`.
- Touching the firmware, the web version or what they share (audio,
  assets, memory use): build them too, `just firmware` and `just web`.
- In a sandbox where rustup can't add the targets, set
  `RUSTUP_TOOLCHAIN=stable`, and build the targets' std yourself:
  `RUSTC_BOOTSTRAP=1 just web -Zbuild-std=std,panic_abort`,
  `RUSTC_BOOTSTRAP=1 just firmware -Zbuild-std=core,alloc`.

## Maps

- The owner paints the maps and places the NPCs. Don't edit their maps
  unasked, and never regenerate a map wholesale: change only what's
  needed, and say what changed.
- Every cell is painted (a test checks; deliberate gaps are listed in
  it). Map ids are file names, unique, in any folder under `game/maps/`.
- After changing or updating the assets: `just terrains`, for Tiled's
  terrain brushes.
- The world check (`game/src/world.rs`, a test) reports what can't be
  reached, never runs, is never given, and more. The owner likes to fix
  findings in their content themselves: allow them in `game/world.lisp`
  with a "To fix" comment, and say so.

## Design: do, show, tell

In this order:

1. **Do.** Let the player do it: push the block onto the plate, freeze
   the water, jump the gap, play the song. Something the player does
   themselves beats any explanation of it.
2. **Show.** When the player can't do it, show it happening: the spark
   running along the pipe and dying at the break, the spikes sinking.
   With characters, what they do matters more than what they say: the
   villain behaving badly is worth more than the villain threatening.
3. **Tell.** Text is the last resort, when nothing else works. Then
   keep it brief and only about the player's next action, above all in
   locked scenes, where the player can only read. No recaps, no
   explaining what was just seen. Respect the player's time.

Text in the game, by the tips in [`STORY.md`](STORY.md):

- Read someone's form in `game/cast.lisp` before writing them a line, and
  keep to it. A "?" there is the owner's to answer: ask, don't make it up.
- Things (signs, chests, objects looked at) describe; they don't speak
  in the first person.
- Items and skills are described briefly, in words, without numbers: "A
  strong hit", "Does weak fire damage", "MP drips away", not "150% of a
  hit, rank 4"; "Heals some HP", not "Heals 30 HP". Only a piece's stats
  and what something costs are numbers.
- Item and card names fit in 12 letters (the build checks).

## Screenshots

`just shots` saves pictures of the screens in `target/shots/` (never
committed): those of the tests' `(shot name)` steps. For a new one, set
the scene up in a test, `(give …)`, `(at …)`, `(press x)`, and end it
with `(shot name)`; keep it if it's worth looking at again, the menus'
are in `game/maps/village/home.test.lisp`. `just shots file.lisp "test"`
takes only that test's. The simulator (`cargo run`) is for playing.
