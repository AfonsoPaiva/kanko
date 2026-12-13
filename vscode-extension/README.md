# Kanko

Stop committing on autopilot. Kanko is a fast, 100% local Git hook in Rust that blocks secret leaks and requires active human review on high-risk commits, integrated directly into VS Code with native UI.

**Website:** [afonsopaiva.github.io/kanko](https://afonsopaiva.github.io/kanko/) | **Source:** [github.com/AfonsoPaiva/kanko](https://github.com/AfonsoPaiva/kanko)

![Kanko in VS Code](https://raw.githubusercontent.com/AfonsoPaiva/kanko/main/vscode-extension/demo-kanko-vscode.gif)

## How it works

- **Secret leak protection:** Scans changes locally on save and commit (80+ credential rules, `.env`/keystores, Shannon entropy). Highlights leaks in the editor and blocks commits before credentials reach Git.
- **Native commit review (`tui` mode):** Trivial edits pass silently. When you click Commit on high-risk code (sensitive paths, SQL, `unsafe`/`.unwrap()`, `eval`/`chmod`/`sudo`, large changes, AST nested loops/async/network I/O), Kanko opens the native Diff viewer and input prompt so you describe the change before committing with any commit message you want.
- **Commit message check (`commit-msg` mode):** Validates your commit message directly against the staged diff with zero popups.
- **Zero clutter:** A single `Kanko` shield button in the bottom-left status bar opens the configuration menu (switch mode, edit `.kanko.toml`, edit `.kanko.secrets`, install or remove hooks).

## Requirements

Install the `kanko` CLI binary first:

```bash
cargo install --git https://github.com/AfonsoPaiva/kanko
```

Or download a prebuilt binary for Linux, macOS, or Windows from [GitHub Releases](https://github.com/AfonsoPaiva/kanko/releases). If `kanko` is not on your `PATH`, set `kanko.binaryPath` in VS Code Settings.

## Commands

Click **Kanko** in the bottom-left status bar, or run from the Command Palette:

- `Kanko: Configure` (switch mode, edit `.kanko.toml` / `.kanko.secrets`, install/uninstall hooks)
- `Kanko: Review Changes`
- `Kanko: Switch Mode (TUI / commit-msg)`

## License

[MIT](LICENSE)
