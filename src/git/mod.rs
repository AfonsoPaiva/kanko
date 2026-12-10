pub mod diff;
pub mod hook;
pub mod trailer;

use std::{io, process::Command};

/// Run `git` and return stdout, or stderr on failure.
pub fn git(args: &[&str]) -> io::Result<String> {
    let out = Command::new("git").args(args).output()?;
    if !out.status.success() {
        return Err(io::Error::other(String::from_utf8_lossy(&out.stderr).trim().to_owned()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
