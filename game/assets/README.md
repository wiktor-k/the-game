# Assets

Two folders with the same layout. The build looks for a path in
`starcube/` first and falls back to `ninja-adventure/`, so a file in
`starcube/` adds to the pack or stands in for one of its files. Only
what the game names ends up in the builds.

## `ninja-adventure/`

The [Ninja Adventure asset pack](https://pixel-boy.itch.io/ninja-adventure-asset-pack)
by Pixel-boy and AAA, released under CC0 (see `ninja-adventure/LICENSE.txt`
and `ninja-adventure/README.md`), as it comes, nothing changed or added:
Update #9 (December 2026). To update it, replace the folder with the new
pack's; the build names any picture the game uses that's gone. Then
`just terrains`: it writes Tiled's terrain brushes into the tilesets
again, or says which ground moved, went or is new.

## `starcube/`

Drawn or changed for this game, in the pack's style:

- `Items/Gear/Armor.png`, `Boot.png`, `Ring.png` and `Charm.png`,
  `Items/WeaponCharacter/Stick/Staff.png`, `Items/Object/Card.png`
  and `Cards.png`, `Actor/Character/Slime2`, `Actor/Monster/GoldTurnip`,
  `Items/Food/Cabbage.png`, `QuestionSeed.png`, `Okonomiyaki.png`,
  `Stew.png` and `Worms.png`.
- Recoloured from the pack's: `Items/Food/GoldTurnip.png`, the gold dishes,
  `GoldenEgg.png` and `MeatStew.png`, `Items/Object/Cookbook.png`, and
  `Actor/Monster/GoldSlime`.
- `Backgrounds/Garden` and `Ui/Boost`: cut out of `Ui/Skill Icon` and
  `Items/Resource/feather.png`; `Garden/Weeds.png` out of
  `TilesetNature.png`.
- `Items/Resource/Ore.png`: `Rock.png` with specks.
- `Ui/Emote/Music.png`: the pack's bubble with a note in it.
- `Items/Treasure/Scale.png`: drawn for the snake's Scales.
- `Backgrounds/Tilesets/TilesetWaterForest.png`: the water in a meadow of
  `TilesetWater.png`, its banks in the green of the forest's grass.
- `Backgrounds/Tilesets/TilesetOverworld.png`: four houses of the pack's
  `TilesetHouse.png`, the sushi place, the stone one, the one with a
  chimney and the steep wooden one, cut down to two tiles by two, for the
  overworld.
- `Backgrounds/Tilesets/TilesetDeep.png`: drawn, deep water out at sea and
  its edge to `TilesetWater.png`'s, by corners; `Water Ripples` recoloured.
  The edge's light water is a shade off the pack's, so that it doesn't
  freeze either: nobody's to stand half over the deep.
- `Backgrounds/Tilesets/TilesetWorld.png`: for the lands over the sea. The
  pack's: the coast of `TilesetWater.png` in snow and in ash, lava for water,
  and out of its map of a world, two and three times as big, the castle, the
  volcano, the skull and the mushroom house. `Hayate` in black. Drawn: the
  pyramids, the step temple, the whirlpool and the smoke.
- `Items/Object/StarQube.png`: drawn, a blue glass cube with a yellow star
  inside, the game's emblem in small.
- `Backgrounds/Animated/Campfire`: put together from the camp tileset's
  fire pit, `FX/Particle/Fire.png` and `FX/Smoke/Smoke`.
- `Items/Projectile/Bomb.png`: the pack's, changed.
- `Items/Object/ScrollWritten.png`: `ScrollEmpty.png` with lines of
  writing, for scrolls without a picture of their own.
- `Items/Object/ScrollDark.png` (`ScrollEmpty.png` darkened, a black orb on
  it) and `Items/WeaponCharacter/NightFang` (`Katana` recoloured): the
  cursed gear.
- `Items/Gear/UnknownWeapon.png`, `UnknownArmor.png`,
  `UnknownAccessory.png` and `UnknownScroll.png`: drawn, in the colours of
  `QuestionSeed.png`.
- `Ui/Runes.png` and `Ui/Board.png`: drawn, the runes scrolls are written in
  and a weapon's board.
- `Items/Gear/Lotus.png`: `Charm.png` recoloured white and pink, for the
  Lotus Charm.
- `Backgrounds/Tilesets/Interior/TilesetInterior.png`: the pack's own,
  from before Update #9 dropped it, for the maps that use it (the wells,
  the tent, the burrow).
- `Backgrounds/Tilesets/TilesetHarbour.png`: Shiohama's: the pack's cliff,
  stairs and ladder in the gray of `TilesetWater.png`'s ruins, its cave
  doors, the beach (sand joined to grass); drawn, a boat, a sail, a crane,
  nets and a lighthouse.
