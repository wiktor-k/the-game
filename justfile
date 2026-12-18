# Formats the code, then fails on clippy warnings, tests or unformatted scripts
check:
    cargo fmt --all
    cargo clippy -q -p game -p script -p sim -p pi -p script-lsp --all-targets -- -D warnings
    cargo test -q -p game -p script -p script-lsp
    cargo run -q -p script --bin fmt -- --check
