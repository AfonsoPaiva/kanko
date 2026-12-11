pub mod ast;
pub mod attest;
pub mod heuristics;
pub mod secrets;

use crate::{config::CONFIG, git::diff::Hunk};
use heuristics::Flagged;
use secrets::Leak;

/// Secret leaks and high-risk files (grouped per file, capped to `max_review_hunks`).
pub fn analyze(hunks: &[Hunk]) -> (Vec<Leak>, Vec<Flagged>) {
    let hunks: Vec<&Hunk> = hunks.iter().filter(|h| !CONFIG.general.ignore_paths.matches(&h.file)).collect();
    if hunks.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let leaks = if CONFIG.secrets.enabled {
        secrets::scan(&hunks)
    } else {
        Vec::new()
    };
    let mut grouped: Vec<Flagged> = Vec::new();
    for fl in hunks
        .into_iter()
        .map(heuristics::assess)
        .filter(|f| f.score >= CONFIG.general.risk_threshold)
    {
        if let Some(prev) = grouped.iter_mut().find(|g| g.hunk.file == fl.hunk.file) {
            prev.score = prev.score.max(fl.score);
            prev.hunk.lines.push(format!("=== {}:{} ===", fl.hunk.file, fl.hunk.start));
            prev.hunk.lines.extend(fl.hunk.lines);
            for q in fl.questions {
                if !prev.questions.contains(&q) {
                    prev.questions.push(q);
                }
            }
        } else {
            grouped.push(fl);
        }
    }
    let cap = CONFIG.general.max_review_hunks;
    if cap > 0 && grouped.len() > cap {
        grouped.sort_by_key(|a| std::cmp::Reverse(a.score));
        grouped.truncate(cap);
    }
    (leaks, grouped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_same_file_hunks_and_caps_to_top_risk() {
        let mut hunks = vec![
            Hunk {
                file: "src/auth/a.rs".into(),
                start: 1,
                lines: vec!["+let x = 1;".into()],
            },
            Hunk {
                file: "src/auth/a.rs".into(),
                start: 40,
                lines: vec!["+x.unwrap();".into()],
            },
        ];
        for i in 0..6 {
            hunks.push(Hunk {
                file: format!("src/auth/f{i}.rs"),
                start: 1,
                lines: vec!["+let y = 1;".into()],
            });
        }
        let (_, flagged) = analyze(&hunks);
        assert_eq!(flagged.len(), 5);
        assert_eq!(flagged[0].hunk.file, "src/auth/a.rs");
        assert_eq!(flagged[0].score, 80);

        let doc_leak = vec![Hunk {
            file: "README.md".into(),
            start: 1,
            lines: vec!["+Mentions unsafe and chmod".into(), format!("+key = \"AKIA{}\"", "0".repeat(16))],
        }];
        let (leaks, doc_flagged) = analyze(&doc_leak);
        assert_eq!(leaks.len(), 1);
        assert!(doc_flagged.is_empty());
    }
}
