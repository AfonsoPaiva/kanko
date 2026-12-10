use super::{diff::Hunk, git};
use std::{fs, io, path::PathBuf};

const KEY: &str = "Kanko-Verified";

fn state() -> io::Result<PathBuf> {
    Ok(PathBuf::from(git(&["rev-parse", "--git-path", "kanko-verified"])?.trim()))
}

/// Stable 12-hex FNV-1a hash of the diff's changed lines (survives git rebase).
pub fn patch_id(hunks: &[Hunk]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for hunk in hunks {
        for b in hunk.file.bytes().chain([0]) {
            h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
        for line in hunk.changed() {
            for b in line.bytes().chain(*b"\n") {
                h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
            }
        }
    }
    format!("{h:016x}")[..12].to_owned()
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

pub fn matches(msg: &str, id: &str) -> bool {
    let needle = format!("| Patch: {id}");
    msg.lines().any(|l| l.starts_with(KEY) && l.contains(&needle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_id_binds_trailer_to_diff_content() {
        let h1 = vec![Hunk {
            file: "a.rs".into(),
            start: 1,
            lines: vec!["+let x = 1;".into()],
        }];
        let h2 = vec![Hunk {
            file: "a.rs".into(),
            start: 1,
            lines: vec!["+let x = 2;".into()],
        }];
        let id = patch_id(&h1);
        assert_ne!(id, patch_id(&h2));
        let msg = format!("feat: x\n\nKanko-Verified: 1/1 critical hunks attested (2s) | Secrets: 0 found | Patch: {id}\n");
        assert!(matches(&msg, &id));
        assert!(!matches(&msg, &patch_id(&h2)));
        assert!(!matches("feat: x\n\nKanko-Verified: fake\n", &id));
    }
}
