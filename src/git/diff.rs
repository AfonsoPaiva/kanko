use std::io;

/// A diff hunk: file path, starting line in the new file, and `+`/`-`/` `-prefixed lines.
pub struct Hunk {
    pub file: String,
    pub start: usize,
    pub lines: Vec<String>,
}

impl Hunk {
    /// Added lines paired with their line number in the new file.
    pub fn added(&self) -> impl Iterator<Item = (usize, &str)> {
        self.lines
            .iter()
            .filter(|l| !l.starts_with(['-', '\\']))
            .zip(self.start..)
            .filter_map(|(l, n)| Some((n, l.strip_prefix('+')?)))
    }
}

/// Staged hunks (deleted files are ignored).
pub fn staged() -> io::Result<Vec<Hunk>> {
    let args = [
        "-c",
        "core.quotePath=false",
        "diff",
        "--cached",
        "--no-color",
        "--no-ext-diff",
        "--no-prefix",
        "--diff-filter=d",
    ];
    super::git(&["rev-parse", "--git-dir"])?; // outside a repo, `git diff` falls back to --no-index
    Ok(parse(&super::git(&args)?))
}

fn parse(diff: &str) -> Vec<Hunk> {
    diff.split("\ndiff --git ")
        .filter_map(|f| Some((f.lines().find_map(|l| l.strip_prefix("+++ "))?.trim_end(), f)))
        .flat_map(|(file, f)| {
            f.split("\n@@ ").skip(1).map(move |h| {
                let (head, body) = h.split_once('\n').unwrap_or((h, ""));
                let start = head.split_once('+').and_then(|(_, s)| s.split([',', ' ']).next()?.parse().ok());
                Hunk {
                    file: file.into(),
                    start: start.unwrap_or(1),
                    lines: body.lines().map(String::from).collect(),
                }
            })
        })
        .collect()
}
