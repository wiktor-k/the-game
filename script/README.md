# Scripts

What NPCs and monsters do is written in a small Lisp, compiled by
`game/build.rs` (with this crate) into a flat list of ops that the game
runs without allocating. Flag, item and character names become numbers.
Mistakes are reported at build time with the file or NPC and the line,
including names that aren't in `items.lisp` and the other lists.

There are two variants:

- **Map scripts**, of NPCs and props on a map (see `game/maps/README.md`):
  they run alongside the game, wait, walk and talk.
- **Battle scripts**, of monsters in `game/monsters.lisp`: they decide what
  the monster does, without waiting.

Each command below says which it's for. Both share `if`, `when`,
`unless`, `do`, `one-of`, `say`, `set`, `clear`, and the conditions
`chance`, `not`, `and`, `or`, flags and comparisons.

How they're written, the patterns that work: [`STYLE.md`](STYLE.md).

## Syntax

A script is S-expressions: lists in parentheses, symbols (`met-old-man`,
`here:water-evaporated`), whole numbers and strings in double quotes (`\"` for
a quote, `\n` to break a line). `;` starts a comment, to the end of the
line. Text is ASCII only for now.

At the top level, a script is sections, `(on name …)`, each a list of
commands run in order:

```lisp
(on start
  (loop (walk right 4) (wait 90) (walk left 4) (wait 90)))

(on interact
  (face player)
  (if met-old-man
    (say "Still here?")
    (do (say "Hello!" "This is a second box.")
        (set met-old-man))))
```

`{id}` in any text is a name, written in when the script is built: a
`(const id "text")` at the top level of the script's files (its own and
what it includes, see `include`), one from `game/consts.lisp`, or a
character's (`{rin}` is "Rin"). A script's own names are for its text
and its tests, so a choice asked and answered is written once:
`(const play "Play")`, `(ask "Cards?" ("{play}" …))`,
`(answer "{play}")`. Their text may name the others, not each other.

`{icon id}` in what's said, asked (its choices too), thought or on a page is
a picture: a button's key, `down left right up a b x y`, an item's icon, by
its id, or a rune, as scrolls are written in, by its colour's letter and its
sign's, as in `items.lisp`'s `(runes …)`. It's as tall as the letters and counts as two of them where a
line breaks; in a battle's message it's as big as icons are there:

```lisp
(say "Press {icon x} to open your bag."
     "Read {icon rock-scroll} at the rubble."
     "Fire's written {icon rt}{icon rw}{icon rx}.")
```

A `(const …)` may have pictures in it too, so what's told in runes has a name:
`consts.lisp` has the elements, `{runes-fire}` and so on.

`{highlight text}` in the same places, but not in battle, stands out: yellow
in a text box, red in a thought. Names and pictures can be in it. It takes no
more room than its letters, and a test's `(said …)` and `(thought …)` find
the text without it:

```lisp
(say "They dug {highlight under the bridge}, all night.")
(think "What's {highlight under the bridge}, then?")
```

`prop:name` anywhere in a map object's script is that object's property
`name` (a string, file or int property), written in when the script is
built: one word, number or `"text"`, never more of a script. A property
that isn't there fails the build. So two objects can share a
script file and differ only in their properties: each of the well's
buckets with `own-dry` and `other-dry` set to its flag and the other's,
and in the file

```lisp
(on cast fire
  (set prop:own-dry)
  (when prop:other-dry (set here:door-open)))
```

It's written in at build time, so unlike `here:` and `self:` it's no name
of its own.

`self:name` in a map object's script is the object's own: set or not, a
number or an item (see `set`), saved, and each object using the script has
one of its own. It may hold something from the start, by a property of that
name in Tiled: a string, an item; an int; or a bool, set or not. So the
garden's squares share `garden.lisp`, and the ones with Ben's cabbages have
`self:crop`, `cabbage`. Saves have them by the object's id.

Flags are global, created on first use, and saved. One starting with
`here:` lasts only while the player stays on the map; one starting with
`tomorrow:` is set by `tomorrow` until the next night's sleep. A monster's
script has only flags of its own, starting with `self:` (up to 8): each
monster in a battle has its own, all clear when it starts.

## Formatting

`cargo run -p script` formats the scripts in `game/`: `.lisp` files and
those in maps. With `--check` it only lists what needs it; given paths, it
formats just those; given `-`, standard input to standard output. A line
aligned with the first argument stays so, any other goes two spaces past
the paren still open, and a line of only `)` joins the one before; line
breaks and comments stay.

In VS Code (`.vscode/`), with the recommended Custom Local Formatters
extension, `.lisp` files are formatted on save and highlighted as Clojure;
the build task (Ctrl+Shift+B) shows script errors in their file.

## Map scripts

An NPC's script is its `script` property in Tiled: the script itself,
or, as a file property, a file relative to the map. A chest's `then` and a map's
`init` are commands without sections.

Sections:

- `(on start …)`: runs from the beginning, its first steps before the map
  is even shown (so an NPC that hides itself is never seen).
- `(on interact …)`: runs instead while the player talks to the NPC (A while
  facing it), then `start` carries on where it was.
  A word first, `(on interact "rest" …)`, is what the button does, shown
  beside it in the corner, 5 letters at most; without one, it goes by
  kind (see Action hints in [`game/README.md`](../game/README.md)).
  `hidden` instead of the word, `(on interact hidden …)`: nothing's shown by
  the button, and no triangle over the NPC, for a secret to be found by trying;
  it works all the same. With an `(on cast …)` too, the triangle's there.
- `(on touch …)`: when the player walks into it.
- `(on cast spell …)`: when a spell is cast at it, see `take-spell`.
- `(on event name …)`: when a script triggers `name`, see `trigger`; it
  runs instead of what was running, as talking does.
- `(on event cleared …)`: the game triggers this one itself, as the last
  monster on the map is beaten, those in ambush too, not those a `when`
  keeps away. They're back another day: set a flag for what's to stay,
  `(on event cleared (set vault-open) (sound door) (hide))`.
- `(on event rain …)`: this one too, of everyone on the map, as it starts
  to rain there, by itself or by a song, or as the party comes in while it
  rains.
- `(on event visit …)`: the game triggers this one too, of whoever a song
  brings, `(map (visit map who))` in `songs.lisp`: `who` of that map, beside
  the leader wherever the party is, in a puff of smoke. Once it's over
  they're gone: `(vanish)` at its end leaves smoke too. Nothing else of theirs
  runs there, nor do their flags keep them away.
- `(on song id …)`: when a song from `songs.lisp` is played on the Pan
  Flute nearby, see `teach-song`; as an event. `(on song else …)`: any
  song without a section of its own, one of the player's own too, over
  after a pause. `(grade)` is how well it was played, see Numbers.
- `(on song (left up up down right right) …)`: when these notes are
  played on the Pan Flute nearby, a tune of the player's own, as soon as
  the last one sounds (no song needs learning). Its notes as a song's (see
  `songs.lisp`), 3 to 13; they may not run as any song's do, anywhere in
  it (it would stop there), nor a song's run as they do anywhere in them
  (it would play first). `(on song else …)` doesn't run for it.

An item in `items.lisp` may have an `(on interact …)` too, in the place of
what it does: it runs as the item's used from the menu, over it, as if
the leader talked to somebody who isn't there. Then it's back to the menu, unless
something came of it: something else in the bag, or the party on its way. It may `(take …)` the item
itself, or leave it to be used again. Nothing else is asked first.

```lisp
(item gold-turnip "Gold Turnip" "Food/GoldTurnip.png"
  (on interact
    (ask "Open it?"
      ("Yes" (take gold-turnip) (give honey))
      ("No")))
  "Something rattles inside.")
```

Scripts run alongside the game: a text box doesn't stop anything, and
walking away closes it (further than `TALK_RANGE`, or a little further than
where it started for someone further off, like a monster that reached for
the party), ending that section; walking away from a question ends the
script. A monster doesn't attack while its NPC talks or handles an event.

## Battle scripts

A monster's script is in its `(monster …)` in `game/monsters.lisp`. It
decides, it doesn't wait: each section runs from the top until an
action, which is what the monster does.

Sections:

- `(on turn …)`: its turn; without an action (or a script), it attacks.
- `(on attacked …)`: after someone in the party strikes it, casts at it,
  or steals from it: an action is its answer, at whoever did, and doesn't
  use up its turn.
- `(on hit …)`: instead of `attacked`, after a strike (an Attack or a
  technique) lands on it.
- `(on element fire …)`, or `ice`, `thunder` or `rock`, once each: instead
  of those two, after anything of that element hits it, even if it does no
  damage: a spell, a scroll's too, a double with it in it (Steam is of both
  its spells'), or a strike of a weapon in it. What reaches several foes at
  once counts here, not for the two above, and they answer one after
  another. Of several elements at once, the first of the four that it has a
  section for.
- `(on hurt …)`: at once whenever any blow hurts it, a strike, a spell,
  a technique or a blast, those reaching several too; no actions, only
  what it does then, like `hurt`.
- `(on dead …)`: as it falls, with its `drop`s. An action is one last
  thing before it's gone.
- `(on item id …)`, once per item: when the party gives it that item in
  battle. After the party, choosing who gets it, comes any monster with a
  section for it; for a scroll, choosing it as the target does this
  instead of the spell. It takes it, and the section runs like `(on
  attacked …)`. Items some monster takes are in the battle's item list
  even if they're of no use to the party (`CONSUMABLES`).

