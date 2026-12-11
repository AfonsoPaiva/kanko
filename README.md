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

---

## How it works

Inspired by Japan's *Shisa Kanko* (Pointing and Calling), Kanko intercepts `git commit` locally in milliseconds:

- **Blocks secret leaks:** 80+ rules (AWS, GCP/Firebase, Proton/PGP, OpenAI, Anthropic, Stripe, GitHub, DB URIs, `.env`, private keys) plus Shannon entropy and custom `.kanko.secrets`.
- **Filters by risk & AST:** trivial edits pass silently; risky changes (sensitive paths, SQL, `unsafe`/`.unwrap()`, `eval`/`chmod`/`sudo`, large diffs, AST nested loops, async, and network I/O) trigger review.
- **Requires real attestation:** isolates flagged files one at a time in a TUI and checks that your summary actually references the diff (rejects gibberish, generic filler, and copy-paste).
- **Enforces in CI:** appends a patch-bound `Kanko-Verified` trailer on `prepare-commit-msg` so `kanko verify-ci` catches `--no-verify` bypasses.

**Languages:** AST + Risk + Secrets for **Rust, TypeScript, JavaScript, Python, Go** | Risk + Secrets for any language.

## Install

```bash
cargo install --git https://github.com/AfonsoPaiva/kanko
```

Prebuilt binaries for Linux, macOS, and Windows are available on [GitHub Releases](https://github.com/AfonsoPaiva/kanko/releases).

## Usage

```bash
kanko init              # install or chain into existing shell hooks (Husky, pre-commit)
kanko check --dry-run   # preview staged secrets and risk scores without opening the TUI
kanko uninstall         # remove kanko hooks cleanly
```

> Interactive review runs inside `git commit` from a terminal.

## Configuration & CI

Drop an optional `.kanko.toml` in your repo root (see [.kanko.toml.example](.kanko.toml.example)) to tune thresholds, ignore paths, entropy, or `strict_block`.

Verify pull requests in GitHub Actions:

```yaml
- run: kanko verify-ci --base origin/${{ github.base_ref }}
```

## License

[MIT](LICENSE)
