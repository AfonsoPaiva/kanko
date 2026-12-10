use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Install `.git/hooks/pre-commit` invoking `kanko check` (without overwriting foreign hooks).
pub fn install() -> io::Result<PathBuf> {
    let dir = super::git(&["rev-parse", "--git-path", "hooks"])?;
    let path = Path::new(dir.trim()).join("pre-commit");
    if fs::read_to_string(&path).is_ok_and(|s| !s.contains("kanko")) {
        return Err(io::Error::other(format!("hook already exists at {}", path.display())));
    }
    fs::create_dir_all(dir.trim())?;
    fs::write(&path, format!("#!/bin/sh\nexec '{}' check\n", std::env::current_exe()?.display()))?;
    #[cfg(unix)]
    fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    Ok(path)
}
