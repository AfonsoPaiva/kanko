use super::git;
use std::{fs, io, path::PathBuf};

const KEY: &str = "Kanko-Verified";

fn state() -> io::Result<PathBuf> {
    Ok(PathBuf::from(git(&["rev-parse", "--git-path", "kanko-verified"])?.trim()))
}

/// Remember the attestation for the tree about to be committed (or forget it).
pub fn save(summary: Option<String>) -> io::Result<()> {
    let path = state()?;
    match summary {
        Some(s) => fs::write(path, format!("{}\n{KEY}: {s}", git(&["write-tree"])?.trim())),
        None => Ok(_ = fs::remove_file(path)),
    }
}

/// prepare-commit-msg: append the saved trailer if it matches the tree being committed.
pub fn apply(msg_file: &str) -> io::Result<()> {
    let path = state()?;
    let Ok(saved) = fs::read_to_string(&path) else { return Ok(()) };
    fs::remove_file(&path)?;
    let (tree, trailer) = saved.split_once('\n').unwrap_or_default();
    if tree == git(&["write-tree"])?.trim() {
        git(&[
            "interpret-trailers",
            "--in-place",
            "--if-exists",
            "replace",
            "--trailer",
            trailer,
            msg_file,
        ])?;
    }
    Ok(())
}

pub fn present(msg: &str) -> bool {
    msg.lines().any(|l| l.starts_with(KEY))
}
