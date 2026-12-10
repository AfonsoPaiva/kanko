use std::{
    fs, io,
    path::{Path, PathBuf},
};

const HOOKS: [(&str, &str); 2] = [("pre-commit", "check"), ("prepare-commit-msg", "trailer \"$1\"")];

/// Install the kanko hooks (without overwriting foreign hooks).
pub fn install() -> io::Result<PathBuf> {
    let dir = PathBuf::from(super::git(&["rev-parse", "--git-path", "hooks"])?.trim());
    let foreign = |p: &Path| fs::read_to_string(p).is_ok_and(|s| !s.contains("kanko"));
    if let Some(p) = HOOKS.iter().map(|(name, _)| dir.join(name)).find(|p| foreign(p)) {
        return Err(io::Error::other(format!("hook already exists at {}", p.display())));
    }
    fs::create_dir_all(&dir)?;
    let exe = std::env::current_exe()?;
    for (name, cmd) in HOOKS {
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\nexec '{}' {cmd}\n", exe.display()))?;
        #[cfg(unix)]
        fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    }
    Ok(dir)
}
