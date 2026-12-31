# Language support and extension architecture

Status: implemented 2026-12-31 (directive §11.5). Full VS Code extension compatibility is **not** claimed and is not planned: the VS Code extension host, marketplace and most extension APIs are Microsoft services or run arbitrary code, which conflicts with this project's rules (no unlicensed assets, no mandatory cloud, no execution of unreviewed code).

## 1. Language support today (honest matrix)

The editor is Monaco (MIT), bundled locally by Vite; nothing is fetched at run time.

| Languages | Level | What you get | What you do not get |
|---|---|---|---|
| TypeScript, JavaScript | Syntax | Highlighting, syntax errors, completion and hover from Monaco's built-in worker | Project-wide type checking (semantic validation is off on purpose: there is no project to resolve, and "cannot find module" noise would be wrong) |
| JSON, CSS, SCSS, Less, HTML | Full (built-in) | Validation, completion, hover, formatting | Framework-aware features |
| Markdown | Highlighting + the app's own preview | Live preview, synchronized scrolling | Linting |
| Svelte, Vue | Highlighting only (as HTML) | — | Component diagnostics |
| Rust, Python, YAML, TOML/INI, XML, shell, PowerShell, batch, SQL files, C/C++, C#, Go, Java | Highlighting only | Syntax colours, bracket matching, folding | **No language server runs.** The Problems panel says so, and the status bar names the level for the open file. The absence of problems in these files does not mean they are error-free. |

(SQL *files* can be edited; the application itself never uses a SQL database.)

## 2. Why a language server is not bundled

A language server (rust-analyzer, pyright, …) is a separate program with its own licence, size and update cycle. Starting one would be an automatic process launch and, for most, a toolchain download. It needs a design decision about installation, process ownership and Windows packaging, so it is deferred rather than faked: **Quick Fix, Rename Symbol and project-wide diagnostics are shown disabled with the reason "needs a language server".** The extension model below leaves room for it without changing the data format.

## 3. Declarative extensions (implemented)

An extension is a folder `<data>/extensions/<id>/` containing `cindrix-extension.json`. Settings > Editor > Extensions shows each one, lets you switch it off, and opens the folder. The same folder is used in portable mode (`CindrixData/extensions`).

```json
{
  "id": "ocean",
  "name": "Ocean",
  "version": "1.0.0",
  "license": "MIT",
  "description": "A blue theme and a file type",
  "contributes": {
    "themes": [{ "name": "Ocean Deep", "base": "vs-dark", "colors": { "editor.background": "#001b2e", "editor.foreground": "#cfe8ff" } }],
    "fileAssociations": [{ "extension": "notes", "language": "markdown" }],
    "snippets": [{ "language": "typescript", "items": [{ "prefix": "clg", "body": "console.log($1);", "description": "Log to the console" }] }]
  }
}
```

### Supported capabilities
- **Themes:** editor colour keys to `#hex` values on a `vs`, `vs-dark` or `hc-black` base (up to 200 colours).
- **File associations:** a file extension mapped to a language that is **already built into the editor**.
- **Snippets:** completion snippets (prefix, body, description) for a built-in language.

### Rules enforced by the service (`crates/cindrix-core/src/extensions.rs`)
1. **Licence verification.** `license` must be an SPDX id on the allow-list: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, MPL-2.0, CC0-1.0, Unlicense, 0BSD, Zlib. Missing, unknown or copyleft-strong licences (for example GPL) are **rejected and listed with the reason**; nothing partial is loaded.
2. **No code.** A manifest with `main`, `browser` or `activationEvents` is rejected. Extension files other than the manifest are never read or executed.
3. **Closed vocabulary.** Unknown contribution types are rejected rather than ignored, so an extension that needs more than this cannot silently half-work.
4. **Bounded input.** Manifest ≤ 256 KB, regular file only (no links), folder name must equal `id`, colours validated, limits on counts and lengths.
5. **No network.** Nothing is downloaded; there is no marketplace.

### Unsupported (documented in the UI as well)
Extension code (JavaScript/WASM/native) is never executed; language servers and debug adapters; marketplace browsing or installation; custom tokenizers/TextMate grammars and semantic providers; webview panels, commands, keybinding contributions, notebooks, authentication providers; any Microsoft/VS Code proprietary service or asset. Theme packs taken from the VS Code marketplace are Microsoft-hosted and are not used; a theme must be written (or converted by its author) into the manifest above under a permitted licence.

## 4. Dependency and licence audit for this round

| Component | Use | Licence | Notes |
|---|---|---|---|
| xterm.js (`@xterm/xterm`, `addon-fit`, `addon-search`) | Terminal widget | MIT | Bundled locally; no network |
| portable-pty | ConPTY / Unix PTY | MIT | wezterm project; verified no SQL dependency |
| toml, semver | Manifest parsing, version ranges | MIT OR Apache-2.0 | |
| yaml-rust2 | `pnpm-lock.yaml` | MIT OR Apache-2.0 | |
| sha2 | Installer SHA-256 verification | MIT OR Apache-2.0 | |
| ureq | Installer download (explicit user action only) | MIT OR Apache-2.0 | Host allow-list in code |
| Monaco editor | Editor | MIT | Already adopted |

Checks: `grep -ci sqlite Cargo.lock` and `pnpm-lock.yaml` return 0 after adding these; no Electron; no AI component; no Microsoft asset.