```lisp
(monster bat "Bat" "BlueBat" (hp 22) (attack 9) (defense 2) (speed 15) (ap 8) (gold 4)
  (on turn
    (if (chance 40) (do (say "Drain!") (skill drain)) (attack)))
  (on dead (drop onigiri 25) (drop apple 50)))
```

An action is at someone in the party as usual: a turn's at anyone
standing, at random; an answer at whoever struck, cast or gave. A last
word aims it otherwise, for `attack`, `skill` and `use`: `last`, the last of
the party to strike it, cast at it or steal from it (anyone if nobody has
yet); `giver`, the last to give it an item; `random`, anyone. Healing aimed heals that one of the
party instead of its side. A racoon fed food heals whoever fed it:

```lisp
(on item cookie (say "The racoon chitters happily.") (skill heal giver))
(on turn (attack last))
```

A flag of its own, for once a battle, kept as it turns into another:

```lisp
(on turn
  (when (and (hp-below 50) (not self:called))
    (set self:called)
    (say "Come, my children!")
    (summon bat))
  (attack))
```

## `include`

```
(include "file")
```

Map, at the top level. Brings in the sections of a file next to the map,
up to 4 deep. The chickens walk each their own way and share their talk:

```lisp
(on start
  (loop
    (wander 2)
    (one-of (wait 20) (wait 50) (wait 90))))

(include "chicken.lisp")
```

The data files (`items.lisp`, `skills.lisp`, `anims.lisp`, `cards.lisp`, `party.lisp`,
`consts.lisp`, `monsters.lisp`) take it too, on a line of its own: the
file's forms go in its place, so monsters, say, can be split by location.
The path is from the including file's folder; an error names the file
it's in. In an editor with script-lsp, Ctrl+click on the name opens it,
and an included file is checked as part of what includes it.

```lisp
(include "monsters/cave.lisp")
```

## `think`

```
(think "text" …)
```

Map. As `say`, in a thought bubble: what Scan reads in a mind, in an
`(on cast scan …)` section.

```lisp
(on cast scan
  (think "If they find the cup before me..."))
```

## `say`

```
(say "text" …)
```

Both. On the map, a text box per string; what doesn't fit its three lines
goes on in the next box, from the last sentence's end if it can. In
battle, a battle message, 40 letters at most.

```lisp
(say "Up you get, dear!"
     "The elder's asked for you twice already.")
```

## `describe`

```
(describe item)
(describe here:name)
```

Map. Says what `items.lisp` has written of an item, or of the one a name
holds (see `set`), in a text box as `say`: for something shown but not
named.

```lisp
(on interact "look"
  (describe here:lot))
```

## `page`

```
(page "line" …)
```

Map. A big window in the middle of the screen, each string a line as
written, for what's longer than a text box: a letter, a book's page, the
Credits. At most 9 lines of 18 letters (the build checks); `""` is an empty
line. A or B closes it, as a text box.

```lisp
(page "StarCube"
      ""
      "Art, music, sound:"
      "Ninja Adventure")
```

## `walk`, `run`

```
(walk dir tiles look)
(run dir tiles look)
```

Map. Walks `tiles` tiles `up`, `down`, `left` or `right`, waiting while
someone is in the way, so keep its route clear of other NPCs' routes. A
wall ends the walk there: in a talk or an event that traps (see `trap`),
and the world check watches everyone go about for a while and says who
walks into one. `run` is the same three times as fast, as fast as the party
runs. With a third word they look that way all along, not where they go:
backing off, or pushed.

```lisp
(walk up 1)
(run left 2 right)
```

## `walk-to`, `run-to`

```
(walk-to point)
(run-to point)
```

Map. Walks, or runs, to the point named `point` on this map, the way found around
walls and whoever stands there, and turns its `facing` way if it has one.
Unlike steps counted, it still gets there once the map's painted anew.
Waits while someone's in the only way; with no way at all it traps.

```lisp
(walk-to stove)
(say "Soup's on!")
```

## `hop`

```
(hop)
(hop character)
```

Map. A little jump on the spot, for joy or a fright, the NPC's or that of
one of the party; the script goes on once it's landed.

```lisp
(hop)
(hop)
(say "We won!")
```

## `wander`

```
(wander tiles)
```

Map. A tile's step in a free direction, at random, never more than `tiles`
from where the NPC started. It only sets off where nobody is, and gives up
the step when someone gets in the way, so nobody waits on it for good.

```lisp
(loop (wander 3) (one-of (wait 40) (wait 90)))
```

## `doze`, `eat`, `chat`, `dance`

```
(doze ticks)
(eat ticks)
(chat ticks)
(dance ticks)
```

Map, for monsters. Busy for so many ticks, which changes what it sees:
dozing, nothing, until the leader comes within a tile without sneaking;
eating (facing down) or chatting (facing whoever's nearest, bubbles going),
half as far; dancing, hopping and turning about, as far as ever. A
monster kind's `(routine …)` in `monsters.lisp` is made of these and the
other map steps.

```lisp
(routine (wander 3) (wait 30) (eat 240) (wander 3) (wait 40))
```

## `face`

```
(face dir)
(face player)
```

Map. Turns `up`, `down`, `left`, `right`, or towards the player.

## `wait`

```
(wait ticks)
```

Map. Waits; 60 ticks a second.


## `until`

```
(until cond)
```

Map. Waits till `cond` holds (see Conditions), looking each tick: for
scenes, rather than counting ticks that a longer walk or another line puts
out of step. With `(over event)`, till everyone acting on an event this
script triggers is done; with `(calm)`, till the camera's there, a fade, a
flash, a shake or a tint is over, sparkles, notes and smoke are gone; with
`(quiet)`, till the last sound is over. `wait` is for a pause as such, a
beat before someone speaks.

```lisp
(camera Hana)
(until (calm))
(trigger chase)
(until (over chase))
(say "Kagemaru: Nowhere left to run, shrine maiden.")
```

## `lock`

```
(lock)
(lock skippable)
```

Map. The player can't walk away, or open the menu, until the end of the block
it's in: a whole `(on …)` right inside one, or the `(when …)`, choice or `(do
…)` around it. Texts stay open however far off whoever says them is, and no
monster attacks: for scenes. As the party can't step aside, whoever walks goes
round them, or through them where there's no room. In a block that's locked
already, another does nothing.

```lisp
(on event card-game
  (lock)
  (if (enough-cards) …))
```

`skippable`: B held for a second runs the rest at eight times the speed, in the
dark, its texts by themselves; B says SKIP as it starts. It stops at
anything up to the player, a question, a fight or a game, and can be skipped
on from there. All it does still happens, so there's nothing to write for it.
For long scenes: a short one's over before B is.

## `open`, `close`

```
(open)
(close)
```

Map. A chest's lid opens until the talk ends, or till `close`. In a mimic's
`(on start …)`, which never ends, it lifts now and then:

```lisp
(loop (wait 600) (open) (wait 8) (close))
```

## `set`, `clear`

```
(set flag)
(clear flag)
(set here:name n)
(set here:name item)
(clear here:name)
(set self:name)
(set spot:name map point)
```

Both. Sets or clears a flag; in battle, one of the monster's own,
`self:name`.

A flag, or a `here:` name, has to be set somewhere: by a script, a plate, a
monster's `defeated` or `away`, or the game itself. The build fails on one
that's asked about, cleared or in a test, and never set (setting it in a
test doesn't count). One that's set and never asked about is a warning, and
an error when it's built for release. `(allow unset flag)` or `(allow
unread flag)` in `game/world.lisp` lets either be, for a story still to be
written.

```lisp
(unless got-allowance
  (say "Here's your allowance. Don't spend it all at once!")
  (give-money 200)
  (set got-allowance))
```

On the map, a `here:` name may hold something instead, till the player
leaves the map, and an object's own, `self:name`, for good: a number (see Numbers), 0 to begin with, and used as one
from then on; or an item, for wherever one is taken (see Items), none to
begin with, and none once it's `clear`ed. Asked about as a flag is, `(when
here:lot …)`, it's whether it holds anything, a number but 0 or an item;
`(set self:met)` has it hold 1. A name holds one kind of thing, and is no
flag, in every script; the build checks.

A `spot:` name holds a place, a point on a map, for `warp`: on every map, and
in saves, till it's set again. Map.

```lisp
(set here:lot honey)
(set here:bid (/ (get here:lot price) 3))
(set here:bid (+ here:bid 5))
```

## `tomorrow`

```
(tomorrow flag)
```

Map. Sets `flag` after the next night's sleep; `tomorrow:flag` is set until
then. The hen lays an egg by the next morning:

```lisp
(if (chance 10) (tomorrow golden-laid) (tomorrow egg-laid))
```

## `errand`, `done`, `goal`

```
(errand id "Title" item "Text.")
(done id)
(goal "Title" "Text.")
```

Map. The journal, a tab of the menu. `errand` notes a favour, once: the
item it's about is its icon; the title takes 14 letters at most, the text
two lines of 18. `done` marks it done, if it was noted. `goal` is what to
do next in the story, one at a time: another replaces it. A new entry is
told (a book and its title), X opening it.

The build keeps who gives an entry, and where, from the script's NPC: the
object's name, the map's and the face of its sprite; so name an NPC as
people would. A favour given in more than one place is put the same in
each. Already in the journal, `errand` and `goal` do nothing: they can run
at every visit, for saves from before them too.

```lisp
(unless errand-stew
  (if (has veggie-stew)
    (ask "Could I have that veggie stew?"
      ("Yes" (take veggie-stew) (set errand-stew) (done stew))
      ("No"))
    (errand stew "Warm stew" veggie-stew "The fisher wants a warm veggie stew.")))
