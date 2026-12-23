# TODO

## Important

- Test saving on the hardware: that erasing a flash sector only blips the
  sound.

## Next

- Tests to Lisp (agreed 2026-12-18, all of them 2026-12-23, started): 76
  Rust tests in `game/src/lib.rs` still play the real maps. Some need
  more of the test language first: a condition for what's worn, for a
  shop, menu, fight or game of cards being up, `said` inside `or`; the
  statue's 300 rubs and the battles' numbers stay Rust tests of
  mechanics, on maps made in the test. Content ones go to the NPC's
  `.lisp` file as `(test …)`, its script moved out of the map
  (a `script` file property); mechanics ones (bridges, railings,
  doorways, followers, wanderers, music on load, saving, battle rules)
  onto maps made in the test, like `arena`. Notes from the first ones: `walk-to`, not `at`, for
  scripts drawn with tiles (`at` stands a tile off, out of reach); `said`
  sees nothing after another `expect`, so put it first; names with spaces
  can't be targeted, use tiles; there's no condition yet for a shop, a menu
  or a game of cards being up (`(has-card c)` covers the Cards).
- Scan★ in battles (asked 2026-12-22, to clarify): cast, the same wave
  and grey as on the map; 1 MP a turn of the caster's while it lasts, 0
  to dispel, gone when they're out of MP; an attack on the caster breaks
  it 1 time in 5, with a line. Bosses (Kagemaru) get a weak point seen
  only through it: a small monster in colour in the middle, doing
  nothing; a blow to it does 5× to the boss. Open: does the weak point
  have HP of its own and can sweeps reach it; is it a monster in
  `monsters.lisp` named by the boss, `(weak-point id)`; where's the
  circle's centre in battle (the caster? the middle?); what does it mean
  for the Scan command, which shows a monster's numbers?
- Constants in a script (asked 2026-12-22, to clarify): a top-level
  `(const id "text")` in an NPC's file, for that file only, used as `{id}`
  in its text and its tests, e.g. `(expect (said "{greeting}"))`, so a
  line's written once. Inlay hints, maybe: a `{id}`'s text after it, and
  what a bare word is (flag, item, const…).
- The dark mine (asked 2026-12-22, to clarify): the mine's maps dark,
  torches lighting a circle around them (flickering), Fire on the map a
  lantern: a circle of light round the party till the map changes, MP
  paid once. Torches placed so Fire isn't needed on the first level.
  Open: which maps (cave, cave2, cave3); how dark (black, or dim); the
  torches as objects the owner places, or proposed; the radius; battles
  in the dark; Y with Fire and nothing ahead in the dark casts the light?
  On the RP2350 the light is a per-pixel distance to a few lights, cheap.
- Shows (agreed 2026-12-18, not started): `shows.lisp`, top-level
  `(show name step …)` shared by skills and monsters, which name theirs,
  e.g. `(show slash)`; the build checks the names. Steps: run-to/walk-to a
  target, lunge, pose, an effect at a target, `(hit)` (where the result the
  engine worked out lands; two split it), shake, flash, sound, wait, back.
  This round: plain attacks (the party's and monsters'), spells, scroll
  spells, techniques, their Rust animations removed. Steal and Card,
  healing, Mirror, revives, vanishing, the ambush's smoke and doubles stay
  built in; doubles later, maybe composed of other shows.
- A card game simulator (asked 2026-12-19): bots playing hands against
  each opponent as their window and bonus grow with wins, to tune decks,
  skills, `WINS_A_CARD` and `WINS_A_STEP`.
- World check (`game/src/world.rs`): hints for rules in Rust code, in
  `world.lisp` next to the allows, when one's needed. Journeys
  (`game/src/bench.rs`): monsters coming back after a night, wanderers'
  groups, scale shops, before/after comparisons.
- Playtest (2026-12-12): stat scrolls were rare, so the party's blows
  barely grew from boss to boss: they drop about three times as often now,
  Kagemaru has 1000 HP and DEF 4. MP ran out: Spring Water sold at the shop
  (60) and dropped more often. To check with the gameplay simulator.

