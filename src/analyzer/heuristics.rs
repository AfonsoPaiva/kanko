use crate::{config::CONFIG, git::diff::Hunk};
use regex::Regex;
use std::sync::LazyLock;

static KEYWORDS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    [
        (
            r"\b(SELECT|INSERT|UPDATE|DELETE|DROP)\b",
            "SQL query touched: are parameters prepared and is data integrity preserved?",
        ),
        (
            r"\bunsafe\b|\.unwrap\(\)",
            "Memory or panic-sensitive code touched: what guarantees safety after this change?",
        ),
        (
            r"\beval\(|\b(chmod|sudo)\b",
            "Code execution or privilege rule touched: why is this change safe?",
        ),
    ]
    .into_iter()
    .map(|(re, q)| (Regex::new(re).unwrap(), q))
    .collect()
});

/// Scored hunk paired with the contextual questions explaining the risk.
pub struct Flagged<'a> {
    pub hunk: &'a Hunk,
    pub score: u32,
    pub questions: Vec<&'static str>,
}

pub fn assess(hunk: &Hunk) -> Flagged<'_> {
    let large = CONFIG.heuristics.large_addition_lines;
    let added = hunk.lines.iter().filter(|l| l.starts_with('+')).count();
    let removed = hunk.lines.iter().filter(|l| l.starts_with('-')).count();
    let changed: Vec<&str> = hunk.changed().collect();
    let mut rules = vec![
        (
            added >= large && removed == 0,
            40,
            "Large addition with no removals (copy-paste?). What does it actually do?",
        ),
        (
            removed >= large && added == 0,
            40,
            "Large deletion with no replacements. Confirm nothing critical was dropped.",
        ),
        (
            CONFIG.heuristics.sensitive_paths.matches(&hunk.file),
            50,
            "Sensitive file (dependencies/infra/auth). What is the impact of this change?",
        ),
    ];
    rules.extend(KEYWORDS.iter().map(|(re, q)| (changed.iter().any(|l| re.is_match(l)), 30, *q)));
    let hits: Vec<_> = rules.into_iter().filter(|r| r.0).collect();
    Flagged {
        hunk,
        score: hits.iter().map(|r| r.1).sum(),
        questions: hits.iter().map(|r| r.2).collect(),
    }
}
