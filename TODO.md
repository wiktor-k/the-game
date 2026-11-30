# TODO

## Important

- Items usable on the field, not only in scripts' `(use …)`: e.g. a scroll
  on a bush, with the spell's animation playing there (the garden's bushes
  just vanish now).

- Test saving on the hardware: that erasing a flash sector only blips the
  sound.

## Later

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
