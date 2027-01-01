#!/bin/sh
# Builds the language server and the extension and installs both, over the
# ones from last time: the server with cargo, the extension in VS Code
# (`code` on the PATH).
set -e
cd "$(dirname "$0")"
cargo install --locked --force --path ../../lsp
npm install
npx vsce package --allow-missing-repository -o game-script.vsix
code --install-extension game-script.vsix --force
