use crate::git::diff::Hunk;
use regex::Regex;
use std::sync::LazyLock;

pub const THRESHOLD: u32 = 50;
const LARGE_ADDITION: usize = 30;
const SENSITIVE: &[&str] = &["Cargo.toml", "package.json", "Dockerfile", "auth", "migrations"];

static KEYWORDS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    [
        (
            r"\b(SELECT|INSERT|UPDATE|DELETE|DROP)\b",
            "Does this SQL query use prepared parameters? Describe what it changes.",
        ),
        (r"\bunsafe\b|\.unwrap\(\)", "What guarantees this will not panic or corrupt memory?"),
        (
            r"\beval\(|\b(chmod|sudo)\b",
            "What input reaches here and why must it execute code or elevate privileges?",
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
    let added: Vec<&str> = hunk.added().map(|(_, l)| l).collect();
    let removed = hunk.lines.iter().any(|l| l.starts_with('-'));
    let mut rules = vec![
        (
            added.len() >= LARGE_ADDITION && !removed,
            40,
            "Large addition with no removals (copy-paste?). What does it actually do?",
        ),
        (
            hunk.file.split('/').any(|p| SENSITIVE.contains(&p)),
            50,
            "Sensitive file (dependencies/infra/auth). What is the impact of this change?",
        ),
    ];
    rules.extend(KEYWORDS.iter().map(|(re, q)| (added.iter().any(|l| re.is_match(l)), 30, *q)));
    let hits: Vec<_> = rules.into_iter().filter(|r| r.0).collect();
    Flagged {
        hunk,
        score: hits.iter().map(|r| r.1).sum(),
        questions: hits.iter().map(|r| r.2).collect(),
    }
}
