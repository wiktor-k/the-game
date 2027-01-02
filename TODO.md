# TODO

## Important

- Test saving on the hardware: that erasing a flash sector only blips the
  sound.
- Try Shiohama on the hardware: 40×44 tiles and the most NPCs of any map
  (`MAX_NPCS` is 80 now), whether it still runs at full speed.

## To talk over first

The owner's ideas of 2027-01-01, each with a way to do it; moved up once
agreed.

- **Numbers that are saved**, the whole game's, as `self:name` are an
  object's own: a byte each, for counters, and for how far a story has got
  instead of a flag for each step. Steps by name, over flags, aren't worth it
  by themselves: asking about the last one does the same. As a number, a step
  put in the middle later mustn't shift the ones after it in saves.
- **The Fishing Log**, what's left of it: something from Hakaru for a page
  that's full; the rare fish to cook with, as a fish is; how big one is shown
  as it's held up.
- **Cooking**, what's left of it: nowhere to cook in Grod yet, and only a cold
  pot in Tsukishiro; a galley on the Hayate (see the ship, below).
- **Scaring off monsters.** An item whose script is `(scare)`: all on the map
  run as weak ones do (`Game::weak`), but bosses, till it's left, as a lantern
  lasts. No clock to watch.
- **Macros**: commands of one's own, in scripts. `(macro (name this that…) …)`,
  the last taking all that's left, written out where it's used, as `(each-row
  …)` is for each row of cards:

  ```lisp
  (macro (says-once flag text)
    (unless flag (set flag) (say text)))
  (says-once met-hunter "Ho there!")
  ```

  The compiler's part is small; the editor's is the bigger one: completing and
  explaining them, errors and the debugger at the line that uses one. `once`
  would be one of them, `(unless flag (set flag) (lock) body…)`. `cook`,
  `refine` and `identify` stay in Rust: they go through `items.lisp`. Worth it
  once the same few lines are copied again and again; not so on 2027-01-01.
- **Mix**, not sure of it yet: two things from the bag into something
  stronger, for a turn. By kinds, not by pairs, so there's no long list to
  keep: food and food, a dish of both; a scroll and a scroll, the double of
  them; food and a scroll, its boost for everyone.
- **Gong's ring** (`gong.lisp`), under the Low Tide, what's left: the master
  could send them there, "You need somebody new to hit."; a boss, not for
  now; more of him in `cast.lisp`.
- **A ship of one's own**, as Suikoden's castle or Breath of Fire's town:
  Mizuki adds a deck, then a cabin for each who moves in. The goods of who
  keeps the shop grow with the ports been to; someone to fish with off the
  side; the frog, for a fee; a room to sleep in. Each is a flag and someone
  `when` it on the ship's map, so nothing new is needed: it's the rooms (the
  owner has begun them, `ship-rooms.tmx`) and the people to find.
