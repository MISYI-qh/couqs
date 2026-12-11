// couqs VS Code extension: colors come from the TextMate grammar, live errors
// come from the chyls-lsp language server (if it is installed).
const vscode = require('vscode');
const { LanguageClient } = require('vscode-languageclient/node');

let client;

function activate(context) {
  const command = vscode.workspace.getConfiguration('couqs').get('serverPath') || 'chyls-lsp';
  client = new LanguageClient(
    'couqs',
    'couqs',
    { command, args: [] },
    { documentSelector: [{ scheme: 'file', language: 'couqs' }, { scheme: 'untitled', language: 'couqs' }] }
  );
  client.start().catch((err) => {
    vscode.window.showWarningMessage(
      'couqs: could not start "' + command + '" (live error checking is off, colors still work). ' + err.message
    );
  });
  context.subscriptions.push({ dispose: () => { if (client) { client.stop(); } } });
}

function deactivate() {
  return client ? client.stop() : undefined;
}

module.exports = { activate, deactivate };
