# Tasks for `just` (https://just.systems); `just --list` shows them.
# Extra arguments to `web` and `firmware` go to cargo, e.g.
# `just firmware --features flash-4m`.

# Formats the code, then fails on clippy warnings, tests, unformatted scripts or typos, side by side; warnings about scripts are only shown
[group('check')]
check: format checks

# The same for GitHub's checks (.github/workflows/check.yml), failing on unformatted code too
[group('check')]
[parallel]
ci: formatted checks

[private]
format:
    cargo fmt --all

[private]
formatted:
    cargo fmt --all --check

[parallel]
[private]
checks: clippy tests scripts typos

[private]
clippy:
    cargo clippy -p game -p defs -p ui -p script -p replay -p sim -p pi -p script-lsp -p maptool --all-targets -- -D warnings

[private]
tests:
    cargo test -q -p game -p defs -p ui -p script -p replay -p sim -p script-lsp -p maptool

[private]
scripts:
    cargo run -q -p script --bin fmt -- --check

# Adds what's new, flags and items, to game/saved.lisp, where each has a number for good: without one, saves don't have it
fix:
    cargo test -q -p game save::tests::fix -- --ignored --nocapture

# Writes a save as text to look into or change: `just unpack save1` writes ~/.starcube/save1.lisp from save1.bin; or give a path
unpack save:
    SAVE={{ quote(save) }} FROM={{ quote(invocation_directory()) }} cargo test -q -p game save::text::unpack -- --ignored --nocapture

# Makes the text a save again: `just pack save1` writes save1.bin from save1.lisp, the one before it kept as save1.old
pack save:
    SAVE={{ quote(save) }} FROM={{ quote(invocation_directory()) }} cargo test -q -p game save::text::pack -- --ignored --nocapture

# Looks for typos in the game's text, the code and the documents; needs `cargo install typos-cli` or `pipx install typos`
[group('check')]
typos:
    typos

# Shows lines without their names, to guess whose they are: what nobody can place could be anyone's
[group('check')]
who-said-it lines="10":
    cargo run -q -p script-lsp -- who-said-it {{ lines }}

# Runs the tests in a script, or only the one named, e.g. `just script-test game/maps/frog.lisp`
[group('check')]
script-test $SCRIPT_TEST_FILE $SCRIPT_TEST_NAME="":
    cargo test -q -p game tests_in_scripts

# Sets the scene up as a script's test does, then it's yours to play: `just play game/maps/village/kid.lisp "takoyaki for his lucky card, once"`; the file's first test without a name; with a line too, all the test plays before it. Each script line is printed as it runs; P pauses, N goes on to the next line
play file test="" line="": (scene file test line)
    cargo run -q -p sim -- --from target/scene.bin --trace {{ quote(file) }}

# The same for an editor's debugger to drive, over the Debug Adapter Protocol: VS Code runs it (editors/vscode)
debug file test="" line="": (scene file test line)
    cargo run -q -p sim -- --from target/scene.bin --debug {{ quote(file) }}

# The scene for the two above, in target/scene.bin; what it prints isn't for the debugger
[private]
scene $SCRIPT_TEST_FILE $SCRIPT_TEST_NAME $PLAY_LINE:
    mkdir -p target
    PLAY_SAVE={{justfile_directory()}}/target/scene.bin cargo test -q -p game scripted::scene -- --ignored --nocapture >&2

# Writes Tiled's terrain brushes into the tilesets, from their pictures; run it after an update of the assets
[group('maps')]
terrains:
    cargo run -q -p maptool --bin terrains

# Sketches dungeons to choose from, in target/sketches, by their seeds; `just sketch seed=7 to=caves/deep` makes the maps of one; what to wish for: maptool/src/bin/sketch.rs
[group('maps')]
sketch *wishes:
    cargo run -q -p maptool --bin sketch -- {{ wishes }}

# Prints the world check's report: what can't be reached, never runs, is never given
[group('check')]
world:
    cargo test -q -p game world -- --nocapture