- **An item that remembers a place**, and takes the party back to it, like
  Farore's Wind: a `spot:` name that holds where the party stands, `(set
  spot:wind here)`, whether it holds any, `(when spot:wind …)`, and `(clear
  spot:wind)`; to be set only on maps of a kind, a map property `kind`,
  `dungeon` say, asked about by `(map-kind dungeon)`. Who has it, what it's
  called.

## Next

- **Skills of one's own, out of tiles.** Agreed with the owner, and tried out in
  a mock-up of his, "Spell tiles", whose rules these are. Scrolls have their
  tiles, the Tile Bag and a weapon's boards show them; next:
  1. The tiles one has: the Tile Bag's first page, a colour a row, how many of
     each, those of several signs below. A scroll is taken apart there, and only
     there: "Take apart?", with the tiles it gives; the scroll's gone.
  2. Laid on a board, they're a skill, learnt by AP as a scroll's, and crumble
     then. X lists the skills anyone's learnt, as the Tile Bag does: grey
     without the tiles for it, what's missing marked in its details; A lays it
     out. What the buttons do is in the corner, as on the map. A weapon says how
     big its boards are, two by three early on and two by four later.
  3. What gear does by itself, curses, and doubles by one alone.

  What they say, read along a row or down a column: the elements are `twx` fire,
  `xwt` ice, `txw` thunder, `wxt` rock, `xtw` leaf, `wtx` steel; `od` gives, `do`
  takes; `op` leaves a status, `po` cures; `dp` quick, `pd` held back; `pt` as
  one strikes, `tp` as one's struck; `dx` once, `xd` always; `td` wider, `dt`
  narrower; `oxp`, `oxxp` stronger, `pxo` weaker and cheaper; two crossed in a
  square, `dw` Scan and `to` Card. Each colour more reaches further: one, a line,
  those round it, all. The strongest is to be twice its scroll for three times
  the MP. Each scroll has a tile too many, or a weaker word, so that one can do
  better.

- Fishing: a better rod, when there is one, replaces the old (only the
  best kept), stats on it from `items.lisp`.

- Many more places before Tsukishiro, as in Lufia: the goal points there
  after the shrine, but it's the end of the road, with the master
  (`black-hall.tmx` is his). The Hayate sails to the first, Kurogane;
  its lines are drafts. To come, once agreed, its mountain, shut by rocks so
  far (the Tengu?). To plan with the owner: what sends the party on from
  there, and what the polite man off the black ship did in the mine. The shrine mended step by step, by flags on
  `shrine.tmx`, its lotus door opened.
- Tsukishiro's judge, who reads out what was taken on the way, as the
  stone frog hints at (`frog.lisp`): `elder-jar`, `shop-basket`,
  `tent-apples`, `dojo-jar`, `ben-cabbage`.
- The lines of the trail, the shrine, Tetsu and the master are drafts.

- World check (`game/src/world.rs`): hints for rules in Rust code, in
  `world.lisp` next to the allows, when one's needed. Journeys
  (`game/src/bench.rs`): monsters coming back after a night, wanderers'
  groups.

- The Amulet only gives DEF +1, though its description says it wards off
  status effects: nothing keeps a status off one of the party yet.
- Gear and scrolls, later (bad gear, the Lotus Charm and the Refiner are
  there, and placed):
  - Weapons teach, armor guards, accessories change you. Two of the same in a
    weapon, one burned and one in a slot: cast in full now, learnt at its own
    pace.
  - Recipes at an NPC: Plain Ring, no slots, and a Care Scroll make a Regen
    Ring. Open accessory slots late in the game.
  - Slotted armor: an element scroll halves that element's damage, two of it
    make it none and then absorb it, more the higher the wearer's affinity;
    techniques counter, Steal snatches when hit.
  - More bad scrolls: Brittle (DEF) → Guard, Weak (ATK) → Power, Bleed (HP) →
    Regen.
  - Special pieces only: a burned bad scroll purified while worn awakens the
    piece into another item, maybe its bad slot open, `(awakens id)`.
  - Cursed gear: Saint's Ashes (steal-only, from the Skull) lift a curse into
    an awakened form (Night Fang → Dawn Fang: techs at half MP); Prayer Beads
    suppress a curse without lifting it; dark against leaf drawn out further
    than leaf refusing cursed weapons, maybe no leaf spells for whoever wears
    a dark scroll.
- Monster scripting, later: counters; a charging look (glow); a changed
  appearance for a phase without another kind; maybe a stock of what a
  monster uses, `(carries apple 2)`, that Steal takes from.
- Animations, later (`anims.lisp`): hits of so many in a hundred each (4
  of 70%); the smoke of an ambush and of a smoke bomb, still in
  `battle.rs`.
- Still in the code, to be data if there's a reason: which status each
  element leaves (`battle/statuses.rs`), how long statuses and boosts last, the
  Pan Flute's grading (`melody.rs`).

## Available, not used yet

What the game can do that no map or list uses yet, to use where it fits:

- Monsters (see `script/README.md`): `(become id full)`; `(summon id)`;
  `(split full)`; aiming `random`; `(use …)` with a revive or a
  scroll; `(luck n)`. Pictures of a boss raising and striking: the pack's
  giant racoon, frog and bamboo have them, too.
- Cards: the `sudden-death` rule of `(cards …)`: after a draw it goes on,
  each with the cards that are theirs on the board.
- Dice: a level for each person who plays, as wins at cards are kept
  (`Game::wins`), once there's a second; now there's one for all, saved, and
  `(dice-level)` reads it.
- Items: accessories raising LUK.
- Map scripts: `(trap "…")`, `take-items`.

## Later

- Battle:
  - Non-damaging skills master by uses.
- Map:
  - An animated flame for torch riddles (see `well.tmx`).

- Stealing: outside Hinoki only some in Shiohama, Kurogane, the shrine and the
  Burrow do anything about it (`(on cast steal …)`).
- Fakes, to make and sell (the auction?), at a price in leaf affinity: false
  gold that sells for much; some that turn on whoever carries them, like
  one that drips gold away and costs money to get rid of.
- Mirrors: things only a mirror shows, like a ghost hovering over someone,
  and someone with a `reflection` of their own: it works, no one has one.
- Skills, more of them:
  - Non-elemental tech scrolls with the plain scroll icon, usable once as
    items too: Quick Hit, Scan, Cover (the Thief Scroll too). They don't
    move affinity.
  - Double techs of two techniques (with an element they're built).
  - A debug screen to get any skill and try it.

- `(picked item)` after a `(take-spell …)` compares the item with the spell's
  number (the picker keeps spells and items in one slot), so it can be
  true by mistake. Nothing checks that now; keep them apart if needed.
- Ore: a plot point later (it makes elemental scrolls; an empire wants it).
- Vibration on the console: a small motor for `AudioEvent::buzz`.

- Skills that raise the chance of rare drops like the Seed.

- Test on the hardware: display rotation and colour inversion.
- Send frames to the display with DMA, so drawing and sending overlap.
- Test sound on the hardware: volume, pops when starting, buffer size.
- Volume setting in the menu.
