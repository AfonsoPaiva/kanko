<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.png">
  <img src="assets/logo.png" alt="kanko" width="340">
</picture>

<br><br>

**Stop committing on autopilot.** A fast, 100% local Rust Git hook for active human code review. No cloud, no paid AI.

[![Release](https://img.shields.io/github/v/release/AfonsoPaiva/kanko?style=flat-square&color=111)](https://github.com/AfonsoPaiva/kanko/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/AfonsoPaiva/kanko/ci.yml?style=flat-square&label=ci)](https://github.com/AfonsoPaiva/kanko/actions/workflows/ci.yml)
[![Website](https://img.shields.io/badge/web-site-111?style=flat-square)](https://afonsopaiva.github.io/kanko/)
[![VS Code](https://img.shields.io/badge/VS_Code-extension-111?style=flat-square)](https://marketplace.visualstudio.com/items?itemName=paiva01.kanko-git)
[![Rust](https://img.shields.io/badge/rust-1.88%2B-111?style=flat-square)](https://www.rust-lang.org)
[![License](https://img.shields.io/github/license/AfonsoPaiva/kanko?style=flat-square&color=111)](LICENSE)

</div>

## How it works

Kanko runs locally on every commit in milliseconds:

- **Blocks secret leaks:** 80+ rules (cloud, AI, auth, DB URIs, env files, private keys), Shannon entropy, and custom rules.
- **Filters by risk & AST:** trivial edits pass silently; risky changes require verification.
- **Two verification modes:** interactive pre-commit review (TUI or native VS Code UI) or direct commit-message validation against the staged diff with zero popups.
- **Enforces in CI:** signs verified commits with a patch-bound trailer to catch bypassed hooks.

## Risk Scoring

Each staged hunk is scored independently. Any hunk at **50+ points** flags its file (capped to the top 5). Comments, docs, and lockfiles are skipped.

| Signal | Examples | Points |
|---|---|---|
| Secret leak | API keys, env files, private keys, high entropy | Block |
| Sensitive path | Auth, migrations, Dockerfiles, package manifests | +50 |
| Large change | 30+ pure added or 30+ pure removed lines | +40 |
| Risky keyword | SQL, unsafe/unwrap, eval, chmod/sudo | +30 each |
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
![VS Code](https://img.shields.io/badge/VS_Code-111?style=flat-square)
![GitHub Actions](https://img.shields.io/badge/GitHub_Actions-111?style=flat-square&logo=githubactions&logoColor=fff)
![Linux](https://img.shields.io/badge/Linux-111?style=flat-square&logo=linux&logoColor=fff)
![macOS](https://img.shields.io/badge/macOS-111?style=flat-square&logo=apple&logoColor=fff)
![Windows](https://img.shields.io/badge/Windows-111?style=flat-square)

## Install

```bash
cargo install --git https://github.com/AfonsoPaiva/kanko
```

Prebuilt binaries: [GitHub Releases](https://github.com/AfonsoPaiva/kanko/releases) | Editor integration: [VS Code Extension](https://marketplace.visualstudio.com/items?itemName=paiva01.kanko-git)

## Usage

```bash
kanko init                    # pre-commit mode: interactive TUI / VS Code review
kanko init --mode commit-msg  # commit-msg mode: validate commit message directly
kanko check --dry-run         # preview staged secrets and risk scores
kanko uninstall               # remove kanko hooks
```

## Config & CI

Add an optional .kanko.toml (see [.kanko.toml.example](.kanko.toml.example)) to customize mode, thresholds, ignored paths, entropy, or strict blocking.

```yaml
- run: kanko verify-ci --base origin/${{ github.base_ref }}
```

## License

[MIT](LICENSE)
