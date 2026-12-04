# The game on a Raspberry Pi with an OLED

For trying the game on a small screen without the console: a Raspberry Pi
(made for a Pi 400) and a Waveshare 1.5" RGB OLED Module (SSD1351, 128×128,
65k colours, SPI). The game shows at 1×: on 128×128 that's about as much of
the world as the console's 240×240 screen shows at 2×, and the panel's pixels
are about the size of the console's doubled ones.

The other 1.5" Waveshare OLEDs (the grey SSD1327 and the black and white
SH1107) are different chips and won't work with this.

## Wiring

On the Pi's 40-pin header (on the Pi 400, at the back; check the pinout,
pin 1 is marked):

| OLED | Pi pin | BCM        |
|------|--------|------------|
| VCC  | 1      | 3.3V       |
| GND  | 6      | ground     |
| DIN  | 19     | GPIO10, MOSI |
| CLK  | 23     | GPIO11, SCLK |
| CS   | 24     | GPIO8, CE0 |
| DC   | 22     | GPIO25     |
| RST  | 13     | GPIO27     |

That's Waveshare's own wiring for its demos. Other GPIOs for DC and RST:
`DC` and `RST` at the top of `src/main.rs`. The module takes 3.3V or 5V;
use 3.3V, the Pi's logic level.

## Setup

1. Turn on SPI: `sudo raspi-config`, Interface Options, SPI, Yes; reboot.
   `ls /dev/spidev0.0` should list it.
2. The user needs the `spi`, `gpio` and `input` groups (Raspberry Pi OS's
   first user has them): `groups` to check, `sudo usermod -aG spi,gpio,input
   $USER` and log in again otherwise.
3. Rust from https://rustup.rs.

## Running

From the repository's root, on the Pi:

    cargo run --release -p pi

Keys, as in the simulator: arrows = joystick, Space = joystick press, Z/X/A/S
= A/B/X/Y, Enter = X (menu), Esc = quit. The keyboard is taken over while the
game runs, so keys don't go to the terminal too. Saves go to
`~/.the-game/`, like the simulator's. No sound yet.

The simulator shows the same at that size: `cargo run -- 128x128`.

## If it doesn't work

- Nothing on the panel: SPI not on, or the wiring (CS, DC, RST especially).
- Red and blue swapped: `REMAP` in `src/main.rs`, 0x74 to 0x70.
- "no keyboard": the user isn't in the `input` group.