# Plays the bench's bot players from the start to each boss and fights it (see game/src/bench.rs)
[group('check')]
journeys bosses="Bear,Master,Cyclops,Kagemaru" runs="200":
    BENCH_MONSTER={{bosses}} BENCH_RUNS={{runs}} cargo test -q -p game --release journeys -- --ignored --nocapture

# Shows what a change to the data did to the whole way: run it before, change things, run it again; `just balance keep` compares with now from here on
[group('check')]
balance keep="" monsters="Skull,Bear,Cyclops,Kagemaru,Lizard,Yeti" runs="60":
    BALANCE={{justfile_directory()}}/target/balance.txt BENCH_KEEP={{keep}} BENCH_MONSTER={{monsters}} BENCH_RUNS={{runs}} \
        cargo test -q -p game --release balance -- --ignored --nocapture

# Shows how many of the bench's bot players have what things on the maps take, spells, Scan★, all gear and food, and what they steal, in the end or by the time they get to a boss
[group('check')]
reach boss="" runs="100":
    BENCH_MONSTER={{boss}} BENCH_RUNS={{runs}} cargo test -q -p game --release reach -- --ignored --nocapture

# Shows what each double does in the time it takes, beside its two halves apart and the best the two could do on turns of their own
[group('balance')]
doubles monsters="Kagemaru,Yeti":
    BENCH_MONSTER={{ quote(monsters) }} cargo test -q -p game --release doubles -- --ignored --nocapture

# Plays campaigns of cards against each opponent, a bot for the party (see game/src/card_bench.rs)
[group('check')]
cards runs="20" games="60" who="":
    CARDS_RUNS={{runs}} CARDS_GAMES={{games}} CARDS_WHO={{who}} cargo test -q -p game --release card_campaigns -- --ignored --nocapture

# Builds the web version into web/ (serve it with `python3 -m http.server -d web`)
[group('build')]
web *args:
    cargo build -p web --profile web --target wasm32-unknown-unknown {{args}}
    cp target/wasm32-unknown-unknown/web/web.wasm web/

# Builds the firmware for the RP2350 (flash it with `cargo run --release` in firmware/)
[group('build')]
[working-directory('firmware')]
firmware *args:
    cargo build --release {{args}}

# Builds the firmware and prints the flash and RAM it takes, and web.wasm's size as last built
[group('build')]
size *args: (firmware args)
    #!/usr/bin/env bash
    set -euo pipefail
    # rustup's llvm-tools component has it, else the system's.
    tool=$(find "$(rustc --print sysroot)" -name llvm-size -print -quit)
    # Sections by where they go: flash at 0x10000000, RAM at 0x20000000;
    # .data starts out in flash, copied to RAM.
    "${tool:-llvm-size}" -A target/thumbv8m.main-none-eabihf/release/firmware | awk \
        -v flash_mb={{ if args =~ 'flash-4m' { '4' } else { '16' } }} '
        $3 >= 268435456 && $3 < 536870912 { flash += $2 }
        $3 >= 536870912 { ram += $2 }
        $1 == ".data" { flash += $2 }
        END {
            printf "flash %8.0f KB, %2.0f%% of %d MB\n", flash / 1024, flash / flash_mb / 10485.76, flash_mb
            printf "RAM   %8.0f KB, %2.0f%% of 512 KB, the rest for the stack\n", ram / 1024, ram / 5242.88
        }'
    if [ -f web/web.wasm ]; then
        printf 'web   %8.0f KB\n' "$(($(wc -c < web/web.wasm) / 1024))"
    fi

# Saves pictures of the game's screens in target/shots, or only of those a script's tests take (`(shot name)`)
[group('check')]
shots $SCRIPT_TEST_FILE="" $SCRIPT_TEST_NAME="":
    mkdir -p target/shots
    SHOTS_DIR={{justfile_directory()}}/target/shots cargo test -q -p game -- tests_in_scripts title_shot
