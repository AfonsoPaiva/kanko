use crate::{config::CONFIG, git::diff::Hunk};
use regex::Regex;
use std::sync::LazyLock;

static KEYWORDS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    [
        (
            r"\b(SELECT|INSERT|UPDATE|DELETE|DROP)\b",
            "SQL touched: are parameters prepared and is data integrity preserved?",
        ),
        (
            r"\bunsafe\b|\.unwrap\(\)",
            "touched: what guarantees this will not panic or corrupt memory?",
        ),
        (
            r"\beval\(|\b(chmod|sudo)\b",
            "touched: what input reaches here and why is this change safe?",
        ),
    ]
    .into_iter()
    .map(|(re, q)| (Regex::new(re).unwrap(), q))
    .collect()
});

static SYMBOL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:fn|def|function|class|struct|enum|interface|type|const|static)\s+([A-Za-z_][A-Za-z0-9_]*)").unwrap()
});

/// Scored hunk paired with code-aware questions explaining the risk.
pub struct Flagged<'a> {
    pub hunk: &'a Hunk,
    pub score: u32,
    pub questions: Vec<String>,
}

pub fn assess(hunk: &Hunk) -> Flagged<'_> {
    let large = CONFIG.heuristics.large_addition_lines;
    let added = hunk.lines.iter().filter(|l| l.starts_with('+')).count();
    let removed = hunk.lines.iter().filter(|l| l.starts_with('-')).count();
    let changed: Vec<&str> = hunk.changed().collect();
    let mut syms: Vec<&str> = Vec::new();
    for m in changed
        .iter()
        .filter_map(|l| SYMBOL.captures(l))
        .map(|c| c.get(1).unwrap().as_str())
    {
        if !syms.contains(&m) && syms.len() < 5 {
            syms.push(m);
        }
    }
    let scope = if syms.is_empty() {
        String::new()
    } else {
        format!(" touching {}", syms.join(", "))
    };

    let (mut score, mut questions) = (0, Vec::new());
    if added >= large && removed == 0 {
        score += 40;
        questions.push(format!("Large addition (+{added}/-0){scope}. What does it actually do?"));
    }
    if removed >= large && added == 0 {
        score += 40;
        questions.push(format!(
            "Large deletion (+0/-{removed}){scope}. Confirm nothing critical was dropped."
        ));
    }
    if CONFIG.heuristics.sensitive_paths.matches(&hunk.file) {
        score += 50;
        questions.push(format!("Sensitive file ({}). What is the impact of this change?", hunk.file));
    }
    for (re, q) in KEYWORDS.iter() {
        if let Some(m) = changed.iter().find_map(|l| re.find(l)) {
            score += 30;
            questions.push(format!("Found `{}` - {q}", m.as_str()));
        }
    }
    Flagged { hunk, score, questions }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_sensitive_keywords_and_deletions() {
        let auth = Hunk {
            file: "src/auth/guard.rs".into(),
            start: 1,
            lines: vec!["-let x = check().unwrap();".into()],
        };
        let fl = assess(&auth);
        assert_eq!(fl.score, 80);
        assert!(fl.questions.iter().any(|q| q.contains(".unwrap()")));

        let benign = Hunk {
            file: "src/note.rs".into(),
            start: 1,
            lines: vec!["+let n = 1;".into()],
        };
        assert_eq!(assess(&benign).score, 0);
    }
}
