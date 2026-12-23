# TODO

## Important

- Test saving on the hardware: that erasing a flash sector only blips the
  sound.

## Ready, waiting for a go

Well defined: each is built once the owner says go.

- Split `game/src/lib.rs` (12k lines; about 8k of them tests), no
  behaviour changed: its five test modules (`tests`, `battle_tests`,
  `level_tests`, `npc_tests`, `item_tests`) into files of their own, and
  `impl Game` into `impl Game` blocks in files by concern (drawing;
  battles and duels; fishing, the flute and songs; the field's A and Y,
  casting, hints; saving and loading; sleep, days and transitions),
  `lib.rs` keeping the struct, setting up and `update`'s dispatch. Every
  later change reads less.
- Animations as data (agreed 2026-12-18 as "shows"; the name's too
  generic, "anims" for now): `anims.lisp`, top-level `(anim name step …)`
  shared by skills and monsters, which name theirs, e.g. `(anim slash)`;
  the build checks the names. Steps: run-to/walk-to a target, lunge,
  pose, an effect at a target, `(hit)` (where the result the engine
  worked out lands; two split it), shake, flash, sound, wait, back. This
  round: plain attacks (the party's and monsters'), spells, scroll
  spells, techniques, their Rust animations removed. Steal and Card,
  healing, Mirror, revives, vanishing, the ambush's smoke and doubles stay
  built in; doubles later, maybe composed of other anims.
- Engine tests on map fixtures: small maps made for the tests, one thing
  each, built once and never changed, for the engine tests still on real
  maps: bridges (going under, those behind going under too, railings),
  the ice slide, fire lighting the dark, music on loading, saving only
  where there are no monsters, the party following in the leader's
  steps, and those on a new game's home (walls, the zoom, the camera
  inside the map, the joystick's scale, Card★ from the menu, losing to
  the load screen, deleting a save).
- Balance, from the playtest of 2026-12-12: stat scrolls were rare, so
  the party's blows barely grew from boss to boss (they drop about three
  times as often now, Kagemaru has 1000 HP and DEF 4); MP ran out (Spring
  Water sold at the shop, 60, and dropped more often). Check it with the
  journeys (`just journeys`): the party's ATK and MP at each boss, wins
  and turns, before and after; tune and report.
- World check: songs' `(on song id …)` sections never run there (tunes'
  do). Run them with the Pan Flute got, the song learnt (its flag) and
  the NPC within `SONG_REACH`; `(on song else …)` with any song learnt.
  Only the miner's Iron Anklet comes from one now.
- Mom's hum (agreed 2026-12-23): a `(hum (notes …))` script command,
  the notes played with the flute's note sounds at a steady beat, the
  script waiting till they're done; no visual hint. At home Mom hums
  `(hum (a right down))` (D B G, the G major chord falling, sol-mi-do)
  on her own, every 8 to 14 seconds, picked at random, no talking needed.
  Played back on the Pan Flute nearby (`(on song (a right down) …)`),
  she says "That tune... your grandfather hummed it, walking me home along
  the river." each time, and hums on: no flag, no item. A test in
  `mom.test.lisp` with `(play (a right down))`.
- Codes (agreed 2026-12-23): `(code "Prompt." ((up up down down left
  right a x) …) … (else …))`, a keypad the player enters a code on with
  the buttons, no flute needed. Codes up to 8 of the directions, A, X and
  Y; the build checks a `(code …)`'s are all as long and none twice. The
  prompt in the text box, above it a row of empty keys as many as a
  code's buttons (only the length shows); each press fills the next with
  its key (`Ui/Input/Keyboard/KeyUp.png`… `KeyA`, `KeyX`, `KeyY`, 13 px;
  an empty one is a key darkened, its letter taken out) and the cursor
  sound. Full, the code's branch runs, or `else`. B closes it at once,
  nothing run. Tests enter one with `(enter (up down a))`. A chest
  object's `code` property ("up down a") locks it: opening asks for the
  code first ("Locked. The code?"), a wrong one "It won't open.". Ben's
  secret Dew Ring chest (`house-ben.tmx`, object 6) gets `code` "up down
  a", and his Scan thought gives it: "My Dew Ring's locked away beside the
  dresser at home. Up, down, A, like hoeing. Safe from the cabbages." The
  keypad to the debug room is the owner's to place, the room too.
- CI checks (agreed 2026-12-23): `.github/workflows/check.yml`, on
  pushes to `main` and on pull requests, beside the Pages workflow: the
  toolchain from `rust-toolchain.toml` plus `wasm32-unknown-unknown`, a
  cargo cache, then `just ci` (as `check`, but `cargo fmt --all --check`
  instead of formatting), `just firmware` and `just web`.
