# Writing scripts

How the game's scripts are written: the patterns that work, as the
scripts use them. What each command does is in [`README.md`](README.md).

## Files

- A script longer than three lines goes in a `.lisp` file beside its map,
  named after its NPC (`kid.lisp`), the object's `script` file property
  naming it; a shorter one stays in the map.
- Objects that act alike share a file and differ by their properties,
  `prop:name` (`ore.lisp`, the well's buckets). Sections several scripts
  have in common go in a file of their own, `include`d (`chicken.lisp`,
  in the hen's).
- At the top, a comment: who or what it is, and what it does for the
  player, in a sentence or two.
- Tests go at the end. When the file runs past 80 lines or so, they go
  in `name.test.lisp` beside it, `(include "name.test.lisp")` at the
  bottom (`snake.lisp`). A map's own tests are `id.test.lisp` too, named
  after the map, so a script isn't named like a map.

## Flags and events

- Flags are what the world remembers, saved: what's happened. Name them
  for the fact (`met-snake`, `ambush-done`, `got-amulet`), not for what
  someone does next.
- Something to happen now, somewhere else: an event, not a flag polled
  in a loop. Whoever starts it triggers it, whoever does it has a section
  for it:

  ```lisp
  ; mom-calls.lisp, a touch trigger at the door
  (on touch
    (hide)
    (trigger mom-calls))

  ; mom.lisp
  (on event mom-calls
    (lock)
    (face player)
    (say "Wait, dear! Before you go..."))
  ```

- How long a flag lasts: `here:` while the player's on the map
  (`here:water-evaporated`), as does what such a name holds, a number or an
  item; set by `tomorrow` after a night's sleep
  (`(tomorrow egg-laid)`); `self:` a monster's own, across its turns.
  `prop:` isn't a flag but a property, written in when it's built.
- Whether something's there: the object's `when` or `unless` property, a
  flag. `(on start (when … (hide)))` is for what no flag says, `(in-party
  rin)`, and for a scene's zone, hidden before its flag is set.

## Once, and one at a time

- Once, and whole: `(once got-ring (say …) (give pearl-ring))`. For a line
  that may be walked away from: `(unless met-snake (set met-snake) (say
  …))`.
- Walking away from a text ends the script there. So what's taken, given
  and set for each other goes together, nothing said in between, or in a
  `once` or after a `(lock)`.
- One a visit, like songs taught: each ends with `(end)`, so the next
  waits for the next talk (`miners-wife.lisp`).
- A scene that plays once: a touch trigger that `(lock)`s and `(hide)`s
  itself, sets its flag at the end, and starts `(on start (when
  ambush-done (hide)))` (`ambush.lisp`). The others in it act on its
  events (`girl.lisp`, `villain.lisp`). Someone who has only one thing to
  do at a time can do it in the scene's own file, `(with Frog (hop))`.

## Brief

Write as if the cartridge were full. Final Fantasy IV's script came out
four times what the ROM could hold, and Takashi Tokita cut it to a
quarter; rereading it for the GBA port, he found it better for the cuts
and kept it as it was, while gestures and poses showed what the words no
longer said ([interview](https://shmuplations.com/takashitokita/)). Yuji
Horii writes Dragon Quest's text to be easy to read and as short as it
can be, like a manga's speech bubbles
([interview](https://www.waseda.jp/inst/weekly/feature-en/2017/05/15/25797/)).

- Write it, then cut it to a quarter. What a pose, an emote or someone
  walking off can say, they say.
- A text box shows three lines of about 18 letters. One thought a box.
  What doesn't fit goes on in the next box, from the last sentence's end
  if it can. A word or two left alone there gets a warning, in the editor
  and from the build: cut a little.
- No greetings to get through, no "as you know", no recap of what was
  just seen.

## Talking

- What to say: [`STORY.md`](../STORY.md); how each of them says it:
  [`game/cast.lisp`](../game/cast.lisp).
- Someone who turns to the player does it first: `(face player)`. Things
  don't.
- Things describe, never in the first person: "A tough bush. Something
  rustles under it."
- About what the player can do next (see Design in `AGENTS.md`).
- Choices that depend on something are guarded, `(when cond ("Play" …))`,
  in one `ask`, not two asks.
- Choices are short, ideally one or two words, and never end with a dot. A
  question to agree to or not has "Yes" and "No", nothing fancier.
- A question and its choices fit in one box of four lines, as in Chrono
  Trigger: up to two lines before "Yes" and "No", one before three
  choices. Whatever leads up to it goes in a `say` before; what it costs
  stays in the question: `(say "Three games.") (ask "200 gold?" …)`. With
  four choices, all of it is said before: `(ask "" …)`.
- Another choice a test answers or checks: `(const id "Text")` at the top,
  `"{id}"` in the `ask` and in the test, so they change together.

## Wandering

A start loop: a step, then one of a few waits, so two don't move in step.

```lisp
(on start
  (loop
    (wander 3)
    (one-of (wait 10) (wait 25) (wait 60) (do (wander 3) (wander 3)))))
```

## Tests

- One `(test …)` for each thing the player can do, named for what
  happens: "Fire burns it away".
- Choices by their text, `(answer "{play}")`, and items by id,
  `(pick gold-cup)`; never up and down through a list.
- What's said, by a word or two that matters, `(expect (said "fresh
  meat"))`, not the whole line.
- `walk-to` where the way there matters; `at` to get on with the rest.
- Wanderers or monsters in the way: `(seed n)` for one that works, or
  `(no-monsters)`.
- A map's ways, or something with no script of its own (a chest, a
  plot): in the map's own tests, `village.test.lisp` beside
  `village.tmx`.
