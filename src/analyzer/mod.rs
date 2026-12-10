pub mod attest;
pub mod heuristics;
pub mod secrets;

use crate::{config::CONFIG, git::diff::Hunk};
use heuristics::Flagged;
use secrets::Leak;

/// Secret leaks and high-risk hunks, skipping ignored paths.
pub fn analyze(hunks: &[Hunk]) -> (Vec<Leak>, Vec<Flagged<'_>>) {
    let hunks: Vec<&Hunk> = hunks.iter().filter(|h| !CONFIG.general.ignore_paths.matches(&h.file)).collect();
    if hunks.is_empty() {
        return (Vec::new(), Vec::new());
    }
    if hunks.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let leaks = if CONFIG.secrets.enabled { secrets::scan(&hunks) } else { Vec::new() };
    let flagged = hunks.into_iter().map(heuristics::assess).filter(|f| f.score >= CONFIG.general.risk_threshold).collect();
    (leaks, flagged)
}
