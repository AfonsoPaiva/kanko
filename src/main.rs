mod analyzer;
mod config;
mod git;
mod tui;

use clap::{Parser, Subcommand};
use config::CONFIG;
use git::{diff, trailer};
use std::{env, io, process::ExitCode, time::Instant};

const OVERRIDE: &str = "CONFIRM FALSE POSITIVE";

/// Kanko - Human Attention Protocol for Git commits
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Install the git hooks in the current repository
    Init,
    /// Remove kanko git hooks from the current repository
    Uninstall,
    /// Analyze staged changes (runs automatically on pre-commit)
    Check {
        /// Report secrets and risk scores without opening the TUI
        #[arg(long)]
        dry_run: bool,
    },
    /// Fail if commits since <BASE> leak secrets or skip attestation of critical hunks
    VerifyCi {
        #[arg(long, default_value = "origin/main")]
        base: String,
    },
    /// Append the Kanko-Verified trailer (runs automatically on prepare-commit-msg)
    #[command(hide = true)]
    Trailer { file: String },
}

fn main() -> ExitCode {
    match run(Cli::parse().cmd) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("kanko: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(cmd: Cmd) -> io::Result<bool> {
    env::set_current_dir(git::git(&["rev-parse", "--show-toplevel"])?.trim())?;
    match cmd {
        Cmd::Init => {
            println!("Hooks installed in {}", git::hook::install()?.display());
            Ok(true)
        }
        Cmd::Uninstall => {
            println!("Removed {} kanko hook(s)", git::hook::uninstall()?);
            Ok(true)
        }
        Cmd::Check { dry_run } => check(dry_run),
        Cmd::VerifyCi { base } => verify_ci(&base),
        Cmd::Trailer { file } => trailer::apply(&file).map(|_| true),
    }
}

fn check(dry_run: bool) -> io::Result<bool> {
    let start = Instant::now();
    let hunks = diff::hunks(&["diff", "--cached"])?;
    let (leaks, flagged) = analyzer::analyze(&hunks);
    if dry_run {
        if !leaks.is_empty() {
            tui::alert(&leaks);
        }
        for fl in &flagged {
            println!("FLAGGED {}:{} (risk {})", fl.hunk.file, fl.hunk.start, fl.score);
            fl.questions.iter().for_each(|q| println!("  > {q}"));
        }
        return Ok(leaks.is_empty() && flagged.is_empty());
    }
    if !leaks.is_empty() {
        tui::alert(&leaks);
        if CONFIG.secrets.strict_block || tui::prompt(&format!("Type \"{OVERRIDE}\" to commit anyway: "))? != OVERRIDE {
            return Ok(false);
        }
    }
    if !flagged.is_empty() && !tui::review(&flagged)? {
        return Ok(false);
    }
    let n = flagged.len();
    let id = trailer::patch_id(&hunks);
    let summary = format!(
        "{n}/{n} critical hunks attested ({}s) | Secrets: {} found | Patch: {id}",
        start.elapsed().as_secs(),
        leaks.len()
    );
    trailer::save((n > 0 || !leaks.is_empty()).then_some(summary))?;
    Ok(true)
}

fn verify_ci(base: &str) -> io::Result<bool> {
    let mut ok = true;
    for sha in git::git(&["rev-list", "--no-merges", &format!("{base}..HEAD")])?.lines() {
        let hunks = diff::hunks(&["show", "--format=", sha])?;
        let (leaks, flagged) = analyzer::analyze(&hunks);
        let verified = trailer::matches(&git::git(&["show", "-s", "--format=%B", sha])?, &trailer::patch_id(&hunks));
        let reason = if !leaks.is_empty() && (CONFIG.secrets.strict_block || !verified) {
            format!("{} secret(s) found", leaks.len())
        } else if !flagged.is_empty() && !verified {
            format!("{} critical hunk(s) without valid Kanko-Verified trailer", flagged.len())
        } else {
            continue;
        };
        println!("FAIL {} {reason}", &sha[..7]);
        leaks.iter().for_each(|l| println!("  [{}] {}:{}", l.kind, l.file, l.line));
        ok = false;
    }
    Ok(ok)
}