```

## `teach-song`

```
(teach-song id)
```

Map. The Pan Flute comes up with the notes of the song `id` from
`songs.lisp` shown, for the player to play after them; the script waits
till it's put away. Played right, the song's learnt: its flag, `song:id`,
set, `(knows-song id)`, to the sound of an item got. Once played on the
flute, NPCs within `SONG_REACH` run their `(on song id …)`.

```lisp
(unless (knows-song lullaby)
  (say "Kappa: The Lullaby. Play it after me.")
  (teach-song lullaby)
  (if (knows-song lullaby)
    (say "Kappa: Play it near something mean.")
    (say "Kappa: Not quite. Again whenever you like.")))
```

## `give`, `take`

```
(give item …)
(give (item n) …)
(take item n)
```

Map. `give` gives one of each item or card named, or `n` of one named
with its count, up to 8 at once: the items first, then the cards. The
last item is held up. `take`'s `n` is optional, 1 by default. Either `n` may
be worked out, `(take scale (offered-amount))`, see Numbers, and the item be
what a name holds or what was picked, `(take (picked))`, see Items. A card
is given only if the player has the Cards (`card-case`), so the Cards and
cards can come together.

```lisp
(give (turnip-seeds 3) carrot-seeds)
(give card-case mouse-card slime-card)
```

## `give-unknown`

```
(give-unknown item …)
```

Map. Gives gear the player doesn't know yet: "Weapon", "Armor" or
"Accessory", with a "?" on its icon, at the bottom of the bag. What it is
shows once it's put on, or `identify`d; till then nothing tells, neither
its price, the same for all of them (100), nor its stats ("ATK: 12 → ?"
where it's put on). If it's cursed, it's found out the hard way; but who'd
refuse a cursed weapon refuses it unknown as well.

A scroll that teaches can be unknown too, "Scroll", and so can a bad one:
in a weapon's slot it shows what it is. A bad one is stuck there, and the
weapon with it, its penalty on, till battles' AP have worked it loose or a
`lift-curse` takes it out; who'd refuse a cursed weapon won't put it in.
Those that are only ever burned in (dark ones, more AP) can't be: nothing
would tell what they are.

The build makes an item for each one given like this somewhere, its id
`unknown:` and the item's, with its own number in `saved.lisp`. It stays
as long as it's listed there, though nothing gives it any more: somebody
may have one in their bag. That's a name for it wherever an item's named:
`(has unknown:wasp-sai)`, a monster's `(drop unknown:dew-ring 5)`, a
chest's `contains`.

```lisp
(one-of (give-unknown dew-ring) (give-unknown wasp-sai))
```

## `identify`

```
(identify)
(identify (else …))
```

Map. Asks "Which one?" for unknown gear or a scroll in the bag, which turns
into what it is; `(else …)` runs if nothing is picked. The same as a
`pick-item` with a branch for each, so something has to be given with
`give-unknown` somewhere.

```lisp
(identify (else (say "Come back with something odd.") (end)))
(take-money 50)
```

## `give-money`, `take-money`

```
(give-money n)
(take-money n)
```

Map. `n` is any number (see Numbers). Taking more than there is takes all
there is, and traps.

```lisp
(give-money 200)
(take-money (/ (money) 2))
```

## `ask`

```
(ask "text" ("choice" …) … (else …))
```

Map. A question with 2 to 4 choices below it, one to a line, in the same
box; runs the commands after the one picked. The last choice backs out: B
picks it. With an `else`, optional, all are to choose from: B closes the
question, and what's after `else` runs, or nothing. Walking away answers
nothing and ends the script.

The box is as tall as for `say`, 3 lines, or a line more if the question
and its choices take it; past 4 it still grows, with a warning. What
doesn't fit is said before; with 4 choices all of it, and nothing's left to
ask:

```lisp
(say "Cards, wares, or a game?")
(ask "" ("Give cards" …) ("Wares" …) ("Play" …) ("Leave"))
```

A choice may be guarded, `(when cond ("choice" …))` or `(unless …)`:
offered only then. Up to 3 in a question; it's compiled once for each way
they go, so each way needs 1 to 4 choices.

```lisp
(say "You're going down the old mine?")
(ask "Take me along!"
  ("Yes"
    (say "Finally, something that hits back!")
    (join rin)
    (hide))
  ("No"
    (say "Suit yourself. I'll be here, punching wood.")))
```

```lisp
(ask "A game?" (when (enough-cards) ("Play" …)) ("Leave" (break)))
```

## `code`

```
(code "text" ((button …) …) … (else …))
```

Map. Asks for a code on the buttons, a row of keys under the text filling
as they're pressed, each sounding its note on the Pan Flute (`hum`): `up`,
`down`, `left`, `right`, `a`, `x` and `y`, up to 8 of them, every code here
as many (the empty keys show how many). Runs the commands after the one
entered, or after `else`. B puts it away at once and ends the script, as
walking away from `ask` does.

```lisp
(code "The door has a keypad."
  ((up up down down left right a x) (sound door) (hide))
  (else (say "Nothing happens.")))
```

## `hint`

```
(hint code button …)
```

Map. Right after the text that tells a code, in however veiled a way: the
buttons it means, as `code`, or a chest's `code` in Tiled, asks for them.
Nothing in the game: the world check (`game/src/world.rs`) counts a code as
known only once a hint of it is reached, and reports a lock whose code no
one tells, or a hint of a code no lock has.

```lisp
(think "Up, down, A, like hoeing. Safe from the cabbages.")
(hint code up down a)
```

## `ask-money`

```
(ask-money "text" least usual most)
(ask-money "text" least usual most (step n) (else "word" …))
```

Map. Asks for an amount of money, in the text's box: from `least` to
`most`, or to what there is, `usual` to begin with, any of them a number to
work out (see Numbers). Left and right change it by `step`, or without one
by `least`; up and down by five times that; it's always so many of them
from `least`. A picks it, `(offered-amount)` then; it takes nothing by
itself. B runs what's after `else`, `(offered-amount)` being 0, and the
script goes on after; without one it ends, as walking away from `ask` does.
The buttons are in the box's corner, B with what it does, the `else`'s
word, 5 letters at most, or NO. With less than `least` it isn't asked, the
script ends and it traps: ask `(money)` first.

```lisp
(if (< (money) 10)
  (say "Come back with money.")
  (do
    (ask-money "How much?" 10 50 100)
    (take-money (offered-amount))
    (say "Thank you kindly!")))
```

```lisp
(ask-money "Your bid?" (+ here:bid 5) (+ here:bid 5) (money)
  (step 5) (else "pass" (set here:out)))
```

## `ask-item`

```
(ask-item item "text" least usual most)
(ask-item item "text" least usual most (step n) (else "word" …))
```

Map. Asks for so many of an item, the same way as `ask-money`, with its icon
and how many there are in the bag: no more than that can be picked. It takes
nothing by itself: `(offered-amount)` is how many were picked. With less than
`least` in the bag it isn't asked, the script ends and it traps: ask
`(has item)` first. To have the player pick which item, see `pick-item`.

```lisp
(when (has scale)
  (ask-item scale "Your bet?" 1 3 10)
  (take scale (offered-amount)))
```

## `simon`

```
(simon "text" n)
(simon "text" n arrows)
```

Map. The NPC shows `n` buttons (1 to 8), picked at random, over their head
one after another, each with its note of the flute; then the text asks for
them on the row of keys of `code`. `arrows`: only those, not A, X and Y. It
goes on after the last one, or the first one wrong; `(success)` tells which.

```lisp
(simon "Now you!" 4 arrows)
(if (success) (give cookie) (say "Nope!"))
```

## `pick-item`, `take-items`

```
(pick-item item …)
(pick-item (item …) … (else …))
(pick-item ((a b) …) …)
(pick-item "text" …)
(take-items …)
```

Map. Asks the player to pick one of these items, listed on top; the rest
are greyed out and can't be picked.

- With plain items, it goes on if one is picked, and ends the script
  otherwise.
- With a branch per item, `(item …)`, it runs the one picked; an
  `(else …)` among them runs if nothing is picked, and the script goes on
  after.
- A branch for a pair, `((a b) …)`: picking either asks "And with what?"
  for the other, then runs it. One of a pair is greyed out without
  something in the bag to go with it; an item can't be both alone and in a
  pair.
- A string first asks with it instead of "Use what?".
- `(kind food)` stands for every item of that kind, see Items; `(picked)` is
  the one picked.
- A branch may be guarded with `when` or `unless`, as in `ask` (not a
  pair).

`take-items` is the same, taking what's picked from the bag first (both of
a pair).

```lisp
(on touch
  (pick-item small-key)
  (take small-key)
  (sound door)
  (set stairs-unlocked)
  (hide))
```

```lisp
(pick-item "Cook with what?"
  ((onigiri fish) (take onigiri) (take fish) (give sushi)
    (say "Sushi, rolled just right!")))
