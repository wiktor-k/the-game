// Starts script-lsp for the game's scripts: the one in the settings
// (`gameScript.server`), else the repository's, with `cargo run`. Its
// "Run Test" lenses run `just script-test` for the test. "Play" ones debug
// it, as does F5 in a script, its first test: `just debug` is the debugger.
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
  const debugging = (file, test) => ({ type: 'gameScript', request: 'launch', name: test || 'Play', file, test });
  context.subscriptions.push(
    // `just` itself, no shell in between: a name like "Ben's garden" needs
    // no quoting then.
    vscode.commands.registerCommand('gameScript.runTest', (file, name) => {
      const run = new vscode.ProcessExecution('just', ['script-test', file, name], { cwd: folder });
      const task = new vscode.Task({ type: 'process' }, vscode.TaskScope.Workspace, name, 'game', run);
      vscode.tasks.executeTask(task);
    }),
    vscode.commands.registerCommand('gameScript.playTest', (file, name) =>
      vscode.debug.startDebugging(vscode.workspace.workspaceFolders?.[0], debugging(file, name)),
    ),
    vscode.debug.registerDebugConfigurationProvider('gameScript', {
      // F5 without a launch.json: the script that's open, its first test.
      resolveDebugConfiguration: (_, config) => {
        const script = vscode.window.activeTextEditor?.document;
        if (config.type || /^\(test /m.test(script?.getText() ?? '')) {
          return config.type ? config : debugging(script.fileName);
        }
        vscode.window.showErrorMessage('A test sets the scene to play, and there is none here: open a script with one.');
      },
    }),
    vscode.debug.registerDebugAdapterDescriptorFactory('gameScript', {
      createDebugAdapterDescriptor: ({ configuration: { file, test, line } }) =>
        new vscode.DebugAdapterExecutable('just', ['debug', file, test ?? '', `${line ?? ''}`], { cwd: folder }),
    }),
    vscode.debug.registerDebugAdapterTrackerFactory('gameScript', {
      createDebugAdapterTracker: () => ({
        onExit: (code) => {
          if (code) {
            vscode.window.showErrorMessage("The game didn't start: see Problems for a mistake in a script, or run `just debug` in a terminal.");
          }
        },
      }),
    }),
    // What's under the mouse, a flag or an item, dashes and all.
    vscode.languages.registerEvaluatableExpressionProvider('game-script', {
      provideEvaluatableExpression: (document, position) => {
        const range = document.getWordRangeAtPosition(position, /[^\s()"]+/);
        return range && new vscode.EvaluatableExpression(range);
      },
    }),
  );
};

exports.deactivate = () => client?.stop();
