use crate::{config::CONFIG, git::diff::Hunk};
use std::{collections::HashSet, sync::LazyLock};

const CONCEPTS: &str = include_str!("../../rules/concepts.rules");

// Allowed a..z letter bigrams (bit i in BIGRAMS[a] = letter 'a'+i may follow 'a'+a).
#[rustfmt::skip]
const BIGRAMS: [u32; 26] = [
    0x3fefdfe, 0x116c917, 0x11e4d95, 0x1166959, 0x3fffdff, 0x11e4931,
    0x11679d1, 0x11f5911, 0x2befc7f, 0x0144111, 0x1146999, 0x13cddff,
    0x114fd1b, 0x1ffffff, 0x3ffffff, 0x11ec995, 0x0100800, 0x17ffdff,
    0x15dfd95, 0x15e59dd, 0x20efd7f, 0x0004111, 0x0066991, 0x118c111,
    0x00ef91d, 0x2004111,
];

const ROWS: &str = "qwertyuiop poiuytrewq asdfghjkl lkjhgfdsa zxcvbnm mnbvcxz";
const NOISE: &str = " a an as at be by do he if in is it me my no of on or so to up we the and for with that this from into are was were has have had not but all any can will some use let pub mut const var def fn func function struct enum class impl self return import export true false none null nil void int str bool vec option result ok err std mod crate type trait async await try catch throw new else elif match switch case break continue while loop print println eprintln format expect clone derive ";

struct Dict {
    groups: Vec<Vec<&'static str>>,
    known: HashSet<&'static str>,
}

static DICT: LazyLock<Dict> = LazyLock::new(|| {
    let (mut groups, mut known) = (Vec::new(), HashSet::new());
    for line in CONCEPTS.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some(rest) = line.strip_prefix("abbrevs:") {
            known.extend(rest.split_whitespace());
        } else {
            let words: Vec<&str> = line.split_whitespace().collect();
            known.extend(words.iter().copied());
            groups.push(words);
        }
    }
    Dict { groups, known }
});

/// Verify that `input` is real prose grounded in `hunk`, returning a personalized error if not.
pub fn verify(input: &str, hunk: &Hunk, seen: &HashSet<String>) -> Result<String, String> {
    let phrase = norm(input);
    if seen.contains(&phrase) {
        return Err(" Already used this exact explanation on a previous hunk ".into());
    }
    if phrase.len() >= 12 && hunk.changed().any(|l| norm(l).contains(&phrase)) {
        return Err(" Looks copy-pasted from the diff - summarize in your own words ".into());
    }

    let file_name = hunk.file.rsplit('/').next().unwrap_or(&hunk.file);
    let parent = hunk.file.rsplit('/').nth(1).unwrap_or("");
    let raw_diff: HashSet<String> = [file_name, parent]
        .into_iter()
        .chain(hunk.changed())
        .flat_map(split_tokens)
        .collect();
    let terms: HashSet<&str> = raw_diff.iter().map(String::as_str).filter(|t| !in_list(NOISE, t)).collect();
    let active: Vec<&Vec<&str>> = DICT
        .groups
        .iter()
        .filter(|g| g.iter().any(|w| terms.iter().any(|t| *t == *w || stem(t, w))))
        .collect();

    let sub_tokens = split_tokens(input);
    if let Some(bad) = sub_tokens.iter().find(|t| !looks_real(t, &raw_diff)) {
        return Err(format!(" Unrecognized word `{bad}` - explain in real words "));
    }

    let distinct: HashSet<String> = input
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|w| w.chars().count() >= 2)
        .collect();
    let min_words = CONFIG.general.min_attestation_words;
    if distinct.len() < min_words {
        return Err(format!(" Need at least {min_words} distinct words (got {}) ", distinct.len()));
    }

    let (mut hits, mut seen_ids) = (Vec::new(), HashSet::new());
    for u in &sub_tokens {
        let id = terms.iter().find(|t| matches_term(u, t)).map(|t| (0, (*t).to_owned())).or_else(|| {
            active
                .iter()
                .enumerate()
                .find(|(_, g)| g.iter().any(|w| matches_term(u, w)))
                .map(|(gi, _)| (1, gi.to_string()))
        });
        if let Some(key) = id
            && seen_ids.insert(key)
        {
            hits.push(u.as_str());
        }
    }

    let need = if terms.len() >= 6 { 2 } else { usize::from(!terms.is_empty()) };
    if hits.len() < need {
        return Err(match hits.first() {
            Some(h) => format!(
                " Only matched `{h}` ({}/{need}) - mention another detail of `{file_name}` ",
                hits.len()
            ),
            None => format!(" Explain what changes in `{file_name}` (0/{need} code concepts matched) "),
        });
    }
    if !sub_tokens.iter().any(|u| u.len() >= 3 && !raw_diff.contains(u.as_str())) {
        return Err(" Add your own explanation, not just raw tokens from the diff ".into());
    }
    Ok(phrase)
}

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn in_list(list: &str, word: &str) -> bool {
    list.contains(&format!(" {word} "))
}

