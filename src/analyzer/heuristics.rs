use crate::{analyzer::ast, config::CONFIG, git::diff::Hunk};
use regex::Regex;
use std::sync::LazyLock;

// (regex, strip_strings, question) - strip_strings=false keeps SQL/shell args inside strings.
static KEYWORDS: LazyLock<Vec<(Regex, bool, &str)>> = LazyLock::new(|| {
    [
        (
            r"\b(SELECT|INSERT|UPDATE|DELETE|DROP)\b",
            false,
            "SQL touched: are parameters prepared and is data integrity preserved?",
        ),
        (
            r"\bunsafe\b|\.unwrap\(\)",
            true,
            "touched: what guarantees this will not panic or corrupt memory?",
        ),
        (
            r"\beval\(",
            true,
            "touched: what input reaches here and why is dynamic code execution safe?",
        ),
        (
            r"\b(chmod|sudo)\b",
            false,
            "touched: why is this permission or privilege change safe?",
        ),
    ]
    .into_iter()
    .map(|(re, strip, q)| (Regex::new(re).unwrap(), strip, q))
    .collect()
});

static SYMBOL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:fn|def|function|class|struct|enum|interface|type|const|static)\s+([A-Za-z_][A-Za-z0-9_]*)").unwrap()
});

/// Scored hunk paired with code-aware questions explaining the risk.
pub struct Flagged {
    pub hunk: Hunk,
    pub score: u32,
    pub questions: Vec<String>,
}

fn is_doc(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    matches!(
        name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).as_deref(),
        Some("md" | "mdx" | "txt" | "rst" | "adoc")
    ) || matches!(
        name.to_ascii_uppercase().as_str(),
        "LICENSE" | "COPYING" | "CHANGELOG" | "AUTHORS" | "NOTICE"
    )
}

pub fn assess(hunk: &Hunk) -> Flagged {
    if is_doc(&hunk.file) {
        return Flagged {
            hunk: hunk.clone(),
            score: 0,
            questions: Vec::new(),
        };
    }
    let large = CONFIG.heuristics.large_addition_lines;
    let added = hunk.lines.iter().filter(|l| l.starts_with('+')).count();
    let removed = hunk.lines.iter().filter(|l| l.starts_with('-')).count();
    let changed_text = hunk.changed().collect::<Vec<_>>().join("\n");
    let ast = ast::inspect(&hunk.file, &changed_text);
    let code_only = ast.as_ref().map_or(changed_text.as_str(), |a| a.code_only.as_str());
    let non_literal = ast.as_ref().map_or(changed_text.as_str(), |a| a.non_literal.as_str());

    let mut syms: Vec<&str> = Vec::new();
    for m in code_only
        .lines()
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
    for (re, strip_strings, q) in KEYWORDS.iter() {
        let hay = if *strip_strings { non_literal } else { code_only };
        if let Some(m) = re.find(hay) {
            score += 30;
            questions.push(format!("Found `{}` - {q}", m.as_str()));
        }
    }
    if let Some(info) = ast.filter(|a| !a.risks.is_empty()) {
        score += 25;
        questions.push(format!(
            "AST structure ({}) - verify bounds, concurrency, or I/O error handling.",
            info.risks.join(", ")
        ));
    }
    Flagged {
        hunk: hunk.clone(),
        score,
        questions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_comments_and_strings_and_scores_ast_risks() {
        let doc = Hunk {
            file: "README.md".into(),
            start: 1,
            lines: vec!["+Uses `unsafe`, `chmod`, and `DELETE` examples.".into()],
        };
        assert_eq!(assess(&doc).score, 0);

        let comment_only = Hunk {
            file: "src/app.rs".into(),
            start: 1,
            lines: vec![
                "+// SELECT * FROM users; x.unwrap(); sudo rm".into(),
                "+let s = \"eval(x) .unwrap()\";".into(),
            ],
        };
        assert_eq!(assess(&comment_only).score, 0);

        let auth = Hunk {
            file: "src/auth/guard.rs".into(),
            start: 1,
            lines: vec!["-let x = check().unwrap();".into()],
        };
        assert_eq!(assess(&auth).score, 80);

        let ast_net = Hunk {
            file: "src/worker.go".into(),
            start: 1,
            lines: vec!["+go func() { http.Get(url) }()".into(), "+db.Exec(\"DELETE FROM jobs\")".into()],
        };
        let fl = assess(&ast_net);
        assert_eq!(fl.score, 55); // +30 SQL +25 AST (concurrency/async + network I/O)
    }
}
