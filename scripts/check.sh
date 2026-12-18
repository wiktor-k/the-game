#!/bin/sh
# What has to pass before a commit: clippy without warnings, the tests,
# and the scripts formatted. Formats the Rust code first.
set -e
cd "$(dirname "$0")/.."
cargo fmt --all
cargo clippy -q -p game -p script -p sim -p pi -p script-lsp --all-targets -- -D warnings
cargo test -q -p game -p script -p script-lsp
cargo run -q -p script --bin fmt -- --check
echo "All checks passed."
