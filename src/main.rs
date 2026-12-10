mod analyzer;
mod git;
mod tui;

use clap::{Parser, Subcommand};
use std::{io, process::ExitCode};

/// Kanko - Human Attention Protocol for Git commits
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Install the pre-commit hook in the current repository
    Init,
    /// Analyze staged changes (runs automatically on pre-commit)
    Check,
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
    Ok(match cmd {
        Cmd::Init => {
            println!("Hook installed at {}", git::hook::install()?.display());
            true
        }
        Cmd::Check => match analyzer::analyze(&git::diff::staged()?) {
            Err(leaks) => {
                tui::alert(&leaks);
                false
            }
            Ok(flagged) => flagged.is_empty() || tui::review(&flagged)?,
        },
    })
}
