# VS Code extension

For the game's scripts, the `.lisp` files under `game/`: highlighting, and
with [`script-lsp`](../../lsp/README.md) errors as you type, completion and
formatting (on save), and over each test "▶ Run Test", as `just
script-test` runs it, and "▶ Play": the game where the test sets out, in the
debugger.

```
editors/vscode/install.sh
```

builds the server, as a release (`cargo install`, to `~/.cargo/bin`), and
the extension (`npm install`, `vsce package`), and installs both over the
last ones; then reload VS Code's window. On Windows
`editors\vscode\install.bat` does, installing Node.js with `winget` first
if there's no `npm`. Open the repository's folder to work on it.

Run it again when the scripts' language has changed, after a pull say: the
server says so when it starts, as it would take what's new for mistakes.
Another server can be named in `gameScript.server`. Tests, "Play" and the
debugger run `cargo` themselves, so they need neither `just` nor a shell.

## Debugger

"▶ Play" over a test, or F5 in a script for its first test, opens the
simulator there. The Debug Console shows each line of the scripts as it
runs, whose it is and where.

- A breakpoint (F9) stops the game before that line, whoever runs it, or
  the next that does something. What monsters do in battle has none.
- F10 goes on to the next line anyone runs, F5 to the next breakpoint; the
  game runs in between, as ever, so there may be a text to read first.
- Stopped, the Variables show the gold, the map, the flags that are set and
  the bag. The mouse over a flag or an item in a script shows what it is
  now, and the Watch and the console know them by name.
- The Call Stack has the line it's stopped before, and what others are in
  the middle of.

Saves made then aren't kept. The debugger is the simulator itself, over the
[Debug Adapter Protocol](https://microsoft.github.io/debug-adapter-protocol/)
(`just debug`, `sim/src/debug.rs`), so other editors that speak it can use
it.
