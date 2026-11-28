# the-game

A small RPG for a DIY handheld: Raspberry Pi Pico 2 (W) with the Waveshare
[Pico-LCD-1.3](https://www.waveshare.com/wiki/Pico-LCD-1.3) (240×240 IPS,
joystick, four buttons). Written in Rust; the same game code runs in a desktop
simulator.

## Layout

- `game/` – game logic and rendering (`no_std`). Draws into any
  `embedded-graphics` `DrawTarget<Color = Rgb565>`; how much of the world is
  visible follows from the screen size and the pixel scale.
- `sim/` – desktop simulator.
- `firmware/` – [Embassy](https://embassy.dev) firmware for the RP2350.
- `web/` – WebAssembly build and page for the browser.
- `script/` – compiler for NPC scripts, used by `game/build.rs`.

`cargo build` / `cargo test` in the repository root cover `game` and `sim`.

Art: [Ninja Adventure](https://pixel-boy.itch.io/ninja-adventure-asset-pack) by
Pixel-boy and AAA (CC0), see `game/assets/`.

## Editing maps

Maps are made in [Tiled](https://www.mapeditor.org) and converted by
`game/build.rs` at build time: open a map in `game/maps/` (`village.tmx`,
the houses, `cave.tmx`), edit, save, `cargo run`.

- Tiles are 16×16. `game/maps/tilesets/` has a tileset for every PNG in
  `game/assets/ninja-adventure/Backgrounds/Tilesets`; add one to a map with
  Map → Add External Tileset. Only tiles used in maps end up in the firmware.
- Tile layers are drawn in order below the player, except layers whose name
  starts with `above` (tree tops, roofs), which are always drawn over it.
- Tiles on the `collision` layer block movement. Any tile works; the red one
  from `collision.tsx` is meant for it. The layer isn't drawn in the game.
- Named point objects mark places: `spawn` (in exactly one map) is where
  the game starts, others are where warps arrive. An optional string
  property `facing` (`up`, `down`, `left`, `right`) turns the player.
- Warps (doors, cave entrances, exits) are rectangle objects with string
  properties `map` (file name without `.tmx`) and `to` (a point in that map).
  Stepping in fades to the other map. Don't put the arrival point on a warp;
  `cargo test` checks that every arrival is free, and that every map, warp
  and chest can be walked to from the start.
- Height levels, like in Chrono Trigger: a group layer named `level 1` (or
  `level 2`, …) holds tile layers and a `collision` layer of a higher level.
  The player is on one level at a time: levels up to its own are drawn below
  it, higher ones above it, and only its own level's collision applies.
  Rectangle objects named `level 0`, `level 1`, … switch the player to that
  level while its feet are inside. The bridge in `village.tmx` shows the idea:
  its span is on level 1, `level 1` zones sit on its ends and `level 0` zones
  just beyond them, and level 1 collision keeps the player on the deck. On
  the river bank below, the player walks under it.
- Tile animations from Tiled's animation editor work, see `water-ripples.tsx`.
- Not supported: infinite maps, flipped or rotated tiles, image collection
  tilesets.


## Simulator

Needs SDL2 (`apt install libsdl2-dev`, `brew install sdl2`).

```sh
cargo run              # 240x240, like the Pico-LCD-1.3
cargo run -- 320x240   # any other screen size
```

| Key        | Button                                            |
| ---------- | ------------------------------------------------- |
| arrows     | joystick                                          |
| Space      | joystick press – hold 1 s to cycle scale 1×/2×/3× |
| Z, X, A, S | A, B, X, Y                                        |
| Enter      | X (menu)                                          |
| Esc        | quit                                              |

## NPCs and scripts

An object with a `sprite` or `animal` property is an NPC; use a point
object, placed where its feet are. Properties:

- `sprite`: a character folder in `game/assets/ninja-adventure/Actor/Character`
  (`AllPreview.png` there shows them all), e.g. `OldMan`.
- `animal`: instead of `sprite`, a 32×16 sheet in
  `game/assets/ninja-adventure/Actor/Animal`: `Dog` for `Dog/SpriteSheet.png`,
  `Chicken/White` for `Chicken/SpriteSheetWhite.png`. Animals are seen from
  the side and mirrored to face where they walk; `faces` (`left`, default,
  or `right`) says which way the sheet looks.
- `script`: the script, as a multi-line text property; or `script-file`, a
  file relative to the map.
- `facing`: `up`, `down`, `left` or `right` (default `down`); `level`: height
  level (default: the level of the layer group it's in).

Scripts are S-expressions with up to two sections. `start` runs from the
beginning; `talk` runs instead while the player talks to the NPC (A while
facing it), then `start` carries on where it was. Scripts run alongside the
game, so the text box never stops anything: A shows the rest of the text or
the next page, and walking away closes it, like in Chrono Trigger.

```lisp
(on start
  (loop (walk right 4) (wait 90) (walk left 4) (wait 90)))

(on talk
  (face player)
  (if met-old-man
    (say "Still here?")
    (do (say "Hello!" "This is a second box.")
        (set met-old-man))))
```

| Command | |
| ------- | - |
| `(say "text" …)` | a text box per string, `\n` breaks the line |
| `(walk dir tiles)` | `dir` is `up`, `down`, `left` or `right`; waits while blocked |
| `(face dir)`, `(face player)` | |
| `(wait ticks)` | 60 ticks per second |
| `(set flag)`, `(clear flag)` | flags are global and created on first use |
| `(give item n)`, `(take item n)` | `n` is optional, 1 by default |
| `(if cond then else)`, `(when cond …)`, `(unless cond …)` | `cond`: a flag, `(has item n)`, `(not …)`, `(and …)`, `(or …)` |
| `(do …)`, `(loop …)`, `(end)` | |

A point object with a `sign` property is something to read: pressing A
while facing it shows the text. Draw the sign (or statue, or counter) with
tiles and put collision under it; the object itself is invisible.

A walking NPC waits while something is in its way, so keep its route clear
of walls and of other NPCs' routes.

Mistakes are reported at build time with the NPC's name and line, including
item names that aren't in `items.lisp`. In the compiled script flags and
items are numbers. Text is ASCII only for now.

## Items, chests and the menu

`game/items.lisp` lists the items: the name used in scripts, the name shown,
an icon from `game/assets/ninja-adventure/Items` and what it does:

```lisp
(item potion "Potion" "Potion/LifePot.png" (heal 30) "Restores 30 HP.")
```

A chest is an object with a `chest` property naming the item in it, plus an
optional `count` and `level`; like NPCs, use a point object. It gives its
item once and stays open (a flag `chest:<map>:<object id>` remembers it).

X opens the menu (Enter or A on a keyboard) and pauses the game: left and
right switch between Items and Status, A uses an item, B or X closes it.
Only HP does anything so far; level, EXP, attack, defence and gold are
placeholders until there's combat.

## Web

Plays in the browser at <https://wiktor-k.github.io/the-game/>, deployed by
`.github/workflows/pages.yml` on every push to `main`. It takes the
simulator's keys, a gamepad (Xbox layout: A, B, X, Y as labelled, Start
opens the menu, holding View zooms; press a button first so the browser reports
it) and, on phones, touch buttons. `?size=320x240` tries other screen sizes. The footer links
the commit the page was built from. To run it locally:

```sh
rustup target add wasm32-unknown-unknown
cargo build -p web --profile web --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/web/web.wasm web/
python3 -m http.server -d web   # then open http://localhost:8000
```

## Firmware

Needs [picotool](https://github.com/raspberrypi/picotool). Hold BOOTSEL while
plugging in the Pico, then:

```sh
cd firmware
cargo run --release
```

Notes:

- If the picture is rotated, change `Rotation` in `firmware/src/main.rs`.
- The display is updated over blocking SPI at 37.5 MHz, about 25 ms per frame.
  Game logic runs at a fixed 60 ticks per second regardless.
