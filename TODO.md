# TODO

## Important

- Items usable on the field, not only in scripts' `(use …)`: e.g. a scroll
  on a bush, with the spell's animation playing there (the garden's bushes
  just vanish now).

- Test saving on the hardware: that erasing a flash sector only blips the
  sound.

## Later

- Skills, shelved while the design settles (talked over, nothing built):
  - Scrolls go into weapon slots; weaker weapons have more slots (e.g.
    ninjaku 2, katana 1, big sword 0). Battles won add their EXP to each
    socketed scroll; once it reaches the spell's `learn`, the character
    knows it for good and the scroll is absorbed, freeing the slot.
  - A spell has only its learned numbers, `(spell fire (power 40) (mp 6)
    (learn 150))`; while learning, with progress p from 0 to 1: MP ×
    (2 − p), power × (½ + ½p), success 40% + 60% × p (constants in one
    place). Fails use the MP and the turn: "The spell fizzles!".
  - Swapping a weapon with scrolls in it asks first (No to begin with):
    they go back to the bag, unlearned.
  - Affinity: a value per element, −50..+50, per character in
    `party.lisp`; learning speed (100 + a)%, spell power (100 + a/2)%, not
    the success chance. Learning a spell adds +10 to its element and −10 to
    the opposite (fire/ice, thunder/rock). The status screen shows one icon,
    the highest (both on a tie, none if nothing is above 0), the element
    scroll's icon.
  - Battle commands: Attack, Skill, Defend, Use; Skill only once something
    is learned or socketed. Learning ones are grey with a thin bar under
    them; no success % shown.
  - Non-elemental tech scrolls with the plain scroll icon, usable once as
    items too: Steal, Quick Hit, Scan, Cover. They don't move affinity.
  - Open: how to reach the slots, (A) a window on the weapon with its
    slots on top and weapons to swap to below, or (B) the status screen's
    gear list scrolling with the slots as rows; learned skills outside
    battle will get a screen of their own later.

- Waiting for "chickens and friends go": chickens fed worms leave an egg
  by the next morning (overnight like the garden); villager errands (3
  carrots for Ben's wife, a stew for the fisherman…) for gold, a card or a
  rare seed.

- Cards (waiting for "card improvements go"): `unique` cards in
  `cards.lisp` (Guard, Master, Elder, Mom, Rin, Cyclops) that opponents
  leave out of their hand once the player owns one, unless they won it
  from the player; silhouettes for cards not found yet in the Cards.
  Later: a collector buying duplicates or trading three for a rare one;
  stronger rematches once there are more cards.

- Garden plots left unused for some nights grow over with weeds again.
- Skills that raise the chance of rare drops like the ? Seed.

- Raw meat for cooking (the unused `Food/Beaf.png`), once some monster can
  drop it naturally: with onigiri, yakitori; with vegetables, a stew.

- Gear only some characters can use (e.g. katanas only for Rin): a list of
  character ids per item in `items.lisp`, greyed out in the party window.
- Gear raising more than one stat, or trading one for another (+ATK −SPD).
- Buying several at once, and a confirmation for expensive things.

- Test on the hardware: display rotation and colour inversion.
- Send frames to the display with DMA, so drawing and sending overlap.
- Tiled terrain brushes for paths and water, so edges are picked while painting.
- A font with Polish letters (embedded-graphics has ISO 8859-2 fonts).
- Flipped and rotated tiles from Tiled.
- Test sound on the hardware: volume, pops when starting, buffer size.
- Volume setting in the menu.
