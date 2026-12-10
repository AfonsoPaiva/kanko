use regex::RegexSet;
use serde::Deserialize;
use std::{fs, process, sync::LazyLock};

pub static CONFIG: LazyLock<Config> = LazyLock::new(|| {
    toml::from_str(&fs::read_to_string(".kanko.toml").unwrap_or_default()).unwrap_or_else(|e| {
        eprintln!("kanko: invalid .kanko.toml: {e}");
        process::exit(1)
    })
});

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub general: General,
    pub secrets: Secrets,
    pub heuristics: Heuristics,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct General {
    pub risk_threshold: u32,
    pub min_attestation_words: usize,
    pub ignore_paths: Globs,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Secrets {
    pub enabled: bool,
    pub strict_block: bool,
    pub entropy_threshold: f64,
    pub forbidden_files: Globs,
    pub allowlist_patterns: Vec<String>,
    pub rules_file: String,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Heuristics {
    pub large_addition_lines: usize,
    pub sensitive_paths: Globs,
}

impl Default for General {
    fn default() -> Self {
        Self {
            risk_threshold: 50,
            min_attestation_words: 4,
            ignore_paths: Globs::new(&[]),
        }
    }
}

impl Default for Secrets {
    fn default() -> Self {
        Self {
            enabled: true,
            strict_block: true,
            entropy_threshold: 4.5,
            forbidden_files: Globs::new(&[]),
            allowlist_patterns: Vec::new(),
            rules_file: ".kanko.secrets".into(),
        }
    }
}

impl Default for Heuristics {
    fn default() -> Self {
        let sensitive = ["Cargo.toml", "package.json", "Dockerfile", "*auth/*", "*migrations/*"];
        Self {
            large_addition_lines: 30,
            sensitive_paths: Globs::new(&sensitive),
        }
    }
}

/// Shell-style globs (`*`, `?`) matched against the full path or the file name.
#[derive(Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct Globs(RegexSet);

impl TryFrom<Vec<String>> for Globs {
    type Error = regex::Error;
    fn try_from(globs: Vec<String>) -> Result<Self, Self::Error> {
        RegexSet::new(
            globs
                .iter()
                .map(|g| format!("^{}$", regex::escape(g).replace(r"\*", ".*").replace(r"\?", "."))),
        )
        .map(Self)
    }
}

impl Globs {
    fn new(globs: &[&str]) -> Self {
        Self::try_from(globs.iter().map(|g| g.to_string()).collect::<Vec<_>>()).unwrap()
    }

    pub fn matches(&self, path: &str) -> bool {
        self.0.is_match(path) || path.rsplit_once('/').is_some_and(|(_, name)| self.0.is_match(name))
    }
}
