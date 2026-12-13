use super::{diff::Hunk, git};
use std::{fs, io, path::PathBuf, thread, time::Duration};

const KEY: &str = "Kanko-Verified";

fn git_path(name: &str) -> io::Result<PathBuf> {
    Ok(PathBuf::from(git(&["rev-parse", "--git-path", name])?.trim()))
}

fn state() -> io::Result<PathBuf> {
    git_path("kanko-verified")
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

/// True if a saved attestation already matches the exact staged tree.
pub fn is_staged_verified() -> io::Result<bool> {
    let Ok(saved) = fs::read_to_string(state()?) else {
        return Ok(false);
    };
    let (tree, _) = saved.split_once('\n').unwrap_or_default();
    Ok(!tree.is_empty() && tree == git(&["write-tree"])?.trim())
}

/// Handshake with an active editor extension (VS Code) when running without a TTY.
/// Returns `None` if no editor responds within 2s, `Some(true)` if verified, `Some(false)` if cancelled.
pub fn wait_for_editor() -> io::Result<Option<bool>> {
    let (editor, pending, reviewing) = (git_path("kanko-editor")?, git_path("kanko-pending")?, git_path("kanko-reviewing")?);
    if !editor.exists() {
        return Ok(None);
    }
    let _ = fs::remove_file(&reviewing);
    fs::write(&pending, git(&["write-tree"])?.trim())?;
    for _ in 0..40 {
        if reviewing.exists() || !pending.exists() {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    if !reviewing.exists() && pending.exists() {
        let _ = fs::remove_file(&pending);
        let _ = fs::remove_file(&editor);
        return Ok(None);
    }
    for _ in 0..6000 {
        if !reviewing.exists() {
            let ok = is_staged_verified()?;
            if !ok {
                eprintln!("kanko: review cancelled");
            }
            return Ok(Some(ok));
        }
        thread::sleep(Duration::from_millis(100));
    }
    let _ = fs::remove_file(&reviewing);
    Ok(Some(false))
}

/// Append a `Kanko-Verified` trailer directly into a commit message file.
pub fn append(msg_file: &str, summary: &str) -> io::Result<()> {
    let trailer = format!("{KEY}: {summary}");
    git(&[
        "interpret-trailers",
        "--in-place",
        "--if-exists",
        "replace",
        "--trailer",
        &trailer,
        msg_file,
    ])?;
    Ok(())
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
