# TODO

## Important

- Items usable on the field, not only in scripts' `(use …)`: e.g. a scroll
  on a bush, with the spell's animation playing there (the garden's bushes
  just vanish now).

- Test saving on the hardware: that erasing a flash sector only blips the
  sound.

## Later

- Skills, shelved while the design settles (talked over, nothing built):
  - Scrolls go into weapon slots (which weapons have how many: below).
    Battles won add their EXP to each
    socketed scroll; once it reaches the spell's `learn`, the character
    knows it for good and the scroll is absorbed, freeing the slot.
  - A spell has only its learned numbers, `(spell fire (power 40) (mp 6)
    (learn 150))`; while learning, with progress p from 0 to 1: MP ×
    (2 − p), power × (½ + ½p), success 40% + 60% × p (constants in one
    place). Fails use the MP and the turn: "The spell fizzles!".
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
  - The Skills tab (mocked up, agreed): after Status, shown only once
    someone has a learned skill, or a weapon with slots and a scroll to put
    in. It lists only those characters; up and down switch them as on
    Status. First line name, MP, page; the sprite on the right; the weapon
    (not selectable) with a dot per slot after its name (filled: a
    scroll in it), its slots under it on a line from its icon; a divider;
    the skills, yellow when usable here (healing, only once learnt), grey
    with a bar while learning. "Weapon slot #1" when there are two.
  - Slots: Ninjaku, Katana, Big Sword none; Dojo Blade and a Sword in the
    mine one; a weak staff in the forest two (name 8 letters at most).
  - Dialogs: the cancelling choice last, picked to begin with, and B picks
    it. Changing a scroll not learnt yet asks first ("Changing the scroll
    resets its progress. Are you sure?"); then the picker, where backing
    out keeps the scroll and picking the same kind does nothing. A scroll
    whose skill is learnt can go in a slot: it does nothing, comes out
    freely and is never used up.
  - Changing a weapon with scrolls not learnt asks before the weapon
    picker, in Status and in Items: "Scrolls will lose their progress:",
    each with its icon and bar, Continue / Cancel.
  - After a battle: "Hero learnt Fire!", then "The scroll crumbles away."
  - Icons in their own pixels: the middle 12×12 instead of shrunk.
  - Tabs that don't fit: the next one shown faded and cut off.
  - Names: scrolls 11 letters at most (Steal's is "Grab Scroll").
  - Ideas for later skills: a chance to turn a monster into its card; a
    30% critical; a slash through a line of monsters, or a cyclone hitting
    all. And a debug screen to get any skill and try it.
  - Another way to grow instead of EXP and levels (EXP is off for now, and
    the game was better for it: food and planning matter): scrolls that
    teach stat gains for good ("Wall Scroll": DEF +5) and are used up like
    the others. With two slots each gets 75% of the points, but two of the
    same scroll learn faster (150%). Passive scrolls that work only while
    socketed (max HP +20%), never learnt. Weapons with bad scrolls that
    can't be taken out the usual way, like FFX's celestial weapons.

- Cards:
  - A collector, a snake in a hidden room under a bush in the forest that
    a fire scroll burns away, a ladder down: the party takes battle poses,
    the snake calms them, it's friendly. It takes cards for items by their
    summed strength (5 to 45), with the hand picker (other music) showing
    the sum; asks them not to tell anyone on the way out. Unique cards
    given to it can be won back from their owners. It could give the zero
    card.
  - A zero card: a rock, half red half blue, strength 0, no arrows; never
    attacks, can't be taken or won. For risky play.
  - The bear back every day, no chest: honey used on it ends the battle
    and starts a surprise game of cards where its card can be won.
  - Stronger rematches once there are more cards.

- Ore: a plot point later (it makes elemental scrolls; an empire wants it).
- Cloud shadows drifting over the village and the forest.
- Y in shops shows the equip preview; the same in Items, or Y opens a
  bigger popup with the details and the preview in both (to decide).
- Items: on the empty last line for gear, the party in tiny sprites with
  a green up, grey equals or red down arrow each.
- A simulator for balance: plays the game (prices, cooking, planting,
  EXP or not) to show what a change does; records playthroughs to look at.
- Vibration (the web's `navigator.vibrate`, Android only; a motor on the
  console), e.g. for the rock scroll.
- Try a Waveshare 1.5" OLED (SSD1351, 128×128) on a Raspberry Pi 400.

- Garden plots left unused for some nights grow over with weeds again.
- Skills that raise the chance of rare drops like the ? Seed.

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
