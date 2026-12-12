// Starts script-lsp for the game's scripts: the one in the settings
// (`gameScript.server`), else the repository's, with `cargo run`.
const vscode = require('vscode');
const { LanguageClient } = require('vscode-languageclient/node');

let client;

exports.activate = () => {
  const server = vscode.workspace.getConfiguration('gameScript').get('server');
  const folder = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
  const run = server
    ? { command: server }
    : { command: 'cargo', args: ['run', '-q', '--release', '-p', 'script-lsp'], options: { cwd: folder } };
  client = new LanguageClient('gameScript', 'Game scripts', { run, debug: run }, {
    documentSelector: [{ language: 'game-script' }],
  });
  client.start();
};

exports.deactivate = () => client?.stop();
