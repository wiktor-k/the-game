# script-lsp

A language server for the game's scripts, the `.lisp` files under `game/`
(not scripts inside `.tmx` maps):

- Errors as you type: the open file compiled as `game/build.rs` would, with
  the game's data (items, skills, cards, party, consts, monsters) as it is
  in the editor, or on disk. A broken data file shows in what's open too,
  named.
- Formatting, as `cargo run -p script --bin fmt`.

It speaks LSP over standard input and output.

## Helix

`.helix/languages.toml` sets it up for the repository: open Helix in its
folder. It runs the server with `cargo run`, so it's always the current
one (the first start builds it).

## Elsewhere

`cargo install --path lsp` puts `script-lsp` on the `PATH`; point the
editor at it for `.lisp` files under `game/`.
