pub mod heuristics;
pub mod secrets;

use crate::git::diff::Hunk;
use heuristics::{Flagged, THRESHOLD};
use secrets::Leak;

/// Scan for secrets first (hard block), then score each hunk by risk.
pub fn analyze(hunks: &[Hunk]) -> Result<Vec<Flagged<'_>>, Vec<Leak>> {
    let leaks = secrets::scan(hunks);
    if !leaks.is_empty() {
        return Err(leaks);
    }
    Ok(hunks.iter().map(heuristics::assess).filter(|f| f.score >= THRESHOLD).collect())
}
