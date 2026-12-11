# the-game

A small RPG for a DIY handheld: an RP2350 board with 16 MB of flash (a
Raspberry Pi Pico 2 fits in its 4 MB for now), the Waveshare
[Pico-LCD-1.3](https://www.waveshare.com/wiki/Pico-LCD-1.3) (240×240 IPS,
joystick, four buttons) and a MAX98357A amplifier for sound. Written in Rust;
the same game code runs in a desktop simulator and in the browser. See
[Hardware](#hardware) for the parts and how to put them together.

## Layout

- `game/` – game logic and rendering (`no_std`). Draws into any
  `embedded-graphics` `DrawTarget<Color = Rgb565>`; how much of the world is
  visible follows from the screen size and the pixel scale.
- `sim/` – desktop simulator.
- `firmware/` – [Embassy](https://embassy.dev) firmware for the RP2350.
- `web/` – WebAssembly build and page for the browser.
- `pi/` – on a Raspberry Pi with a 128×128 OLED, for trying a small
  screen; wiring and setup in `pi/README.md`.
- `script/` – compiler for NPC scripts, used by `game/build.rs`.

`cargo build` / `cargo test` in the repository root cover `game` and `sim`.

Art, music and sounds: [Ninja Adventure](https://pixel-boy.itch.io/ninja-adventure-asset-pack)
by Pixel-boy and AAA (CC0), see `game/assets/`.

## Editing maps

Maps are made in [Tiled](https://www.mapeditor.org) and converted by
`game/build.rs` at build time: open a map in `game/maps/` (`village.tmx`,
the houses, `cave.tmx`, `forest.tmx`), edit, save, `cargo run`.

- Tiles are 16×16. `game/maps/tilesets/` has a tileset for every PNG in
  `game/assets/ninja-adventure/Backgrounds/Tilesets`; add one to a map with
  Map → Add External Tileset. Only tiles used in maps end up in the firmware.
- Tile layers are drawn in order below the player, except layers whose name
  starts with `above` (tree tops, roofs), which are drawn over whoever
  stands under them (feet on one of their tiles); anyone else, standing in
  front, is drawn over them.
  For a dense forest, put each row of trees a tile lower and a tile to the
  side of the one above: tree tops on `above`, trunks on `objects`, so each
  row's tops cover the trunks behind them. A hidden way through trees: move
  its trunks from `objects` to an `above` layer before `above` (the forest's
  `above-hidden`) and clear their collision, so one can walk behind them.
- Tiles on the `collision` layer block movement. Any tile works; the red one
  from `collision.tsx` is meant for it. The layer isn't drawn in the game.
  For edges that are only partly solid, like Chrono Trigger's, use the
  shapes in `collision-shapes.tsx` (add it to the map as an external
  tileset): halves, quarters, all but a quarter, diagonal halves and corner
  triangles. Whatever is drawn on a collision tile is solid, to the pixel,
  flipped and rotated as placed, so more shapes are just more pixels in
  `collision-shapes.png`. Walking straight into a wall's edge by up to 4
  pixels slips past it (sliding along diagonals), but not around NPCs or
  chests.
- Named point objects mark places: `spawn` (in exactly one map) is where
  the game starts, others are where warps arrive. An optional string
  property `facing` (`up`, `down`, `left`, `right`) turns the player.
- Warps (doors, cave entrances, exits) are rectangle objects with string
  properties `map` (file name without `.tmx`) and `to` (a point in that map).
  Stepping in fades to the other map. An arrival point may be on a warp, as
  on stairs leading both ways: it waits until the player steps off.
  `cargo test` checks that no arrival is in a wall, and that every map, warp
  and chest can be walked to from the start, up ladders and over bridges.
- Rectangle objects named `fishing` mark water to fish in: with the
  `fishing-rod` item, A casts while facing one. A `catches` property
  says what bites there and how often, out of the sum: items or cards,
  e.g. `fish 55, shrimp 33, fish-card 2` (at least one item).
- Height levels, like in Chrono Trigger: a group layer named `level 1` (or
  `level 2`, …) holds tile layers and a `collision` layer of a higher level.
  The player is on one level at a time: levels up to its own are drawn below
  it, higher ones over any part of it they overlap (`above` layers only
  once its feet are under them), and only its own level's collision
  applies. A bridge's tiles, ends included, all belong on its level.
  Rectangle objects named `level 0`, `level 1`, … switch the player to that
  level while its feet are inside. The bridge in `village.tmx` shows the idea:
  its span is on level 1, `level 1` zones sit on its ends and `level 0` zones
  just beyond them, and level 1 collision keeps the player on the deck.
  `cave2.tmx` has ledges on level 1, reached by ladders, with bridges over
  the corridors.
- Tile animations from Tiled's animation editor work, see `water-ripples.tsx`.
- A map property `exit`, a map and a point like `village cave-door`, makes
  it a dungeon: a smoke bomb from the menu takes the party there.
- Music: a map property `music` names a track in
  `game/assets/ninja-adventure/Audio/Musics` without `.ogg`, e.g.
  `4 - Village`. Every map needs one, so a save loaded there plays the right
  track. A map with the track that's playing already keeps it going rather
  than starting over.
- A map property `name` is what save slots call the place, e.g. `Hinoki
  Village` (default: the file name).
- Not supported: infinite maps, flipped or rotated tiles, image collection
  tilesets.


## Simulator

Needs SDL2 (`apt install libsdl2-dev`, `brew install sdl2`), for the window,
sound and game controllers. Without a sound device it runs silent.

```sh
cargo run              # 240x240, like the Pico-LCD-1.3
cargo run -- 320x240   # any other screen size
```

| Key          | Button                                            |
| ------------ | ------------------------------------------------- |
| arrows, IJKL | joystick                                          |
| Space        | joystick press – hold 1 s to cycle scale 1×/2×/3× |
| Z, X, A, S   | A, B, X, Y                                        |
| Enter        | X (menu)                                          |
| Esc          | quit                                              |

A game controller works too (Xbox and the others SDL knows): d-pad or left
stick for the joystick, stick press for the joystick press, A/B/X/Y for
A/B/X/Y, and Start for X (menu).

## NPCs and scripts

An object with a `sprite` or `animal` property is an NPC; use a point
object, placed where its feet are. Properties:

- `sprite`: a character folder in `game/assets/ninja-adventure/Actor/Character`
  (`AllPreview.png` there shows them all), e.g. `OldMan` (or `oldman`:
  folder names match in any case). Or a monster's, for a friendly one, e.g.
  `Slime`.
- `animal`: instead of `sprite`, a 32×16 sheet in
  `game/assets/ninja-adventure/Actor/Animal`: `Dog` for `Dog/SpriteSheet.png`,
  `Chicken/White` for `Chicken/SpriteSheetWhite.png`. Animals are seen from
  the side, facing right, and mirrored when they walk left.
- `script`: the script, as a multi-line text property; or `script-file`, a
  file relative to the map. In a script, `(include "file")` brings in the
  sections of a file next to the map: the chickens walk each their own way
  and share `(include "chicken.lisp")` for talking.
  `cargo run -p script` formats the scripts in `game/`, `.lisp` files and
  those in maps (`--check` only lists what needs it; a path, just those;
  `-`, standard input to standard output): a line aligned with the first
  argument stays so, any other goes two spaces past the paren still open,
  and a line of only `)` joins the one before; line breaks and comments
  stay. In VS Code (`.vscode/`), with the recommended Custom Local
  Formatters extension, `.lisp` files are formatted on save and
  highlighted as Clojure; the build task (Ctrl+Shift+B) shows script
  errors in their file.
- `facing`: `up`, `down`, `left` or `right` (default `down`); `level`: height
  level (default: the level of the layer group it's in).
- `when`: a flag; the NPC (or chest) is only there while it's set.
- `unless`: a flag; the NPC is gone while it's set. A tile object with
  only `when`, `unless` or `away` (a herb that gets picked) is an NPC too.
- `away`: a flag; the NPC is gone while it's set, and a night's sleep
  clears it. A monster's is set when it's beaten: the bear is back every
  day.
- `defeated`: for monsters, a flag set when it's beaten. It stays gone, also
  after the map is entered again, unless it has `away`.
- `reach`: for monsters, how close in tiles the player can come before it
  attacks (default 1; 0 is touching it).
- `ambush`: for monsters, `true` keeps it unseen until it attacks; it jumps
  out in a puff of smoke. Give it a `reach` so it springs as the player
  passes.
- `random`: for monsters, `true` puts it on a free spot of the map each
  time it's entered, at least `SCATTER_AWAY` from the player, like the
  Flams roaming the Cyclops's room.

Any monster beaten stays gone until the map is entered again, even with
a `when` flag that's set.

Scripts are S-expressions in sections. `start` runs from the
beginning, its first steps before the map is even shown (so an NPC that
hides itself is never seen); `interact` runs instead while the player
talks to the NPC (A while facing it), `touch` when the player walks into
it, `cast` when Y casts at it (the first NPC with one up to three tiles ahead,
`CAST_REACH`, while anyone knows a spell or the bag holds a scroll of one),
and `(on event name …)` when a monster's script triggers that event (see
Battles), then `start` carries on where it was. A monster doesn't attack
while its NPC talks or handles an event. Scripts run alongside the game: a text box
doesn't stop anything, and walking away closes it (further than
`TALK_RANGE`, or a little further than where it started for someone
further off, like a monster that reached for the party), ending that
section.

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

| Command | |
| ------- | - |
| `(say "text" …)` | a text box per string, `\n` breaks the line. `{id}` in any text is a name, written in when the script is built: `(const id "text")` from `game/consts.lisp`, or a character's (`{rin}` is "Rin") |
| `(walk dir tiles)` | `dir` is `up`, `down`, `left` or `right`; waits while blocked |
| `(wander tiles)` | a tile's step in a free direction, at random, never more than `tiles` from where the NPC started |
| `(face dir)`, `(face player)` | |
| `(lock)` | the player can't walk away, or open the menu, until the talk (or event) ends, and texts stay open however far off whoever says them is: for scenes |
| `(open)` | a chest's lid opens until the talk ends |
| `(wait ticks)` | 60 ticks per second |
| `(set flag)`, `(clear flag)` | flags are global and created on first use |
| `(tomorrow flag)` | sets `flag` after the next night's sleep (`tomorrow:flag` until then), like an egg the hen lays |
| `(set here:flag)` | a flag starting with `here:` lasts only while the player stays on the map: entering any map clears it, like ice that thaws |
| `(give item n)`, `(take item n)` | `n` is optional, 1 by default; `(take picked)` takes one of what the last `(pick-item …)` got; `(give-money n)` and `(take-money n)` give and take money (all there is if not enough, a trap), `n` any number as in comparisons, e.g. `(take-money (/ (money) 2))`; `(give slime-card n)` gives cards, if the player has the Cards (`card-case`) |
| `(ask "text" ("choice" …) ("choice" …))` | a question with 2 to 4 choices, runs the commands after the one picked; walking away answers nothing. The last choice backs out: B picks it |
| `(when cond ("choice" …))`, `(unless cond …)` | among `ask`'s choices (or `pick-item`'s items, not pairs): offered only then. Up to 3 in a question; it's compiled once for each way they go, so each way needs 1 to 4 choices: `(ask "A game?" (when (enough-cards) ("Play" …)) ("Leave" (break)))` |
| `(join character)`, `(leave character)` | adds a character from `party.lisp` to the party, or takes one out (anyone but the last one; the next one leads if the leader goes; their gear goes in the bag, and joining again brings them back as they were) |
| `(hide)`, `(show)`, `(vanish)` | removes the NPC from the map until it's entered again, or brings it back; `(vanish)` hides it in a puff of smoke |
| `(heal)` | restores everyone's HP and MP |
| `(sleep)` | the leader lies down in this bed (the object is at its foot) while the others wait out of sight; the screen fades out to a chime and back in, then they get up where they were. The script waits until then |
| `(wake)` | the leader wakes up in this bed: the screen stays dark while what's said next is read, then fades in and they get up to where they stand. The script goes on right away, so `(wake) (say "Good morning!")` says it in the dark |
| `(sound name)` | plays a sound effect: `boom`, `item`, `door`, … (`SFX` in `game/build/audio.rs`, lower case) |
| `(shop item …)` | opens a shop selling these items (they need a price); the script waits until it's closed |
| `(shop-scales (item price) …)` | the same, selling for Scales, the snake's money, at these prices; it buys nothing |
| `(give-cards)` | opens the Cards to give cards away, each for its strength in Scales, asked first; the script waits until they're closed |
| `(pose attack)`, `(pose cheer)`, `(pose stand)` | the party strikes a battle pose on the map, or stands as usual again; a new map ends it |
| `(clouds n)`, `(rain)`, `(rain off)`, `(leaves n)` | the map's weather until it's left: n clouds' shadows (up to 4), rain or none, n falling leaves (up to 8) |
| `(save)` | opens the save screen; the script waits until it's closed |
| `(pick-item item …)` | asks the player to pick one of these items, listed on top; the rest are greyed out and can't be picked. Goes on if one is picked, ends the script otherwise |
| `(pick-item (item …) …)` | the same, with what to do for each: `(pick-item (apple (take apple) (heal)) (cookie (say "Crunch.")))`; an `(else …)` among them runs if nothing is picked, and the script goes on after |
| `(pick-item ((a b) …) …)` | a branch for a pair: picking either one asks "And with what?" for the other, then runs it, e.g. `((onigiri fish) (take onigiri) (take fish) (give sushi))`. One of a pair is greyed out without something in the bag to go with it; an item can't be both alone and in a pair |
| `(pick-item "Give what?" …)` | either, asked with that instead of "Use what?". `food` stands for anything edible (what heals or revives): `(pick-item "Give what?" (food (take picked) (say "Yum!")))` |
| `(take-items …)` | `(pick-item …)`, taking what's picked from the bag first (both of a pair) |
| `(on cast spell …)` | a section per spell cast at the NPC, by Y or `(take-spell)`, and `(on cast else …)` for nothing cast: `(on cast fire (set burnt) (hide)) (on cast rock (say "Smashed!"))`. One question offers them all: each spell the party has learnt, under its caster and their MP, greyed out if it costs more MP than they have; right goes to the items, with the scrolls teaching these on top. With none learnt it's only the items, "Use what?". If nobody knows any and there's no scroll of one, it asks nothing. A spell is paid with the caster's MP, a scroll used up; its effect plays on the NPC, then its section runs |
| `(take-spell)` | goes on to the `(on cast …)` sections' question, so talking can offer the same as Y: `(on interact (say "A tough bush.") (take-spell))`; the script ends there |
| `(take-spell (spell …) … (else …))` | asks for one of these spells there and then, for asking only now and then: a plain `(on cast …)` section (instead of per-spell ones) with `(when ready (take-spell (care …)))`. `(else …)` runs if nothing is picked and the script goes on after; without it, the script ends |
| `(trap "text")` | something that shouldn't happen: printed on the console (stderr in the simulator, the browser's console), nothing on the console hardware. Joining a full party and `(cards …)` without enough cards trap too |
| `(warp map point)` | takes the player to the point named `point` in `map` (its file name), like a warp object; the script ends there |
| `(one-of …)` | does one of the commands in it, at random |
| `(fight npc monster)` | a battle against the NPC named `npc` on the map, as `monster` from `monsters.lisp`; waits until it's over. Losing it isn't game over |
| `(cards who (deck card …) (skill n) friendly)` | a game of cards against `who`, a name that remembers the cards they win (the last 32, `TAKEN`); their hand is those cards (the newest five at most), so they can be won back, filled up from the deck. `skill`: 0 random, 1 mostly and 2 always the move that takes most, 3 also keeping its cards covered (0 if left out); against a hand stronger than theirs (in all) they're wary: from 1 up a card of a kind in their hand is guarded, played when the player has one card left to answer with, put where it's hard to take, and taken back first, and at 3 they weigh the player's best answer too; `friendly`: no card changes hands; otherwise the winner takes one card it flipped, or all of them after a perfect game (every card on the board its own). Waits until it's over, then `(won)` says whether the player won and `(lost)` whether they lost: neither if they backed out or drew |
| `(if cond then else)`, `(when cond …)`, `(unless cond …)` | `cond`: a flag, `(has item n)`, `(in-party character)`, `(picked item)` (what the last `(pick-item …)` got), `(can-cast spell)` (someone has learnt it, or a scroll teaching it is in the bag), `(won)` and `(lost)` (the last `(fight …)` or `(cards …)`; running away is neither), `(enough-cards)` (the Cards and a hand's worth to play), `(all-cards)` (every card there is), `(party-full)`, `(chance n)` (n in a hundred), `(not …)`, `(and …)`, `(or …)`; `(< a b)`, `<=`, `>`, `>=`, `=` compare numbers: a number, `(money)`, `(count item)`, or `(+ a b)`, `(- a b)` (never below 0), `(* a b)`, `(/ a b)` (rounding down; by 0, a trap and 0) of them, more than two from the left, e.g. `(>= (money) (* 2 (count apple)))` |
| `(do …)`, `(loop …)`, `(break)`, `(end)` | `(break)` leaves the loop it's in, going on after it: a question asked again until its last choice, `("Leave" (break))`, like the snake's and the frog's. Walking away from a question ends the script |

A point with a `script` and an `icon` property, an item's id, is that item
lying about, drawn small, like the egg in the hen's pen (`when egg-laid`).

A tile object (a tile placed with Tiled's Insert Tile tool) with a `script`
is an NPC drawn as that tile, a prop like a locked door:

```lisp
(on start
  (when stairs-unlocked (hide)))
(on touch
  (pick-item small-key)
  (take small-key)
  (sound door)
  (set stairs-unlocked)
  (hide))
```

A tile object with `flat` (a bool) lies flat on the ground instead: drawn
with it, under everyone and their shadows, and walked over, like the ice
on the forest's puddle (`when here:puddle-frozen`). The puddle itself is a
prop that Ice freezes: `(on cast ice (set here:puddle-frozen) …)` with
`unless here:puddle-frozen`; it thaws when the map is entered again. The
bamboo by the mine is flat too (`when bamboo-grown`, which Care on its
shoot sets): climbed like the cave's ladder, `level 1` and `level 0`
zones at its ends, to a clearing on the cliff.

A point object with a `bird` property, an animal sheet like `Parrot/Red`, is
a spot where a bird pecks the ground; scared off, it flies to another of
the map's bird spots. A map property `leaves`, an int up to 8, has that
many leaves drift down through the view.

`clouds`, an int up to 4, has that many clouds' shadows drift slowly
across the map, darkening everything under them (`FX/Particle/Clouds.png`,
its edge lighter than its middle); `rain`, a bool, has it rain there on
rainy days: one day in four (`RAINY_DAYS`), a night's sleep deciding, sets
the flag `raining`, which scripts can check too. Rain falls and splashes
(`FX/Particle/Rain.png`, `RainOnFloor.png`) and darkens the map a little.
The world is drawn through `weather::Shaded`, which does the darkening.

`init`, a string of script commands, is the map's own script, run as it's
entered before it's shown and again after a night's sleep, like an
invisible NPC's `start` coming first: e.g. `(when storm (clouds 4)
(rain))` to set the weather for a scene. What a script sets lasts until
the map is left; the next time, the properties and `init` decide again.

Everyone who walks (characters and animals) has a shadow: the ground under
their feet drawn again, darker, through an oval mask (`scaled::Shade`), so
it works on any colour. Only the ground layers darken (named `ground`,
`details`, `rugs` or `bridge`, `GROUND_LAYERS` in the build); the others,
like trees and furniture, are drawn over the shadow. An animal's feet are
the lowest row of its first frame, found by the build.

A point object with a `sign` property is something to read: A while facing
it shows the text. Draw the sign with tiles and put collision under it;
the object itself is invisible. A point object with just a `script` is the
same, with a script instead of a text. A rectangle with just a `script` is
in the way and there to talk to all over it, so it needs no collision.

Facing something solid a tile wide, A talks to whoever stands right behind
it: a shopkeeper behind a counter needs nothing more than collision under
the counter.

An NPC walking with `(walk …)` waits while something is in its way, so
keep its route clear of walls and of other NPCs' routes. One that
`(wander …)`s only sets off where nobody is, and gives up a step when
someone gets in the way, so nobody waits on it for good.

Mistakes are reported at build time with the NPC's name and line, including
item names that aren't in `items.lisp`. In the compiled script flags and
items are numbers. Text is ASCII only for now.

## Items and chests

`game/items.lisp` lists the items: the name used in scripts, the name shown,
an icon from `game/assets/ninja-adventure/Items` and what it does:

```lisp
(item yakitori "Yakitori" "Food/Yakitori.png" (heal 30) "Restores 30 HP." (price 30))
(item small-key "Small Key" "Treasure/SilverKey.png" key "Opens one door.")
```

Effects: `(heal n)`, `(heal full)`, `(heal-all n)` (everyone in the party),
`(revive n)` (a fallen one back up with n HP; healing doesn't reach the
fallen), `(mp n)` (n MP to one standing), `flee` (away from a battle; from
the menu, out of a dungeon),
`(fire n)`, `(ice n)`, `(thunder n)`, `(rock n)` (n damage to one monster,
whatever its defense, in battle only; see elements below), `(blast n)` (n
damage to every monster at once, whatever its defense and element, in
battle only, like the Star Qube) and `key` (never used up; scripts check for it
with `(has …)`, ask for it with `(pick-item …)` and take it with `(take …)`).
Healing items are food, with icons from `Items/Food`: `food` in `(pick-item …)`
means anything that heals or revives. `(seed crop n)` is planted in a
garden plot and grows n of `crop` overnight (see below); `(random (id n) …)`
is opened from the menu into one of these items or cards, by weight out of
their sum (cards only with the Cards). `(grow stat n)` raises `max-hp`,
`attack`, `defense` or `speed` by n for good, eaten from the menu (who eats
it chosen with the stat before and after, like gear) or in battle, for a
turn. Scrolls in a weapon's slots teach skills (see Skills below):
`(teaches skill)` names the one from `skills.lisp`, and a `scroll` effect
is for a scroll that does nothing else.

The `(price n)` at the end is optional: it's what shops ask, and they buy
the item back for half. Items without one can't be bought or sold. Food
can have a `(boost …)` too, for battles only: `haste` (turns twice as
often), `guard` and `power` (half as much defense or attack again), `regen`
(a tenth of the HP back at each turn) or `focus` (30 more in a hundred for
critical hits), for `BOOST_TURNS` more of the eater's turns, and everyone's
if it heals all. Its icon (`Ui/Boost`) follows the effect in the menu and
the item preview in battle. In battle it's eaten even at full HP, shown by
a ring in its colour around them and named when eaten; outside, it only
heals.

Gear is worn, one piece per slot, and raises one stat (`attack`, `defense`
or `speed`, and for an accessory `luck`, shown as LUK on the Status
screen):

```lisp
(item katana "Katana" "Weapons/Katana/Sprite.png" (weapon (attack 4)) "A samurai's sword.")
(item chain-mail "Chain Mail" "Gear/Armor.png" (armor (defense 4) (speed -1)) "Iron rings.")
(item swift-boots "Swift Boots" "Gear/Boot.png" (accessory (speed 3)) "Light boots.")
```

A weapon whose icon has a `SpriteInHand.png` next to it (all of the pack's
`Items/Weapons` do) shows in the hand when striking. A weapon's hidden
`(critical n)` adds n in a hundred to the 5 of a critical hit (twice the
damage); its hidden `(kill n)` makes n in a hundred of its Attacks that
land, on anything but a boss, kill outright, with "Death" over the foe in
violet instead of a number, as in Final Fantasy (no overkill); gear's hidden `(counter n)` strikes back at a monster that hits
its wearer, n times in a hundred. Gear may change one more stat, up or
down, like the chain mail's `(speed -1)`; the item's details and the gear
picker list every stat a swap changes. The picker has the best first, what
raises its stat most. `Items/Gear` holds armor and accessory
icons cut out of the pack's `Ui/Skill Icon`. A weapon's `(slots n)`, 1
or 2 (`MAX_SLOTS`), holds scrolls; they show as rings after its name,
filled where a scroll is.

A chest is an object with a `chest` property naming the item (or card) in
it, plus an optional `count`, `level` and `say` (a line said on opening
it) and `then` (script commands run once it's taken, e.g.
`(when (in-party rin) (say "Rin: Let's go!"))`); like NPCs, use a point
object. It gives its item once and stays open
(a flag `chest:<map>:<object id>` remembers it). A card stays in it, the
lid closing again, until the player has the Cards.

A tile object with `contains` instead of `chest` is the same, looking like
its tile: a herb, a barrel. Once taken it's gone, or with `open` (a tile's
id in the same tileset) it shows that tile. No flag or script needed.

`tall` n on a tile object (an NPC's too) draws the n - 1 tiles above its
tile in the tileset over it, up to 4: one object for a plant two tiles
high.

### Garden plots

A `plot` object is a garden square. Its `plot` property says what's on it
at first, shown by the object's tile: an item to pick (e.g. `cabbage`),
`bush` (burnt or smashed away by casting Fire or Rock), or
nothing (`""`, a 16×16 rectangle instead of a tile object). An optional
`then` runs once that's gone. On the bare soil, any `(seed …)` item can
be planted; after a night's sleep it's ripe, showing the crop's icon, and
gives the crop. Casting Care (`CARE` in the build) at a growing plot
ripens it at once. Bare soil left for three nights (`WEEDS_NIGHTS`) grows
weeds, pulled out with A. Flags `plot:<map>:<object id>…` remember it all. Bare
plots are drawn as a hole, what grows in them sunk a third into it
(`Backgrounds/Garden`).

### Shops

`(shop item …)` opens a shop selling these items; the script carries on once
the player leaves it:

```lisp
(on interact
  (say "Welcome! Have a look around.")
  (shop onigiri cookie ninjaku katana chain-mail)
  (say "Come again!"))
```

Buying or selling asks how many: left and right change it by one, up and
down by ten, up to what the gold pays for and the bag holds (99 of a
kind), or what there is to sell.

The snake in its burrow under a bush in the forest's nook (casting Fire
burns it away) collects cards: `(give-cards)` takes them for Scales, its
own money, a card's strength each, and `(shop-scales …)` sells for them.
Scales are an item (`scale`), never sold. Only spare cards can be given:
the last of a kind is dimmed and kept. Unique cards given away come back
into their owners' hands, to be won again.
With 20 Scales to show (kept), it plays cards too, at skill 2, with the
Zero Rock, unique, in its hand. Closing its Cards with every card there
is wins its prize once, the Star Qube (`star-qube-given`).

## Party

`game/party.lisp` lists the characters who can be in the party; the first
one starts in it, scripts add others with `(join id)` and take them out
with `(leave id)`:

```lisp
(character rin "Rin" "Samurai" (hp 90 90) (mp 24 24) (attack 6) (defense 6) (speed 13) (gear katana) (favorite takoyaki) (affinity (thunder 10) (rock -10)))
```

The third part is a folder in `game/assets/ninja-adventure/Actor/Character`:
its sprite walks on the map and shows in the menu. It can be a monster's
from `Actor/Monster` too, like `Skull`; those have no poses of their own,
so they strike, fall and cheer as they stand. Stats are without gear;
`(gear …)` lists what they start with on; `(favorite …)`, a food that
heals them half as much again ("Loves it!", a heart in battle);
`(affinity …)`, how at home they are in each element and in leaf magic
(`(leaf n)`), −50 to 50 (0 if left out; see Skills). The party
holds three
(`MAX_PARTY`); `(join …)` with no room does nothing, so check
`(party-full)` first. Whoever leaves keeps their stats and skills (the save
keeps them too) for when they join again; the first in the party is the one
walking on the map, the others `FOLLOW_GAP` steps behind each other.

## Battles

`game/monsters.lisp` lists the monsters:

```lisp
(monster bat "Bat" "BlueBat" (hp 22) (attack 9) (defense 2) (speed 15) (ap 8) (gold 4)
  (on turn
    (if (chance 40) (do (say "Drain!") (drain)) (attack)))
  (on dead (drop onigiri 25) (drop apple 50)))
```

The third part is a folder in `game/assets/ninja-adventure/Actor/Monster`
(or a character's, for a monster that looks like a person). In a map, a
point object with a `monster` property naming one places it; a `sprite`
gives it other looks, a `script` makes it wander, like any NPC.

What a monster does in battle is a script too, with the same `if`, `when`,
`unless`, `do`, `one-of` and `say` as an NPC's, but run differently: it
decides, it doesn't wait. Each section runs from the top until an action,
which is what the monster does:

| Section | |
| ------- | - |
| `(on turn …)` | its turn; without an action (or a script), it attacks |
| `(on attacked …)` | after someone in the party strikes it: an action is its answer, at whoever struck, and doesn't use up its turn |
| `(steal item n)` | what Steal can take from it, n in a hundred each, any number of them; without any, what it may drop (not what it always does). Each is taken off its list once stolen |
| `(on dead …)` | as it falls: `(drop item chance)` leaves an item (or card) behind, chance in a hundred. Only one, the first that comes up, so drops are listed rarest first (the build checks); sure ones (100), like a boss's key, all come on top of it. What it leaves goes in the bag as it vanishes, kept even if the party then loses or runs (a note each then); won, one line names it all, each with its icon, with the AP and the gold: "Got Apple, 3 AP and $100", scrolling by if it doesn't fit. An action is one last thing before it's gone |

Actions: `(attack)`; `(drain)`, half the damage and the monster heals as
much; `(steal)`, an item from the bag, never a key item (its luck against
the target's), given back when it's beaten, lost if it flees; `(sap n)`, an ice spell taking n MP (no more than they have) from
whoever in the party has most, the number white with a small "MP" (MP
back is blue); spells, the same as items':
`(fire n)`, `(ice n)`, `(thunder n)`, `(rock n)`; `(cast fire-scroll)`, a
scroll's spell, with its icon and name shown; `(heal n)`, n HP back to a hurt one
of its side at random, itself too, or `(heal-all n)` to each hurt one;
`(revive)`, bringing back the others
that fell; `(flee)`, running away, gone without leaving AP, gold or drops.
Heal and revive only happen if there's anyone to heal or bring back; else
the script goes on. `(say "text")` puts up a battle message.
Conditions: `(chance n)`, n in a hundred (NPCs have it too); `(alone)`,
the others it fought beside have all fallen; `(alone n)`, and it's its nth
turn like that; `(hp-below n)`, under n in a hundred of its HP.

Overkill, as in Final Fantasy X: a blow that fells a monster and does at
least its max HP shows a small orange "OVERKILL" over the number. Its AP
count half again, as does the HP it took towards mastering the skill that
did it, and each of its drops gets two goes, as if the rarer of two were
left. Both numbers are constants in `game/src/battle.rs`: `OVERKILL`, the
blow in a hundred of the max HP, and `OVERKILL_BONUS`, what AP and HP
count, in a hundred.

`(rare id n)` makes one of them on a map, n times in a hundred, monster `id`
instead, looking like it from the start, at most one each time the map is
entered: a slime is sometimes a gold slime, which runs off unless beaten
quickly.

`(on item id …)`, once per item: in battle, that item can go to the
monster too: after the party, choosing who gets it, comes any monster
with a section for it; for a scroll, choosing it as the target does this
instead of the spell. It takes it, and the section runs like `(on
attacked …)`. Items some monster takes are in the battle's item list even
if they're of no use to the party (`CONSUMABLES`). Any monster section can
also `(end-battle)`, over with nobody winning (what follows still says and
triggers things, nothing else), and `(trigger name)`: once the battle's
over, every NPC on the map with `(on event name …)` runs it. The bear:

```lisp
(on item honey (end-battle) (trigger card-game))
```

and on the map its NPC plays cards if the player has `(enough-cards)`,
then goes.

A boss is a folder in `Actor/Boss` instead, drawn big from its `Idle.png`,
plus `(music "track")` for its own battle music and `(boss)`: no running
away. A monster's `reach` and `defeated` (see NPCs) work for bosses too;
`defeated` can bring out a chest (`when`). Effects come from
`game/assets/ninja-adventure/FX`, party poses from each character's
`SeparateAnim` folder (`Attack.png`, `Dead.png`, `Item.png`).

A monster may have one element: `(immune fire)` takes nothing from fire,
`(absorb fire)` heals by it (fire, ice, thunder or rock). Fire and ice
oppose each other, thunder and rock: the opposite element does twice the
damage to one immune, three times to one that absorbs. Strikes, the party's and monsters', land the striker's `(luck n)` in a
hundred of the target's (10 for anyone without), from `MIN_HIT` (25) to
`MAX_HIT` (95) times in a hundred; a miss shows "Miss". Spells and
techniques always land. Monsters' HP at the start of a battle and spells' damage vary by
`SPREAD` (10%) either way; hits already vary with attack. A spell that
hurts a monster may leave a status for some of its turns, shown by a
blinking ring around it and a bubble on its turns; never on a boss. The
chance is `STATUS_CHANCE` (20%) in `game/src/battle.rs`, or
`STATUS_CHANCE_MASTERED` (40%) when the caster has mastered the spell:

| Spell | Status | |
| ----- | ------ | - |
| rock | stun | its next turn is lost |
| fire | burn | 3 turns, a tenth of its HP at the start of each |
| ice | slow | 3 turns, which come half as often |
| thunder | shock | 3 turns, its defense halved |

A new status replaces the one before. Monsters' spells at the party do
plain damage.

Monsters within three tiles of the one touched join the battle. Beaten
monsters are gone until the map is entered again, unless `defeated`.

Turns come by speed, as in Final Fantasy X: a turn waits `TURN / speed`,
and the column on the right shows who's next. What a party member does
has a rank, the wait after it in thirds of their usual one: an attack and
spells 3 (`NORMAL_RANK`), defending and items 2 (`QUICK_RANK`), a spell
anything from 1 to 8 with `(rank n)` in `skills.lisp`. While they choose,
the column shows where their next turn would land, for the command, skill
or target under the cursor.

## Skills

`game/skills.lisp` lists the skills, each taught by a scroll
(`(teaches …)` in `items.lisp`):

```lisp
(spell fire "Fire" (fire 40) (mp 4) (learn 150) "A burst of flame.")
(spell heal "Care" (heal 30) (mp 4) (learn 120) "Leaf magic that heals.")
(spell quake "Quake" (rock 120) (mp 20) (learn 400) (rank 6) "Shakes the earth.")
(tech quick-draw "Quick Draw" (hit 150) (mp 3) (learn 120) (rank 2) "A cut faster than the eye.")
(tech pinwheel "Pinwheel" (hit 110) (zone shuriken) (mp 6) (learn 180) (rank 4) "…")
(gain fury "Fury" (attack 3) (learn 100) "Hits harder, for good.")
```

The menu's tabs are Items, Equip, Skills (once someone knows or is
learning a spell), Status, and Save at a save point; in a shop Buy, Sell,
Equip and Status. The Equip tab lists a character's gear, the weapon's
slots on lines under it, scrolling with its own bar; left and right go
through the party. A on a piece chooses what to wear, on a slot the scroll
for it. The Skills tab lists their spells, grey without the MP for them,
then under "with Rin" and so on the doubles they'd do with each of the
others, both MP shown ("4+6"); gains are in their stats. Status, Equip and
Skills share a top: sprite, name, and which of the party ("1/2"), with a
small arrow under it on Status (down goes to the next) and arrows either
side in Equip's and Skills' lists (left and right do). Battles won give
the monsters' `(ap n)` to each scroll in the weapons of those standing,
75% each with both slots learning or mastering (mastering's HP shares the
same way); at `learn` AP the skill is learnt and the scroll crumbles away.
Two of the same spell or technique learn or master it together, so half
as fast again, and both crumble; two of the same gain each learn one of
their own. Taking a scroll out, or changing the weapon, loses its
progress, so both ask first once it has any. Y on a skill, or a scroll in
the Equip tab, shows all about it: its MP, what it does for that member (their
affinity counting) and its rank, how far it's learnt or mastered, and the
doubles it makes with the party (MP aside), scrolling with up and down
when taller than the menu; what mastering brings stays a surprise.

Steal, `(steal id "Name" (mp n) (learn n) (master n) "About.")` (the
Thief Scroll teaches it), takes an item from a foe: the first of its steal
list, rarest first, that comes up at its chance, off the list then; "Couldn't
steal." if none does, "Nothing to steal." once it's empty. Learning, it
fails as often as other skills do. What it takes counts towards mastering
it, 100 less the item's chance (the rarer, the more); mastered, it has two
goes at each.

Mirror, `(spell id "Name" (mirror n) (mp n) (learn n) "About.")` (the
Glass Scroll teaches it), is ice magic cast at one of the party: for `n`
of their turns, as Reflect in Final Fantasy, a white ring blinks round
them and a spell cast at them, a monster's or healing from the rest of the
party, bounces back to whoever cast it ("Reflected!"); one bounced back to
a monster counts its element. Spells on everyone, items and scrolls go
through, as does their own healing. Each cast counts 20 towards learning
or mastering it; `(master n (power p))` makes it last `p` in a hundred as
long.

A spell (`fire`, `ice`, `thunder` or `rock` damage to one foe, or `heal`
for one of the party) is learnt once and cast with the Skill command in
battle (healing ones, like Care, from the Skills tab too); a scroll of one already known does
nothing in a slot. A technique (`tech`) is learnt and used the same way,
in battle only: a strike at one foe, `(hit n)` in a hundred of a plain
attack's damage, its defense counting, with no element; its scroll is
plain (`ScrollEmpty.png`), and the master gives Rin his Quick Draw's. With
`(line dash)` or `(line stone)` it reaches every foe on the line from the
user through the one aimed at and on (10 px either side), with `(zone
shuriken)` or `(zone spin)` every foe within 32 px of it (24 for a spin);
while aiming, a dotted line or circle shows them, a white cursor over the
one aimed at and faint ones over the rest, as in Chrono Trigger (lit less
in the turn column too), and each is hit in turn as the dash, stone,
shuriken or spin passes (`game/src/sweep.rs`). A double
(`(double id "Name" (of tech spell) (hit n) …)`) is in the Skill list of
either of two party members while one knows the technique (a line or zone
one) and the other the spell: each pays the MP of theirs ("6+4", grey if
either is short), both their next turns wait by its rank (both lit in the
turn column while choosing), and the element and its status count on each
foe hit, as for the spell. While
being learnt, at progress p from 0 to 1, it can
already be cast: MP × (2 − p), power × (½ + ½p), and it works (40 +
60p)% of the time, else "The spell fizzles!", the MP gone. A gain
(`attack`, `defense`, `speed`, `max-hp`, `max-mp`) counts in as it's
learnt (by progress, rounded down: all of it only once learnt), and can be learnt again and again, each time slower: `learn` × (1
+ times / 2). Constants are in `game/src/skills.rs`.

Mastering, as in Tales of Phantasia (`(master n …)` on a spell or a
technique): a scroll of a skill known already, in a weapon's slot, counts
the HP its uses take off foes or heal in battle, no more than they had or
lacked, up to n; a yellow bar in the Skills tab, nothing in battle. After
the battle that gets there, the skill is mastered (`learnt` 2, so saves
need nothing more) and the scroll crumbles; taking it out or changing the
weapon loses the count, as for learning. Mastered in its place (`(power
n)`, `(rank n)`) the skill gets a star; beside it (`(zone)`, `(line)` or
`(all)` with `(mp n)` and maybe `(power n)`, in a hundred of the plain
one's; spells only) the build adds a starred skill of its
own (`fire*`) after the plain one, listed once that's mastered: the spell's
effect on every foe it reaches at once, its element and status counting,
or healing the whole party (from the Skills tab too). How far a zone
reaches is `zone()` in `game/src/sweep.rs`: the shuriken's, and the spin's,
also a mastered spell's. Skill lists are
cheapest first (then in `skills.lisp` order), doubles after the rest.

Affinity: learning a spell adds 10 to its element and takes 10 from the
opposite one (fire and ice, thunder and rock), each cast that works 1
(`CAST_STEP`), within ±50. Healing (Care) is leaf magic, the same with no
opposite (`affinity[LEAF]`, after the four elements; saved at the end, so
older saves load). Spells learn (100 + a)% as fast and are (100 + 2a)% as
strong above 0, (100 + a)% below: twice as strong at 50, half at −50. A
scroll used in battle is a quarter stronger than its spell's base, so
more than one cast with no affinity, less than one at home in the
element. The status screen shows what they're most at home in.

## Fishing

With the `fishing-rod` item, facing a `fishing` rectangle, A casts, using
up one `BAIT` (in `game/build.rs`); without any, `NO_BAIT_SAY` is said.
What's caught: the Silver Cup (`FIRST_CATCH`, with a line,
`FIRST_CATCH_SAY`) while the player hasn't got it, otherwise one of the
rectangle's `catches`, by weight (cards only with the `card-case`). The
catch is held up in the character's item pose.

## Cards

`game/cards.lisp` lists the cards for `(cards …)` games:

```lisp
(card slime-card "Slime" "Slime" (strength 1) (arrows n e)
  "Sticky, but harmless.")
```

The third part is a folder in `Actor/Monster` or `Actor/Character`: the card
shows its first frame; or an icon file in `Items`. Arrows, of `n ne e se s
sw w nw`, are drawn on the card's edges and corners; the strength, 1 to 9,
at the bottom right. A card with `(strength 0)` and no arrows is a
blocker, half blue half red: put down, it's like the board's rocks, no
one's, never flipped or counted, so never won or lost, but a perfect game
takes it with the rest.

Cards come from chests (`chest` naming a card), `(give …)` and monsters'
`(drop …)`, but only once the player has the `card-case` item; until then
none come in (monsters don't drop them at all), and chests with a card
stay shut. A card there's only one of belongs in a chest (or a script that
checks `(has card-case)`), not in the drop of a monster that can be beaten
only once. A card marked `unique` (after its line about it) is one of a
kind: once the player has one, opponents leave it out of their hand, unless
they won it from the player. The Cards show those not found yet as
silhouettes. A game started with
`(cards …)` plays `CARD_MUSIC` (`game/build.rs`).

## Saving

`(save)` opens the save slots; where there are no monsters on the map the
menu has a Save tab too.

A save holds the flags, items, cards (and the last hand played, and the
cards opponents won), gold, party (and who left it) and where the player
stands, naming things by hashes of their names, so it still loads after
`items.lisp`, the scripts or the maps change (whatever is gone is left
out). Each frontend stores it its own way: the device in the last three 4K
sectors of the flash (`memory.x` keeps the program out of them), the web
version in the browser's local storage, the simulator in
`~/.the-game/save1.bin` … `save3.bin`.

## Web

Plays in the browser at <https://wiktor-k.github.io/the-game/>, deployed by
`.github/workflows/pages.yml` on every push to `main`. It takes the
simulator's keys, a gamepad (Xbox layout; press a button first so the
browser reports it) and, on phones, touch buttons. `?size=320x240` tries
other screen sizes. Sound starts with the first key press or tap. It plays
offline too: `web/sw.js`, a service worker, fetches everything from the
network while there is one (so a refresh gets the latest build) and keeps
the last page and wasm for when there isn't. With
`web/manifest.webmanifest` and the icons (the hero, facing down) it can be
put on a phone's home screen. Phones that can vibrate do for the big blasts
(`AudioEvent::buzz`). To run it locally:

```sh
rustup target add wasm32-unknown-unknown
cargo build -p web --profile web --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/web/web.wasm web/
python3 -m http.server -d web   # then open http://localhost:8000
```

## Sound

The game reports what should be heard (`Game::take_audio`: start a track,
play an effect) and `game::audio::Mixer` turns that into samples, so the
simulator, the browser and the console sound the same. `game/build.rs`
converts music (OGG) and effects (WAV) to mono 16 kHz IMA ADPCM, about 8 KB
per second; the effects are listed in `SFX` in `game/build/audio.rs`. On the
console the mixer runs on the second core and streams to the amplifier over
I2S (PIO and DMA).

## Hardware

| Part | Notes |
| ---- | ----- |
| [Waveshare RP2350-Plus-M, 16 MB](https://www.waveshare.com/rp2350-plus.htm) | Pinout compatible with the Pico 2, with pre-soldered headers and 16 MB of flash for the music. Has a LiPo battery header too. Any Pico 2 shaped RP2350A board with 16 MB works the same. A Raspberry Pi Pico 2 (H, W, WH) works for now, see Firmware: its 4 MB are nearly full. |
| [Waveshare Pico-LCD-1.3](https://www.waveshare.com/pico-lcd-1.3.htm) | Display, joystick and buttons; plugs onto the Pico. [Wiki](https://www.waveshare.com/wiki/Pico-LCD-1.3). |
| [Adafruit MAX98357A I2S amplifier](https://www.adafruit.com/product/3006) | 3 W class D amp with a built-in DAC. Generic MAX98357A boards have the same pins and work too. [Guide](https://learn.adafruit.com/adafruit-max98357-i2s-class-d-mono-amp). |
| Speaker, 4–8 Ω, 1–3 W | For example Adafruit's [40 mm 4 Ω 3 W](https://www.adafruit.com/product/3968) or the smaller [mini oval 8 Ω 1 W](https://www.adafruit.com/product/3923). |
| [Pimoroni Pico Omnibus](https://shop.pimoroni.com/products/pico-omnibus) | Dual expander: the display goes on one set of pins, the amp's wires on the other. Optional, see below. |
| 5 female–female jumper wires | Amp to the Omnibus. |

You'll need a soldering iron for the amp's header strip and speaker terminal.

Wiring (the Omnibus labels every pin; Pico pin numbers count from pin 1 next
to the USB port, down one side and back up the other):

| MAX98357A | Pico | Pin |
| --------- | ---- | --- |
| DIN | GP26 | 31 |
| BCLK | GP27 | 32 |
| LRC | GP28 | 34 |
| GND | GND | 38 |
| Vin | VSYS (5 V from USB) | 39 |
| GAIN, SD | not connected | |

The display and buttons use GP2–3, GP8–13 and GP15–21, so these pins are
free. If you move them, LRC must be the GPIO right after BCLK (the PIO
program drives the two as a pair). Unconnected GAIN gives 9 dB; connect it to GND for 12 dB if it's
too quiet, or to Vin for 6 dB if too loud.

Assembly:

1. Solder the header strip and the speaker terminal block onto the amp.
2. Plug the Pico into the Omnibus's female header, then the display onto one
   of its male pin rows, both the right way round: the Omnibus and the
   display mark where the USB port goes.
3. Connect the amp to the other male pin row as in the table, and the speaker
   to the amp's + and − terminals.
4. Flash the firmware (below). The village music should start right away.

Without the Omnibus, solder five wires to the Pico's pins 31, 32, 34, 38 and
39 from underneath, or to the castellated pads along its edge, before
plugging the display on.

## Firmware

Needs [picotool](https://github.com/raspberrypi/picotool). Hold BOOTSEL while
plugging in the Pico, then:

```sh
cd firmware
cargo run --release
```

On a board with 4 MB of flash, like the Raspberry Pi Pico 2, add
`--features flash-4m`: the saves go at the end of the flash, so the size
matters. The game fills about 3.9 of the 4 MB, mostly with music (about
480 KB a minute), so it won't fit for long.

Notes:

- If the picture is rotated, change `Rotation` in `firmware/src/main.rs`.
- The display is updated over blocking SPI at 37.5 MHz, about 25 ms per frame.
  Game logic runs at a fixed 60 ticks per second regardless.
- Sound runs on core 1 with 32 ms buffers (`AUDIO_BUFFER`); if it stutters
  or the volume is off, see GAIN above and `MUSIC_VOLUME` / `SFX_VOLUME` in
  `game/src/audio.rs`. Without the amp connected the game runs the same.