- Bad gear (designed 2026-12-05; burned scrolls and cursed gear are done):
  - Descriptions warn: plain for good gear, a subtle hint for bad.
  - Good gear, the rest: Mind and Life (max MP and HP) burned into
    accessories.
  - Ideas, later: weapons teach, armor guards, accessories change you.
    Burned spells in accessories give a passive (Care: Regen, Mirror:
    auto-Reflect, Scan: foes' HP bars), not stacking. Weapons may lend
    a burned spell or technique (signature moves); one burned and one
    socketed of the same: cast in full now, learnt at its own pace.
    Customizing via recipes at an NPC (Plain Ring, no slots, + Care
    Scroll: Regen Ring); open accessory slots late in the game. Slotted
    armor: an element scroll halves that element's damage, two of it
    make it none and then absorb it, more the higher the wearer's
    affinity; techniques counter, Steal snatches when hit.
  - Agreed 2026-12-12, built; to place: the bad gear (chests, rare
    drops) and the Refiner NPC, `(refine)`:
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
    MP); Prayer Beads suppress a curse without lifting it; the conflict
    between dark and leaf drawn out (maybe no leaf spells for whoever
    wears a dark scroll).
  - Debug room behind a rock-breakable wall in the village (`here:`
    flag): bad gear, the Night Fang, a Lotus Charm, Triple AP and
    triple-mastering accessories (plain properties, not refinable), the
    refiner.
- Monster scripting, later: counters; a charging look (glow); a changed
  appearance for a phase without another kind; maybe a stock of what a
  monster uses, `(carries apple 2)`, that Steal takes from.
- Script language:
  - A language server (`lsp-server`) and a small VS Code extension to
    start it: errors as you type (unknown names squiggled), formatting,
    item/skill/flag completion.
  - `(button interact)` in text: the key's glyph (A in an inverse circle
    on the console, the key on web/sim; the assets have key graphics).
- Skills as scripts: animation, sounds and when each number pops (4 hits
  of 70%), shared by monsters and the party so techs move both ways.

## Available, not used yet

What the game can do that no map or list uses yet, to use where it fits:

- Monsters (see `script/README.md`): `(become id)` and `(become id full)`
  (the two-phase monster, for the next map); `(summon id)`; `(split
  full)`; `self:` flags, `(turn)`, `(pass)` and `(on cast element …)`, as
  in a charge that ice breaks; aiming `last` and `random`; `(use …)` with
  a revive or a scroll, and `(cast scroll)`; a monster's `(steal)`, and
  `(steal item n)` lists; `(luck n)`.
- Songs: Ode to Joy, Twinkle and the Bridal Chorus do something only in
  battle; on the map, only what NPCs make of them.
- Cards: a card past `MAX_CARDS` (250) is lost, with a trap; a better
  way, like offering to give one away.
- Items: `(kill n)` on a weapon; accessories raising LUK.
- Map scripts: arithmetic (`+ - * /`), `(count item)`, `(trap "…")`, `{id}`
  names from `consts.lisp`, `take-items`.

## Later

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
  - Overworld: the village has no way out to it yet (entering the village
    from it lands by the frog); the port town has no map behind it.


- Skills, more of them:
  - Non-elemental tech scrolls with the plain scroll icon, usable once as
    items too: Quick Hit, Scan, Cover (the Thief Scroll too). They don't
    move affinity.
  - Double techs, as in Chrono Trigger: a tech combined with an element
    (doing the same, elementally) or with the other hero's tech.
  - Passive scrolls that work only while socketed (max HP +20%), never
    learnt.
  - A debug screen to get any skill and try it.
  - Tend, Care for the whole party: 20 HP each, 8 MP, learnt in 200 AP;
    a rarer scroll, dropped by tougher monsters. In battle and the menu,
    no one to choose: arrows over everyone, as for an item that heals all.
    On the field, Tend could ripen every garden plot.

- Cards:
  - Stronger rematches once there are more cards.

- A small pond in the middle of the forest, with a tiny island holding the
  Bo Staff's chest; on one side the water is a single tile wide, for Ice to
  freeze and cross.
- `(picked item)` after a `(take-spell …)` compares the item with the spell's
  number (the picker keeps spells and items in one slot), so it can be
  true by mistake. Nothing checks that now; keep them apart if needed.
- Ore: a plot point later (it makes elemental scrolls; an empire wants it).
- A simulator for balance: plays the game (prices, cooking, planting,
  AP, battles: spell, technique and mastery numbers) to show what a change
  does; records playthroughs to look at.
- Vibration on the console: a small motor for `AudioEvent::buzz`.

- Skills that raise the chance of rare drops like the ? Seed.

- Gear only some characters can use (e.g. katanas only for Rin): a list of
  character ids per item in `items.lisp`, greyed out in the party window.

- Test on the hardware: display rotation and colour inversion.
- Send frames to the display with DMA, so drawing and sending overlap.
- Tiled terrain brushes for paths and water, so edges are picked while painting.
- Flipped and rotated tiles from Tiled.
- Test sound on the hardware: volume, pops when starting, buffer size.
- Volume setting in the menu.
