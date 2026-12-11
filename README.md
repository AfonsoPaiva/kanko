# Kanko

Human Attention Protocol (*Shisa Kanko* / Pointing and Calling) for Git commits.

Kanko is a fast, 100% local Rust CLI and Git hook that blocks leaked secrets and interrupts autopilot commits by isolating high-risk hunks one at a time in a terminal UI, requiring a brief explanation grounded in the actual diff before committing.

## Features

- **Secret leak blocking:** 80+ built-in rules (AWS, GCP/Firebase, Proton/PGP, OpenAI, Anthropic, Stripe, GitHub, DB URIs, private keys, `.env`, keystores) plus Shannon entropy detection and custom `.kanko.secrets` rules.
- **Smart risk scoring + AST:** Trivial edits pass silently in milliseconds. Uses `tree-sitter` (Rust, TypeScript/JS, Python, Go) to ignore comments/strings and detect structural risks (nested loops, async/concurrency, network I/O) alongside sensitive files, large changes, SQL, `unsafe`/`.unwrap()`, and `eval`/`chmod`/`sudo`.
- **Low-fatigue review:** Groups hunks per file, caps prompts to the top highest-risk files (`max_review_hunks`), and chains cleanly into existing shell hooks (Husky, `pre-commit`, custom scripts).
- **Active attestation:** Rejects gibberish, generic filler, copy-pasted diff lines, and reused phrases; verifies your explanation references what the hunk actually changes.
- **CI enforcement:** Appends a patch-bound `Kanko-Verified` trailer on `prepare-commit-msg` so `kanko verify-ci` catches commits pushed with `--no-verify`.

## Install

```bash
cargo install --git https://github.com/AfonsoPaiva/kanko
```

Or download a prebuilt binary from [GitHub Releases](https://github.com/AfonsoPaiva/kanko/releases), or install from a local checkout:

```bash
cargo install --path .
```

## Quickstart

```bash
kanko init              # install pre-commit and prepare-commit-msg hooks
kanko check --dry-run   # inspect staged secrets and risk scores without opening the TUI
kanko uninstall         # remove kanko hooks
```

Once initialized, `git commit` runs Kanko automatically. *(Note: commits that trigger the TUI require an interactive terminal.)*

## Configuration

Optional `.kanko.toml` in the repository root (see [.kanko.toml.example](.kanko.toml.example)):

```toml
[general]
risk_threshold = 50
min_attestation_words = 4
max_review_hunks = 5
ignore_paths = ["*.lock", "package-lock.json", "yarn.lock", "pnpm-lock.yaml"]

[secrets]
enabled = true
strict_block = true
entropy_threshold = 4.5
allowlist_patterns = []
rules_file = ".kanko.secrets"

[heuristics]
large_addition_lines = 30
sensitive_paths = ["*auth/*", "*migrations/*", "Dockerfile", "Cargo.toml", "package.json"]
```

## CI Verification

Prevent `--no-verify` bypasses in pull requests:

```yaml
- run: kanko verify-ci --base origin/${{ github.base_ref }}
```

## License

MIT - see [LICENSE](LICENSE).
