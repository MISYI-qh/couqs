# Using couqs in editors

Two parts: **colors** (a grammar) and **live errors** (the `chyls-lsp` program, a language server). Install the binaries first (see README), so `chyls-lsp` is on your PATH.

## VS Code

Install `couqs-vscode.vsix` from the GitHub release: Extensions > ... > Install from VSIX. It gives colors, the logo icon, 4-space settings, and live errors through `chyls-lsp` (setting `couqs.serverPath` if it is not on the PATH).

## Acode (Android)

Install `couqs-acode.zip` from the release as a plugin zip. It gives colors for `.cqs` files and the couqs logo as their file icon (Acode Settings, Icon theme, `couqs`). Live errors are not available in Acode; use `chyls file.cqs` in Termux.

## Sublime Text, TextMate, other editors that read TextMate grammars

Use `couqs.tmLanguage.json` from the release (also in `editors/vscode/syntaxes/`).

## Neovim (0.8+)

Live errors:

```lua
vim.filetype.add({ extension = { cqs = 'couqs' } })
vim.api.nvim_create_autocmd('FileType', {
  pattern = 'couqs',
  callback = function()
    vim.bo.expandtab = true
    vim.bo.shiftwidth = 4
    vim.lsp.start({ name = 'couqs', cmd = { 'chyls-lsp' }, root_dir = vim.fn.getcwd() })
  end,
})
```

Colors: use `editors/tree-sitter-couqs` with nvim-treesitter (custom parser).

## Helix

`~/.config/helix/languages.toml`:

```toml
[language-server.couqs]
command = "chyls-lsp"

[[language]]
name = "couqs"
scope = "source.couqs"
file-types = ["cqs"]
language-servers = ["couqs"]
indent = { tab-width = 4, unit = "    " }
```

Colors: add the grammar from `editors/tree-sitter-couqs` under `[[grammar]]`.

## Emacs (eglot)

```elisp
(define-derived-mode couqs-mode prog-mode "couqs")
(add-to-list 'auto-mode-alist '("\\.cqs\\'" . couqs-mode))
(with-eval-after-load 'eglot
  (add-to-list 'eglot-server-programs '(couqs-mode . ("chyls-lsp"))))
```

## Any other editor with LSP support (Kate, Zed, Sublime LSP, ...)

Point it at the command `chyls-lsp` (stdio) for files ending in `.cqs`.

> Tested here: the TextMate grammar (with the real vscode-textmate engine), the Acode mode (with the real Ace engine), the Tree-sitter grammar (generate + parse) and the language server (a scripted LSP session). The editor configs above are not tested in the editors themselves.

## File icon in Neovim (nvim-web-devicons)

```lua
require('nvim-web-devicons').set_icon({ cqs = { icon = 'Q', color = '#d0351a', name = 'Couqs' } })
```
