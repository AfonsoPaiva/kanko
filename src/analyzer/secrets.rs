use crate::{config::CONFIG, git::diff::Hunk};
use regex::{Regex, RegexSet};
use std::{fs, sync::LazyLock};

const BUILTIN: &str = include_str!("../../rules/secrets.rules");

#[derive(serde::Serialize)]
pub struct Leak {
    pub file: String,
    pub line: usize,
    pub kind: &'static str,
}

struct Catalog {
    files: RegexSet,
    allow: RegexSet,
    kinds: Vec<String>,
    patterns: RegexSet,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let extra = fs::read_to_string(&CONFIG.secrets.rules_file).unwrap_or_default();
    let (mut files, mut allow, mut kinds, mut exprs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (kind, pat) in BUILTIN
        .lines()
        .chain(extra.lines())
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once(" :: ").map(|(k, p)| (k.trim(), p.trim())))
        .filter(|(_, p)| Regex::new(p).map_err(|e| eprintln!("kanko: invalid secret rule: {e}")).is_ok())
    {
        match kind {
            "file" => files.push(pat),
            "allow_file" => allow.push(pat),
            _ => {
                kinds.push(kind.to_owned());
                exprs.push(pat);
            }
        }
    }
    Catalog {
        files: RegexSet::new(files).unwrap(),
        allow: RegexSet::new(allow).unwrap(),
        kinds,
        patterns: RegexSet::new(exprs).unwrap(),
    }
});

/// Quoted value assigned to a suspicious name, e.g. `api_key = "..."`.
static ASSIGNMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)(key|secret|token|passw(or)?d|pwd|auth)\w*["']?\s*[:=]+\s*["']([^"'\s]{20,})["']"#).unwrap());

fn forbidden(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let c = &*CATALOG;
    (c.files.is_match(name) || c.files.is_match(path) || CONFIG.secrets.forbidden_files.matches(path))
        && !c.allow.is_match(name)
        && !c.allow.is_match(path)
}

/// Shannon entropy in bits per byte.
fn entropy(s: &str) -> f64 {
    let mut counts = [0usize; 256];
    s.bytes().for_each(|b| counts[b as usize] += 1);
    let n = s.len() as f64;
    counts
        .iter()
        .filter(|&&c| c > 0)
        .map(|&c| -(c as f64 / n) * (c as f64 / n).log2())
        .sum()
}

fn kind(line: &str) -> Option<&'static str> {
    if CONFIG.secrets.allowlist_patterns.iter().any(|p| line.contains(p.as_str())) {
        return None;
    }
    let c = &*CATALOG;
    c.patterns
        .matches(line)
        .into_iter()
        .next()
        .map(|i| c.kinds[i].as_str())
        .or_else(|| {
            ASSIGNMENT
                .captures_iter(line)
                .any(|m| entropy(&m[3]) >= CONFIG.secrets.entropy_threshold)
                .then_some("High Entropy Secret")
        })
}

/// Forbidden files, known credential patterns and high-entropy assignments in added lines.
pub fn scan(hunks: &[&Hunk]) -> Vec<Leak> {
    hunks
        .iter()
        .flat_map(|h| {
            let file = (forbidden(&h.file) && h.added().next().is_some()).then_some((h.start, "Forbidden File"));
            let hits = h.added().filter_map(|(n, l)| Some((n, kind(l)?)));
            file.into_iter().chain(hits).map(|(line, kind)| Leak {
                file: h.file.clone(),
                line,
                kind,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_patterns_entropy_and_forbidden_files() {
        let aws = format!("+k = \"AKIA{}\"", "0".repeat(16));
        let high = format!("+api_secret = \"{}\"", ('A'..='Z').chain('a'..='f').collect::<String>());
        let hunks = [
            Hunk {
                file: ".env".into(),
                start: 1,
                lines: vec!["+".into()],
            },
            Hunk {
                file: ".env.example".into(),
                start: 1,
                lines: vec!["+KEY=placeholder".into()],
            },
            Hunk {
                file: "a.py".into(),
                start: 1,
                lines: vec![aws, high],
            },
            Hunk {
                file: ".env".into(),
                start: 1,
                lines: vec!["-SECRET=1".into()],
            },
        ];
        let refs: Vec<&Hunk> = hunks.iter().collect();
        let kinds: Vec<&str> = scan(&refs).into_iter().map(|l| l.kind).collect();
        assert_eq!(kinds, vec!["Forbidden File", "AWS Access Key", "High Entropy Secret"]);
    }
}
