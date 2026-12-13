use crate::config::Mode;
use std::{fs, io, path::PathBuf};

const HOOKS: [(&str, &str); 3] = [
    ("pre-commit", "check"),
    ("prepare-commit-msg", "trailer \"$1\""),
    ("commit-msg", "msg \"$1\""),
];

fn hooks_dir() -> io::Result<PathBuf> {
    Ok(PathBuf::from(super::git(&["rev-parse", "--git-path", "hooks"])?.trim()))
}

fn is_kanko_line(line: &str) -> bool {
    line.contains("# kanko") || (line.starts_with("exec '") && line.contains("kanko"))
}

/// Install or safely chain kanko into existing shell hooks (Husky, pre-commit, custom scripts).
pub fn install(mode: Option<Mode>) -> io::Result<PathBuf> {
    let dir = hooks_dir()?;
    fs::create_dir_all(&dir)?;
    let exe = std::env::current_exe()?.to_string_lossy().replace('\\', "/");
    let flag = match mode {
        Some(Mode::Tui) => " --mode tui",
        Some(Mode::CommitMsg) => " --mode commit-msg",
        None => "",
    };
    for (name, cmd) in HOOKS {
        let path = dir.join(name);
        let extra = if name == "prepare-commit-msg" { "" } else { flag };
        let snippet = format!("'{exe}' {cmd}{extra} || exit 1 # kanko");
        let content = match fs::read_to_string(&path) {
            Ok(existing) => {
                let mut lines: Vec<&str> = existing.lines().filter(|l| !is_kanko_line(l)).collect();
                let shebang = lines.first().copied().unwrap_or("");
                if !shebang.starts_with("#!") || !shebang.contains("sh") {
                    return Err(io::Error::other(format!(
                        "non-shell hook exists at {} (invoke 'kanko {cmd}' from it manually)",
                        path.display()
                    )));
                }
                lines.insert(1, &snippet);
                format!("{}\n", lines.join("\n"))
            }
            Err(_) => format!("#!/bin/sh\n{snippet}\n"),
        };
        fs::write(&path, content)?;
        #[cfg(unix)]
        fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    }
    Ok(dir)
}

/// Remove only kanko lines from hooks; deletes hook files only if no foreign lines remain.
pub fn uninstall() -> io::Result<usize> {
    let dir = hooks_dir()?;
    let mut removed = 0;
    for (name, _) in HOOKS {
        let path = dir.join(name);
        let Ok(existing) = fs::read_to_string(&path) else { continue };
        if !existing.lines().any(is_kanko_line) {
            continue;
        }
        let kept: Vec<&str> = existing.lines().filter(|l| !is_kanko_line(l)).collect();
        if kept.iter().all(|l| l.trim().is_empty() || l.starts_with("#!")) {
            fs::remove_file(&path)?;
        } else {
            fs::write(&path, format!("{}\n", kept.join("\n")))?;
        }
        removed += 1;
    }
    Ok(removed)
}
