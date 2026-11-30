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
- `script/` – compiler for NPC scripts, used by `game/build.rs`.

`cargo build` / `cargo test` in the repository root cover `game` and `sim`.

Art, music and sounds: [Ninja Adventure](https://pixel-boy.itch.io/ninja-adventure-asset-pack)
by Pixel-boy and AAA (CC0), see `game/assets/`.

## Editing maps

Maps are made in [Tiled](https://www.mapeditor.org) and converted by
`game/build.rs` at build time: open a map in `game/maps/` (`village.tmx`,
the houses, `cave.tmx`), edit, save, `cargo run`.

- Tiles are 16×16. `game/maps/tilesets/` has a tileset for every PNG in
  `game/assets/ninja-adventure/Backgrounds/Tilesets`; add one to a map with
  Map → Add External Tileset. Only tiles used in maps end up in the firmware.
- Tile layers are drawn in order below the player, except layers whose name
  starts with `above` (tree tops, roofs), which are drawn over whoever
  stands under them (feet on one of their tiles); anyone else, standing in
  front, is drawn over them.
  For a dense forest, put each row of trees a tile lower and a tile to the
  side of the one above: tree tops on `above`, trunks on `objects`, so each
  row's tops cover the trunks behind them.
- Tiles on the `collision` layer block movement. Any tile works; the red one
  from `collision.tsx` is meant for it. The layer isn't drawn in the game.
  For edges that are only partly solid, like Chrono Trigger's, use the
  shapes in `collision-shapes.tsx` (add it to the map as an external
  tileset): halves, quarters, all but a quarter, diagonal halves and corner
  triangles. Whatever is drawn on a collision tile is solid, to the pixel,
  flipped and rotated as placed, so more shapes are just more pixels in
  `collision-shapes.png`. The pond, the river banks and the mine's pools use
  them. Walking straight into a wall's edge by up to 4 pixels slips past it
  (sliding along diagonals), but not around people or chests.
- Named point objects mark places: `spawn` (in exactly one map) is where
  the game starts, others are where warps arrive. An optional string
  property `facing` (`up`, `down`, `left`, `right`) turns the player.
- Warps (doors, cave entrances, exits) are rectangle objects with string
  properties `map` (file name without `.tmx`) and `to` (a point in that map).
  Stepping in fades to the other map. Don't put the arrival point on a warp;
  `cargo test` checks that every arrival is free, and that every map, warp
  and chest can be walked to from the start, up ladders and over bridges.
- Rectangle objects named `fishing` mark water to fish in (see Fishing).
- Height levels, like in Chrono Trigger: a group layer named `level 1` (or
  `level 2`, …) holds tile layers and a `collision` layer of a higher level.
  The player is on one level at a time: levels up to its own are drawn below
  it, higher ones above it while it stands under them (as with `above`), and
  only its own level's collision applies.
  Rectangle objects named `level 0`, `level 1`, … switch the player to that
  level while its feet are inside. The bridge in `village.tmx` shows the idea:
  its span is on level 1, `level 1` zones sit on its ends and `level 0` zones
  just beyond them, and level 1 collision keeps the player on the deck. On
  the river bank below, the player walks under it. The maze below the mine
  (`cave2.tmx`) has more: ledges on level 1, reached by ladders, with
  bridges over the corridors.
- Tile animations from Tiled's animation editor work, see `water-ripples.tsx`.
- A map property `exit`, a map and a point like `village cave-door`, makes
  it a dungeon: a smoke bomb from the menu takes the party there.
- Music: a map property `music` names a track in
  `game/assets/ninja-adventure/Audio/Musics` without `.ogg`, e.g.
  `4 - Village`. Every map needs one, so a save loaded there plays the right
  track. A map with the track that's playing already keeps it going rather
  than starting over (houses have the village's). Copy more tracks from the
  pack as needed.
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

| Key        | Button                                            |
| ---------- | ------------------------------------------------- |
| arrows     | joystick                                          |
| Space      | joystick press – hold 1 s to cycle scale 1×/2×/3× |
| Z, X, A, S | A, B, X, Y                                        |
| Enter      | X (menu)                                          |
| Esc        | quit                                              |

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
- `facing`: `up`, `down`, `left` or `right` (default `down`); `level`: height
  level (default: the level of the layer group it's in).
- `when`: a flag; the NPC (or chest) is only there while it's set.
- `unless`: a flag; the NPC is gone while it's set, like the sword on the
  dojo wall once won.
- `defeated`: for monsters, a flag set when it's beaten. It stays gone, also
  after the map is entered again.
- `reach`: for monsters, how close in tiles the player can come before it
  attacks (default 0: touching it).
- `ambush`: for monsters, `true` keeps it unseen until it attacks; it jumps
  out in a puff of smoke. Give it a `reach` so it springs as the player
  passes.

Scripts are S-expressions with up to three sections. `start` runs from the
beginning, its first steps before the map is even shown (so an NPC that
hides itself is never seen); `talk` runs instead while the player talks to the NPC (A while
facing it), `touch` when the player walks into it, then `start` carries on
where it was. Scripts run alongside the
game, so the text box never stops anything: A (or B) shows the rest of the
text or the next page, Y moves the box between the top and the bottom, and
walking away closes it, like in Chrono Trigger. The menu doesn't open while
someone talks.

```lisp
(on start
  (loop (walk right 4) (wait 90) (walk left 4) (wait 90)))

(on talk
  (face player)
  (if met-old-man
    (say "Still here?")
    (do (say "Hello!" "This is a second box.")
        (set met-old-man))))
```

| Command | |
| ------- | - |
| `(say "text" …)` | a text box per string, `\n` breaks the line |
| `(walk dir tiles)` | `dir` is `up`, `down`, `left` or `right`; waits while blocked |
| `(wander tiles)` | a tile's step in a free direction, at random, never more than `tiles` from where the NPC started: the villagers, the dog and the chickens loop it with `(one-of …)` pauses and looks around |
| `(face dir)`, `(face player)` | |
| `(wait ticks)` | 60 ticks per second |
| `(set flag)`, `(clear flag)` | flags are global and created on first use |
| `(give item n)`, `(take item n)` | `n` is optional, 1 by default; `(take picked)` takes one of what the last `(use …)` got; `(give gold n)` gives gold; `(give slime-card n)` gives cards, if the player has the Cards (`card-case`) |
| `(ask "text" ("choice" …) ("choice" …))` | a question with 2 or 3 choices, runs the commands after the one picked; walking away answers nothing. The last choice backs out: B picks it |
| `(join character)`, `(leave character)` | adds a character from `party.lisp` to the party, or takes one out (anyone but the last one; the next one leads if the leader goes; their gear goes in the bag, and joining again brings them back as they were) |
| `(hide)`, `(show)` | removes the NPC from the map until it's entered again, or brings it back |
| `(heal)` | restores everyone's HP and MP |
| `(sleep)` | the leader lies down in this bed (the object is at its foot) while the others wait out of sight; the screen fades out to a chime and back in, then they get up where they were. The script waits until then |
| `(wake)` | the leader wakes up in this bed: the screen stays dark while what's said next is read, then fades in and they get up to where they stand. The script goes on right away, so `(wake) (say "Good morning!")` says it in the dark |
| `(sound name)` | plays a sound effect: `boom`, `item`, `door`, … (`SFX` in `game/build/audio.rs`, lower case) |
| `(shop item …)` | opens a shop selling these items (they need a price); the script waits until it's closed |
| `(save)` | opens the save screen; the script waits until it's closed |
| `(use item …)` | asks the player to pick one of these items, listed on top; the rest are greyed out and can't be picked. Goes on if one is picked, ends the script otherwise |
| `(use (item …) …)` | the same, with what to do for each: `(use (apple (take apple) (heal)) (cookie (say "Crunch.")))` |
| `(use "Give what?" …)` | either, asked with that instead of "Use what?". `food` stands for anything edible (what heals or revives): `(use "Give what?" (food (take picked) (say "Yum!")))` |
| `(warp map point)` | takes the player to the point named `point` in `map` (its file name), like a warp object |
| `(one-of …)` | does one of the commands in it, at random |
| `(fight npc monster)` | a battle against the NPC named `npc` on the map, as `monster` from `monsters.lisp`; waits until it's over. Losing it isn't game over |
| `(cards who (deck card …) (skill n) friendly)` | a game of cards (see Cards) against `who`, a name that remembers the cards they win; their hand comes from the deck and those cards. `skill` 0 to 3 (0 if left out), `friendly` for no card changing hands; waits until it's over, then `(won)` says whether the player won and `(lost)` whether they lost: neither if they backed out or drew |
| `(if cond then else)`, `(when cond …)`, `(unless cond …)` | `cond`: a flag, `(has item n)`, `(in-party character)`, `(picked item)` (what the last `(use …)` got), `(won)` and `(lost)` (the last `(fight …)` or `(cards …)`; running away is neither), `(party-full)`, `(chance n)` (n in a hundred), `(not …)`, `(and …)`, `(or …)` |
| `(do …)`, `(loop …)`, `(end)` | |

A tile object (a tile placed with Tiled's Insert Tile tool) with a `script`
is an NPC drawn as that tile: a prop like the rubble in the cave, which
hides itself when blown up, or the locked door in the maze below it:

```lisp
(on start
  (when stairs-unlocked (hide)))
(on touch
  (use small-key)
  (take small-key)
  (sound door)
  (set stairs-unlocked)
  (hide))
```

A point object with a `bird` property, an animal sheet like `Parrot/Red`, is
a spot where a bird pecks the ground. Coming within about two tiles scares
it off: it flies away from the player, above everything, and a while later
lands on one of the map's bird spots, one away from the player. The village
has four.

A point object with a `sign` property is something to read: pressing A
while facing it shows the text. Draw the sign (or statue) with tiles and
put collision under it; the object itself is invisible. A point object with
just a `script` is the same, with a script instead of a text: Ben's bed
asks whether to rest, then `(sleep)`s and `(heal)`s the party (they sparkle).
A rectangle with just a `script` is in the way and there to talk to all
over it, so it needs no collision: the stone frogs in the village and by the
stairs to the boss share `game/maps/frog.lisp` (a `script-file`). They say
something wise, then offer to save, or to take an offering, only one that
does something: an apple heals the party, a cookie's fortune gets read out
(one of ten), both get eaten; the Gold Cup takes the party to Grod and
stays theirs.

Touching the sword on the dojo wall (two tile objects sharing
`dojo-sword.lisp`), the master offers to fight for it: winning gets the
Dojo Blade and takes the sword off the wall (`unless`), losing just gets
the hero mocked. The chickens' pen has a gate; a chicken given a cookie
lays an egg every other time or so.

A new game starts in the Hero's home (`house4.tmx`), in bed: the screen is
dark while Mom says good morning (the bed's `(wake)`), then it fades in and
he gets up; the bed is for resting like Ben's. Mom gives him a 200 gold
allowance, once. A guard (`Knight`) blocks the mine: entry requires a
permit. The elder (`house5.tmx`) gives one, with three smoke bombs, only
to a hero with the Silver Cup and Rin in the party ("it's dangerous to go
alone"); shown it, the guard steps aside for good (`guard-moved`: one
guard object with `unless`, one beside the door with `when`). The jar in
the elder's house has an apple.

Facing something solid a tile wide, A talks to whoever stands right behind
it: a shopkeeper behind a counter needs nothing more than collision under
the counter.

A walking NPC waits while something is in its way, so keep its route clear
of walls and of other NPCs' routes.

Mistakes are reported at build time with the NPC's name and line, including
item names that aren't in `items.lisp`. In the compiled script flags and
items are numbers. Text is ASCII only for now.

## Items, chests and the menu

`game/items.lisp` lists the items: the name used in scripts, the name shown,
an icon from `game/assets/ninja-adventure/Items` and what it does:

```lisp
(item yakitori "Yakitori" "Food/Yakitori.png" (heal 30) "Restores 30 HP." (price 30))
(item dynamite "Dynamite" "Projectile/Dynamite.png" key "Clears rubble.")
```

Healing items are always food, from `Items/Food`: from an apple (6 HP,
`(heal 6)`) to honey (all of it, `(heal full)`); roast meat,
`(heal-all 40)`, gives everyone in the party 40 HP, with no one to choose.
Food doesn't reach the fallen: a revive herb, `(revive 30)`, brings one
back with 30 HP.
Apples are cheap, and most monsters leave one behind every other time.
Items with `flee`, like the smoke bomb, get the party away from a battle,
and from the menu out of a dungeon (a map with an `exit`); elsewhere the
menu shows them grey. Spells, `(fire n)`, `(ice n)` and `(thunder n)`, deal
n damage to one monster, whatever its defense, each with its own animation
and sound; they're used only in battle. The scrolls cast
them (fire 30, ice 40, thunder 50); monsters drop them now and then.

The `(price n)` at the end is optional: it's what shops ask, and they buy
the item back for half. Items without one, like key items, can't be bought
or sold.

Key items, like the dynamite, aren't used up from the menu or in battle
(the menu shows them grey); scripts check for them with `(has …)`, ask for
them with `(use …)` and take them with `(take …)`.

Gear is worn, one piece per slot, and raises one stat (`attack`, `defense`
or `speed`):

```lisp
(item katana "Katana" "Weapons/Katana/Sprite.png" (weapon (attack 4)) "A samurai's sword.")
(item chain-mail "Chain Mail" "Gear/Armor.png" (armor (defense 4)) "Iron rings.")
(item swift-boots "Swift Boots" "Gear/Boot.png" (accessory (speed 3)) "Light boots.")
```

A weapon whose icon has a `SpriteInHand.png` next to it (all of the pack's
`Items/Weapons` do) shows in the hand when striking. `Items/Gear` holds
armor and accessory icons cut out of the pack's `Ui/Skill Icon`.

A chest is an object with a `chest` property naming the item in it, plus an
optional `count`, `level` and `say` (a line said on opening it); like NPCs,
use a point object. It gives its item once and stays open (a flag
`chest:<map>:<object id>` remembers it).
Whatever comes in, from a chest, a script's `(give …)` or what beaten
monsters leave behind, gets a note like "Got Big Sword" (or "Got 3
Onigiri"), with its icon, at the top of the screen for two seconds (at the
bottom while a text box is at the top). A puts it away first, before it
talks to anyone or opens anything.

X opens the menu (Enter or A on a keyboard) and pauses the game: left and
right switch between Items and Status, B or X closes it. Under the list:
the item's description (scrolling if it doesn't fit), what it does, e.g.
"Restores 10 HP" or "Weapon ATK +3", and the gold on the right; below the list, a faded part of
the next row shows it goes on, and a small triangle when it goes on above. A on an item opens
a window over the list (what's under a window like this is dimmed, as is
the map under the menu) with the party and their stat the item changes;
for the one with the cursor also what it would become, e.g. "ATK: 12 → 15"
(green if it goes up, red if down), and if the gear it would take off
raised another stat, a line for that too, marked with that piece's icon;
A again uses it, or puts the gear on, on the character with the cursor (what they had on goes back
in the bag); B goes back. The party holds up to three characters
(`MAX_PARTY`); up and down page through them on the Status tab (left and
right too once on the gear), which shows their gear: A moves to it, and A
on a slot lists the pieces in the bag that
fit it, with Remove (grey) on top and what the choice would do below, e.g.
"ATK: 17 → 12"; A puts the piece on (or takes it off), B goes back. Gear
can't be changed in battle.

### Shops

A script opens a shop with `(shop item …)`, listing what it sells; the
script carries on once the player leaves it:

```lisp
(on talk
  (say "Welcome! Have a look around.")
  (shop onigiri cookie ninjaku katana chain-mail)
  (say "Come again!"))
```

The shop works like the menu, with three tabs: Buy, Sell and Status. A on
Buy buys one of the item with the cursor (prices the gold can't cover are
grey). Sell lists what the player has that has a price, with what a shop
pays (half), and sells one. In both, how many the player has shows left of
the gold, and Y shows instead what the gear with the cursor would do for
each of the party, e.g. "Hiro ATK: 12 → 13" (Y again goes back). Status
is the menu's, to take gear off and sell it.
The shopkeeper in the village's middle house sells the basics.

## Party

`game/party.lisp` lists the characters who can be in the party; the first
one starts in it, scripts add others with `(join id)` and take them out
with `(leave id)`:

```lisp
(character rin "Rin" "Samurai" (hp 90 90) (mp 24 24) (attack 6) (defense 6) (speed 13) (gear katana))
```

The third part is a folder in `game/assets/ninja-adventure/Actor/Character`:
its sprite walks on the map and shows in the menu. It can be a monster's
from `Actor/Monster` too, like `Skull`; those have no poses of their own,
so they strike, fall and cheer as they stand. Stats are without gear;
`(gear …)` lists what they start with on. The party holds three
(`MAX_PARTY`); `(join …)` with no room does nothing, so check
`(party-full)` first. Whoever leaves keeps their level and stats (the save
keeps them too) for when they join again; the first in the party is the one
walking on the map. Rin, in the dojo, is the example: she asks to come
along, joins if you say yes and there's room, and hides from the dojo from
then on:

```lisp
(on start
  (when (in-party rin) (hide)))
(on talk
  (ask "Want me to come along?"
    ("Yes, join me!"
      (if (party-full)
        (say "Your party's full. Make some room and come back.")
        (do (say "Lead the way.") (join rin) (hide))))
    ("Not now." (say "Suit yourself."))))
```

On the map the rest of the party walks in the player's footsteps, a tile
apart (`FOLLOW_GAP`), and stops when the player stops; through a door
everyone arrives together.

## Battles

`game/monsters.lisp` lists the monsters:

```lisp
(monster bat "Bat" "BlueBat" (hp 22) (attack 9) (defense 2) (speed 15) (exp 8) (gold 4)
  (on turn
    (if (chance 40) (do (say "Drain!") (drain)) (attack)))
  (on dead (drop apple 50) (drop onigiri 25)))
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
| `(on dead …)` | as it falls: `(drop item chance)` leaves an item behind, chance in a hundred (after winning, each gets a "Got" note); an action is one last thing before it's gone, like the skull's last bite |

Actions: `(attack)`; `(drain)`, half the damage and the monster heals as
much (white and green numbers); spells, the same as items':
`(fire n)`, `(ice n)`, `(thunder n)`; `(heal n)`, n HP back to a hurt one
of its side at random, itself too, or `(heal-all n)` to each hurt one;
`(revive)`, bringing back the others
that fell. Heal and revive only happen if there's anyone to heal or bring
back; else the script goes on. `(say "text")` puts up a battle message.
Conditions: `(chance n)`, n in a hundred (NPCs have it too); `(alone)`,
the others it fought beside have all fallen; `(alone n)`, and it's its nth
turn like that; `(hp-below n)`, under n in a hundred of its HP.

A boss is a folder in `Actor/Boss` instead, drawn big from its `Idle.png`,
plus `(music "track")` for its own battle music and `(boss)`: no running
away. The Cyclops in the mine's deepest hall fights beside two Flams: hit
it while they stand and it answers with fire. Once they've fallen it counts
down, "Four...", "Three...", a number a turn, and brings them back on its
fifth turn alone; fell them first, then hurry:

```lisp
(on turn
  (when (alone 1) (say "Four..."))
  (when (alone 2) (say "Three..."))
  (when (alone 3) (say "Two..."))
  (when (alone 4) (say "One..."))
  (when (alone 5) (say "Rise, my Flams!") (revive))
  (attack))
(on attacked
  (unless (alone) (say "Counter: Fire!") (fire 40)))
(on dead (drop cyclops-eye 100))
```

It notices the player two tiles off (`reach`); beating it sets its
`defeated` flag, which brings out a chest (`when`) where it stood, and it
always drops the Cyclops Eye: an accessory whose hidden `(counter 25)`
strikes back at a monster that hits its wearer, one time in four.

Touching a monster, or coming within its `reach`, starts a battle on the
spot, like in Chrono Trigger: monsters within three tiles join in, and the
party spreads out where it stands, the others stepping out beside the
player and everyone facing the way the player faces the monsters (they
fall back in line after). The camera moves so the party is clear of the
battle windows, and
each monster walks to the nearest spot where it can be seen: on screen, out
from under windows, tree tops and roofs. Turns come in an order set by
speed, like Final Fantasy X's. The column on the right shows the next ones
as tags, each fighter's face on blue for the party and red for
monsters: the current turn has the cursor, fast fighters show up more
often, and each tag is a pixel or more right of the one before, more the
longer it comes after it; the column grows with them. While choosing a target, its tags light up. On a party member's turn
(marked with a ▼ over them), from the window at the bottom left (or the
top, whichever is further from everyone; Y moves it, and messages with
it): Attack
(choose a monster), Defend (twice the defense until their next turn;
spells don't care) or Use (choose food in the item picker, then who gets
it, which shows their HP before and after, where the commands go; or a
scroll, then the monster). Every item is confirmed before it's used: one
for the whole party, like roast meat or a smoke bomb, points blinking arrows
at everyone standing and shows what it does for each of them (in the menu
too); A uses it, B goes back. A smoke bomb from the item picker gets
everyone away, except from a boss: there it isn't used up. There's no
party window: a bar under each of the party shows their health, green, then
yellow below half and red below a quarter. Damage floats over heads in
white, healing in green.

Fighters step in to strike, with a slash or claw over the target, which
flinches. Now and then a party member lands a critical hit: twice the
damage, and the screen flashes white as it hits. The chance is 5 in 100
plus the weapon's hidden `(critical n)` from `items.lisp` (the katana's is
15). Beaten monsters blink out in a puff of smoke, fallen party members
lie down, and the party cheers when it wins or runs back the way it came when
it gets away. The poses come from each character's `SeparateAnim` folder
(`Attack.png`, `Dead.png`, `Item.png`), the effects from
`game/assets/ninja-adventure/FX`.

Winning gives EXP and gold; levels add HP, MP, attack, defence and every
other level speed, and heal completely. Beaten monsters are gone until the
map is entered again. Losing ends the game and brings up the load screen.
After running away, touching a monster does nothing for two seconds.

The mine has three levels. Rubble blocks the stairs to the second; the woman
walking around the village square gives you dynamite once you've seen it.
The second is a maze: the Small Key for the locked stairs down lies at the
end of the ledges, the Big Sword at the end of a tunnel hidden behind the
rock, and monsters lie in ambush along the way. The third is the Demon
Cyclops' hall.

## Fishing

The fisher by the bridge is starving: say yes and give her anything to
eat (`(use "Give what?" (food …))`) and she gives the Fishing Rod. With it,
facing water marked by a `fishing` rectangle (the river and the pond in the
village), A casts. A bubble shows the float is waiting; now and then a fish
nibbles, the float twitching, and A then scares it off ("It got away...").
When one bites, the float goes under with a splash and a red "!": A hooks
it, if it comes within half a second. A before anything nibbles, or B,
reels in. The catch is held up and noted: the Silver Cup while the player
hasn't got it (so the story needs one catch; the kid dropped it in the
river), otherwise Fish, Shrimp, Calamari or Octopus, all food, and rarely
a Fish card (`CATCHES` in `game/build.rs` says how often).

## Cards

Cards are for a card game played with the people in the world.
`game/cards.lisp` lists them:

```lisp
(card slime-card "Slime" "Slime" (strength 1) (arrows n e)
  "Sticky, but harmless.")
```

The third part is a folder in `Actor/Monster` or `Actor/Character`: the card
shows its first frame. Arrows, of `n ne e se s sw w nw`, are drawn on the
card's edges and corners; the strength, 1 to 9, at the bottom right.

Cards come from chests (`chest` naming a card), scripts' `(give …)` and
monsters' `(drop slime-card 5)`, but only once the player has the Cards,
a key item (`card-case`, a stack of cards in the bag): until then none
come in, and chests with a card stay shut ("Huh? Just a card. I'll leave
it here."). So a card that can be had only once, like the Cyclops's or
Rin's, goes in a chest (or a jar whose script checks for `card-case`),
never in a one-time monster's drop. Using the Cards from the bag opens
them: every kind of card in a grid, five to a row, those not found yet
as "?", and several of a kind as a pile. The arrows move around it; under
it are the card's name, how many there are and a line about it; the title
shows how many kinds have been found. B goes back to the bag. A card that
comes in gets a note with a card and its name, like "Got Slime"; several
kinds at once get one, like "Got 5 cards"; cards that come with the Cards
item are in it, and get none.

A script's `(cards …)` starts a game, to music of its own ("27 - Chill").
First the player picks a hand of five in the same grid: A adds the card
with the cursor (cards with none left are dimmed), B takes the last one
back. With five, "Play these?" pops up over the grid, clear of the hand
(No goes back to picking, A asks again); B with none, or X any time,
asks "Quit?". The
hand played last time is already picked: A asks to play it. The board is 4×4 with two rocks, somewhere else
each game; their hand lies face down above it, the player's below, and
beside it the score, each side's cards on the board and in hand. Who goes
first is random. On the player's turn an arrow bobs over the card lifted
out of the hand: left and right choose a card, A picks it up, the arrows
move it over the board (what it would take blinks), A puts it down, B puts
it back.

A card put down takes each card it points at, unless that card points
back: then they fight, and the stronger wins (the one already there, on a
tie). The loser turns over, and so do the cards on its side it points at.
A card that loses a fight takes nothing more. Once both hands are down,
whoever has more cards wins; unless the game is friendly, the winner takes
one of the loser's cards it turned over: the player chooses with the
arrows and A, an opponent picks at random (the rest is dimmed, so it's
clear which one). When the player chooses,
everything else is dimmed, the one with the cursor is framed, those they
have none of yet twinkle, and a line below says "Owl: new!" or "Snake:
you have 2". Opponents keep what they win
(the last 32, in the save) and play with it, so it can be won back; they
play by `skill`: 0 at random, 1 mostly and 2 always for the most cards
taken, 3 also keeping their own cards covered.

Ben's wife gives the Cards, five weak ones, and plays
friendly games at skill 0. The kid by the river plays well (skill 3),
for fun or for real with the same cards, so the player can see how hard
it is first. The student plays at skill 2 with the Master's card. Once the
guard at the mine has seen the permit, he plays for cards, at skill 1,
with the only Guard card.

## Saving

The game starts on the load screen: New Game, then three save slots, each
showing the party, the place and the play time; the party of the slot with
the cursor jumps for joy. Losing brings it up again. The cursor starts on
the latest save, if there's one. Up and down choose, A starts or loads; Y
(S on a keyboard) deletes a save, after asking.

Where there are no monsters on the map (the village, the houses) the menu
has a Save tab with the same slots. Elsewhere there are save points:
anything whose script runs `(save)`, like the stone frog by the stairs to
the boss. Saving over a slot asks first; the slots stay up after saving.

A save holds the flags, items, cards (and the last hand played, and the
cards opponents won), gold, party (and who left it) and where the player stands,
naming things by hashes of their names, so it still loads after
`items.lisp`, the scripts or the maps change (whatever is gone is left
out). Each frontend stores it its own way: the device in the last three 4K
sectors of the flash (`memory.x` keeps the program out of them), the web
version in the browser's local storage, the simulator in
`~/.the-game/save1.bin` … `save3.bin`.

## Web

Plays in the browser at <https://wiktor-k.github.io/the-game/>, deployed by
`.github/workflows/pages.yml` on every push to `main`. It takes the
simulator's keys, a gamepad (Xbox layout: A, B, X, Y as labelled, Start
opens the menu, holding View zooms; press a button first so the browser reports
it) and, on phones, touch buttons. `?size=320x240` tries other screen sizes.
Sound starts with the first key press or tap (browsers don't allow it
earlier); the footer turns it off, zooms (holding the zoom button for a
second, so standing still) and links the commit the page was built from. To run it locally:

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