- `just size` (agreed 2026-12-23): builds the firmware and prints its
  flash use (`.text`, `.rodata`, `.data`) and RAM use (`.data`, `.bss`),
  each of what the RP2350 has (16 MB flash, 4 MB with `flash-4m`; 520 KB
  RAM), with `llvm-size` (rustup's `llvm-tools`); and `web.wasm`'s size.
- `just shots` (agreed 2026-12-23): a `shots` binary in `sim` rendering a
  fixed set of scenes to PNGs in `target/shots/`, never committed: the
  title, the menu's tabs and pickers, a dialogue, a battle, fishing, the
  flute, a game of cards. Scenes the public API doesn't reach set up by
  functions behind a `shots` feature of `game`, instead of the temporary
  `pub fn`s; AGENTS.md's Screenshots section to match.
- Record and replay (agreed 2026-12-23): a development tool in the
  simulator and the web version, recording only when asked (`--record
  run.rec` in the simulator; `?record` in the web version's address, a
  download link once stopped). A recording: the save it starts from, or
  a new game, the game's seed, then the buttons each tick, run-length
  coded; anything else the game reads besides buttons too, so a replay
  is the same game. Replaying (`--replay run.rec`, `--to tick`; on the
  web, the file dropped on the page) runs it fast to its end or that
  tick, then hands over the controls: any moment can be gone back to,
  past the three saves.
- Journal (agreed 2026-12-23, mocked up): a menu tab after Status.
  Rows: the icon of the item an entry is about, its title (12 letters at
  most, checked), open ones newest first, done ones at the bottom grey,
  their icons dimmed; the main goal pinned on top, yellow, with a "!".
  Under the list the selected entry's text, two lines at most (checked).
  A on an entry: its details, who gave it and where, taken at build time
  from the script's NPC (its object's name, so some want tidying: Ben's
  is "old man") and its map's name, with the NPC's faceset when its
  sprite has one; B back. Scripts: `(errand id "Title" item "Text.")`,
  `(done id)`, `(goal "Title" "Text.")`; a "New in the journal" note on
  one added. Saved, at the end of the format. First a list of every
  favour and goal in the scripts with draft titles and texts for the
  owner to reword; then the scripts get their lines.
- Stage in the Burrow (agreed 2026-12-23, sketched): painted in the top
  right beside the Mole's counter, where the hatch is now: a plank floor
  (house tileset 18-19, 18), curtains at its sides (22-23, 16-18), two
  banners on the wall behind (24 and 26, 20-21). The hatch and its
  secret hole move to the bottom-right corner, past the owl, as the
  Mole's thought says. A song played standing on it is performed:
  `(on song else …)` runs for a song of the player's own too (the miner
  and his wife, who have one, smile at those as well), `(grade)` the
  notes played graded, a learnt song's too, as a number (D 0 … S 4); and
  new, `(player-on)`, whether the leader stands on the object. A hidden object over the stage tips by
  grade once a day (S 50, A 30, B 15, C 5 gold; `tomorrow:` flags); the
  owl, the axolot and the mouse turn to it and react with a bubble (S
  hearts, A and B smiles, C and D sleepy); the first S, the Kappa gives a
  new Kappa card (stats to fit the set).
- Leaf refuses cursed weapons (agreed 2026-12-23): whoever's Status
  screen shows the leaf icon (`skills::leaning` has `LEAF`, a tie too)
  won't put on a cursed weapon. It stays in the bag and in the pickers,
  not hidden as `(only id)` gear is; picked, the denied sound and a line
  of theirs, one at random from a list in `party.lisp`, their name put
  before it: `(refuses "I don't want this!" "This stinks!")`, "Hana: I
  don't want this!". Without a list (the Hero, he's silent): "Hero
  refuses to equip it." The build checks each line, name and all, fits
  the menu's message. `Stats::use_item` has no dice yet: it needs them
  for the pick. One already worn stays on, even if they turn to leaf
  later. Cursed weapons only, not bad gear. Lines for Hana and Rin are
  drafted for the owner to reword.
