# TODO

## Important

- **Save to flash**: flags, inventory, stats, current map and position, in a
  reserved sector at the end of the 4 MB flash. Needs a version number, and
  item and flag numbers that stay stable when `items.lisp` or scripts change
  (e.g. store names or hashes instead of positions).

## Later

- Test on the hardware: display rotation and colour inversion.
- Send frames to the display with DMA, so drawing and sending overlap.
- Tiled terrain brushes for paths and water, so edges are picked while painting.
- Combat, so level, EXP, attack, defence and gold do something.
- Party members following the player on the map, like in Chrono Trigger.
- A font with Polish letters (embedded-graphics has ISO 8859-2 fonts).
- Flipped and rotated tiles from Tiled.
- Test sound on the hardware: volume, pops when starting, buffer size.
- Volume setting in the menu.
