use crate::git::diff::Hunk;
use regex::{Regex, RegexSet};
use std::{env, fs, sync::LazyLock};

const BUILTIN: &str = include_str!("../../rules/secrets.rules");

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
    let extra = fs::read_to_string(env::var("KANKO_SECRETS_FILE").unwrap_or_else(|_| ".kanko.secrets".into())).unwrap_or_default();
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
    Catalog { files: RegexSet::new(files).unwrap(), allow: RegexSet::new(allow).unwrap(), kinds, patterns: RegexSet::new(exprs).unwrap() }
});

fn forbidden(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    (CATALOG.files.is_match(name) || CATALOG.files.is_match(path)) && !CATALOG.allow.is_match(name) && !CATALOG.allow.is_match(path)
}

/// Scan staged hunks for forbidden files and credential patterns in added lines.
pub fn scan(hunks: &[Hunk]) -> Vec<Leak> {
    hunks
        .iter()
        .flat_map(|h| {
            let file = (forbidden(&h.file) && h.added().next().is_some()).then_some((h.start, "Forbidden File"));
            let hits = h.added().filter_map(|(n, l)| Some((n, CATALOG.kinds[CATALOG.patterns.matches(l).into_iter().next()?].as_str())));
            file.into_iter().chain(hits).map(|(line, kind)| Leak { file: h.file.clone(), line, kind })
        })
        .collect()
}
