// Starts script-lsp for the game's scripts: the one in the settings
// (`gameScript.server`), else the repository's, with `cargo run`. Its
// "Run Test" lenses run `just script-test` for the test.
const vscode = require('vscode');
const { LanguageClient } = require('vscode-languageclient/node');

let client;

exports.activate = (context) => {
  const server = vscode.workspace.getConfiguration('gameScript').get('server');
  const folder = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
  const run = server
    ? { command: server }
    : { command: 'cargo', args: ['run', '-q', '--release', '-p', 'script-lsp'], options: { cwd: folder } };
  client = new LanguageClient('gameScript', 'Game scripts', { run, debug: run }, {
    documentSelector: [{ language: 'game-script' }],
  });
  client.start();
  context.subscriptions.push(
    vscode.commands.registerCommand('gameScript.runTest', (file, name) => {
      // `just` itself, no shell in between: a name like "Ben's garden"
      // needs no quoting then.
      const run = new vscode.ProcessExecution('just', ['script-test', file, name], { cwd: folder });
      const task = new vscode.Task({ type: 'process' }, vscode.TaskScope.Workspace, name, 'game', run);
      vscode.tasks.executeTask(task);
    }),
  );
};

exports.deactivate = () => client?.stop();
