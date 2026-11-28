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

`cargo build` / `cargo test` in the repository root cover `game` and `sim`.

Art: [Ninja Adventure](https://pixel-boy.itch.io/ninja-adventure-asset-pack) by
Pixel-boy and AAA (CC0), see `game/assets/`. `game/build.rs` converts the PNGs
to RGB565 at build time.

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
