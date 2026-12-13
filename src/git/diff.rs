use std::io;

/// A diff hunk: file path, starting line in the new file, and `+`/`-`/` `-prefixed lines.
#[derive(Clone)]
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

/// Staged + unstaged + untracked hunks (for live editor diagnostics).
pub fn working() -> io::Result<Vec<Hunk>> {
    let mut out = hunks(&["diff", "HEAD"]).or_else(|_| hunks(&["diff", "--cached"]))?;
    let untracked = super::git(&["-c", "core.quotePath=false", "ls-files", "--others", "--exclude-standard"])?;
    for file in untracked.lines().filter(|l| !l.is_empty()) {
        let Ok(bytes) = std::fs::read(file) else { continue };
        if bytes.len() > 262_144 {
            continue;
        }
        let lines = match std::str::from_utf8(&bytes) {
            Ok(s) if !s.is_empty() => s.lines().map(|l| format!("+{l}")).collect(),
            _ => vec!["+".into()],
        };
        out.push(Hunk {
            file: file.to_owned(),
            start: 1,
            lines,
        });
    }
    Ok(out)
}

fn parse(diff: &str) -> Vec<Hunk> {
    let (mut out, mut file, mut new_empty) = (Vec::new(), String::new(), false);
    let (mut old_rem, mut new_rem) = (0usize, 0usize);
    let mut cur: Option<Hunk> = None;

    for line in diff.lines() {
        if old_rem > 0 || new_rem > 0 {
            if let Some(h) = cur.as_mut() {
                h.lines.push(line.to_owned());
            }
            match line.as_bytes().first() {
                Some(b'+') => new_rem = new_rem.saturating_sub(1),
                Some(b'-') => old_rem = old_rem.saturating_sub(1),
                Some(b'\\') => {}
                _ => {
                    old_rem = old_rem.saturating_sub(1);
                    new_rem = new_rem.saturating_sub(1);
                }
            }
            if old_rem == 0 && new_rem == 0 {
                out.extend(cur.take());
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("diff --git ") {
            if new_empty && !file.is_empty() {
                out.push(Hunk {
                    file: file.clone(),
                    start: 1,
                    lines: vec!["+".into()],
                });
            }
            file = split_diff_path(rest).to_owned();
            new_empty = false;
        } else if line.starts_with("new file mode ") {
            new_empty = true;
        } else if let Some(p) = line.strip_prefix("+++ ").map(str::trim_end)
            && p != "/dev/null"
        {
            file = p.to_owned();
        } else if let Some(p) = line.strip_prefix("--- ").map(str::trim_end)
            && p != "/dev/null"
            && file.is_empty()
        {
            file = p.to_owned();
        } else if let Some(rest) = line.strip_prefix("@@ ") {
            new_empty = false;
            let (o, (start, n)) = parse_header(rest);
            (old_rem, new_rem) = (o, n);
            cur = Some(Hunk {
                file: file.clone(),
                start: start.max(1),
                lines: Vec::new(),
            });
            if old_rem == 0 && new_rem == 0 {
                out.extend(cur.take());
            }
        }
    }
    if let Some(h) = cur {
        out.push(h);
    } else if new_empty && !file.is_empty() {
        out.push(Hunk {
            file,
            start: 1,
            lines: vec!["+".into()],
        });
    }
    out
}

fn split_diff_path(rest: &str) -> &str {
    let half = rest.len() / 2;
    if rest.as_bytes().get(half) == Some(&b' ') && rest[..half] == rest[half + 1..] {
        &rest[..half]
    } else {
        rest.split_whitespace().last().unwrap_or("")
    }
}

fn parse_header(head: &str) -> (usize, (usize, usize)) {
    let mut parts = head.split_whitespace();
    let old = parts
        .next()
        .and_then(|s| s.strip_prefix('-'))
        .map(parse_range)
        .map_or(0, |(_, c)| c);
    let new = parts.next().and_then(|s| s.strip_prefix('+')).map(parse_range).unwrap_or((1, 0));
    (old, new)
}

fn parse_range(s: &str) -> (usize, usize) {
    match s.split_once(',') {
        Some((a, b)) => (a.parse().unwrap_or(1), b.parse().unwrap_or(0)),
        None => (s.parse().unwrap_or(1), 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_empty_new_file_and_embedded_diff_text() {
        let diff = "\
diff --git .env .env
new file mode 100644
index 0000000..e69de29
diff --git doc.md doc.md
index 111..222 100644
--- doc.md
+++ doc.md
@@ -1,1 +1,3 @@
 keep
+diff --git fake fake
+@@ -1 +1 @@
diff --git old.rs old.rs
deleted file mode 100644
--- old.rs
+++ /dev/null
@@ -1,2 +0,0 @@
-line1
-line2
";
        let hunks = parse(diff);
        assert_eq!(hunks.len(), 3);
        assert_eq!(hunks[0].file, ".env");
        assert_eq!(hunks[0].added().count(), 1);
        assert_eq!(hunks[1].file, "doc.md");
        assert_eq!(
            hunks[1].added().collect::<Vec<_>>(),
            vec![(2, "diff --git fake fake"), (3, "@@ -1 +1 @@")]
        );
        assert_eq!(hunks[2].file, "old.rs");
        assert_eq!(hunks[2].changed().collect::<Vec<_>>(), vec!["line1", "line2"]);
    }
}