```

## `take-spell`

```
(take-spell)
(take-spell (spell …) … (else …))
```

Map. Spells cast at an NPC run its `(on cast spell …)` sections, one per
spell (any that's cast, Mirror, Sap and Haste too; no technique but Steal,
from right in front, see `steals`), and `(on cast else …)` for nothing cast. Y casts at the
first NPC with one up to three tiles ahead (`CAST_REACH`), while anyone
knows a spell or the bag holds a scroll of one; `(take-spell)` asks the
same, so talking can offer it too, and the script ends there.

One question offers them all: each spell the party has learnt, under its
caster and their MP, greyed out if it costs more MP than they have; right
goes to the items, with the scrolls teaching these on top. With none
learnt it's only the items, "Use what?". If nobody knows any and there's no
scroll of one, it asks nothing. A spell is paid with the caster's MP, a
scroll used up; its effect plays on the NPC, then its section runs.

```lisp
(on interact
  (unless (can-cast rock)
    (say "Old stones fill a doorway here, loose and cracked."))
  (take-spell))
(on cast rock
  (sound boom)
  (set wall-broken)
  (hide)
  (say "The stones crumble away! A passage lies behind them."))
(on cast else)
```

With spells listed, it asks for one of these there and then, for asking
only now and then: a plain `(on cast …)` section, without a spell, instead
of one per spell. `(else …)` runs if nothing is picked and the script goes
on after; without it, the script ends.

```lisp
(on cast (when ready (take-spell (care …))))
```

## `steals`

```
(steals (item chance) … (else …))
(steals (tries n) (item chance) (card chance) (money much chance) … (else …))
```

Map, in an `(on cast steal …)` section: what whoever cast it can take from
them, up to 16 things, each with its chance in a hundred. Two apples are
two things, `(apple 60) (apple 60)`. A window lists them with their chances
(cards only once the party has the Cards) and how many tries are left; one
picked, it asks first. What's gone stays where it was, grey, with "Got" for
its chance; with no tries left it's all grey, and Steal opens the window
for no MP, to look back on.

It can be tried three times in all, or `n`, 1 to 9, ever: a success is a try
too. The save keeps how many that took and what's gone, by who it is on the
map (its place in the list: add new things at the end), so there's one
`(steals …)` in a script. The music goes nearly quiet and the map darkens as
long as the window's up, and there's a rustle and a moment before it's known
how a try went. After a success the window stays up. A failure closes it and
runs `(else …)`, or says "Couldn't steal.".

However it went, the script then goes on, and may ask how: `(success)`, they
have something they didn't before; `(failure)`, they were caught, whatever
they had till then; neither, they closed it without a try. An `(on cast steal
…)` without a `(steals …)` is for those with nothing to take, or who don't
let it get that far.

Each try takes whoever does it 2 away from leaf magic, and the rest of the
party 1, see `affinity`. It takes someone who knows Steal, right in front;
mastered, or with the Thief Gloves on, they have more goes at each thing,
which the chances shown count. So does a song played on the Pan Flute just
before, by its `(grade)`: while they listen, each thing's up to half as much
again likely.

```lisp
(on cast steal
  (steals (turnip-seeds 60) (turnip-seeds 60) (cabbage 45) (question-seed 12)
    (else (say "My cabbages have quicker hands than you.")))
  (when (success) (say "Something's been at my seeds. Snails, I bet.")))
```

## `affinity`

```
(affinity (element n) …)
```

Map. Moves how at home the party is in elements or leaf magic, written as in
`party.lisp`: `fire`, `ice`, `thunder`, `rock` or `leaf`, by -50 to 50. It
moves whoever cast what the section answers, or the leader, by `n`, and the
others half as far; for an element, as far away from the opposite one.
Leaves fall from them as they're taken away from leaf magic, and rise as
they're brought closer: for what they do, bad or good.

```lisp
(ask "Give it back?"
  ("Yes" (take honey) (affinity (leaf 4)))
  ("No" (affinity (leaf -4))))
```

## `join`, `leave`, `choose-party`

```
(join character)
(leave character)
(choose-party)
```

Map. `join` adds a character from `party.lisp` to the party. Three walk and
fight; with one more, the player chooses who, and the others wait, along all
the same: `(in-party …)` holds for them too. `choose-party` has the player
choose again, if anyone's waiting, before the fight that's next, say. The
script goes on once it's chosen.

`leave` takes one out, walking or waiting: anyone but the last one; the next
one leads if the leader goes, and the first of those waiting steps in. Their
gear goes in the bag, and joining again brings them back as they were.

```lisp
(join rin)
```

## `hide`, `show`, `vanish`

```
(hide)
(show)
(vanish)
```

Map. Removes the NPC from the map until it's entered again, whatever its
flags say, or brings it back, one beaten in a scene's `(fight …)` too, on its feet again; `vanish`
hides it in a puff of smoke.

```lisp
(on start
  (when (in-party rin) (hide)))
```

For a flag, the object's `unless` or `when` property does it at any time
(`game/maps/README.md`).

## `learn-limit`

```
(learn-limit who)
```

Map. `who`, in the party, learns their limit break, the `(limit …)` of
`party.lisp`, with its gauge full, and a note says so; one who knows it has
the gauge full again. Learnt in a scene, it can be used in the fight after.

```lisp
(say "Hana: Stand aside.")
(walk left 1)
(learn-limit hana)
```

## `lift-curse`

```
(lift-curse)
```

Map. Takes off anything cursed the party wears, into the bag, still
cursed, and out bad scrolls stuck in their weapons (see `game/README.md`).
The frog, for ginseng:

```lisp
(ginseng
  (if (cursed)
    (do (take ginseng) (sound revive) (lift-curse)
        (say "The frog gulps the ginseng. Something dark slips free!"))
    (say "Ribbit. Nothing here is cursed. Keep the ginseng.")))
```

## `refine`

```
(refine)
(refine (else …))
```

Map. The Refiner: asks "Refine what?" for a piece of bad gear in the bag
(gear with a bad scroll burned in, items.lisp), which is taken, and its
scrolls given, each with its note; `(else …)` runs if nothing is picked.
Good gear and cursed weapons aren't offered. The same as a `pick-item`
with a branch for each piece of bad gear, so it needs one in items.lisp.

```lisp
(on interact
  (say "Odd gear? I'll take it apart.")
  (refine (else (say "Nothing? Come back with something odd.")))
  (say "There. Two scrolls, as good as new."))
```

## `forge`

```
(forge command … (else …))
(forge (free cond) command … (else …))
(forge free command …)
```

Map. The forge: the player picks one of the weapons `(forged …)` in
items.lisp, all of them listed, and which copy of its card goes in, a good
one maybe making a `(finer …)` weapon; the commands run, for what there's to see
of it, then it's given and what it's made from is taken, at once, so a
player who walks away meanwhile loses nothing. `(else …)` runs if nothing
is picked; without it the script ends. With `(free cond)`, it takes no gold
if `cond` holds.

```lisp
(forge (free here:paid-in-songs)
  (sound rock)
  (wait 30)
  (else (end)))
(say "Mind the edge.")
```

## `cook`

```
(cook "Title?" dish (dish command …) … (item command …) … (else …))
```

Map. Someone who cooks these dishes: two things are picked from the bag, by
"Title?", "Cook with what?" if it has none, and taken, and the dish they make
given, by its `(cooked …)` in items.lisp. A dish's commands, what there's to
say of it, are for the first time anyone makes it with the player; from then on
it's in the cookbook. The rest is as in `pick-item`: items that go with
nothing, and `(else …)` if nothing is picked.

```lisp
(cook "Cook with what?"
  mochi
  (sushi (say "Quick as a fish!"))
  (worms (say "Not in my kitchen!")))
```

It's the same as a `pick-item` with each dish's pairs in it, as many as it has:

```lisp
((onigiri fish)
  (take onigiri)
  (take fish)
  (give sushi)
  (unless cooked:sushi
    (set cooked:sushi)
    (say "Quick as a fish!")))
```

## `cook-book`

```
(cook-book)
```

Map. At a fire, a stove: the cookbook opens, with the dishes in it, what
there's food for in white, and as many of one are made at once as there's food
for; the script goes on once it's closed. Used from the bag, the item
`cookbook`, it's only to read.

A dish is in it while the flag `cooked:` with its name is set: `cook` does, or
whoever tells them how, `(set cooked:hot-pot)`.

```lisp
(when (has cookbook) (cook-book))
```

## `heal`

```
(heal)
```

Map: restores everyone's HP and MP. In battle, an action, the same for the
party, the fallen too.

## `sleep`

```
(sleep)
```

Map. The leader lies down in this bed while the others wait out of sight;
the screen fades out to a chime and back in, then they get up where they
were. The script waits until then. The bed's object is a rectangle over the
whole bed, so A reaches it from any side; the leader lies in its middle
across, the head at its top.

```lisp
("Yes"
  (sleep)
  (heal)
  (say "You wake up rested. Everyone is in top shape."))
```

## `wake`

```
(wake)
(wake map point)
```

Map. The leader wakes up in this bed: the screen stays dark while what's
said next is read, then fades in and they get up to where they stand. The
script goes on right away, so what's said next is said in the dark.

With a map and a point, the leader is taken there in the dark, lying in
the bed nearest the point (an NPC whose script has `(sleep)`), and gets up
to the point as the screen fades in; the script ends there, as with
`warp`. That's how a new game begins, in `start.lisp`.

```lisp
(on event new-game
  (fade out)
  (join hiro)
  (say "Good morning, Hero!")
  (wake home bed-side))
