# TODO

## Important

- Test saving on the hardware: that erasing a flash sector only blips the
  sound.
- Try Shiohama on the hardware: 40×44 tiles and the most NPCs of any map
  (`MAX_NPCS` is 80 now), whether it still runs at full speed.

## Ready, waiting for a go

Well defined: each is built once the owner says go.

- **Points and offers in battle.** Two kinds of things that aren't foes: a
  point, hit like one (Ozzie's switches), found out by the player; and an
  offer, said by the hint, at a moment (Final Fantasy X's trigger commands).
  - `(point id)` in a boss's entry, once for each: monster `id` comes with
    it, struck and cast at like any other, never taking a turn, not to be
    beaten to win, gone when the boss goes. Its own script says what a blow
    or an element does, as now. It counts among the four monsters a battle
    has room for. It stands where the map has a point object of its name,
    else halfway to the party.
  - `(point id secret)`: only through Scan★, as `secret` things on the map.
    That's what a `(weak-point id)` is, so that one goes: Kagemaru's becomes
    `(point kagemaru-heart secret)`.
  - `(point id)` as a condition: whether it still stands.
  - `(offer "WORD" who target …)`, not an action: from now on, on `who`'s
    turn (anyone's, left out), the hint shows `WORD` by a left arrow, in the
    corner the d-pad is at, smaller than in the mockups. Left puts the cursor on `target` (`party`, `self`
    for the boss, or a point), A does it, for their turn, B goes back. What
    follows runs then, in the boss's script, as an `(on item …)` does. Gone
    once done, till offered again; one for each of the party at a time.
  - An offer may only say something: a hint, for the turn it takes. Offered
    late, some turns in, for who hasn't found it out; it hints and doesn't
    tell; and by who'd notice, Hana what an animal wants, Rin an opening.
  - `(heal)` in battle too: the party's HP and MP, all of it.
  - `self:` flags to last through a `(become …)`: now they're cleared, so
    once a battle would be once a form.
  - First: Kurogane, `HELP`, Hana's, once at half his HP: she calls Akane,
    who heals the party. Kagemaru, `TALK`, one each: Rin provokes him, and he
    goes for her; Hana gets through to him, and his mirror's down; the Hero
    holds out a hand, and he hesitates.
  - Then: a brazier by the Cyclops, a point: Ice puts it out, and without it
    he can't call his Flams back.
  - And hints: the ninth cat, stolen from, takes a fish as the bear takes
    honey, and is "a cat" again, there as before (`ninth-cat.lisp` has it run
    off unless the party loses); Hana, late: "He washes his food, even now."
    The bear (honey), the yeti (hot pot), Kurogane's raised blade (Rin).
- **Limit breaks.** One for each of the party, done by an input of its own,
  once their gauge is full.
  - Up, on their turn, beside an offer's left, so either can be chosen: the
    hint shows its name by an up arrow, small as the left one, a rainbow
    running through it. Then the cursor, for whom (the whole party, for
    Hana's); A begins the input, and that's their turn and the gauge; B,
    before it, goes back.
  - "Left Hand", Rin's: mashing A, a blow for each press, at one foe. Fills
    as she's hit.
  - "Eight Steps", the Hero's: a row of arrows to copy in time, as the row of
    keys `(code …)` draws, a cut at one foe for each right one; all right,
    one more at every foe. Fills as the others are hurt.
  - "Supper Bells", Hana's: A as each bell rings, timed as hits are: some HP
    and MP for everyone each time; all of them, the fallen get up and
    everyone has Regen (in place of the boost they have, as ever). Fills by
    the MP she spends, and gives back less than that.
  - The gauge isn't drawn in battle: once it's full, their HP bar is a
    rainbow, a dark one where HP's missing, and there's a sound and a sparkle
    as it fills. On the Status tab it's shown, once their limit's learnt.
  - It's kept between battles, and saved (a byte each, and which are learnt).
    On a map without monsters (`Map::safe`) it drops with every step, from
    full to empty in about a walk round the village; a night's sleep empties
    it. Where there are monsters it never drops by itself.
  - Each is learnt in a scene: Hana's before Kurogane's hall ("Stand
    aside"); Rin's and the Hero's, the owner to place.
  - New in the data: `(limit id "Name" input what …)` in `skills.lisp`; in
    `party.lisp`, whose it is and what fills it; a script's
    `(learn-limit who)`, as a skill is learnt from a scroll and AP, not from
    a script.
  - For testing: a way to learn all of them, and fill the gauges, in the cave
    behind the waterfall (`clearing-cave.tmx`), by its mailboxes.
- **A song that calls a shop.** Hako, a mimic in the Low Tide Club, sells
  what he's swallowed.
  - Won over: he's a chest there with the hiccups, his wares all over the
    floor, and needs a scare: the Mountain King. Not told, only hinted at, by
    the hiccups and the club's ghost, whose "boo" does nothing. Then he
    teaches Pop Goes the Weasel, its last line (`x left up right down`).
  - Played on any map, a chest lands beside the party in a puff of smoke. A
    line from him, one of a few, then a choice: his wares, a bit of talk
    (where he's been, what he's swallowed), or nothing. A line as he goes,
    the lid snaps shut, and he's off in smoke. To grow later.
  - His wares: a few always there, food and drink, and four or so of a longer
    list, others after each night's sleep; longer lists as the party gets to
    new places, by `if`. Nothing unknown before the mountain. He buys as any
    shop does.
  - New: `(map (visit id))` in `songs.lisp`: someone on no map comes to the
    party, their script runs, and they go. NPCs belong to a map till now, so
    a song can't fetch one.
  - New: `(some n item …)` among a shop's items: only `n` of these, drawn
    at random, new ones after a night's sleep; the rest of the list is always
    sold. Drawn from a number that's saved and changes with each sleep, so
    leaving, or loading a save, doesn't draw again.
  - His form in `cast.lisp`, first.

## To talk over first

The owner's ideas of 2027-01-01, each with a way to do it; moved up once
agreed.

- **Plots kept as steps**, not as a flag for each. Most of a story's flags
  come one after another, or shut each other out, so most mixes of them
  can't be, and nothing says so. Saves don't mind: a flag's a bit.
  - `(steps kurogane arrived night below saved)` at the top of `saved.lisp`:
    a name, and its steps in order, the first when a game begins. A byte in
    the save, numbered as flags are.
  - `(set kurogane night)`; as conditions, `(kurogane night)`, just there,
    and `(>= kurogane night)`, there or past it. A step that isn't one is an
    error, and the editor knows them.
  - A garden square's the same: `empty`, `turnip`, `carrot`…, shut out of
    each other by being one thing.
  - For new stories at first. An old one's moved only when it's worked on,
    its steps saying which flag each was, so that older saves come along.
- **The fishing collection.** A mockup first. A page for each water, a
  silhouette for a fish not caught yet, its biggest size once it is. Opened
  from a key item, the Fishing Log, from the fisher along with the rod, as
  the Cards are.
- **The cookbook.** Akane's gran gives it. What's been cooked once anywhere
  is in it, before she gives it too ("you can add the ones you know
  already"). At a fire, a list of them, as the shop's: white what there's
  enough for, grey what not, then how many, as many as there's food for. From
  the bag the same list, only to read. One flag for each dish. The recipes, now
  in the scripts of whoever cooks (`mom.lisp`), go to a list of their own,
  `recipes.lisp`, and a pot's script is `(cook)`.
- **Scaring off monsters.** Once weak ones run away: an item whose script is
  `(scare)`, all on the map run as weak ones do, but bosses, till it's left,
  as a lantern lasts. No clock to watch.
- **Forage**: in battle, something that grows or lies about on this map, by
  the map's own list, `forage`, as waters have `catches`. Once a battle, and
  a turn, so there's nothing to gain by staying.
- **Mix**: two things from the bag into something stronger, for a turn. By
  kinds, not by pairs, so there's no long list to keep: food and food, a
  dish of both; a scroll and a scroll, the double of them; food and a
  scroll, its boost for everyone.
- **Skipping scenes.** B held, a ring closes round it, as long as
  (a second) it's held; then the scene goes on at eight times the speed, its
  texts by themselves, the screen dark but for a ">>", till it's over or
  there's something to choose. It runs, so all it does is done: nothing to
  undo or to get wrong. Only between `(lock skippable)` and its `(unlock)`, as
  the script says.
- **A ship of one's own**, as Suikoden's castle or Breath of Fire's town:
  Mizuki adds a deck, then a cabin for each who moves in. The goods of who
  keeps the shop grow with the ports been to; someone to fish with off the
  side; the frog, for a fee; a room to sleep in. Each is a flag and someone
  `when` it on the ship's map, so nothing new is needed: it's the rooms (the
  owner has begun them, `ship-rooms.tmx`) and the people to find.
- **Places kept in memory.** A `(warp map point)` goes to a fixed point, so
  one ship needs a map for each port. Instead `here` could be kept by name:
  `(keep-place pier)` where the party boards, `(warp kept pier)` where it
  leaves; saved, one for each name. With that the Hayate is one map: at sea,
  a flag, its gangway's gone and a layer of deep water shows, so layers need a
  `when`, as objects have one.

## Next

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

- Bad gear (designed 2026-12-05; burned scrolls and cursed gear are done):
  - Descriptions warn: plain for good gear, a subtle hint for bad.
  - Ideas, later: weapons teach, armor guards, accessories change you.
    Weapons may lend
    a burned spell or technique (signature moves); one burned and one
    socketed of the same: cast in full now, learnt at its own pace.
    Customizing via recipes at an NPC (Plain Ring, no slots, + Care
    Scroll: Regen Ring); open accessory slots late in the game. Slotted
    armor: an element scroll halves that element's damage, two of it
    make it none and then absorb it, more the higher the wearer's
    affinity; techniques counter, Steal snatches when hit.
  - Agreed 2026-12-12, built; the Refiner, `(refine)`, is Shiohama's
    Yaki; more bad gear to place (chests, rare drops):
    - Bad scrolls: items with a penalty while worn and the clean scroll
      they purify into; never in weapon slots. Two pairs: Leak (1 in 3
      of the wearer's turns loses 1 MP, white "1 MP" popup) → Sap (takes
      MP from a foe, 0 MP, as monsters' sap); Sloth (SPD -3) → Haste
      (gives an ally the dishes' Haste boost). Later maybe Brittle (DEF)
      → Guard, Weak (ATK) → Power, Bleed (HP) → Regen.
    - Bad gear: accessories with a good and a bad scroll burned in, the
      penalty whenever worn, never changing: Brawl Band (Fury + Leak),
      a second (Wall + Sloth). Only in chests and rare drops; the build
      checks no shop sells gear with scrolls burned in.
    - Lotus Charm (accessory, one open slot, bad scrolls only), from the
      frog the first time it lifts a curse, saying in its way it may
      come in handy against bad things: the scroll in it is purified by
      full battle AP, its penalty applying meanwhile; a draining bar,
      "Purifying", numbers counting down, in the Equip tab under it.
      Done, the clean scroll goes to the bag with a note; taken out
      midway, it starts over, warned as a begun slot.
    - Refiner NPC: splits bad gear into its two scrolls, the piece gone;
      not dark scrolls, nor good gear (unlimited supply, cheap power).
    - Later, special pieces only: a burned bad scroll purified while
      worn awakens the piece into another item, maybe its bad slot
      open, `(awakens id)`.
  - Cursed gear, later: Saint's Ashes (steal-only, from the Skull) lift a
    curse into an awakened form (Night Fang → Dawn Fang: techs at half
    MP); Prayer Beads suppress a curse without lifting it; dark against
    leaf drawn out further than leaf refusing cursed weapons, maybe no
    leaf spells for whoever wears a dark scroll.
  - Debug room behind a rock-breakable wall in the village (`here:`
    flag): bad gear, the Night Fang, a Lotus Charm, Triple AP and
    triple-mastering accessories (plain properties, not refinable), the
    refiner.
- Monster scripting, later: counters; a charging look (glow); a changed
  appearance for a phase without another kind; maybe a stock of what a
  monster uses, `(carries apple 2)`, that Steal takes from.
- Animations, later (`anims.lisp`): hits of so many in a hundred each (4
  of 70%); the smoke of an ambush and of a smoke bomb, still in
  `battle.rs`.
- Still in the code, to be data if there's a reason: which status each
  element leaves (`battle/statuses.rs`), how long statuses and boosts last, the
  Pan Flute's grading (`melody.rs`), what burns or breaks a garden bush.

## Available, not used yet

What the game can do that no map or list uses yet, to use where it fits:

- Monsters (see `script/README.md`): `(become id full)`; `(summon id)`;
  `(split full)`; `(pass)`; aiming `random`; `(use …)` with a revive or a
  scroll; `(luck n)`. Pictures of a boss raising and striking: the pack's
  giant racoon, frog and bamboo have them, too.
- Songs: nobody on a map hears Twinkle, the Bridal Chorus, Mountain King
  or Raindrop yet.
- Cards: the `sudden-death` rule of `(cards …)`: after a draw it goes on,
  each with the cards that are theirs on the board.
- Dice: a level for each person who plays, as wins at cards are kept
  (`Game::wins`), once there's a second; now there's one for all, saved, and
  `(dice-level)` reads it.
- Items: `(kill n)` on a weapon; accessories raising LUK.
- Map scripts: arithmetic (`+ - * /`), `(count item)`, `(trap "…")`, `{id}`
  names from `consts.lisp`, `take-items`.

## Later

- Battle:
  - Non-damaging skills master by uses.
- Map:
  - Pushable blocks on marked tiles, opening a passage from above.
  - An animated flame for torch riddles (see `well.tmx`).

- Stealing: outside Hinoki only some in Shiohama, the shrine and the Burrow
  do anything about it (`(on cast steal …)`).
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

- Cards:
  - Stronger rematches once there are more cards.

- `(picked item)` after a `(take-spell …)` compares the item with the spell's
  number (the picker keeps spells and items in one slot), so it can be
  true by mistake. Nothing checks that now; keep them apart if needed.
- Ore: a plot point later (it makes elemental scrolls; an empire wants it).
- `just balance` plays fights and shops: cooking, planting and mastering
  aren't in it.
- Vibration on the console: a small motor for `AudioEvent::buzz`.

- Skills that raise the chance of rare drops like the Seed.

- Test on the hardware: display rotation and colour inversion.
- Send frames to the display with DMA, so drawing and sending overlap.
- Test sound on the hardware: volume, pops when starting, buffer size.
- Volume setting in the menu.
