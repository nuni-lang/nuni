# Using nuni in an editor

Put `nuni` on the editor's PATH or use the absolute path to the binary in the examples.
The editor starts `nuni lsp` and talks to it over standard input and output. nuni looks like Elm, so
the examples use the Elm grammar for colors, for `.nuni` files.

The server checks the project of the nearest `nuni.toml` with the unsaved contents of open
files. That includes the modules in `tests/` and `benchmarks/`. Outside a project it checks the file alone. It offers formatting, quick fixes, hover,
go to definition, document symbols, references, rename and completion. Try typing `List.`
in an expression, or jump to the definition of `List.map`. The first jump writes a read-only
copy of that core module under `$XDG_CACHE_HOME/nuni/core/src` (by default
`~/.cache/nuni/core/src`).

## Helix

Add this to [languages.toml](https://docs.helix-editor.com/languages.html) in the Helix
configuration directory or in the project's `.helix` directory. Helix reads the latter
only in a workspace you have told it to trust.

```toml
[language-server.nuni]
command = "nuni"
args = ["lsp"]

[[language]]
name = "nuni"
scope = "source.nuni"
grammar = "elm"
file-types = ["nuni"]
comment-token = "--"
indent = { tab-width = 4, unit = "    " }
roots = ["nuni.toml"]
language-servers = ["nuni"]
```

For colors, copy the directory `queries/elm` of Helix's runtime to `runtime/queries/nuni` in its configuration directory.

## Neovim

With [Neovim 0.11 or later](https://neovim.io/doc/user/lsp/), add this to `init.lua`.

```lua
vim.filetype.add({ extension = { nuni = "elm" } })
vim.lsp.config("nuni", {
  cmd = { "nuni", "lsp" },
  filetypes = { "elm" },
  root_markers = { "nuni.toml" },
})
vim.lsp.enable("nuni")
```

## Zed

Install the [Elm extension](https://zed.dev/docs/languages/elm). Override its
[server binary](https://zed.dev/docs/configuring-languages) in `settings.json`,
replacing the example path with the full path to nuni.

```json
{
  "file_types": { "Elm": ["nuni"] },
  "lsp": {
    "elm-language-server": {
      "binary": {
        "path": "/absolute/path/to/nuni",
        "arguments": ["lsp"]
      }
    }
  }
}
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
