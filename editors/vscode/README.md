# VS Code extension

For the game's scripts, the `.lisp` files under `game/`: highlighting, and
with [`script-lsp`](../../lsp/README.md) errors as you type, completion and
formatting (on save), and "▶ Run Test" over each test, running `just
script-test` for it.

```
editors/vscode/install.sh
```

builds it (`npm install`, `vsce package`) and installs it in VS Code;
again after changing it. It runs the repository's server with `cargo run`
(the first start builds it): open the repository's folder. To run one
installed with `cargo install --path lsp` instead, set `gameScript.server`
to `script-lsp`.
