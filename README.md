# StarCube

A small RPG for a DIY handheld: an RP2350 board with 16 MB of flash (a
Raspberry Pi Pico 2 fits in its 4 MB for now), the Waveshare
[Pico-LCD-1.3](https://www.waveshare.com/wiki/Pico-LCD-1.3) (240×240 IPS,
joystick, four buttons) and a MAX98357A amplifier for sound. Written in Rust;
the same game code runs in a desktop simulator and in the browser. See
[`firmware/README.md`](firmware/README.md) for the parts and how to put
them together.

## Layout

- `game/` – game logic and rendering (`no_std`). Draws into any
  `embedded-graphics` `DrawTarget<Color = Rgb565>`; how much of the world is
  visible follows from the screen size and the pixel scale. Its rules and
  lists (items, party, monsters, skills, cards, saving, sound):
  [`game/README.md`](game/README.md); maps:
  [`game/maps/README.md`](game/maps/README.md).
- `sim/` – desktop simulator, below.
- `firmware/` – [Embassy](https://embassy.dev) firmware for the RP2350:
  [`firmware/README.md`](firmware/README.md).
- `web/` – WebAssembly build and page for the browser:
  [`web/README.md`](web/README.md).
- `pi/` – on a Raspberry Pi with a 128×128 OLED, for trying a small
  screen: [`pi/README.md`](pi/README.md).
- `replay/` – recordings of the game played, for the simulator and the web
  version.
- `defs/` – what scripts and items, skills and songs become: commands,
  effects, animations' steps, shared by `script` and `game`.
- `ui/` – windows and text boxes, and pictures read from the asset files,
  shared by `game` and the scripts' editor, whose previews they are.
- `script/` – compiler for NPC and monster scripts, used by
  `game/build.rs`; the language: [`script/README.md`](script/README.md).
- `lsp/` – language server for the scripts: errors as you type,
  completion, formatting: [`lsp/README.md`](lsp/README.md); its VS Code
  extension: [`editors/vscode/`](editors/vscode/README.md).
- `maptool/` – for painting maps: sketches of dungeons, and the terrain
  sets of Tiled's terrain brush.
- `justfile` – tasks for [`just`](https://just.systems), listed by
  `just --list`: `check` (what has to pass before a commit; it needs
  [`typos`](https://github.com/crate-ci/typos)), `world`
  (the world check's report), `web` and `firmware` (their builds); how
  to work on the code: [`AGENTS.md`](AGENTS.md).

`cargo build` / `cargo test` in the repository root cover `game`, `script`
and `sim`.

Art, music and sounds: [Ninja Adventure](https://pixel-boy.itch.io/ninja-adventure-asset-pack)
by Pixel-boy and AAA (CC0), and our own additions in its style, kept
apart; see `game/assets/`.

## Simulator

Needs SDL2 (`apt install libsdl2-dev`, `brew install sdl2`), for the window,
sound and game controllers. Without a sound device it runs silent.

```sh
cargo run              # 240x240, like the Pico-LCD-1.3
cargo run -- 320x240   # any other screen size
```

To go back to any moment of a game, record it:

```sh
cargo run -- --record run.rec                      # till the window's closed
cargo run -- --replay run.rec                      # at once to its end, then play on
cargo run -- --replay run.rec --to 3:25            # or to a moment, -0:10 from the end, 600 ticks
cargo run -- --replay run.rec --record more.rec    # recorded on
cargo run -- --from save.bin                       # from a save, at once; none are kept
cargo run -- --trace kid.lisp                      # script lines as they run; P pauses, N steps
cargo run -- --debug kid.lisp                      # the same for an editor's debugger, see editors/vscode
```

A recording holds the saves it started from and the buttons of every tick,
so it's small, and right only for the version of the game (content too)
it was made with. What's saved while it's replayed isn't stored; saves
after that go to the usual slots.

| Key          | Button                                            |
| ------------ | ------------------------------------------------- |
| arrows, IJKL | joystick                                          |
| Space        | joystick press – hold 1 s to cycle scale 1×/2×/3× |
| Z, X, A, S   | A, B, X, Y                                        |
| Enter        | X (menu)                                          |
| Esc          | quit                                              |

A game controller works too (Xbox and the others SDL knows): d-pad or left
stick for the joystick, stick press for the joystick press, A/B/X/Y for
A/B/X/Y, and Start for X (menu).
