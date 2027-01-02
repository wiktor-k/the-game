# Maps

Maps are made in [Tiled](https://www.mapeditor.org) and converted by
`game/build.rs` at build time: open a map here (`village/village.tmx`, the
houses beside it, `caves/cave.tmx`, `forest/forest.tmx`), edit, save,
`cargo run`. Scripts are described
in [`script/README.md`](../../script/README.md). The short version, as
tables: [`OVERVIEW.md`](OVERVIEW.md). Maps go in folders here, one per
location; a map is named by its file name alone, so no two may share
one. A script file is found from its map's folder: beside it, or
`../frog.lisp` for one on maps in several.

The build stops at a property that does nothing where it is, a slip like
`unles` or an `unless` on a warp, and at a named object it doesn't know. It
warns of objects that are nothing at all, of layers with an offset (the
game draws them without) and of a layer's own properties.

## Dungeons from a sketch

`just sketch` draws four dungeons as pictures, `target/sketches/1.png` and
so on, by their seeds: a way through with quiet rooms between the fights,
side ways to treasure or a key, doors, a way back that opens from the far
side, ladders and holes between the floors. Every one can be played
through. What to wish for, with what it is otherwise:

```
just sketch way=9 branches=4 locks=1 shortcuts=1 floors=2 stairs=2 look=mine seed=1 show=4
```

`way` is how many rooms to the end, `stairs` how often it goes down or up,
`look` `mine` or `cave`. With `to=`, the maps of the seed's dungeon are
written instead, one a floor, `caves/deep.tmx` and `caves/deep-2.tmx`:

```
just sketch seed=3 to=caves/deep
```

Their walls, collision, ladders and holes work as they are. What else goes
where is on the object layer `sketch`, by name (`monster`, `treasure`,
`key 1`, `door 1`, `needs Ice`, `bolt`, `rest`, `end`): notes, to put the
real things in place of. The build passes over a layer of that name on any
map. The way in, `entrance`, is for you to join to another map.

## Layers, places and map properties

- Tiles are 16×16. `game/maps/tilesets/` has a tileset for every PNG in
  `Backgrounds/Tilesets` in `game/assets/starcube` and
  `game/assets/ninja-adventure`; add one to a map with
  Map → Add External Tileset. Only tiles used in maps end up in the firmware.
- Paths, water, boards, cobbles, cliff tops and the world map's land and
  woods can be painted with Tiled's terrain brush (T), which picks the
  edges and corners: pick the ground in View → Views and Toolbars →
  Terrain Sets, `Inside` to paint it, `Around` or the eraser to take it
  back. `just terrains` writes the sets into the tilesets, from the names
  in `maptool/src/terrains.rs`; it leaves sets made by hand alone. A test
  fails when a picture changed and they no longer fit it, and names a
  ground it finds that has no name yet.
- Tile layers are drawn in order below the player, except layers whose name
  starts with `above` (tree tops, roofs), which are drawn over whoever
  stands under them (one of their tiles beside their feet, as far as the
  sprite is wide); anyone else, standing in front, is drawn over them.
  For a dense forest, put each row of trees a tile lower and a tile to the
  side of the one above: tree tops on `above`, trunks on `objects`, so each
  row's tops cover the trunks behind them. A hidden way through trees: move
  its trunks from `objects` to an `above` layer before `above` (the forest's
  `above-hidden`) and clear their collision, so one can walk behind them.
- A layer property `clear`, a bool, on an `above` layer is for what light
  comes through, like falling water: it casts no shade, and whoever's under
  it shows as a shadow in it, and not in the water below. The `clearing`'s
  waterfall is on one, `above-water`.
- Tiles on the `collision` layer block movement. Any tile works; the red one
  from `collision.tsx` is meant for it. The layer isn't drawn in the game.
  For edges that are only partly solid, like Chrono Trigger's, use the
  shapes in `collision-shapes.tsx` (add it to the map as an external
  tileset): halves, quarters, all but a quarter, diagonal halves and corner
  triangles. Whatever is drawn on a collision tile is solid, to the pixel,
  flipped and rotated as placed, so more shapes are just more pixels in
  `collision-shapes.png`. Walking straight into a wall's edge by up to 4
  pixels slips past it (sliding along diagonals), but not around NPCs or
  chests.
- Named point objects mark places where warps and scripts' `(warp …)` and
  `(wake …)` arrive (a new game begins at `start.lisp`'s `(wake home
  bed-side)`). An optional string property `facing` (`up`, `down`,
  `left`, `right`) turns the player.
- Warps (doors, cave entrances, exits) are rectangle objects with string
  properties `map` (file name without `.tmx`) and `to` (a point in that map).
  Stepping in fades to the other map. An arrival point may be on a warp, as
  on stairs leading both ways: it waits until the player steps off.
  `cargo test` checks that no arrival is in a wall, and that every map, warp
  and chest can be walked to from the start, up ladders and over bridges.
- Rectangle objects named `fishing` mark water to fish in: with a rod
  (the `fishing-rod`), A held casts while facing one. A `catches` property
  says what bites there and how often, out of the sum: items or cards,
  e.g. `fish 55, shrimp 33, fish-card 2` (at least one item, six at most,
  each with a `(size from to)` in `items.lisp`). A `water` property is its
  name in the Fishing Log, 12 letters at most: all of one name are one water,
  on other maps too, with the same `catches`; named anew, what older saves
  have of it is forgotten. With `when` or `unless`, a flag, there are fish only
  while it's set, or isn't: round the Hayate while she's at sea. Each has a
  few fish at most, however big: make a big water of several, and keep
  them off land, stones and boats, as the fish swim straight across. See
  Fishing in [`game/README.md`](../README.md).
- A point object with `catch` (an item or a card) in a `fishing` rectangle
  lies there, caught once with the rod; an optional `say` is said then.
- `secret` (a bool) on an NPC object (a chest too) or a warp: it's there
  only while Scan★ reveals it, the leader within `REVEAL` pixels of where
  it was cast (on an overworld, see `overworld`). Mark the spot with a ring of stones, the `ring`
  tileset's nine tiles: what it means is said once, by Hoshi in Shiohama.
- A tile object with `push` (a bool) is a block: leaning on it a moment
  (`PUSH_LEAN` ticks) slides it a tile away, if there's room. Rectangle
  objects named `plate` with a `flag` (a string) set that flag while a
  block stands on them (its feet inside), and clear it once none does; a
  `here:` flag fits, as blocks go back where they were when the map is
  entered again. Gates (`when`/`unless`) and scripts read the flag. The
  world check takes plates as pressed once their map is reached. In
  `cave.tmx`, blocks go into the two breaks in a pipe (plates with
  `here:pipe-west` and `here:pipe-east`); the orb's `(on cast bolt …)`
  sends a `(spark wire)` along the pipe, which stops at a break, and
  sets `mine-power` only with both pressed, and the spikes go.
- A polyline object with a name is a line for a script's `(spark name)`
  to run along, from its first point.
- Rectangle objects named `gap` mark what the party jumps over, like a
  chasm between ledges or boulders: holding a direction into one a
  moment jumps to the nearest spot past it with room, up to `MAX_JUMP`
  pixels (three tiles, a gap two tiles across at most). Put collision
  under the gap, so it's not walked into. The world check jumps them too.
- Water on the ground freezes under Ice (a spell with `(map freeze)`,
  `skills.lisp`) cast at it on the map (Y facing
  it), the 3×3 tiles around the one aimed at, to slide on until the map
  is left. Rectangle objects named `flowing` mark water that doesn't, a
  river's say, with `flow` the way it goes (`up`, `down`, `left` or
  `right`): light glints drift that way on its water, and now and then a
  leaf floats by along the middle. Water is a tile with the pack's water
  colour in it, on level 0, with collision: deep water (`deep.tsx`, with
  a terrain brush) is darker, so it doesn't freeze. An overworld ends in it,
  or the party could walk off its edge; a test checks. Rectangle objects named `ice`
  mark ice painted on the map, slid on the same way: rocks on it are what
  one stops at. Several make up a shape, land left out, to stop on.
  A test slides every way there is, and fails where there's no way back.
- Rectangle objects named `wind`, with `flow` as a `flowing`'s, are where it
  blows: the party's carried off that way, faster than they run, unless one of
  them is heavy, by runes that always keep them steady (`habits.lisp`).
- Poison is what's painted in the pack's purple: the terrain `Poison in mud` of the
  `water` tileset, or the `pool` tileset's, a big one of nine tiles and a small one
  of four, clear round them, to put on any ground. Put no collision on it: it's
  waded through, for some HP, and frozen like water. One's by the mine in
  `kurogane.tmx`. See Poison in [`game/README.md`](../README.md).
- A rectangle object named `hint` with `use`, an item's id or a spell's
  (`pan-flute`, `fire`; mastered Scan is `scan-star`), says what to use
  there: with the leader on it, Y's hint is its name instead of USE. It's
  lit when it can be used: the item's in the bag; or someone knows the
  spell and has the MP, or there's a scroll of it, and there's something
  ahead (or around) it'd be cast at. Else it's grey, still readable. Y has
  the Pan Flute up at once, opens the bag on any other item, and for a
  spell opens the usual choice of spells, on it. Without the item, or for a
  spell that can't be cast yet, Y does what it does anywhere.
- Rectangle objects named `mirror` go over a mirror's tiles, from the glass
  down to where the floor starts under it: whoever's before it shows in the
  glass, from their other side, as far behind the rectangle's bottom as
  they are before it. The `mirror` tileset has a small one, one tile, for
  who's right up to it, and a tall one, two tiles, to see from farther off.
  Glass is a tile with their plain glass colour in it, on level 0, put
  collision under it.
- Height levels, like in Chrono Trigger: a group layer named `level 1` (or
  `level 2`, …) holds tile layers and a `collision` layer of a higher level.
  The player is on one level at a time: levels up to its own are drawn below
  it, higher ones over any part of it they overlap (`above` layers only
  when they're at its feet), and only its own level's collision
  applies. A bridge's tiles, ends included, all belong on its level.
  Rectangle objects named `level 0`, `level 1`, … switch the player to that
  level while its feet are inside. The bridge in `village.tmx` shows the idea:
  its span is on level 1, `level 1` zones sit on its ends and `level 0` zones
  just beyond them, and level 1 collision keeps the player on the deck.
  Whoever walks under it or up to it from the side mustn't step up through
  its end: give the end collision on level 0, start its `level 1` zone half a
  tile before it, on the ground, and make the `level 0` zone there a tile
  wider on each side. Where zones overlap, the higher level's counts.
  `cave2.tmx` has ledges on level 1, reached by ladders, with bridges over
  the corridors.
- Tile animations from Tiled's animation editor work, see
  `water-ripples.tsx`; on tile objects too, see `door.tsx`.
- A map property `exit`, a map and a point like `village cave-door`, makes
  it a dungeon: a smoke bomb from the menu takes the party there.
- Music: a map property `music` names a track in
  `Audio/Musics` in the assets (`game/assets/starcube`, else
  `game/assets/ninja-adventure`) without `.ogg`, e.g.
  `4 - Village`. Every map needs one, so a save loaded there plays the right
  track. A map with the track that's playing already keeps it going rather
  than starting over. `music-volume`, an int, 0 to 100 (all of it, unless
  given), has all music quieter there, but in battles and games of cards.
- Rectangle objects named `ambient` mark where a sound comes from, on and
  on, like a waterfall's: `sound` (a string) names one in
  `Audio/Sounds/Ambient` in the assets, without `.wav`. It's loudest in the
  rectangle and fades out `reach` tiles away (an int, 8 unless given), in a
  straight line, walls or not. One is heard at a time, the loudest where
  the leader is; none in a battle or a game of cards. One beyond a door has
  it heard from the next room, as in `clearing-cave`.
- A map property `name` is what save slots and the journal call the place, e.g. `Hinoki
  Village` (default: the file name). With `announced`, a bool, it comes up
  for a moment as the party arrives: for a town, not for its houses, as
  it comes up again only after another such place, or an overworld.
- A map property `far`, a bool, has it seen from further away, like the
  pass above the shrine: the map is drawn one scale step smaller (2× is
  drawn at 1×; 1× stays), text and menus at the scale chosen. It has no
  battles, since they spread the party out and lay their windows out in
  the map's pixels: the build rejects monsters there.
- A map property `overworld`, a bool, makes it an overworld: it's `far`,
  and its warps are places, which stop the party. By one its `name` comes
  up over it, small, and A goes in. A `secret` one doesn't stop them, and nothing says
  it's there, though A goes in all the same, till it's been to (a flag
  `visited:<map>` remembers it) or Scan★ reveals it.
  `overworld.tmx`, an island with Grod in the north and Shiohama, the
  port town, in the south, is one; Grod's south edge and Shiohama's
  north gate lead out to it. South of it is a smaller island, Kurogane's,
  only seen from the ship that sails there, see `ride` in
  [`script/README.md`](../../script/README.md). Over the sea are more lands,
  of snow, desert, ash and jungle, where the ship can't land: each has shallow
  water round it and deep sea after that, so nobody gets there over ice.
- A map property `as`, a sprite's name as an NPC's, has them walk there,
  alone, in the party's place, with no menu, spells or battles: someone's
  memory, or a scene elsewhere. `faded`, a bool, fades its colours like an
  old picture. A script brings the party there and back (`(warp …)`).
- A map property `dark`, a bool, makes it dark (`dark.rs`), as caves in
  Link to the Past; or an int, 1 to 100, only so dark, in a hundred, 100
  being the same as the bool: up to 60 (`DUSK`) everyone sees without a
  light, a room indoors. Dark, it's black, battles too, but for circles of light round
  its torches (point objects named `torch`, where the flame burns; a
  stick and a flame are drawn there) and a small one round the leader,
  each with a dimmer edge; no light is quite full but a small, warm
  circle by each torch's flame, flickering. Fire cast there from Y with nothing ahead
  lights a wide circle round the party, the lantern, its edge flickering
  as the torches' do, until the map is left, its MP paid once. The mine's
  first two levels are dark.
- A map property `lit`, a flag's name, on a `dark` map: once that's set,
  it's dark no more, for good.
- A rectangle named `dark`, with an int `dark`, 0 to 100: it's so dark in
  there, whatever the rest of the map is, coming to it softly over a tile
  at its edges. A dark corner in a light room; or with 0, a light one in a
  dim room, where a window shines in. At most 8 seen at once.
- A map property `grown`, a bool, has its floor grown anew each time it's
  entered (`game/src/grown.rs`), a cave like those painted here:
  corridors, shafts and side rooms, ledges up ladders, bridges over the
  corridors, pools of poison where those are high enough to go round. All of it
  can be walked to, and as a rule the way on only up a ladder. What's painted is never seen but in Tiled, and a plain room
  will do; it's for the floor's size, 30 to 48 tiles by 22 to 48, a
  corridor for every ten rows, and for what's on the map, which goes to
  its place on the floor:
  - the object named `way-in` where the party comes in, wherever the warp
    there points, and `way-on` as far from it as can be: both at a wall,
    stairs with `(on touch (warp …))`, say; the way back up a floor
    that's gone leads out, and had better ask first;
  - `random` monsters anywhere;
  - the rest, chests above all, up to eight of them, out of the way: at
    the ends of ledges, in side rooms, then at the corridors' ends. Those
    chests are shut again each time.

  Warp rectangles, points and other areas stay where they're painted, so
  they're no use there. The world check and tests of scripts walk what's
  painted. Kurogane's mine is, but for its last level.
- Tiles flipped or turned in Tiled (X, Y, Z) are drawn so; each way takes the
  room of another tile. Not supported: infinite maps, image collection
  tilesets.

## NPCs

An object with a `sprite` or `animal` property is an NPC; use a point
object, placed where its feet are. Its name (`Ben`, `fisher`) is how scripts
and tests call it, and the journal, if it asks for something, and the Skills
tab, if it takes a healing spell: "bamboo shoot" there is "Bamboo shoot".
Properties:

- `sprite`: a character folder in `Actor/Character` in the assets
  (`AllPreview.png` there shows them all), e.g. `OldMan` (or `oldman`:
  folder names match in any case). Or a monster's, for a friendly one, e.g.
  `Slime`. A sheet wider than the pack's 64 pixels, still a column for each
  way, down, up, left and right, is of something bigger, 32×32 say: the
  ship `Hayate`.
- `animal`: instead of `sprite`, a 32×16 sheet in
  `Actor/Animal` in the assets: `Dog` for `Dog/SpriteSheet.png`,
  `Chicken/White` for `Chicken/SpriteSheetWhite.png`. Animals are seen from
  the side, facing right, and mirrored when they walk left.
- `script`: the script, as a multi-line text property, or a file property
  naming a file relative to the map. In a script, `(include "file")`
  brings in the sections of a file next to the map: the chickens walk
  each their own way and share `(include "chicken.lisp")` for talking.
  `prop:name` in it is the object's property `name`, so objects can share
  a script and differ in their properties: the ores share `ore.lisp`,
  each setting its own `unless` flag. And `self:name` is the object's own,
  kept in saves; a property of that name is what it holds at first, a
  string (an item), an int or a bool. See [`script/README.md`](../../script/README.md).
- `monster`: a monster from `game/monsters.lisp`, met in battle when
  touched; a `sprite` gives it other looks, a `script` makes it wander,
  like any NPC.
- `glows`: a lantern it carries, how far that lights around it, in pixels
  (a torch lights 48): in the dark, see `dark`, and through a scene's
  `(tint …)`, in a warm light. It flickers; a thing's, like a window's, is
  steady. Not in a battle.
- `reflection`: how it looks in the water and in mirrors, if not as it
  does: a character, a monster or an animal, by the names above. What a
  disguise doesn't hide.
- `facing`: `up`, `down`, `left` or `right` (default `down`); `level`: height
  level (default: the level of the layer group it's in).
- `when`: a flag; the NPC (or chest) is only there while it's set. With
  `unless` too, both count.
- `unless`: a flag; the NPC is gone while it's set. A tile object with
  only `when`, `unless` or `away` (a herb that gets picked) is an NPC too.
- `away`: a flag; the NPC is gone while it's set, and a night's sleep
  clears it. A monster's is set when it's beaten: the bear is back every
  day.
- `defeated`: for monsters, a flag set when it's beaten. It stays gone, also
  after the map is entered again, unless it has `away`.
- `routine`: for a monster, which of its kind's named routines it does
  (`monsters.lisp`), instead of the unnamed one; not with a `script`, which
  replaces the routine, nor in ambush. An empty `(on start)` script keeps it
  standing still.
- `reach`: for monsters, how far in tiles it sees the player coming and
  attacks (by default its kind's `(sight n)`, see `monsters.lisp`; 0 is
  touching it), less while it's busy (see `game/README.md`): only ahead of it, in the quarter
  of a circle it faces; beside or behind it, only touching it starts a
  battle. One in `ambush`, unseen, springs all round.
- `ambush`: for monsters, `true` keeps it unseen until it attacks; it jumps
  out in a puff of smoke. Give it a `reach` so it springs as the player
  passes.
- `brave`: for monsters, `true` has it attack even a party it can't stand a
  blow from, instead of running away (see Battles in `game/README.md`).
- `random`: for monsters, `true` puts it on a free spot of the map each
  time it's entered, at least `SCATTER_AWAY` from the player, like the
  Flams roaming the Cyclops's room.

Any monster beaten stays gone until the map is entered again, even with
a `when` flag that's set, and then too if it's one of the last three maps
left, unless the party slept since. A boss's `reach` and `defeated` work the same;
`defeated` can bring out a chest (`when`).

An NPC walking with `(walk …)` waits while something is in its way, so
keep its route clear of walls and of other NPCs' routes. One that
`(wander …)`s only sets off where nobody is, and gives up a step when
someone gets in the way, so nobody waits on it for good.

## Props

A point with a `script` and an `icon` property, an item's id, is that item
lying about, drawn small, like the egg in the hen's pen (`when egg-laid`);
without a `script`, it's only there to be seen.
With a `here:` name as its `icon`, it's whatever item the name holds now
(see `set` in [`script/README.md`](../../script/README.md)), and gone while
that's none.

A tile object (a tile placed with Tiled's Insert Tile tool) with a `script`
is an NPC drawn as that tile, a prop like a locked door, its `unless`
property `stairs-unlocked`:

```lisp
(on touch
  (pick-item small-key)
  (take small-key)
  (sound door)
  (set stairs-unlocked))
```

A tile object with `flat` (a bool) lies flat on the ground instead: drawn
with it, under everyone and their shadows, and walked over, like the
bamboo by the mine (`when bamboo-grown`, which Care on its shoot sets):
climbed like the cave's ladder, `level 1` and `level 0` zones at its ends,
to a clearing on the cliff.

Something bigger than a tile that goes away whole is a tile object for each
of its tiles, all with the same script and `unless`, like the log in the
forest (`log.lisp`): Fire on any sets the flag they're all gone by.

`frozen` (a bool) on a tile object draws its water frozen, streaked like
the pack's ice and still: the pack has ice only beside snow, so for ice
beside grass put the same water tiles there as objects, `flat` and
`frozen`, shown `when` the flag Ice sets.

A point object with a `sign` property is something to read: A while facing
it shows the text. Draw the sign with tiles and put collision under it;
the object itself is invisible. A point object with just a `script` is the
same, with a script instead of a text. A rectangle with just a `script` is
in the way and there to talk to all over it, so it needs no collision;
unless there's nothing to talk to or bump into (no `(on interact …)` or
`(on touch …)`): then it's a place, walked on, like a stage hearing what's
played there.

Facing something solid a tile wide, A talks to whoever stands right behind
it: a shopkeeper behind a counter needs nothing more than collision under
the counter. Not a chest or a dot, which a wall may stand before. Whoever
A would talk to (with a `talk` section, not talking
yet) has a small bobbing marker over them, as in Sea of Stars, while
nothing else is up (`Game::actionable`).

## Weather, birds and shadows

A point object with a `bird` property, an animal sheet like `Parrot/Red`, is
a spot where a bird pecks the ground; scared off, it flies to another of
the map's bird spots. A map property `leaves`, an int up to 8, has that
many leaves drift down through the view.

`forage`, a string, says what grows or lies about there, for Forage
(`skills.lisp`): items and how often, out of their sum, as `catches` does
for a water, `apple 44, egg 24, honey 4`. Without it, it's `consts.lisp`'s
`forage-anywhere`. Something to eat in it gives a hurt foe something to find.

`clouds`, an int up to 4, has that many clouds' shadows drift slowly
across the map, darkening everything under them (`FX/Particle/Clouds.png`,
its edge lighter than its middle); `rain`, a bool, has it rain there on
rainy days: one day in four (`RAINY_DAYS`), a night's sleep deciding, sets
the flag `raining`, which scripts can check too (the rain songs set it,
the Sun Song clears it). Rain falls and splashes
(`FX/Particle/Rain.png`, `RainOnFloor.png`) and darkens the map a little.
`snow`, a bool, has it always snow there instead (`FX/Particle/Snow.png`),
and hard, on the wind, while `raining` is set: what a rain song brings
there, and the Sun Song ends. The leader's steps leave prints there
(`prints.rs`), on ground of the pack's snow colours, that fill up again.
Where it rains, fish bite twice as soon, and what's planted ripens at once
(see Garden plots).
The world is drawn through `weather::Shaded`, which does the darkening.

`init`, a string of script commands, is the map's own script, run as it's
entered before it's shown and again after a night's sleep, like an
invisible NPC's `start` coming first: e.g. `(when storm (clouds 4)
(rain))` to set the weather for a scene. What a script sets lasts until
the map is left; the next time, the properties and `init` decide again.

Everyone who walks (characters and animals) has a shadow: the ground under
their feet drawn again, darker, through an oval mask (`scaled::Shade`), so
it works on any colour. Only the ground layers darken (named `ground`,
`details`, `rugs` or `bridge`, `GROUND_LAYERS` in the build); the others,
like trees and furniture, are drawn over the shadow. An animal's feet are
the lowest row of its first frame, found by the build. A bird's stays on the
ground as it flies, smaller and fainter the higher it is (`Bird::shadow`).

What stands on a map, trees, houses, walls and furniture, casts a shade 4
pixels right and down on the ground beside it, as dark as people's shadows.
The build works it out from the tiles (`build/shade.rs`), nothing's painted:
all that isn't on a ground layer casts it, but for what's walked over with
nothing solid on both sides, like a doormat, and for the ground painted on
the same tile, a ledge's say; so do higher levels and the `above` layers.
The `bridge` layer does on water, and from a higher level on the ground it
leads over: not on what's as high as it is, the ground with it on its level,
or what's walked onto off its ends, going by the collision there. So a
bridge or a pier needs the `bridge` layer, the water on another under it. The ground tiles are drawn darker there as they're
drawn (`Level::shade`). Objects placed as tiles cast none.

## Chests

A chest is an object with a `chest` property naming the item (or card) in
it, plus an optional `count`, `level` and `say` (a line said on opening
it) and `then` (script commands run once it's taken, e.g.
`(when (in-party rin) (say "Rin: Let's go!"))`); like NPCs, use a point
object. A `code` ("up down a", see `code` in
[`script/README.md`](../../script/README.md)) locks it: it's asked for
first. It gives its item once and stays open
(a flag `chest:<map>:<object id>` remembers it). A card stays in it, the
lid closing again, until the player has the Cards. `unknown:` and a piece
of gear or a scroll, `unknown:wasp-sai`, gives it unknown, see
`give-unknown` in [`script/README.md`](../../script/README.md); Scan★ shows
what it is. With `refills`, a bool, it's full again after a night's sleep; what's in it
may differ by chance in its `then`, `(when (chance 20) (give cookie))`.

With `monster` too, a chest is a mimic: opening it is a battle first, a
deadly one, and beaten it opens. It needs a name of its own on the map. Its
lid lifts for a moment every ten seconds or so, and Scan reads its mind
(`chest-mimic` in `consts.lisp`).

A tile object with `contains` instead of `chest` is the same, looking like
its tile: a herb, a barrel. Once taken it's gone, or with `open` (a tile's
id in the same tileset) it shows that tile. No flag or script needed.

A point object with `contains` is the same with nothing to see. With
`twinkle` (a bool) too, it's a small blue dot on the ground that glints
now and then, as Chrono Trigger marks what's to be found. A point with a
`script` can twinkle as well.

`tall` n on a tile object (an NPC's too) draws the n - 1 tiles above its
tile in the tileset over it, up to 4: one object for a plant two tiles
high.

## Garden plots

A garden square is a 16×16 rectangle with the script
[`garden.lisp`](garden.lisp) and `weeds`, an int: how many days it's bare
till there are some. Any item that's a `seed` can be sown there; it's ripe
the next day, in the rain, or by Care, and gives what it `(grows …)`. All of
that's the script's; the game only draws the square (`npc/garden.rs`) by
what the script keeps there: bare, a hole; sown, a sprout; ripe, the crop's
icon, sunk a third into it; or weeds. And it says so beside A: SOW, PICK,
WEED or LOOK. What's there at first is up to its properties:

- `self:crop`, an item, and `self:many`, how many: something ripe already.
  With `self:bens`, a bool, it's Ben's own, and he says something.
- `self:bush`, a bool: a tile object, in the way till Fire or Rock is cast
  at it; its tile shows it.
- `self:day`, an int, 1: bare from the first day.

Bare plots are drawn from `Backgrounds/Garden`.
