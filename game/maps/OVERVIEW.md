# How a Tiled map becomes the game

**tl;dr**: `game/build.rs` reads every `.tmx` under `maps/` at build time and
turns each into a `pub static NAME: MapData` in generated Rust. Tiles go
into one atlas, layers into `u16` arrays, collision into `u8` arrays,
objects into NPCs, warps, zones and points. Nothing is parsed at run
time. A bad map fails the build with `maps/…/x.tmx: …`. Details and
examples: [`README.md`](README.md).

## The map

- 16×16 tiles, finite (not infinite) maps, no image collection tilesets.
- Maps sit in folders under `maps/`, one per location: `village/` (and
  its houses), `caves/`, `forest/` (the bridge, the tent, the burrow, a hidden
  clearing with a cave to try things out in), `grod/`, `shio/` (Shiohama, its houses, caves and ship), `shrine/`
  (the mountain trail, the pass with its view, the lotus shrine, and it
  whole, remembered), `kurogane/` (a village on an island, three of its houses, and its mine,
  three levels grown anew on the way in and a painted one, a boss's, under them; and its
  mountain, a road, a ledge and a summit),
  `tsukishiro/` (so far a hall); the
  overworld at the top, with `frog.lisp`, the frog's script
  on maps in several of them. The id
  is the file stem alone (`maps/caves/cave2.tmx` → `cave2`), so stems
  must be unique (the build says if not). Warps, `(warp …)` and saves
  use it. Paths in a map (tilesets, script files) are relative to its
  own folder; Tiled updates the tileset paths when a map is moved with it.
- Map properties:

| Property | Type | Meaning |
|---|---|---|
| `music` | string | Required. Track played there |
| `music-volume` | int | How loud, 0–100; default 100 |
| `name` | string | Shown name; default is the stem, capitalised |
| `announced` | bool | The name comes up as the party arrives |
| `exit` | string | `"map point"`, where an escape item leads out |
| `init` | string | Script commands run `on start`, before any NPC's |
| `forage` | string | What Forage finds, `apple 44, egg 24`; default `consts.lisp`'s `forage-anywhere` |
| `leaves`, `clouds` | int | Falling leaves (0–8), cloud shadows (0–4) |
| `rain` | bool | Rain, on rainy days |
| `snow` | bool | Always snow, hard on those days |
| `far` | bool | Drawn a scale smaller; no monsters |
| `overworld` | bool | `far`, and its warps are places, entered with A |
| `as` | string | Sprite of who walks there alone, in the party's place; no menu |
| `faded` | bool | Colours faded, a memory's |
| `dark` | bool, int | Black but around torches and the party (`dark.rs`) |

## Tile layers

Layers are drawn in file order. Each tile is looked up in its tileset
and added to one shared atlas, deduplicated. Tiled's tile animations
are kept. Flipped or rotated tiles are drawn unflipped, with a warning.

| Layer name | Becomes |
|---|---|
| `collision` | What blocks walking, not drawn. A tile from a tileset named `collision…` blocks only its drawn pixels; any other tile blocks the whole cell |
| `above…` | Drawn over everyone (tree tops, roofs). With the layer property `clear`, a bool: no shade, and those under it show as shadows (falling water) |
| `ground…`, `details…`, `rugs…`, `bridge…` | The ground: shadows fall on it |
| anything else | Drawn under the actors standing on it (walls, furniture) |

A layer with the property `when`, a flag, is there only while it's set, one with
`unless` only while it isn't, as objects are; a `here:` flag fits, set by the
map's `init`: `shio-ship.tmx` has its gate shut and deep water round it at sea.
It casts no shade, so what stands there either way goes on a layer of its own
without. Not `collision`: an object with `when` can be in the way instead.

A tile from a `collision…` tileset on a layer not named `collision` is a
build error. Every cell must have a tile on some layer, or the previous
frame shows through (test `every_cell_is_painted`).

## Levels (heights)

- Top-level layers are level 0.
- A group layer named `level 1`, `level 2`, … holds that level's tile
  and collision layers, for example a bridge over a river.
- A rectangle named `level N` is a zone: feet inside it switch the
  player to level N.
- Each level has its own collision. Levels above the player's are drawn
  over them.

## Objects

An object's properties decide what it is, checked in this order:

| Has | Becomes |
|---|---|
| `sprite`, `animal`, `monster`, `script`, `flat` or `frozen` | NPC (see below) |
| `chest` or `contains` | Chest, or a tile that holds an item (`count`, `say`, `open`, `refills`); a chest with `monster` is a mimic |
| `weeds` | An NPC drawn as a garden square, by what its script keeps |
| `bird` | Bird pecking there, flies off when approached |
| `sign` | Text read on interact |
| `map` + `to` (rectangle) | Warp to point `to` in map `map` |
| `when`, `unless` or `away` only | Tile there only sometimes (a herb) |
| `catch` (point in a `fishing` rectangle) | Something lying in the water, caught once (`say` said then) |
| name `fishing` (rectangle) | Water to fish in: `catches`, what bites and how often, and `water`, its name in the Fishing Log |
| name `flowing` (rectangle), `flow` | Water Ice doesn't freeze, a river's; which way it flows, glints and a leaf showing it |
| name `ambient` (rectangle), `sound`, `reach` | A sound heard on and on, fading out `reach` tiles away |
| name `ice` (rectangle) | Ice painted there, slid on |
| name `hint` (rectangle) + `use` | What to use there, an item or a spell: Y's hint is its name, grey while it can't be |
| name `plate` (rectangle) + `flag` | Sets `flag` while a pushed block is on it |
| name `torch`, as a point | A torch on a wall, its flame there, lighting a dark map |
| name `level N` (rectangle) | Level zone, see above |
| a name, as a point | Named point: warp target, `facing` optional |

## NPCs

- Looks:
  - `sprite`: a character, or a monster's looks.
  - `animal`, or `monster`: a monster to fight.
  - With none of these, a tile object is drawn as its tile (`tall` n
    for taller ones, `flat` to walk over it), an `icon` item is drawn
    as that item, and anything else is invisible: a point, or a
    rectangle that blocks.
- Script: `script`, a string (inline) or a file (a `.lisp` next to
  the map), compiled at build time. `prop:name` in the script reads the
  object's own properties.
- Placement:
  - `level`: defaults to the layer's level.
  - `facing`: defaults to down.
  - Feet sit at the point, or at the bottom centre of a tile object.
- Presence: `when` (flag set), `unless` (flag unset), `away` (gone
  until a night's sleep).
- Monsters only: `defeated` (a flag), `reach` (tiles, default 1),
  `ambush`, `random`.
- Tile objects only: `push`, a block pushed a tile at a time on to plates.
- `secret` (NPCs, chests, warps): there only while Scan★ reveals it; a
  place on an overworld, unnamed till it's been to.
- At most 80 NPCs per map (`MAX_NPCS`); `init` counts as one.

## Checks on maps

- **Build:** unknown items, flags, maps, points or properties of the
  wrong type fail the build.
- **`cargo test -p game`:**
  - Map tests: sizes, a solid outside, every cell painted.
  - The world check (`world.rs`, allows in `world.lisp`): every map,
    warp, chest and NPC script reachable, following flags and
    collision.
