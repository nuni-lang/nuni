# Using nuni in an editor

Put `nuni` on the editor's PATH or use the absolute path to the binary in the examples.
The editor starts `nuni lsp` and talks to it over standard input and output. Colors come from the grammar
[tree-sitter-nuni](https://github.com/nuni-lang/tree-sitter-nuni).

The server checks the project of the nearest `nuni.toml` with the unsaved contents of open
files. That includes the modules in `tests/` and `benchmarks/`. Outside a project it checks the file alone. It offers formatting, quick fixes, hover,
go to definition, document symbols, references, rename and completion. Try typing `List.`
in an expression, or jump to the definition of `List.map`. The first jump writes a read-only
copy of that core module under `$XDG_CACHE_HOME/nuni/core/src` (by default
`~/.cache/nuni/core/src`).

## Helix

Clone the grammar's repository. Append its `editors/helix/languages.toml` to `~/.config/helix/languages.toml`,
copy the queries, `editors/helix/*.scm`, to `~/.config/helix/runtime/queries/nuni/`, and run:

```sh
hx --grammar fetch
hx --grammar build
hx --health nuni
```

## Neovim

With [Neovim 0.11 or later](https://neovim.io/doc/user/lsp/), add this to `init.lua`.

```lua
vim.filetype.add({ extension = { nuni = "nuni" } })
vim.lsp.config("nuni", {
  cmd = { "nuni", "lsp" },
  filetypes = { "nuni" },
  root_markers = { "nuni.toml" },
})
vim.lsp.enable("nuni")
```

## Zed

Clone the extension, [zed-nuni](https://github.com/nuni-lang/zed-nuni), run `zed: install dev extension` and
choose its directory. If `nuni` is not on the path, say where it is in `settings.json`:

```json
{ "lsp": { "nuni": { "binary": { "path": "/absolute/path/to/nuni", "arguments": ["lsp"] } } } }
```

Zed lays out a file when it is saved only if the settings say so, as it does that by itself for few languages:

```json
{ "languages": { "Nuni": { "format_on_save": "on" } } }
```

## VS Code

Install an Elm syntax extension that registers the `elm` language ID and
[Simple LSP Client](https://marketplace.visualstudio.com/items?itemName=wdomitrz.simple-lsp-client).
Add this to `settings.json` and reload the window.

```json
{
  "files.associations": { "*.nuni": "elm" },
  "simpleLspClient.servers": {
    "nuni": {
      "cmd": ["nuni", "lsp"],
      "filetypes": ["elm"],
      "formatting": true
    }
  }
}
```
