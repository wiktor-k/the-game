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

`cargo build` / `cargo test` in the repository root cover `game` and `sim`.

Art: [Ninja Adventure](https://pixel-boy.itch.io/ninja-adventure-asset-pack) by
Pixel-boy and AAA (CC0), see `game/assets/`.

## Editing maps

Maps are made in [Tiled](https://www.mapeditor.org) and converted by
`game/build.rs` at build time: open `game/maps/test.tmx`, edit, save,
`cargo run`.

- Tiles are 16×16. `game/maps/tilesets/` has a tileset for every PNG in
  `game/assets/ninja-adventure/Backgrounds/Tilesets`; add one to a map with
  Map → Add External Tileset. Only tiles used in maps end up in the firmware.
- Tile layers are drawn in order below the player, except layers whose name
  starts with `above` (tree tops, roofs), which are always drawn over it.
- Tiles on the `collision` layer block movement. Any tile works; the red one
  from `collision.tsx` is meant for it. The layer isn't drawn in the game.
- A point object named `spawn` on an object layer marks where the player's
  feet start.
- Height levels, like in Chrono Trigger: a group layer named `level 1` (or
  `level 2`, …) holds tile layers and a `collision` layer of a higher level.
  The player is on one level at a time: levels up to its own are drawn below
  it, higher ones above it, and only its own level's collision applies.
  Rectangle objects named `level 0`, `level 1`, … switch the player to that
  level while its feet are inside. The bridge in `test.tmx` shows the idea:
  its span is on level 1, `level 1` zones sit on its ends and `level 0` zones
  just beyond them, and level 1 collision keeps the player on the deck. On
  the river bank below, the player walks under it.
- Tile animations from Tiled's animation editor work, see `water-ripples.tsx`.
- Not supported: infinite maps, flipped or rotated tiles, image collection
  tilesets.

Every `game/maps/*.tmx` becomes a static (`test.tmx` → `TEST`); the game
currently starts in `TEST`.

## Simulator

Needs SDL2 (`apt install libsdl2-dev`, `brew install sdl2`).

```sh
cargo run              # 240x240, like the Pico-LCD-1.3
cargo run -- 320x240   # any other screen size
```

| Key        | Button                                         |
| ---------- | ---------------------------------------------- |
| arrows     | joystick                                       |
| Space      | joystick press – cycles pixel scale 1×/2×/3×   |
| Z, X, A, S | A, B, X, Y                                     |
| Esc        | quit                                           |

## Web

Plays in the browser at <https://wiktor-k.github.io/the-game/>, deployed by
`.github/workflows/pages.yml` on every push to `main`. On phones it shows
touch buttons; `?size=320x240` tries other screen sizes. To run it locally:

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
