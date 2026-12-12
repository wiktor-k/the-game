#!/bin/sh
# Builds the extension and installs it in VS Code (`code` on the PATH).
set -e
cd "$(dirname "$0")"
npm install
npx vsce package --allow-missing-repository -o game-script.vsix
code --install-extension game-script.vsix