```

## `sound`

```
(sound name)
```

Map. Plays a sound effect: `boom`, `item`, `door`, … (`SFX` in
`game/build/audio.rs`, lower case).

## `shop`

```
(shop item-or-(item price) …)
(shop (off n) item-or-(item price) …)
(shop item-or-(item price) … (some n item-or-(item price) …))
```

Map. Opens a shop selling these items, each at its own price, or with
`(item price)` at this one, even an item with none, like a scroll; the
script waits until it's closed. The shop buys back only what has a price
of its own, at half.

`(some n …)`, last, sells `n` of these besides, others after each night's
sleep: drawn by how many nights the party's slept, which is saved, so coming
back, or loading a save, doesn't draw again. 16 sold at once at most, out of a
list of 32.

`(off n)` takes `n` in a hundred off, any number (see Numbers): a `here:`
name set by a song played nearby, say, a different one for each, or 0 till
then. It's rounded up, and never less than shops give for the item; prices
that are down show in yellow. To a party they caught stealing (see `steals`)
they ask a quarter more instead, in red, till the map's left, whatever's
off.

```lisp
(on interact
  (say "Welcome! Have a look around.")
  (shop onigiri cookie ninjaku katana chain-mail)
  (say "Come again!"))

(on interact (shop (fire-scroll 1) (cut-scroll 1)))
(on interact (shop onigiri noodles (some 2 cookie mochi sushi (dew-ring 150))))

(on song lullaby (emote sleepy) (set here:mole-off 50))
(on song joy (emote smile) (set here:mole-off 10))
(on interact (shop (off here:mole-off) mud-cookie old-cheese))
```

## `shop-scales`

```
(shop-scales (item price) …)
(shop-scales (off n) (item price) …)
```

Map. The same, selling for Scales, the snake's money, at these prices; it
buys nothing.

```lisp
(shop-scales (ginseng 8) (fire-scroll 12) (ice-scroll 12))
```

## `give-cards`

```
(give-cards)
```

Map. Opens the Cards to give cards away, each for its strength in Scales,
asked first; the script waits until they're closed.

## `teach-monsters`

```
(teach-monsters)
```

Map. Opens the Cards to teach a monster: a kind of them by its card, then a
skill by its scrolls in the bag, `(lesson n)` of them in `items.lisp`, asked
first. The scrolls are gone, and the script goes on; closed without
teaching anybody, it ends.

```lisp
(say "Shimi: Paper! Did you bring paper?")
(teach-monsters)
(say "Shimi: Mm. Dusty.")
```

## `pay-freed`

```
(pay-freed)
```

Map. Gives the Scales that cards set free are worth, those there was no
room for in the Cards, as many as fit in the bag; the rest stay owed. Ask
`(freed-cards)` before.

```lisp
(when (freed-cards)
  (say "These came by themselves. Yours?")
  (pay-freed))
```

## `stance`

```
(stance down)
(stance attack)
(stance cheer)
(stance stand)
```

Map. The NPC itself stands in a pose of its character's sprite (its
`SeparateAnim`): fallen, striking the way it faces, cheering; or as usual
again. Only an NPC with a character's `sprite`.

```lisp
(on event chase (run right 18) (stance down) (say "Hana: Ah...!"))
```

## `spread`, `turn-to`

```
(spread)
(turn-to character)
```

Map. For a scene, till the player walks: `spread` stands the party side by
side, facing the leader's way, each where they can walk to from the
leader; `turn-to` turns them all to `character` among them, and them to
the leader (after a `spread`, as they'll stand).

```lisp
(spread)
(turn-to hana)
(wait 20)
(say "Hana: Thank you...")
```

## `fade`, `darken`, `flash`

```
(fade out)
(fade in)
(darken n)
(flash)
```

Map. For scenes: the screen fades to black, back again, or to `n` eighths
of the light (8 as usual), and the script waits until it has; text stays
readable. Another map is lit as usual again: left in the dark, `(fade out)
(warp …)`, it fades in there. `flash` whites the screen out
for a moment and goes on.

```lisp
(darken 6)
(trigger appear)
…
(trigger strike)
(flash)
```

## `shake`, `tint`

```
(shake ticks)
(tint colour)
(tint off)
```

Map. For scenes; the script goes on at once, `(until (calm))` waits till
it's over. `shake` shakes the screen, for half a second if `ticks` is left
out. `tint` turns everything on the map to a colour, slowly: one named in
`consts.lisp` (`evening`, `night`, `firelight`), or `"rrggbb"`, how much of
red, green and blue stays, `ff` all of it. It lasts till `(tint off)` or
another map; while the screen's faded out it's there at once. Lanterns
keep it off around them, see `glows` in
[`game/maps/README.md`](../game/maps/README.md). Text and windows keep their colours.

```lisp
(sound boom)
(shake)
(tint firelight)
```

## `emote`

```
(emote name)
(emote name character)
```

Both. On the map, a bubble over the NPC's head for a moment and a half, or
over a party member's; the script goes on. In battle, over the monster's,
till its next turn. Names, in the order of the pack's
`Ui/Emote/emote1.png` to `emote30.png`: `gasp`, `nervous`, `dizzy`,
`angry`, `blank`, `grin`, `suspicious`, `wink`, `smug`, `annoyed`, `smile`,
`worried`, `sad`, `bored`, `scared`, `crying`, `upset`, `content`,
`frustrated`, `dots`, `alert`, `alarm`, `question`, `figure`, `puzzled`,
`heartbreak`, `love`, `sleepy`, `star`, `cross`.

```lisp
(emote alert rin)
(wait 30)
(say "Rin: Sh! Somebody's running.")
```

A big blow, warned of a turn before:

```lisp
(on turn
  (when (chance 30) (emote alarm) (say "It rears up!") (skill slam))
  (attack))
```

## `bubble`

```
(bubble n)
(bubble n party)
(bubble)
```

Map. A number (see Numbers) in a bubble over the NPC's head, or the
leader's, till the next one: there's one on the map at a time. `(bubble)`
takes it away. The script goes on.

```lisp
(set here:bid (+ here:bid 5))
(bubble here:bid)
```

## `notes`

```
(notes)
```

Map. Music notes rise over the NPC's head for a moment, as it plays; the
script goes on. The Burrow's Kappa, in a loop:

```lisp
(on start
  (loop
    (notes)
    (wait 40)))
```

## `hum`

```
(hum (note …))
```

Map. Hums the notes, a button each as in `(on song (left up …))`, 1 to 13
of them, in the Pan Flute's voice, two a second; the script goes on once
they're done. Mom, for someone to play it back to her:

```lisp
(on start
  (loop
    (one-of (wait 480) (wait 840))
    (hum (a right down))))
```

## `lead`

```
(lead point)
```

Map. For a scene: the leader walks to the point named `point` on this map,
straight, or around what's in the way, the party following, and turns the
point's `facing` way if it has one; the script waits until they're there
(or stuck).

```lisp
(lock)
(lead ambush-spot)
```

## `spark`

```
(spark line)
```

Map. A spark runs along the polyline named `line` on this map, from its
first point, and fizzles out at the first `plate` on the way that has no
block on it; the script waits until it's done. Check the plates' flags
after it for what it reached.

```lisp
(on cast bolt
  (spark wire)
  (when (and here:pipe-west here:pipe-east)
    (set mine-power)))
```

## `camera`

```
(camera npc)
(camera party)
```

Map. The camera pans to the NPC named `npc` and follows it while it's
there, or back to the party: for scenes, with `lock`. The text box keeps
out of their way then, at the top or at the bottom, instead of the player's.
A battle takes the camera back.

## `ride`

```
(ride npc)
(ride npc steered)
(ride off)
```

Map. The party gets into the NPC named `npc`, a ship, a raft, a cart: out
of sight, they go where its script has it go, over water and walls too. X
does what its own `(on interact …)` says, A what's near, whichever way it's
headed, but chests stay shut. No bag, no spells and no fights meanwhile.
`(ride off)` lets them out where it is, or, with a `(warp …)` right after
it, where that takes them. If they go off to another map in between, inside
it maybe, it waits as it is, its music too: back on its map, wherever they
come in, they're in it again and it goes on from there. A save made inside
keeps where it is if it's `steered`; else, from there, it sets off anew.

`steered`, it goes where the player has it go, wherever the ground's water,
shallow or deep, with nothing on it. They get off where something says so:
a port is a rectangle around its pier with an `(on interact "land" …)`, not
there but `when` they're steering.

The ship on the world's map, `(on interact "deck" …)` the way inside:

```lisp
(on start
  (when sailing-out
    (ride hayate)
    (walk down 20)
    (ride off)
    (clear sailing-out)
    (warp kurogane pier)))

(on interact "deck"
  (warp at-sea entrance))
```

And a port:

```lisp
(on interact "land"
  (ride off)
  (clear steering)
  (warp kurogane pier))
