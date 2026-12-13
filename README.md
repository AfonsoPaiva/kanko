<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.png">
  <img src="assets/logo.png" alt="kanko" width="340">
</picture>

<br><br>

**Stop committing on autopilot.** A fast, 100% local Rust Git hook for active human code review, with no cloud and no paid AI.

[![Release](https://img.shields.io/github/v/release/AfonsoPaiva/kanko?style=flat-square&color=111)](https://github.com/AfonsoPaiva/kanko/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/AfonsoPaiva/kanko/ci.yml?style=flat-square&label=ci)](https://github.com/AfonsoPaiva/kanko/actions/workflows/ci.yml)
[![Website](https://img.shields.io/badge/web-site-111?style=flat-square)](https://afonsopaiva.github.io/kanko/)
[![Rust](https://img.shields.io/badge/rust-1.88%2B-111?style=flat-square)](https://www.rust-lang.org)
[![License](https://img.shields.io/github/license/AfonsoPaiva/kanko?style=flat-square&color=111)](LICENSE)

</div>


## How it works

Inspired by Japan's *Shisa Kanko* (Pointing and Calling), Kanko intercepts `git commit` locally in milliseconds:

- **Blocks secret leaks:** 80+ rules (AWS, GCP/Firebase, Proton/PGP, OpenAI, Anthropic, Stripe, GitHub, DB URIs, `.env`, private keys) plus Shannon entropy and custom `.kanko.secrets`.
- **Filters by risk & AST:** trivial edits pass silently; risky changes open an interactive terminal review.
- **Requires real attestation:** isolates flagged files one at a time and checks that your summary references the diff (rejects gibberish, filler, and copy-paste).
- **Enforces in CI:** appends a patch-bound `Kanko-Verified` trailer on `prepare-commit-msg` so `kanko verify-ci` catches `--no-verify` bypasses.

## Risk Scoring

Every staged hunk is scored independently. Any hunk reaching **50+ points** (`risk_threshold`) flags its file for TUI review (grouped per file, capped to the top 5). Comments and doc files are skipped by heuristics; lockfiles are ignored by default.

| Signal | Examples | Points |
|---|---|---|
| Secret leak | API keys, `.env`, private keys, high entropy | Block |
| Sensitive path | `*auth/*`, `*migrations/*`, `Dockerfile`, `Cargo.toml`, `package.json` | +50 |
| Large change | 30+ added lines (0 removed) or 30+ removed (0 added) | +40 |
| Risky keyword | SQL, `unsafe`/`.unwrap()`, `eval(`, `chmod`/`sudo` | +30 each |
| AST structure | Nested loops, async/concurrency, network I/O | +25 |

## Support

| Language / Tool | Secrets | Risk | AST |
|---|---|---|---|
| ![Rust](https://img.shields.io/badge/Rust-111?style=flat-square&logo=rust&logoColor=fff) | Yes | Yes | Yes |
| ![TypeScript](https://img.shields.io/badge/TypeScript-111?style=flat-square&logo=typescript&logoColor=fff) ![JavaScript](https://img.shields.io/badge/JavaScript-111?style=flat-square&logo=javascript&logoColor=fff) | Yes | Yes | Yes |
| ![Python](https://img.shields.io/badge/Python-111?style=flat-square&logo=python&logoColor=fff) | Yes | Yes | Yes |
| ![Go](https://img.shields.io/badge/Go-111?style=flat-square&logo=go&logoColor=fff) | Yes | Yes | Yes |
| ![C](https://img.shields.io/badge/C-111?style=flat-square&logo=c&logoColor=fff) ![Ruby](https://img.shields.io/badge/Ruby-111?style=flat-square&logo=ruby&logoColor=fff) ![Shell](https://img.shields.io/badge/Shell-111?style=flat-square&logo=gnubash&logoColor=fff) ![Docker](https://img.shields.io/badge/Docker-111?style=flat-square&logo=docker&logoColor=fff) + any text | Yes | Yes | - |
| ![Markdown](https://img.shields.io/badge/Docs_(.md/.txt)-111?style=flat-square&logo=markdown&logoColor=fff) | Yes | Ignored | - |

![Git](https://img.shields.io/badge/Git_Hooks-111?style=flat-square&logo=git&logoColor=fff)
![pre-commit](https://img.shields.io/badge/Husky_%2F_pre--commit-111?style=flat-square&logo=precommit&logoColor=fff)
![GitHub Actions](https://img.shields.io/badge/GitHub_Actions-111?style=flat-square&logo=githubactions&logoColor=fff)
![Linux](https://img.shields.io/badge/Linux-111?style=flat-square&logo=linux&logoColor=fff)
![macOS](https://img.shields.io/badge/macOS-111?style=flat-square&logo=apple&logoColor=fff)
![Windows](https://img.shields.io/badge/Windows-111?style=flat-square)

## Install

```bash
cargo install --git https://github.com/AfonsoPaiva/kanko
```

Prebuilt binaries for Linux, macOS, and Windows are available on [GitHub Releases](https://github.com/AfonsoPaiva/kanko/releases).

## Usage

```bash
kanko init                    # install hooks in TUI mode (chains into Husky, pre-commit)
kanko init --mode commit-msg  # validate the commit message directly (no TUI)
kanko check --dry-run         # preview staged secrets and risk scores without opening the TUI
kanko uninstall               # remove kanko hooks cleanly
```

> Use `--mode commit-msg` (or `mode = "commit-msg"` in `.kanko.toml`) to validate commit messages without showing code or needing an interactive terminal.

## Configuration & CI

Drop an optional `.kanko.toml` in your repo root (see [.kanko.toml.example](.kanko.toml.example)) to tune thresholds, ignore paths, entropy, or `strict_block`.

Verify pull requests in GitHub Actions:

```yaml
- run: kanko verify-ci --base origin/${{ github.base_ref }}
```

## License

[MIT](LICENSE)
