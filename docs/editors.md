# Using elmx in an editor

Put `elmx` on the editor's PATH or use the absolute path to the binary in the examples.
The editor starts `elmx lsp` and talks to it over standard input and output. Enable one
Elm server at a time to avoid duplicate diagnostics and edits.

The server checks the project of the nearest `elmx.toml` with the unsaved contents of open
files. That includes the modules in `tests/` and `benchmarks/`. Outside a project it checks the file alone. It offers formatting, quick fixes, hover,
go to definition, document symbols, references, rename and completion. Try typing `List.`
in an expression, or jump to the definition of `List.map`. The first jump writes a read-only
copy of that core module under `$XDG_CACHE_HOME/elmx/core/src` (by default
`~/.cache/elmx/core/src`).

## Helix

Add this to [languages.toml](https://docs.helix-editor.com/languages.html) in the Helix
configuration directory or in the project's `.helix` directory. Helix reads the latter
only in a workspace you have told it to trust.

```toml
[language-server.elmx]
command = "elmx"
args = ["lsp"]

[[language]]
name = "elm"
roots = ["elmx.toml"]
language-servers = ["elmx"]
```

## Neovim

With [Neovim 0.11 or later](https://neovim.io/doc/user/lsp/), add this to `init.lua`.

```lua
vim.lsp.config("elmx", {
  cmd = { "elmx", "lsp" },
  filetypes = { "elm" },
  root_markers = { "elmx.toml" },
})
vim.lsp.enable("elmx")
```

## Zed

Install the [Elm extension](https://zed.dev/docs/languages/elm). Override its
[server binary](https://zed.dev/docs/configuring-languages) in `settings.json`,
replacing the example path with the full path to elmx.

```json
{
  "lsp": {
    "elm-language-server": {
      "binary": {
        "path": "/absolute/path/to/elmx",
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
  "simpleLspClient.servers": {
    "elmx": {
      "cmd": ["elmx", "lsp"],
      "filetypes": ["elm"],
      "formatting": true
    }
  }
}
```
