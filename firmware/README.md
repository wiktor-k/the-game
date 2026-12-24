# Firmware

For the console: an RP2350 board, the Pico-LCD-1.3 and a MAX98357A
amplifier. [Embassy](https://embassy.dev) firmware; the game itself is in
`game/`.

## Hardware

| Part | Notes |
| ---- | ----- |
| [Waveshare RP2350-Plus-M, 16 MB](https://www.waveshare.com/rp2350-plus.htm) | Pinout compatible with the Pico 2, with pre-soldered headers and 16 MB of flash for the music. Has a LiPo battery header too. Any Pico 2 shaped RP2350A board with 16 MB works the same. A Raspberry Pi Pico 2 (H, W, WH) is too small, see Flashing. |
| [Waveshare Pico-LCD-1.3](https://www.waveshare.com/pico-lcd-1.3.htm) | Display, joystick and buttons; plugs onto the Pico. [Wiki](https://www.waveshare.com/wiki/Pico-LCD-1.3). |
| [Adafruit MAX98357A I2S amplifier](https://www.adafruit.com/product/3006) | 3 W class D amp with a built-in DAC. Generic MAX98357A boards have the same pins and work too. [Guide](https://learn.adafruit.com/adafruit-max98357-i2s-class-d-mono-amp). |
| Speaker, 4–8 Ω, 1–3 W | For example Adafruit's [40 mm 4 Ω 3 W](https://www.adafruit.com/product/3968) or the smaller [mini oval 8 Ω 1 W](https://www.adafruit.com/product/3923). |
| [Pimoroni Pico Omnibus](https://shop.pimoroni.com/products/pico-omnibus) | Dual expander: the display goes on one set of pins, the amp's wires on the other. Optional, see below. |
| 5 female–female jumper wires | Amp to the Omnibus. |

You'll need a soldering iron for the amp's header strip and speaker terminal.

Wiring (the Omnibus labels every pin; Pico pin numbers count from pin 1 next
to the USB port, down one side and back up the other):

| MAX98357A | Pico | Pin |
| --------- | ---- | --- |
| DIN | GP26 | 31 |
| BCLK | GP27 | 32 |
| LRC | GP28 | 34 |
| GND | GND | 38 |
| Vin | VSYS (5 V from USB) | 39 |
| GAIN, SD | not connected | |

The display and buttons use GP2–3, GP8–13 and GP15–21, so these pins are
free. If you move them, LRC must be the GPIO right after BCLK (the PIO
program drives the two as a pair). Unconnected GAIN gives 9 dB; connect it to GND for 12 dB if it's
too quiet, or to Vin for 6 dB if too loud.

Assembly:

1. Solder the header strip and the speaker terminal block onto the amp.
2. Plug the Pico into the Omnibus's female header, then the display onto one
   of its male pin rows, both the right way round: the Omnibus and the
   display mark where the USB port goes.
3. Connect the amp to the other male pin row as in the table, and the speaker
   to the amp's + and − terminals.
4. Flash the firmware (see Flashing). The village music should start right away.

Without the Omnibus, solder five wires to the Pico's pins 31, 32, 34, 38 and
39 from underneath, or to the castellated pads along its edge, before
plugging the display on.

## Flashing

Needs [picotool](https://github.com/raspberrypi/picotool). Hold BOOTSEL while
plugging in the Pico, then:

```sh
cd firmware
cargo run --release
```

The game takes about 12.5 MB of the flash, mostly music (about 480 KB a
minute), and 169 KB of RAM besides the stack; `just size` builds it and
says. It no longer fits a board with 4 MB of flash, like the Raspberry Pi
Pico 2, unless tracks are taken out: then add `--features flash-4m`, as
the saves go at the end of the flash.

Notes:

- If the picture is rotated, change `Rotation` in `firmware/src/main.rs`.
- The display is updated over blocking SPI at 37.5 MHz, about 25 ms per frame.
  Game logic runs at a fixed 60 ticks per second regardless.
- Sound runs on core 1 with 32 ms buffers (`AUDIO_BUFFER`); if it stutters
  or the volume is off, see GAIN above and `MUSIC_VOLUME` / `SFX_VOLUME` in
  `game/src/audio.rs`. Without the amp connected the game runs the same.
