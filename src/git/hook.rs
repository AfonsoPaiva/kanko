use std::{
    fs, io,
    path::{Path, PathBuf},
};

const HOOKS: [(&str, &str); 2] = [("pre-commit", "check"), ("prepare-commit-msg", "trailer \"$1\"")];

fn hooks_dir() -> io::Result<PathBuf> {
    Ok(PathBuf::from(super::git(&["rev-parse", "--git-path", "hooks"])?.trim()))
}

/// Install the kanko hooks (without overwriting foreign hooks).
pub fn install() -> io::Result<PathBuf> {
    let dir = hooks_dir()?;
    let foreign = |p: &Path| fs::read_to_string(p).is_ok_and(|s| !s.contains("kanko"));
    if let Some(p) = HOOKS.iter().map(|(name, _)| dir.join(name)).find(|p| foreign(p)) {
        return Err(io::Error::other(format!(
            "hook already exists at {} (chain manually by adding 'kanko check' / 'kanko trailer \"$1\"')",
            p.display()
        )));
    }
    fs::create_dir_all(&dir)?;
    let exe = std::env::current_exe()?.to_string_lossy().replace('\\', "/");
    for (name, cmd) in HOOKS {
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\nexec '{exe}' {cmd}\n"))?;
        #[cfg(unix)]
        fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    }
    Ok(dir)
}

/// Remove only kanko-managed hooks, leaving foreign hooks untouched.
pub fn uninstall() -> io::Result<usize> {
    let dir = hooks_dir()?;
    let mut removed = 0;
    for (name, _) in HOOKS {
        let path = dir.join(name);
        if fs::read_to_string(&path).is_ok_and(|s| s.contains("kanko")) {
            fs::remove_file(&path)?;
            removed += 1;
        }
    }
    Ok(removed)
}