```

## `music`

```
(music "28 - Tension")
(music)
```

Map. Plays a track (a file in the asset pack's `Audio/Musics`, as a map's
`music`), or with none the map's own again; the one playing already goes
on. It plays on after battles until the map's left.

## `pose`

```
(pose attack)
(pose cheer)
(pose stand)
```

Map. The party strikes a battle pose on the map, or stands as usual again;
a new map ends it.

```lisp
(pose attack)
(say "A snake! It rears up, hissing.")
(pose stand)
```

## `clouds`, `rain`, `leaves`

```
(clouds n)
(rain)
(rain off)
(leaves n)
```

Map. The map's weather until it's left: `n` clouds' shadows (up to 4), rain
or none, `n` falling leaves (up to 8). In a map's `init`, for a scene:

```lisp
(when storm (clouds 4) (rain))
```

## `save`

```
(save)
```

Map. Opens the save screen; the script waits until it's closed.

```lisp
("Save" (save))
```

## `waypoint`, `travel`

```
(waypoint)
(travel)
```

Map. `waypoint`: from now on the party can come back to this NPC, to stand
right in front of it; a flag of its own, `place:map:object`, remembers it.
`travel` lists the places so marked, by their maps' names, and takes the party
to the one picked; B closes it, and the script goes on. The stone frog marks
its place as it's talked to, and the Frog Medal, an item whose script is
`(travel)`, goes back to any.

```lisp
(on interact (waypoint) (say "Ribbit."))
```

## `flags`

```
(flags)
```

Map. For trying things out: lists all the game's flags by name, as
`saved.lisp` numbers them, those set in white; A sets the one at the cursor, or
clears it, left and right go a page on. The script waits until it's closed.

```lisp
("Flags" (flags))
```

## `warp`

```
(warp map point)
(warp spot:name map point)
```

Map. Takes the player to the point named `point` in `map` (its file name),
like a warp object; the script ends there. With a `spot:` name first, to the
place it holds (see `set`), or to this one while it holds none: a ship that
puts the party ashore where it lies.

```lisp
(on touch
  (unless snake-secret
    (set snake-secret)
    (say "The snake calls after you: \"Not a word about me up there, yes?\""))
  (warp forest burrow))
```

```lisp
(on touch (set spot:pier kurogane pier) (warp shio-ship entrance))
(on touch (warp spot:pier shiohama gangway))
```

## `fight`

```
(fight npc monster)
(fight npc monster deadly)
(fight npc monster one)
(fight npc monster practice)
```

Map. A battle against the NPC named `npc` on the map, as `monster` from
`monsters.lisp`; waits until it's over, then `(success)` and `(failure)` say how
it went. Losing it isn't game over, unless it's `deadly`.

With `one`, for one of the party alone: the player picks who, if there's more
than one; B picks nobody, and it's neither won nor lost. Whoever it is fights
from where the leader stood, the others step back and look on, and only the one
who fought gets AP. After it, they stand where they stood in it: `(lead …)`
takes the leader somewhere.

For `practice`, nothing's at stake: everyone's MP is back each turn, and once it's
over they're as they were before it, and so is the bag: HP, what was used up, and
what was learnt or mastered, too. What they've laid and learnt is for trying out.

```lisp
(fight monk master)
(if (success)
  (do (say "Master: Well fought! It's yours. Use it well.")
      (give dojo-blade))
  (say "Master: Ha! Come back when you can hold a chopstick."))
```

## `cards`

```
(cards who (deck card …) (skill n [most]) (level n) friendly open)
```

Map. A game of cards against `who`, a name that remembers the cards they
win (the last 32, `TAKEN`); their hand is those cards (the newest five at
most), so they can be won back, filled up from the deck. Waits until it's
over, then `(success)` says whether the player won and `(failure)` whether they
lost: neither if they backed out or drew. Without enough cards it does
nothing and traps: check `(enough-cards)` first.

- `skill`: 0 random, 1 mostly and 2 always the move that takes most, 3
  also keeping its cards covered (0 if left out); with a `most`, a skill
  better every 15 wins against them (`WINS_A_SKILL`), up to it. Their
  cards are better too, with wins against them, up to their most: from
  skill 1 levelled, from 2 with arrows more than the kind's; and they draw
  from six of their deck, weakest first, moving up (see `game/README.md`).
- `level`: how many levels up their cards are from the start, 0 to 3, on
  top of what their skill and the wins against them give.
- `friendly`: no card changes hands, nor do the player's cards level up,
  and all of theirs are the deck's, those there's only one of too, though
  the player has them;
  otherwise the winner takes one card it flipped, or all of them after a
  perfect game (every card on the board its own).
- `open`: both hands are shown, so they see the player's cards too.
  Against a hand stronger than theirs (in all), or at skill 3 any, they're
  wary: from 1 up a card of a kind in their hand is guarded, played when
  the player has one card left to answer with, put where it's hard to
  take, and taken back first, and at 3 they weigh the player's best answer
  too.

```lisp
(cards bear (deck bear-card racoon-card spider-card bat-card slime-card) (skill 1))
```

## `dice`

```
(dice (each n) (lesson flag) (level (bluff n) (trust n) (call n) (sweat n)) …)
```

Map. A game of liar's dice, over the map, darkened (see `game/README.md`).
Waits until it's over, then `(success)` says whether the player won and
`(failure)` whether they lost, giving up too.

- `level`: how well they play, in percent, 0 if left out: how often they
  `bluff`, bid as if they had dice they don't; how much they `trust` the
  player, take each of their hidden dice to be likelier than by chance to
  show a number they bid; how likely a bid has to be, less and they `call`
  it a lie; and how often they `sweat` over a bid of their own that's
  likelier false than not. They never look at the player's dice.
- Several levels: they begin at the first, and play the next one after a
  game the player wins, the one before after one they lose. It's saved,
  and the same for whoever plays dice; `(dice-level)` is which, see Numbers.
- `each`: how many dice each begins with, 1 to 3, 3 if left out. A game
  with two takes about 3 to 6 rounds, with three 7 to 11.
- `lesson`: the first round with the cups off, to show how it goes, their
  first bid false. Once: unless `flag` is set; it sets it.

```lisp
(dice (lesson duarte-taught)
  (level (bluff 60) (call 40) (sweat 90))
  (level (bluff 30) (trust 25) (call 40) (sweat 30)))
```

## `with`

```
(with name command …)
```

Map. The one with this name on the map does the commands, as if they were
in their own script, instead of what they were at, as for an event; the
script goes on once they're done. For a scene told in one place, instead of
an event in each one's file:

```lisp
(with Frog (hop) (hop) (emote love))
(say "Host: Sold!")
```

What's `(picked …)`, `(success)` or `(player-on)` in it is theirs; flags and
`prop:` are the script's it's in. No `(break)` or `(end)` out of it, nor one
`with` in another. For several at the same time, `trigger` an event. The
build checks that they're there.

## `trap`, `log`

```
(trap "text")
(log "text")
```

Map. `trap`: something that shouldn't happen, printed on the console
(stderr in the simulator, the browser's console as an error, and in red
on the line under the web page's links), nothing on the console
hardware. Joining a full party, `cards` without enough cards, taking more
money than there is, dividing by 0 and, in a talk or an event, walking
into a wall trap too; a test fails on a trap.
`log`: a note, nothing wrong, to follow what a script does: the same, but
as info, and in the line's usual colour. A song of the player's own on
the flute logs its grade there too.

## `expect`

```
(expect cond)
```

Both. Unless `cond` holds, a trap naming it and its line, `line 4:3:
expected (has small-key)`: what a script takes for granted, said. In a
test, a step that fails the test (see Tests).

## `if`, `when`, `unless`

```
(if cond then else)
(when cond …)
(unless cond …)
```

Both. `else` is optional. See Conditions.

```lisp
(when (and bear-beaten (not hunter-heard))
  (set hunter-heard)
  (say "You beat the bear?! The woods are mine to hunt again."))
```

## `once`

```
(once flag …)
```

Map. The first time only: while the flag isn't set. As `(unless flag (set flag)
(lock) …)`: the player can't walk away or open the menu till its end, so what's
in it is done whole: nothing given twice, or taken and not given for. A flag for a while works too: `here:met` once a visit,
`tomorrow:fed` once a day.

```lisp
(once got-ring
  (say "Here, my best pearl.")
  (give pearl-ring))
```

A line the player may walk away from: `(unless met-snake (set met-snake)
(say "Easy, easy!"))`.

## `do`

```
(do …)
```

Both. Several commands where one goes, as in `if`.

## `each-row`

```
(each-row …)
```

Both, and in tests, among their steps. Its commands written out once for
each row of the Cards (`cards.lisp`), as the build reads the script, one
row's after another's. In them:

- `{row}`, alone or in a name, is the row's id: `snake-row-{row}`;
- `{cards}` its cards, one after another, for `(has-card {cards})` or
  `(give {cards})`;
- `{scales}` what the snake gives for it, a number, in text too.

```lisp
(each-row
  (when (and (has-card {cards}) (not snake-row-{row}))
    (set snake-row-{row})
    (say "A whole row of them! For that, {scales} scales.")
    (give (scale {scales}))))
```

## `one-of`

```
(one-of …)
(one-of (weight n command …) …)
```

Both. Does one of the commands in it, at random. One in a `(weight n …)`, a
few if need be, comes up `n` times as often as one that isn't, 1 to 99.

```lisp
(one-of (wait 20) (wait 50) (wait 90))

(one-of (weight 9 (give honey)) (give honey-card))
```

## `loop`, `break`, `end`

```
(loop …)
(break)
(end)
```

Map. `loop` runs its commands again and again; `break` leaves the loop
it's in, going on after it; `end` ends the script. A question asked again
until its last choice, like the snake's and the frog's:

```lisp
(loop
  (ask "What brings you?"
    ("Save" (save))
    ("Leave" (break))))
