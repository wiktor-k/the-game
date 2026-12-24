# TODO

## Important

- Test saving on the hardware: that erasing a flash sector only blips the
  sound.
- Try Shiohama on the hardware: 60×60 tiles and the most NPCs of any map
  (`MAX_NPCS` is 80 now), whether it still runs at full speed.

## Ready, waiting for a go

Well defined: each is built once the owner says go. None now.

## Next

- Fishing: a better rod, when there is one, replaces the old (only the
  best kept), stats on it from `items.lisp`.

- Tsukishiro, where the goal points after the shrine: the Hayate sailing
  there (wind and papers: `mizuki.lisp`, `kenji.lisp`), the town, the
  master (`black-hall.tmx` is his). The shrine mended step by step, by
  flags on `shrine.tmx`, its lotus door opened.
- Tsukishiro's judge, who reads out what was taken on the way, as the
  stone frog hints at (`frog.lisp`): `elder-jar`, `shop-basket`,
  `tent-apples`, `dojo-jar`, `ben-cabbage`.
- The lines of the trail, the shrine, Tetsu and the master are drafts.

- Saves, for later: room for some 220 more flags is left in a
  save's 4096 bytes (`everything_fits` in `save.rs` fails 200 short of
  full). Then two flash sectors a save, or 2-byte hashes for names, the
  build failing on two that clash.

- World check (`game/src/world.rs`): hints for rules in Rust code, in
  `world.lisp` next to the allows, when one's needed. Journeys
  (`game/src/bench.rs`): monsters coming back after a night, wanderers'
  groups, scale shops.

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
- Script language:
  - `(button interact)` in text: the key's glyph (A in an inverse circle
    on the console, the key on web/sim; the assets have key graphics).
- Animations, later (`anims.lisp`): hits of so many in a hundred each (4
  of 70%); the smoke of an ambush and of a smoke bomb, still in
  `battle.rs`.
- Still in the code, to be data if there's a reason: which status each
  element leaves (`battle/statuses.rs`), how long statuses and boosts last, the
  Pan Flute's grading (`melody.rs`), what burns or breaks a garden bush.

## Available, not used yet

What the game can do that no map or list uses yet, to use where it fits:

- Monsters (see `script/README.md`): `(become id)` and `(become id full)`
  (the two-phase monster, for the next map); `(summon id)`; `(split
  full)`; `(pass)` and `(on cast element …)`, as in a charge that ice
  breaks; aiming `last` and `random`; `(use …)` with a revive or a
  scroll, and `(cast scroll)`; `(luck n)`.
- Songs: nobody on a map hears Twinkle, the Bridal Chorus, Mountain King
  or Raindrop yet.
- Cards: the `sudden-death` rule of `(cards …)`: after a draw it goes on,
  each with the cards that are theirs on the board.
- Cards: a card past `MAX_CARDS` (250) is lost, with a trap; a better
  way, like offering to give one away.
- Items: `(kill n)` on a weapon; accessories raising LUK.
- Map scripts: arithmetic (`+ - * /`), `(count item)`, `(trap "…")`, `{id}`
  names from `consts.lisp`, `take-items`.

## Later

- Engine tests apart from the content: some still play the real game
  (Rin gone from the dojo's first frame, the frog saving, the ambush
  leading to its spot, each village water's own catch, no sneaking past
  the rubble, a new game's good morning).

- Battle:
  - Non-damaging skills master by uses.
  - Timed hits (Mario RPG): one window per skill, A as it lands (a
    first strike's too); stacks
    with crits and overkill; a small word and a sound.
  - Mimic chests; weak roaming monsters fleeing from a strong party.
- Map:
  - Sounds louder near their source, for a waterfall location: an ambient
    loop whose volume follows the player's distance to a marked area.
  - Pushable blocks on marked tiles, opening a passage from above.
  - An animated flame for torch riddles (see `well.tmx`).

- Skills, more of them:
  - Non-elemental tech scrolls with the plain scroll icon, usable once as
    items too: Quick Hit, Scan, Cover (the Thief Scroll too). They don't
    move affinity.
  - Double techs of two techniques (with an element they're built).
  - A debug screen to get any skill and try it.

- Cards:
  - Stronger rematches once there are more cards.

- A small pond in the middle of the forest, with a tiny island holding the
  Bo Staff's chest; on one side the water is a single tile wide, for Ice to
  freeze and cross.
- `(picked item)` after a `(take-spell …)` compares the item with the spell's
  number (the picker keeps spells and items in one slot), so it can be
  true by mistake. Nothing checks that now; keep them apart if needed.
- Ore: a plot point later (it makes elemental scrolls; an empire wants it).
- `just balance` plays fights and shops: cooking, planting, mastering and
  Call aren't in it.
- Vibration on the console: a small motor for `AudioEvent::buzz`.

- Skills that raise the chance of rare drops like the ? Seed.

- Test on the hardware: display rotation and colour inversion.
- Send frames to the display with DMA, so drawing and sending overlap.
- Tiled terrain brushes for paths and water, so edges are picked while painting.
- Flipped and rotated tiles from Tiled.
- Test sound on the hardware: volume, pops when starting, buffer size.
- Volume setting in the menu.
