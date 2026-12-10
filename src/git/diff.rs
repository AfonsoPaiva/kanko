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

    /// Added or removed lines stripped of their `+`/`-` prefix.
    pub fn changed(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().filter_map(|l| l.strip_prefix(['+', '-']))
    }
}

/// Hunks produced by a diff command, e.g. `["diff", "--cached"]` or `["show", "--format=", sha]`.
pub fn hunks(cmd: &[&str]) -> io::Result<Vec<Hunk>> {
    let args = [
        &["-c", "core.quotePath=false"],
        cmd,
        &["--no-color", "--no-ext-diff", "--no-prefix"],
    ]
    .concat();
    Ok(parse(&super::git(&args)?))
}

fn parse(diff: &str) -> Vec<Hunk> {
    diff.split("\ndiff --git ")
        .filter_map(|f| {
            let plus = f.lines().find_map(|l| l.strip_prefix("+++ "))?.trim_end();
            let file = if plus == "/dev/null" {
                f.lines().find_map(|l| l.strip_prefix("--- "))?.trim_end()
            } else {
                plus
            };
            Some((file, f))
        })
        .flat_map(|(file, f)| {
            f.split("\n@@ ").skip(1).map(move |h| {
                let (head, body) = h.split_once('\n').unwrap_or((h, ""));
                let start = head
                    .split_once('+')
                    .and_then(|(_, s)| s.split([',', ' ']).next()?.parse().ok())
                    .unwrap_or(1);
                Hunk {
                    file: file.into(),
                    start: start.max(1),
                    lines: body.lines().map(String::from).collect(),
                }
            })
        })
        .collect()
}
