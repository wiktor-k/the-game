# Tasks for `just` (https://just.systems); `just --list` shows them.
# Extra arguments to `web` and `firmware` go to cargo, e.g.
# `just firmware --features flash-4m`.

# Formats the code, then fails on clippy warnings, tests or unformatted scripts
[group('check')]
check: format checks

# The same for GitHub's checks (.github/workflows/check.yml), failing on unformatted code too
[group('check')]
ci: && checks
    cargo fmt --all --check

[private]
format:
    cargo fmt --all

[private]
checks:
    cargo clippy -q -p game -p script -p sim -p pi -p script-lsp --all-targets -- -D warnings
    cargo test -q -p game -p script -p script-lsp
    cargo run -q -p script --bin fmt -- --check

# Runs the tests in a script, or only the one named, e.g. `just script-test game/maps/frog.lisp`
[group('check')]
script-test $SCRIPT_TEST_FILE $SCRIPT_TEST_NAME="":
    cargo test -q -p game tests_in_scripts

# Prints the world check's report: what can't be reached, never runs, is never given
[group('check')]
world:
    cargo test -q -p game world -- --nocapture

# Plays the bench's bot players from the start to each boss and fights it (see game/src/bench.rs)
[group('check')]
journeys bosses="Bear,Master,Cyclops,Kagemaru" runs="200":
    BENCH_MONSTER={{bosses}} BENCH_RUNS={{runs}} cargo test -q -p game --release journeys -- --ignored --nocapture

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