- `Items/Food/Kelp.png`, `Wasabi.png`, `CurrySpice.png`, `Sashimi.png`,
  `SeaCurry.png`, `KelpRoll.png` and `HotPot.png`, and
  `Items/Object/ClubCard.png`: recoloured from the pack's, and from ours.
- `Items/Food/GrubSkewer.png`, `EyeBroth.png`, `SlimeJelly.png` and
  `OldCheese.png`: drawn; `MudCookie.png` and `BogWater.png`: the pack's
  cookie and water, gone off.
- `Items/Food/KelpSoba.png`, `CurryUdon.png`, `Ramen.png` and
  `GoldRamen.png`: the pack's `Noodle.png` recoloured, with toppings drawn.
- `Actor/Monster/Mimic`: drawn, out of the pack's red chest
  (`Items/Treasure/BigTreasureChest.png`).
- `Items/Treasure/FrogMedal.png`: drawn.
- `Backgrounds/Tilesets/TilesetPool.png`: the pack's cave pool, from its
  `TilesetWater.png`, without the ground round it, and a small one drawn like it.
- `Backgrounds/Tilesets/TilesetMountain.png`: drawn, prints of a sandal with
  one tooth. `Actor/Character/Hermit`: the pack's `OldMan3` in the colours of its
  `Tengu`. `Actor/Character/BlackShip`: `Hayate` in black.
  `Items/Resource/FeatherRed.png`: the pack's feather in red.
- `Backgrounds/Tilesets/TilesetShip.png`: drawn, a fish tank, its middle
  column for as wide a one as needed, a tub of ice, a puddle and a box of
  soil. `Actor/Monster/StrawMan`: drawn. `Actor/Animal/TankFish`: the pack's
  `Fish`, from the side, in other colours. `Items/Treasure/StoneFrog.png`: the
  stone frog of the pack's `TilesetHouse.png`, small.
- `Backgrounds/Tilesets/TilesetGrod.png`: drawn, doors shut, each in the shape of
  a doorway of the pack's `TilesetHouse.png`, and fire in its kiln's mouth.
- `Backgrounds/Tilesets/TilesetKurogane.png`: drawn, a pair of sandals, a
  bar across a door, a window, and bellows, both ways.
- `Actor/Boss/KuroganeCold` and `KuroganeHot`: the pack's
  `GiantBlueSamurai` and `GiantRedSamurai`, one side of them, cut to square
  frames, their feet in one place.
- `Actor/Boss/SlimeKing`: the pack's `GiantSlime`, cut to square frames.
- `Actor/Boss/Brazier` and `BrazierCold`: the pillar of the pack's
  `TilesetDungeon` with the flames of `FX/Particle/Fire` in place of its orb,
  and with them out.
- `Actor/Character/Hayate`: drawn, a ship for the overworld, in the
  colours of the pack's `Backgrounds/Vehicles/Boat.png`.
- `Actor/Animal/Gull`: drawn, the size and pose of the pack's parrots;
  `Actor/Animal/Crab`: drawn.
- `Actor/Animal/CatWhite`: the pack's two cats, cut to the 32×16 of its
  other animals.
- `Items/Gear/RingCoral.png`, `RingEmber.png`, `RingPearl.png` and
  `RingStorm.png`: `Ring.png` recoloured; `CharmGlass.png`: `Charm.png`;
  `Spyglass.png` and `SwordGuard.png`: drawn.
- `Backgrounds/Tilesets/TilesetRing.png`: drawn, a ring of stones: Scan★
  here.
- `Backgrounds/Tilesets/TilesetShio.png`: `TilesetHarbour.png`'s crane
  mirrored, the pack's tub of fish iced, its chest sealed by magic and on a
  rope, a pepper plant, withered and well, drawn in its pot, and a mailbox.
- `Backgrounds/Tilesets/TilesetDoor.png`: drawn, a door with a hole to
  peek through: shut, someone looking out (three ways), open.
- `Backgrounds/Tilesets/TilesetMirror.png`: drawn, a small mirror and a
  tall one.
- `Actor/Monster/Ryujin`: drawn, for its card; `Seiryu`: recoloured from
  it, in the greens of the pack's `Boss/DragonGreen`.
- `Ui/Dice.png`: drawn, the dice and a cup; `Noble`'s face cut out of its
  `Faceset.png`, and three of the pack's bubbles with their tails turned.
- `FX/InkSplash.png` and `InkBall.png`: the pack's water splash and energy
  ball, dark as ink.