fn split_tokens(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut prev_lower) = (Vec::new(), String::new(), false);
    for c in s.chars().chain([' ']) {
        if c.is_alphanumeric() {
            if prev_lower && c.is_uppercase() && cur.len() >= 2 {
                out.push(cur.to_lowercase());
                cur.clear();
            }
            prev_lower = c.is_lowercase();
            cur.push(c);
        } else {
            if cur.chars().count() >= 2 {
                out.push(cur.to_lowercase());
            }
            cur.clear();
            prev_lower = false;
        }
    }
    out
}

fn looks_real(w: &str, raw_diff: &HashSet<String>) -> bool {
    if raw_diff.contains(w) || DICT.known.contains(w) || w.chars().any(|c| c.is_ascii_digit()) {
        return true;
    }
    if w.len() >= 4 && (raw_diff.iter().any(|t| within_edits(w, t, 1)) || DICT.known.iter().any(|t| within_edits(w, t, 1))) {
        return true;
    }
    let letters: Vec<u8> = w.bytes().filter(u8::is_ascii_lowercase).collect();
    if letters.is_empty() {
        return w.chars().any(char::is_alphabetic);
    }
    if letters.len() < 2
        || letters.iter().all(|&b| b == letters[0])
        || letters.windows(3).any(|t| t[0] == t[1] && t[1] == t[2])
        || !letters.iter().any(|b| b"aeiouy".contains(b))
        || letters.windows(4).any(|r| ROWS.contains(std::str::from_utf8(r).unwrap_or("")))
        || letters.windows(2).any(|p| p[0] == b'q' && p[1] != b'u')
    {
        return false;
    }
    let good = letters
        .windows(2)
        .filter(|p| (BIGRAMS[(p[0] - b'a') as usize] >> (p[1] - b'a')) & 1 == 1)
        .count();
    good * 4 >= (letters.len() - 1) * 3
}

fn stem(a: &str, b: &str) -> bool {
    a.len() >= 4 && b.len() >= 4 && {
        let p = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
        p >= 4 && p * 2 >= a.len().min(b.len())
    }
}

/// Exact match, shared 4+ char stem, or minor spelling mistake (1 edit, or 2 edits for 8+ chars).
fn matches_term(word: &str, term: &str) -> bool {
    word == term
        || stem(word, term)
        || (word.len() >= 4 && term.len() >= 4 && within_edits(word, term, if word.len().min(term.len()) >= 8 { 2 } else { 1 }))
}

fn within_edits(a: &str, b: &str, max_d: usize) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len().abs_diff(b.len()) > max_d {
        return false;
    }
    let (mut prev, mut curr) = ((0..=b.len()).collect::<Vec<_>>(), vec![0; b.len() + 1]);
    for (i, &ca) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + usize::from(ca != cb));
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()] <= max_d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_cheats_and_accepts_synonyms_and_typos() {
        let docker = Hunk {
            file: "Dockerfile".into(),
            start: 1,
            lines: vec!["+FROM alpine:3.20".into(), "+RUN chmod 755 /app/run.sh".into()],
        };
        let seen = HashSet::new();
        assert!(verify("iofjj siodpfjs iojfsojf oisjef", &docker, &seen).is_err());
        assert!(verify("this changes some code to fix a bug", &docker, &seen).is_err());
        assert!(verify("alpine chmod run", &docker, &seen).is_err());
        assert!(verify("FROM alpine:3.20", &docker, &seen).is_err());
        assert!(verify("builds container image and makes executables", &docker, &seen).is_ok());
        assert!(verify("builds contaner image with permisions", &docker, &seen).is_ok());
    }
}
