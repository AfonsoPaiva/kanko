mod analyzer;
mod config;
mod git;
mod tui;

use clap::{Parser, Subcommand};
use config::{CONFIG, Mode};
use git::{diff, trailer};
use serde::Serialize;
use std::{collections::HashSet, env, fs, io, process::ExitCode, time::Instant};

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
    Init {
        /// Review mode: `tui` (interactive diff review) or `commit-msg` (validate commit message without TUI)
        #[arg(long, value_enum)]
        mode: Option<Mode>,
    },
    /// Remove kanko git hooks from the current repository
    Uninstall,
    /// Analyze staged changes (runs automatically on pre-commit)
    Check {
        /// Report secrets and risk scores without opening the TUI
        #[arg(long)]
        dry_run: bool,
        /// Output secrets and flagged files as JSON (implies no TUI)
        #[arg(long)]
        json: bool,
        /// Include unstaged and untracked files (for live editor checks)
        #[arg(long)]
        all: bool,
        #[arg(long, value_enum)]
        mode: Option<Mode>,
    },
    /// Fail if commits since <BASE> leak secrets or skip attestation of critical hunks
    VerifyCi {
        #[arg(long, default_value = "origin/main")]
        base: String,
    },
    /// Append the Kanko-Verified trailer (runs automatically on prepare-commit-msg)
    #[command(hide = true)]
    Trailer { file: String },
    /// Validate the commit message against staged risks (runs automatically on commit-msg)
    #[command(hide = true)]
    Msg {
        file: String,
        #[arg(long, value_enum)]
        mode: Option<Mode>,
    },
    /// Validate an explanation for a staged file or stamp the reviewed tree (editor integrations)
    #[command(hide = true)]
    Attest {
        #[arg(long)]
        file: Option<String>,
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        seen: Vec<String>,
        /// Save the Kanko-Verified stamp for the current staged tree
        #[arg(long)]
        stamp: bool,
    },
}

#[derive(Serialize)]
struct JsonReport<'a> {
    leaks: &'a [analyzer::secrets::Leak],
    flagged: Vec<JsonFlagged<'a>>,
}

#[derive(Serialize)]
struct JsonFlagged<'a> {
    file: &'a str,
    start: usize,
    score: u32,
    questions: &'a [String],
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
        Cmd::Init { mode } => {
            println!("Hooks installed in {}", git::hook::install(mode)?.display());
            Ok(true)
        }
        Cmd::Uninstall => {
            println!("Removed {} kanko hook(s)", git::hook::uninstall()?);
            Ok(true)
        }
        Cmd::Check { dry_run, json, all, mode } => check(dry_run, json, all, mode),
        Cmd::VerifyCi { base } => verify_ci(&base),
        Cmd::Trailer { file } => trailer::apply(&file).map(|_| true),
        Cmd::Msg { file, mode } => verify_msg(&file, mode),
        Cmd::Attest { file, text, seen, stamp } => attest_cmd(file, text, seen, stamp),
    }
}

fn check(dry_run: bool, json: bool, all: bool, mode: Option<Mode>) -> io::Result<bool> {
    let start = Instant::now();
    let hunks = if all {
        diff::working()?
    } else {
        diff::hunks(&["diff", "--cached"])?
    };
    let (leaks, flagged) = analyzer::analyze(&hunks);
    if json {
        let report = JsonReport {
            leaks: &leaks,
            flagged: flagged
                .iter()
                .map(|fl| JsonFlagged {
                    file: &fl.hunk.file,
                    start: fl.hunk.start,
                    score: fl.score,
                    questions: &fl.questions,
                })
                .collect(),
        };
        println!("{}", serde_json::to_string(&report).map_err(io::Error::other)?);
        return Ok(leaks.is_empty() && flagged.is_empty());
    }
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
    if mode.unwrap_or(CONFIG.general.mode) == Mode::CommitMsg || trailer::is_staged_verified()? {
        return Ok(true);
    }
    if !flagged.is_empty() {
        if !tui::has_tty()
            && let Some(ok) = trailer::wait_for_editor()?
        {
            return Ok(ok);
        }
        if !tui::review(&flagged)? {
            return Ok(false);
        }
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

fn attest_cmd(file: Option<String>, text: Option<String>, seen: Vec<String>, stamp: bool) -> io::Result<bool> {
    let hunks = diff::hunks(&["diff", "--cached"])?;
    let (leaks, flagged) = analyzer::analyze(&hunks);
    if stamp {
        if !leaks.is_empty() && CONFIG.secrets.strict_block {
            return Ok(false);
        }
        let n = flagged.len();
        let id = trailer::patch_id(&hunks);
        let summary = format!(
            "{n}/{n} critical hunks attested (editor) | Secrets: {} found | Patch: {id}",
            leaks.len()
        );
        trailer::save((n > 0 || !leaks.is_empty()).then_some(summary))?;
        return Ok(true);
    }
    let (Some(file), Some(text)) = (file, text) else {
        return Err(io::Error::other("--file and --text are required unless --stamp is set"));
    };
    let Some(fl) = flagged.iter().find(|f| f.hunk.file == file) else {
        return Ok(true);
    };
    let seen: HashSet<String> = seen.into_iter().collect();
    match analyzer::attest::verify(&text, &fl.hunk, &seen) {
        Ok(phrase) => {
            println!("{phrase}");
            Ok(true)
        }
        Err(reason) => {
            eprintln!("{}", reason.trim());
            Ok(false)
        }
    }
}

fn verify_msg(msg_file: &str, mode: Option<Mode>) -> io::Result<bool> {
    if mode.unwrap_or(CONFIG.general.mode) != Mode::CommitMsg {
        return Ok(true);
    }
    let hunks = diff::hunks(&["diff", "--cached"])?;
    let (leaks, flagged) = analyzer::analyze(&hunks);
    if flagged.is_empty() && leaks.is_empty() {
        return Ok(true);
    }
    let raw = fs::read_to_string(msg_file)?;
    let id = trailer::patch_id(&hunks);
    if trailer::matches(&raw, &id) {
        return Ok(true);
    }
    let msg = raw
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("Kanko-Verified:"))
        .collect::<Vec<_>>()
        .join(" ");
    if msg.trim().is_empty() {
        return Ok(true);
    }
    if !flagged.is_empty() {
        let combined = combine(&flagged);
        if let Err(reason) = analyzer::attest::verify(&msg, &combined, &HashSet::new()) {
            let max_risk = flagged.iter().map(|f| f.score).max().unwrap_or(0);
            let files: Vec<&str> = flagged.iter().map(|f| f.hunk.file.as_str()).collect();
            eprintln!(
                "kanko: commit message flagged (risk {max_risk} in {}) - {}",
                files.join(", "),
                reason.trim()
            );
            return Ok(false);
        }
    }
    let n = flagged.len();
    let summary = format!(
        "{n}/{n} critical hunks attested (commit-msg) | Secrets: {} found | Patch: {id}",
        leaks.len()
    );
    trailer::append(msg_file, &summary)?;
    Ok(true)
}

fn combine(flagged: &[analyzer::heuristics::Flagged]) -> diff::Hunk {
    if flagged.len() == 1 {
        return flagged[0].hunk.clone();
    }
    let mut lines = Vec::new();
    for fl in flagged {
        lines.push(format!("+{}", fl.hunk.file));
        lines.extend(fl.hunk.lines.iter().cloned());
    }
    diff::Hunk {
        file: "staged changes".into(),
        start: 1,
        lines,
    }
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