```

## `pass`

```
(pass)
```

Battle action. Nothing this turn; what it said shows.

## `attack`

```
(attack)
(attack n)
```

Battle action. A strike at one of the party, its luck against theirs; `n`
in a hundred of its attack, `(attack 200)`, for a blow warned of the turn
before (see `emote`, and charges in `skill`): whoever defends against it
takes no more than from any other.

## `skill`

```
(skill id)
(skill id aim)
```

Battle action. A skill from `game/skills.lisp`, by its id, as strong as the
party's just learnt, for no MP; its rank says how far away the monster's
next turn is, as for the party. Doing one where it stands, a monster hops
where the party raise their arms or weapon (`(pose …)` in
`game/anims.lisp`). Called by its card, the monster knows those its script
uses anywhere, and those `(knows skill …)` lists beside its stats, for one
that holds back in its fight. What each kind does:

- A spell: at one of the party, whatever the defense, varying by `SPREAD`.
- `sap`: MP, no more than they have, from whoever in the party has most
  (unless aimed), the number white with a small "MP".
- A technique: a strike that much harder, named; a zone's (`shuriken`,
  `spin`) at those beside them too.
- A charge (`slam`): a blow held back, the monster ringed in yellow, landing
  by itself on its next turn, instead of `(on turn …)`. What breaks it is in
  `skills.lisp`. Whom it's at is picked as it lands, unless aimed.
- `steal`: an item from the bag, never a key item, its luck against the
  target's; given back when it's beaten, lost if it flees.
- `drain`: a bite, half the damage, that heals the monster as much.
- A stance (`coil`): it defends, and answers the first strike to land on it
  before its next turn, no spell.
- `scan`: a stare. Whom it's at is ringed in red, and its next turn is a blow
  at them, twice as hard (`STARE` in `battle.rs`), as a charge's, but nothing
  breaks it.
- Healing: a hurt one of its side, at random, itself too.
- `haste`: one of its side not hasted, a friend before itself.
- `mirror`: a Mirror on itself, its ring showing it, unless it has one; the
  party's spells at it come back at whoever cast them.

- `fire-call`, a recall: the others that fell are back, with all their HP;
  the box says so by itself, "Call: Flams" after a Fire Scroll.
- `mime`: what anyone else did last, done again, "Mime!", if it can be and
  is of use: an attack, defending, a skill of the party's, a mastered one as
  its plain one. `me-too`: the same, by its side only.
- `cover`: it defends, and till its next turn steps in before whoever else of
  its side is struck at, taking the blow; spells, and what reaches several,
  it lets by.
- A double that heals (`leaf-wheel`): all of its side, together with another
  there whose own script uses the other half of it, Care to its Pinwheel or
  the other way round; both hop. That one's next turn waits as if it had
  done it alone.

Healing, `haste`, `mirror`, a recall, `mime`, `cover` and doubles only with someone to help, and to do
it with; else the script goes on. The build refuses the rest: doubles that
strike, gains, other boosts, and what
cards or the map are for.

A blow warned of, for the party to break or defend against:

```lisp
(on turn
  (when (chance 35) (emote alarm) (say "The bear rears up!") (skill slam))
  (attack))
```

## `defend`

```
(defend)
```

Battle action. Braces itself, as Defend does: twice the defense against
strikes till its next turn, which comes a little sooner, ringed in blue;
what it said shows.

```lisp
(when (hp-below 40) (say "It shuts itself up!") (defend))
```

## `use`

```
(use item)
```

Battle action. Uses an item as the party would, any number of times, its
icon and name shown while it plays out: food heals a hurt one of its side,
itself too (food for everyone, each hurt one); a revive brings back one of
its side that fell, with that much HP; a scroll casts its spell at one of
the party, through a Mirror. Food and revives only with someone for them;
else the script goes on. Its next turn comes a little sooner, as after the
party's Use.

```lisp
(on turn (when (hp-below 50) (use onigiri)) (attack))
```

## `flee`

```
(flee)
```

Battle action. Runs away, gone without leaving AP, gold or drops.

```lisp
(on turn (when (chance 8) (flee)))
```

## `become`

```
(become id)
(become id full)
```

Battle action. Turns into the monster `id` in a puff of smoke, with its
looks, stats, drops and script, starting afresh: its own flags clear, its
first turn to come, no status. It keeps its share of HP (half of its HP
left is half of the new one's), or with `full`, all of it.

```lisp
(on hit (when (hp-below 50) (say "The goblin drops its hammer!") (become goblin-bare)))
```

## `summon`

```
(summon id)
```

Battle action. The monster `id` comes, with all its HP, in a puff of smoke
beside it: as many as there's room for, 4 monsters in all (fallen ones
count). Only with room; else the script goes on. Summoned ones are gone
from the map once the battle's over.

```lisp
(on turn (when (chance 30) (say "Come, my children!") (summon bat)) (attack))
```

## `split`

```
(split)
(split full)
```

Battle action. Another of its kind, with its looks, comes beside it as
`summon` does, each with half its HP; with `full`, the new one has all
its most HP and it keeps its own. Only with room and, without `full`, 2 HP
to share.

```lisp
(on hit (when (chance 50) (split)))
```

## `hurt`

```
(hurt id n)
```

Battle, not an action: the monster `id` in the battle, if it's there and
standing, loses `n` HP, its number shown over it; if that fells it, it
falls once the script's done. A point (`(point id)` in
`monsters.lisp`) passes blows on to its boss so.

```lisp
(on hurt (hurt kagemaru (* (damage) 5)))
```

## `dispel`

```
(dispel)
```

Battle, not an action. What's on the monster is gone: its Mirror, its boost.

```lisp
(offer "TALK" hana self (dispel) (say "Hana: You needn't do this, you know."))
```

## `boost`

```
(boost power)
(boost power 9)
```

Battle, not an action. Whoever of the party last gave the monster something
(`(on item …)`), or did what it offers (`offer`), gets a dish's boost, `haste`,
`guard`, `power`, `regen` or `focus`, for 3 of their turns, or as many as it
says, 99 at most: the whole fight.

```lisp
(offer "TALK" rin self (say "Rin: That's it? Trees hit harder.") (boost power 99))
```

## `offer`

```
(offer "WORD" who target command …)
```

Battle, not an action. From now on the party can do something in place of a
turn's usual: on `who`'s turn, a character (or anyone's, left out), the hint
shows `WORD`, 5 letters at most, by a left arrow. Left points at `target`:
`party`, `self` for the monster, or a point of its, by its id, as long as that
stands; A does it, B goes back. What follows runs then, as in `(on item …)`:
what it says is shown, and an action is the monster's. Done, it's gone till
it's offered again; one at a time for each of them, and one for anyone. It
lasts as the monster turns into another. `giver` is then whoever did it.

It may only say something: a hint, for the turn it takes.

```lisp
(when (and (hp-below 50) (not self:helped))
  (set self:helped)
  (offer "HELP" hana party (say "Hana: Akane! ...Please.") (heal)))