- Shiohama, the port town (design agreed 2026-12-23; "Shio" to those
  living there; mocked up: a sketch and a tile mock-up, shared in chat,
  not in the repository). Claude paints it, last: once everything else
  here is done. The plot that ties it in comes later; the town is built
  without it. First, before any painting, a draft for the owner to
  reword: who lives in each house and what they say, the shops' stock
  and prices, the dishes, the cards and the enemies. In painting:
  forest all around the town, and trees, bushes and flowers filling the
  gaps between houses, a step clear of streets and doors (no bare grass
  left); houses joined, wall to wall, some opening
  into each other inside, so they don't all look alike; every
  multi-tile thing whole, none cut in half (the first mock-up has some)
  nor grown over by the forest, and stone stairs, not the pack's snowy
  ones (the last mock-up has both).
  - Map: 60×60 tiles; north the gate to the overworld, south the sea. An
    upper town on a cliff whose edge wanders, a lower town at the water.
    Between them a band of stone cliffs three tiles tall, stepping up and
    down: broad stairs where the road comes down, narrower ones west and
    east, a ladder in a quiet corner, and a cave mouth halfway along, a
    smugglers' passage under the upper town coming out by the warehouses
    (second mock-up). Houses packed unevenly, crooked
    alleys, no grid. Music "31 - Sunny"; the ship "39 - Boat"; the sea
    cave "18 - Aquatic". Overworld: the village's spot becomes forest, no
    way in; the two houses and the pier in the south are Shiohama, walked
    near, entered.
  - Places, as numbered in the last mock-up: 1 the gate (a guard, Daichi,
    Samurai); 2 the inn Nami-ya (Sachi, Woman: a bed, a save); 3 the
    plaza and fountain (children, Mio and Ren, Child and Boy); 4 the frog
    statue on its own square (the plot around it to tweak); 5 the
    harbourmaster, Kenji (Noble): the ship doesn't sail yet; 6 the packed
    houses, a path over the rooftops (level 1) to a chest; 7 the market
    street: the fishmonger Nori (Villager2: fish, shrimp, calamari), the
    spice seller Kiku (Woman: new things to cook with Mom), a card trader
    Shun (Villager4); 8 the tavern Kamome: Gen behind the counter
    (OldMan2), Old Isao (OldMan3, a Parrot by him); 9 the warehouses, one
    behind a keypad; 10 the shipyard, Taku (Villager5), a hull in dry
    dock, a crane; 11 the canal and its bridges; 12 the piers, fished
    from (fish 50, shrimp 25, calamari 15, octopus 8, fish-card 2); 13 the
    Hayate at the long pier, Captain Mizuki (NinjaWater), its deck and a
    cabin; 14 the lighthouse Misaki on the breakwater, its keeper Tomoe
    (OldWoman); 15 the smugglers' passage in the cliff; 16 the ladder; 17
    the sea cave behind the beach (octopuses, molluscs). Cats about (Cat,
    CatOrange). The Refiner's workshop (`(refine)`, see Bad gear): the two
    kilns side by side between the plaza and the frog's square.
  - Every house lived in, with rooms inside, by people with lives, gossip
    and customs of their own, no fillers; small things too, a grandma
    complaining about the kids. Counting joined houses as one, the last
    mock-up has 19 buildings: the inn, the tavern, the harbourmaster's,
    the warehouses, the Refiner's and 14 homes. Agreed: no music on the
    piers, it calls the wind (play the flute there and people react); the
    day's first catch goes to the frog; everyone blames someone else for
    the missing fish (the cats, a ghost, a light in the cliff), which
    together lead to the smugglers' passage.
  - Reached by the Gold Cup to Grod and over the overworld, for now; the
    owner has another idea for later. The Silver Cup at its frog goes to
    the village, as at any frog.
  - New minor enemies in the passage and the sea cave, no boss.
  - Shops: the fish, spices for new dishes with Mom, a row of sea cards.
    The Iron Anklet and the Brawl Band are enough for the Refiner now.
  - Limits, checked 2026-12-23. NPCs: 40 a map (`MAX_NPCS`, in `lib.rs`
    and `build.rs`), chests, plots and signs among them, the village at
    36; raise it to 80: 92 bytes each, so 4 KB more RAM with a map of
    60×60, of the 352 KB the firmware leaves for the stack. How fast the
    console updates that many is to be tried on it. Saves: the fullest
    takes 3073 bytes of 4096, a flag 4, so some 250 flags more.

## Next

- Fishing: a better rod, when there is one, replaces the old (only the
  best kept), stats on it from `items.lisp`.

- A song of the player's own on the flute is graded (`melody.rs`), only
  logged: what a grade does is still to decide.

- World check (`game/src/world.rs`): hints for rules in Rust code, in
  `world.lisp` next to the allows, when one's needed. Journeys
  (`game/src/bench.rs`): monsters coming back after a night, wanderers'
  groups, scale shops, before/after comparisons.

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
    MP); Prayer Beads suppress a curse without lifting it; dark against
    leaf drawn out further than leaf refusing cursed weapons (see Ready),
    maybe no leaf spells for whoever wears a dark scroll.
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
