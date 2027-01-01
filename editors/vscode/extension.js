// Starts script-lsp for the game's scripts, the one the install script put
// on the PATH unless the settings name another (`gameScript.server`). Its
// "Run Test" lenses run the test as `just script-test` does. "Play" ones
// debug it, as does F5 in a script, its first test: the simulator is the
// debugger, as in `just debug`. Cargo itself is run each time, no shell in
// between: Windows has none that `just` likes, and a name like "Ben's
// garden" needs no quoting then.
const vscode = require('vscode');
const { LanguageClient } = require('vscode-languageclient/node');

let client;

exports.activate = (context) => {
  const server = vscode.workspace.getConfiguration('gameScript').get('server');
  const folder = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
  const run = { command: server || 'script-lsp' };
  // Tells the server when one changes on disk: it keeps what it's read.
  const files = vscode.workspace.createFileSystemWatcher('**/game/**/*.{lisp,tmx}');
  client = new LanguageClient('gameScript', 'Game scripts', { run, debug: run }, {
    documentSelector: [{ language: 'game-script' }],
    synchronize: { fileEvents: files },
  });
  client.start().catch(() =>
    vscode.window.showErrorMessage(`${run.command} didn't start: run editors/vscode/install again.`),
  );
  const debugging = (file, test) => ({ type: 'gameScript', request: 'launch', name: test || 'Play', file, test });
  context.subscriptions.push(
    files,
    vscode.commands.registerCommand('gameScript.runTest', (file, name) => {
      const run = new vscode.ProcessExecution('cargo', ['test', '-q', '-p', 'game', 'tests_in_scripts'], {
        cwd: folder,
        env: { SCRIPT_TEST_FILE: file, SCRIPT_TEST_NAME: name },
      });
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
        new vscode.DebugAdapterExecutable(
          'cargo',
          ['run', '-q', '-p', 'sim', '--', '--debug', file, '--test', test ?? '', '--line', `${line ?? ''}`],
          { cwd: folder },
        ),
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
