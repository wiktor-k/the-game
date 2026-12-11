# TODO

## Important

- Test saving on the hardware: that erasing a flash sector only blips the
  sound.

## Next

- Equip tab (Items, Equip, Skills, Status, Save; hidden while empty):
  every piece of gear with slots and its scrolls, freeing the Skills
  tab. Mockup first. The gear picker gets room for the item's
  description, a last warning before equipping something cursed.
- Mirror (ice spell): spells cast at whoever has it, healing too, go
  back at the caster for a couple of rounds.
- Weapons that may kill outright, `n`% (not bosses); failing, a normal
  hit.
- A little randomness: monsters' HP at the start of a battle, damage.
- Script numbers: arithmetic, e.g. `(take-money (- (money) 5))`.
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
- Monster scripting (items 2–6, 18, 31):
  - Per-enemy state: flags and counters, plus its own turn counter, for
    sequences (first this, then that) and phases.
  - Reacting to what hit it: `(on hit fire …)` / `(on cast fire …)`,
    several blocks; a charge interrupted by one element.
  - `(become id)`: replace itself (CT goblin losing its hammer, a counter
    phase that looks different); `(summon id)` / a slime splitting in two.
  - `(use apple)` like the player, with a "who uses what" popup; scrolls
    hit the party.
  - Targets for commands: last attacker, whoever gave it an item, a
    random party member (a racoon fed food heals its giver).
- Script language:
  - `(when …)` guards on `ask` and item-picking arms (compile-time: one
    question per guard combination, bodies shared; cap 3).
  - Formatter; later a VS Code language server (unknown names squiggled,
    item/skill/flag completion).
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
  - Steal (Thief Scroll): a steal list per monster (`monsters.lisp`,
    default its drops), each success removes the item; chance grows with
    learning; mastered by the rarity of what's stolen; Steal★ draws twice
    and keeps the rarer; cheap in MP. A monster that steals adds the item
    to its drops; lost if it flees.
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
  - Luck: missable physical attacks (to discuss with the Status rework).
- Map:
  - Pushable blocks on marked tiles, opening a passage from above.
  - An animated flame for torch riddles (see `well.tmx`).
  - Multi-tile objects are tedious to edit; chest-like containers with
    other open/closed graphics, no flag names or scripts needed.


- Skills, more of them:
  - Non-elemental tech scrolls with the plain scroll icon, usable once as
    items too: Steal ("Grab Scroll"), Quick Hit, Scan, Cover. They don't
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
