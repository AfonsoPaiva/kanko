use crate::git::diff::Hunk;
use regex::Regex;
use std::sync::LazyLock;

pub struct Leak {
    pub file: String,
    pub line: usize,
    pub kind: &'static str,
}

const FORBIDDEN: &[&str] = &[".env", ".env.local", "id_rsa", "credentials.json"];

static PATTERNS: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
    [
        ("AWS Key", r"\b(AKIA|ASIA)[0-9A-Z]{16}\b"),
        ("Google Cloud Key", r"\bAIza[0-9A-Za-z_-]{35}"),
        ("Azure Storage Key", r"AccountKey=[A-Za-z0-9+/=]{40,}"),
        ("Terraform Token", r"\b[A-Za-z0-9]{14}\.atlasv1\.[A-Za-z0-9_=-]{60,}"),
        ("Anthropic Key", r"\bsk-ant-[A-Za-z0-9_-]{20,}"),
        ("OpenAI Key", r"\bsk-[A-Za-z0-9_-]{20,}"),
        ("Stripe Key", r"\b[sr]k_live_[A-Za-z0-9]{20,}"),
        ("GitHub Token", r"\b(gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{22,})"),
        ("Slack Webhook", r"hooks\.slack\.com/services/[A-Za-z0-9/]+"),
        ("Private Key", r"-----BEGIN [A-Z ]*PRIVATE KEY-----"),
        ("Password in URI", r"\b[a-z][a-z0-9+.-]*://[^\s:/@]+:[^\s/@]+@"),
    ]
    .into_iter()
    .map(|(kind, re)| (kind, Regex::new(re).unwrap()))
    .collect()
});

fn forbidden(file: &str) -> bool {
    file.rsplit('/')
        .next()
        .is_some_and(|n| FORBIDDEN.contains(&n) || n.ends_with(".pem"))
}

/// Scan staged hunks for forbidden files and credential patterns in added lines.
pub fn scan(hunks: &[Hunk]) -> Vec<Leak> {
    hunks
        .iter()
        .flat_map(|h| {
            let file = forbidden(&h.file).then_some((h.start, "Forbidden File"));
            let hits = h
                .added()
                .filter_map(|(n, l)| PATTERNS.iter().find(|(_, re)| re.is_match(l)).map(|(k, _)| (n, *k)));
            file.into_iter().chain(hits).map(|(line, kind)| Leak {
                file: h.file.clone(),
                line,
                kind,
            })
        })
        .collect()
}
