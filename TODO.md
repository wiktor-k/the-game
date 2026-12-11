# TODO

## Important

- Test saving on the hardware: that erasing a flash sector only blips the
  sound.

## Next

- Bad gear (designed 2026-12-05; burned scrolls and cursed gear are done):
  - Descriptions warn: plain for good gear, a subtle hint for bad.
  - Good gear, the rest: Mind and Life (max MP and HP) burned into
    accessories; good scrolls burned into weapons (lent like an
    accessory's; spells and techniques castable while worn).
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
  - Cursed gear, later: Saint's Ashes (steal-only, from the Skull) purify
    into an awakened form (Night Fang → Dawn Fang: techs at half MP);
    Prayer Beads suppress a curse without lifting it; the conflict
    between dark and leaf drawn out (maybe no leaf spells for whoever
    wears a dark scroll).
  - Brawl Band (bad accessory): Fury (ATK +3) and Leak burned in.
  - Debug room behind a rock-breakable wall in the village (`here:`
    flag): two Brawl Bands, the Night Fang, a Lotus Charm, Triple AP and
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
- Items: the Glass Scroll (Mirror), the Card Scroll, the Night Fang and
  the Thorn Blade, not placed; `(kill n)` on a weapon; accessories raising LUK.
- Map scripts: arithmetic (`+ - * /`), `(count item)`, `(trap "…")`, `{id}`
  names from `consts.lisp`, `take-items`.

## Later

- Battle:
  - First strike: touching a monster from behind (or A next to it) hits
    it before the battle screen, stronger, crits and overkill apply;
    Y next to it opens the skills menu (time stops) with it as a target.
    Not on bosses. A kill shows only the spoils line.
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
