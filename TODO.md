# TODO

## Important

- Test saving on the hardware: that erasing a flash sector only blips the
  sound.

## Next

- The gear picker gets room for the item's description, a last warning
  before equipping something cursed.
- Bad and cursed gear (designed 2026-12-05):
  - Scrolls burned into gear: filled dots in the description, shown only
    while worn; A on one says it won't come out. Descriptions warn: plain
    for good gear, a subtle hint for bad, menacing for cursed.
  - Bad scrolls (Leak: ice, battle only, 1 in 3 at the wearer's turn loses
    1 MP, white "1 MP" popup) unlearn while worn: reverse bar (black fills
    from the left, numbers count down, "Unlearning"), full AP, no 75%
    share. Taking it off midway warns like a begun slot. A clean piece is
    its own item kind: `(awakens id)`.
  - Refiner NPC: a selector of gear with burned scrolls; splits bad gear
    into its scrolls ("still looks nasty…"); won't touch dark scrolls.
  - Lotus Charm (accessory, one slot): takes a bad scroll, unlearns it
    (penalty applies), then it cracks into the clean scroll (`(cleans
    sap-scroll)`): Leak → Sap (party Sap: 0 MP). Bad scrolls don't fit
    weapon slots, good ones don't fit the charm.
  - Cursed gear: a dark scroll (black orb, sticky): can't be unequipped,
    jingle and message on equip. Lifted at the frog (see item 40 below).
    No AP: the piece gets no AP, so it never wears off by itself. Optional
    later: Saint's Ashes (steal-only, from the Skull) purify into an
    awakened form (Night Fang → Dawn Fang: techs at half MP); Prayer
    Beads suppress a curse without lifting it.
  - Night Fang (Rin's sword, 2 slots): Blood Scroll (dark, techs cost
    double their MP as HP), locked; no leaf scrolls in the other slot,
    maybe no leaf spells for the wearer. A second dark scroll to check the
    mechanics: Bane/Recoil Scroll, 1/8 of the damage dealt back to the
    wielder. Dark scrolls configurable in `items.lisp`. Lifting: offer a
    revive herb (rename it to a real plant, e.g. Ginseng) to the frog,
    removing every cursed weapon from everyone; the frog greets with a
    remark about the curse instead; with nothing cursed it says so.
  - Brawl Band (bad accessory): Fury (ATK +3) and Leak burned in.
  - Debug room behind a rock-breakable wall in the village (`here:`
    flag): two Brawl Bands, the Night Fang, a Lotus Charm, Triple AP and
    triple-mastering accessories (plain properties, not refinable), the
    refiner.
- Monster scripting (items 2–6, 18, 31), decided 2026-12-11:
  - Per-monster flags, `self:charging` (as `here:` on maps), and `(turn)`,
    its turn number: `(when (= (turn) 3) …)`. Counters later.
  - Reacting to what hit it: `(on hit …)` plain hits, `(on cast fire …)`
    the party's spells, several blocks. A charge is a flag and a message,
    broken by e.g. `(on cast ice (clear self:charging) (say "…"))`; a
    charging look (glow) later.
  - `(become id)`: replace itself, keeping its share of HP (a flag for
    full HP); `(summon id)` and splitting, next to it, up to 4 monsters; a
    split shares its HP (each half), configurable likewise. A changed
    appearance (a counter phase that looks different) later.
  - `(use apple)` like the player, with a "who uses what" popup; scrolls
    hit the party. Unlimited, as in JRPGs; later maybe a stock,
    `(carries apple 2)`, that Steal takes from.
  - Targets: an optional last word on actions, `(attack last)` (last
    attacker), `(heal giver)` (whoever gave it an item: a racoon fed food
    heals its giver), `(fire 30 random)`; the default as now.
- Script language:
  - A language server (`lsp-server`) and a small VS Code extension to
    start it: errors as you type (unknown names squiggled), formatting,
    item/skill/flag completion.
  - Docs to `script/README.md`, RFC style: variants (map, battle), a
    dry `## \`command\`` section each, with real examples.
  - `(button interact)` in text: the key's glyph (A in an inverse circle
    on the console, the key on web/sim; the assets have key graphics).
- README split into short technical sub-READMEs (firmware setup, maps…).
- Skills as scripts: animation, sounds and when each number pops (4 hits
  of 70%), shared by monsters and the party so techs move both ways.

## Later

- Battle:
  - First strike: touching a monster from behind (or A next to it) hits
    it before the battle screen, stronger, crits and overkill apply;
    Y next to it opens the skills menu (time stops) with it as a target.
    Not on bosses. A kill shows only the spoils line.
  - Card (Card Scroll): turns a monster into its card if available,
    chance inverse to its HP left (and learning progress); no AP or
    spoils; not bosses; popup with the card. Card★ (rank 2, 1 MP) turns
    cards into items, in battle too; unique cards warn first.
  - Scan: a monster's HP, element and drops; on people, their thoughts
    (`(on read …)`, a thought-bubble window); Scan★ scans every foe.
    Reveal (Scan★ on the map): a grayscale circle around the player for a
    few seconds; secret chests drawn over a solid object (pot, bush) and
    openable only then; secret entrances active only then (and only when
    stepped onto). Hint them with landmarks (a ring of stones).
    Non-damaging skills master by uses.
  - Timed hits (Mario RPG): one window per skill, A as it lands; stacks
    with crits and overkill; a small word and a sound.
  - Mimic chests; weak roaming monsters fleeing from a strong party.
- Map:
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
- A font with Polish letters (embedded-graphics has ISO 8859-2 fonts).
- Flipped and rotated tiles from Tiled.
- Test sound on the hardware: volume, pops when starting, buffer size.
- Volume setting in the menu.