```

## `drop`

```
(drop item chance)
```

Battle, in `(on dead …)`. Leaves an item (or card) behind, `chance` in a
hundred. Only one, the first that comes up, so drops are listed rarest
first (the build checks); sure ones (100), like a boss's key, all come on
top of it. An overkill gives each two goes. Cards drop only with the Cards.

```lisp
(on dead (drop raw-meat 100) (drop wall-scroll 10))
```

## `snatch`, `retreat`

```
(snatch item)
(retreat)
```

Battle, `snatch` on the map too. `snatch` takes `item` for good, out of the bag or off whoever wears
it, and says so: a scene's theft, it always lands (on the map too, quietly:
the script says it). `retreat`: gone in a
puff of smoke, beaten as if it had fallen, even from a `fight`: its AP,
gold and its `(on dead …)` drops the party's, what it stole gone with it.
In `(on dead …)`, it gets away instead of falling:

```lisp
(on dead (drop smoke-bomb 100) (say "...Enough.") (retreat))
```

## `end-battle`, `trigger`

```
(end-battle)
(trigger name)
```

`end-battle`, battle: the battle's over, nobody winning (what follows still
says and triggers things, nothing else). `trigger`: every NPC on the map
with `(on event name …)` runs it, in a monster's script once the battle's
over, in a map's right after; a scene's cues, each NPC acting its part
(`game/maps/forest/ambush.lisp`). The bear, given honey:

```lisp
(on item honey (end-battle) (trigger card-game))
```

## Conditions

For `if`, `when`, `unless`, and guards in `ask` and `pick-item`.

Both:

- `flag`, or `(flag name)`: the flag is set; in battle, one of the
  monster's own, `self:name`. A name that may hold something, `here:lot` or
  `self:crop`, does.
- `(not cond)`, `(and cond …)`, `(or cond …)`.
- `(chance n)`: `n` in a hundred.
- `(< a b)`, `(<= a b)`, `(> a b)`, `(>= a b)`, `(= a b)`: compare
  numbers.

Map:

- `(has item n)`: at least `n` (1 if left out) in the bag; `(has (kind
  seed))`: any of that kind, see Items.
- `(in-party character)`: walking along or waiting, see `join`.
- `(over event)`: nobody's acting on `event` any more, which this script
  triggers; see `until`.
- `(calm)`: nothing's on its way or fading on the screen, see `until`.
- `(quiet)`: no sound's playing; music doesn't count.
- `(player-on)`: the leader stands on the object, a rectangle, as on a
  stage.
- `(knows-song id)`: the song's learnt, see `teach-song`.
- `(cursed)`: someone in the party wears something cursed, or has a bad
  scroll stuck in their weapon.
- `(worn item)`: someone in the party wears it.
- `(picked item)`: what the last `pick-item` got.
- `(can-cast skill)`: someone has learnt it, or a scroll teaching it is in
  the bag; one for battles too, like Call.
- `(success)`, `(failure)`: how the last `fight`, `cards`, `dice`, `simon` or
  `steals` went; running away, or trying nothing, is neither.
- `(enough-cards)`: the Cards and a hand's worth to play.
- `(all-cards)`: every card there is.
- `(caught item)`: one was caught some time, as the Fishing Log has it.
- `(freed-cards)`: cards were set free that `(pay-freed)` hasn't paid for,
  and there's room for some Scales.
- `(has-card card)`: at least one of `card` in the Cards; of each, if
  there's more than one.

Battle:

- `(alone)`: the others it fought beside have all fallen; `(alone n)`, and
  it's its nth turn like that.
- `(hp-below n)`: under `n` in a hundred of its HP.
- `(point id)`: its point of this kind, `(point id)` in `monsters.lisp`, still
  stands.

A test's `expect`, besides the map's (see Tests):

- `(said "text")`, `(thought "text")`: something said, or thought, since
  the last step but an `expect`, has `text` in it.
- `(on-map id)`: the party's on the map `id`.
- `(sells item)`: a shop's up, selling `item`.
- `(full-hp)`: everyone in the party at full HP.
- `(foes n)`: a fight's up, with `n` foes in it, points aside.
- `(offers "choice")`: the question asked has a choice with that in it,
  as `answer` finds them: for guarded choices.
- `(errand id)`, `(done id)`: this favour's in the journal, open, or done.
- `(goal "Title")`: this is the journal's main goal.
- `(up what)`: `shop`, `menu`, `fight`, `cards` (a game of them), `dice`,
  `giving` (the Cards, to give from), `teaching` (them, to teach a monster
  by), `stealing` (someone's pockets), `flute` or `save` (the slots) is up.

```lisp
(when (alone 3) (say "Two..."))
```

## Numbers

Where a number is compared or given:

- `5`: a whole number.
- `(money)`: the money there is. Map.
- `(offered-amount)`: what was picked last, as `(ask-money …)` or
  `(ask-item …)` asked. Map.
- `(dice-level)`: the level whoever plays `dice` plays at now, 0 the
  first. Map.
- `(count item)`: how many are in the bag. Map.
- `here:name`, `self:name`: what it holds, see `set`. Map.
- `(day)`: which day it is, from 1; a night's sleep makes it the next. Map.
- `(get item property default)`: what `items.lisp` says of it, `price` or
  `yield`; where it says nothing, `default`, 0 if left out. See Items. Map.
- `(grade)`: how well the last song on the Pan Flute was played, 0 to 4,
  the letters D to S (see the flute in
  [`game/README.md`](../game/README.md)). Map.
- `(turn)`: the monster's turn, from 1 (a lost turn counts). Battle.
- `(damage)`: in `(on hit …)` or `(on hurt …)`, the damage of the blow
  that landed. Battle.
- `(+ a b)`, `(- a b)`, `(* a b)`, `(/ a b)`, `(% a b)`: two of them worked
  out, `%` what's left after dividing; more than two, from the left. Never
  below 0; a division rounds down, and by 0 it traps and is 0.

```lisp
(when (>= (money) (* 2 (count apple))) …)
```

## Items

Where an item is taken, given or held (`take`, `give`, `set`, `describe`,
`get`), it may be one only known as the script runs. Map.

- `apple`: this one.
- `here:name`, `self:name`: the one the name holds, see `set`.
- `(picked)`: the one the last `pick-item` got.
- `(get item grows default)`: what grows of it, a seed, `(grows …)` in
  `items.lisp`; `default`, or none, where that says nothing.

- `(kind what)`: in `has` and `pick-item`, any item of that kind: what it
  says after its icon in `items.lisp` (`key`, `scroll`, `seed`, `weapon`,
  `armor` or `accessory`), or its own `(kind …)`, like `(kind food)`.

```lisp
(unless (has (kind seed)) (say "You could grow something here.") (end))
(pick-item "What to plant?" (kind seed))
(take (picked))
(set self:crop (get (picked) grows))
(set self:many (get (picked) yield 1))
```

## Tests: `test`, `map`, `at`, `walk-to`, `interact`, `answer`, `press`, `exit`, `push`, `wait`, `play`, `learn`, `master`, `learn-song`, `no-monsters`, `seed`, `pick`, `wear`, `wound`, `sleep`, `fight`

```
(test "name" step …)
```

At the end of an NPC's script, a test of it, run with the game's tests
(`scripted.rs`): it starts on the NPC's map, the leader beside them facing
them (or across a counter, not shut in behind one; where they'd stand, if
they're not there yet), and plays the steps
in turn; a step that fails fails the test, its file, line and step
named. A script on several maps is tested on the first, unless the test
starts with `(map id)`, one of its maps (another fails the build: it'd
never be played). A map's own tests, of its ways and of what has no
script of its own (a chest), go in `id.test.lisp` beside it,
`village.test.lisp`: they start at its `entrance` point. None of it is in
the game. `just script-test file [name]` runs only a file's tests, or the
one named. `just play file [name] [line]` opens the simulator where the
test sets out, its first steps, `(give …)`, `(set …)`, `(at …)`, done, for
you to play on; with a line, all steps before it. The terminal shows each
line of the scripts as it runs, whose it is and where; what NPCs do by
themselves, `(on start …)`, only of that file. P pauses the game and goes
on, N goes on to the next line and stops before it. In VS Code "▶ Play"
over the test does it with breakpoints, see its
[README](../editors/vscode/README.md). Steps:

- Any script command, `(give pan-flute)`, `(set met-hana)`, `(join rin)`:
  run as an NPC's would be, nowhere to be seen.
- `(expect cond)`: `cond` holds, a script condition or one of the test's
  (see Conditions), now or after a while with no button pressed: a scene
  may go on, a door open, a fight come up, no need to wait for it. `(not
  …)` holds as soon as it does. A script condition is checked once
  nothing's asked or up (a shop, a game): answer or close it first; `said`
  is for right after what said it, before any other step.
- `(at name)`, `(at x y)`: beside someone, facing them, or on a point or a
  tile, at once.
- `(walk-to name)`, `(walk-to x y)`: walked there, the way found around
  what's in the way, off warps but one there, onto the level a zone
  takes the leader to (over a bridge); someone's beside them (or across a
  counter), facing them.
- `(interact)`: A to whoever's ahead, unless something's being said already,
  then A through what's said, to the end, a question or a keypad; or till the
  flute, a menu, a fight or a shop is up.
- `(answer "choice")`: the choice with that in it, then on as `interact`.
- `(enter (up down a))`: these buttons on the keypad up, then on as
  `interact`.
- `(offer 70)`: this much picked, as `(ask-money …)` or `(ask-item …)` asks,
  then on as `interact`; it fails if it can't be.
- `(shot name)`: a picture of the screen, `name.png`, for `just shots`
  (in `target/shots`), a second and a half on, for what moves in or
  spells itself out; else nothing.
- `(press button)`, `(press button ticks)`: down, left, right, up, a, b, x
  or y, held for a tick or so many.
- `(exit dir)`: walking that way till the party's on another map.
- `(push dir)`: walking into a block that way till it slides.
- `(wait)`, `(wait ticks)`: a second, or so many ticks; rarely needed, as
  `expect` waits.
- `(cast skill)`: Y, the skill picked and cast, then on as `interact`.
- `(play song)`: the song on the Pan Flute (up from the bag, chosen if
  there's a choice), then on as `interact`. `(play (left up up …))`:
  these notes, a tune.
- `(learn skill)`, `(master skill)`, `(learn skill character)`: learnt by
  the leader, or by someone in the party; mastered.
- `(learn-song song)`.
- `(no-monsters)`: the map's monsters gone, for a test not about them.
- `(seed n)`: the game's random numbers start from `n` (1 to 999999), so
  what's left to chance comes out the same each time.
- `(pick item)`: with the bag up for a `pick-item`, the item picked, or with
  someone's pockets up, `steals`, a try at it; then on as `interact`.
- `(wear item)`: the leader puts it on, from the bag.
- `(wound n)`: everyone's HP down to `n`, if it's more.
- `(sleep)`: a night's sleep where the leader stands, as in a bed.
- `(fight win)`, `(fight lose)`: the battle that's up fought out, the party
  made much too strong for it, or too weak; then on as `interact`.
- `(fight "TALK")`: everyone defends, kept well, till someone can do that by
  Left, see `offer`, and it's done. What's said in a battle counts as `said`.
- `(simon win)`, `(simon lose)`: the buttons shown by `simon` repeated, or
  the first one wrong; then on.
- `(cards win)`, `(cards lose)`, `(cards draw)`: the game of cards that's
  up over, so; then on as `interact`.
- `(dice win)`, `(dice lose)`: the same for a game of dice.

Before each step but an `expect`, the leader's let finish getting
somewhere or holding something up, and the notes of what came in go.

```lisp
(test "teaches the Lullaby till it's played right"
  (interact)
  (press down) ; a wrong note
  (expect (not (up flute)))
  (interact)
  (expect (said "Not quite"))
  (interact)
  (play lullaby)
  (expect (knows-song lullaby)))
```
