use crate::{config::CONFIG, git::diff::Hunk};
use std::collections::HashSet;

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
const TECH: &str = " sql http https jwt ssh db pr fs tls ssl pgp gcp npm sdk rpc tcp udp dns csv xml pdf cfg src pwd html css grpc smtp sh js ts rs md rb fn str std vec ptr cmd msg pkg tmp ctx fmt dbg cli csrf hmac pkcs rwx ";
const NOISE: &str = " the and for with that this from into are was were has have had not but all any can will some use let pub mut const var def fn func function struct enum class impl self return import export true false none null nil void int str bool vec option result ok err std mod crate type trait async await try catch throw new else elif match switch case break continue while loop print println eprintln format expect clone derive ";

/// Verify that `input` is real prose grounded in `hunk` (not gibberish, filler, or copy-paste).
pub fn verify(input: &str, hunk: &Hunk, seen: &HashSet<String>) -> Result<String, &'static str> {
    let phrase = norm(input);
    if seen.contains(&phrase) {
        return Err(" Phrase already used on another hunk ");
    }
    if phrase.len() >= 12 && hunk.changed().any(|l| norm(l).contains(&phrase)) {
        return Err(" Do not copy lines directly from the diff ");
    }

    let raw_diff: HashSet<String> = std::iter::once(hunk.file.as_str())
        .chain(hunk.changed())
        .flat_map(split_tokens)
        .collect();
    let terms: HashSet<&str> = raw_diff
        .iter()
        .map(String::as_str)
        .filter(|t| (t.len() >= 3 || t.bytes().all(|b| b.is_ascii_digit())) && !in_list(NOISE, t))
        .collect();

    let sub_tokens = split_tokens(input);
    if sub_tokens.iter().any(|t| !looks_real(t, &raw_diff)) {
        return Err(" Looks like gibberish - explain in real words ");
    }

    let distinct: HashSet<String> = input
        .split_whitespace()
        .map(|w| fold(w.trim_matches(|c: char| !c.is_alphanumeric())))
        .filter(|w| w.chars().count() >= 2)
        .collect();
    if distinct.len() < CONFIG.general.min_attestation_words {
        return Err(" Enter more distinct real words ");
    }

    let grounded = terms.iter().filter(|t| sub_tokens.iter().any(|u| stem_match(u, t))).count();
    let need = if terms.len() >= 8 { 2 } else { usize::from(!terms.is_empty()) };
    if grounded < need {
        return Err(" Reference what this hunk changes (symbols, files, or data) ");
    }
    if !sub_tokens.iter().any(|u| u.len() >= 3 && !raw_diff.contains(u.as_str())) {
        return Err(" Explain in your own words, not just tokens from the diff ");
    }
    Ok(phrase)
}

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn in_list(list: &str, word: &str) -> bool {
    list.contains(&format!(" {word} "))
}

fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            _ => c,
        })
        .collect()
}

fn split_tokens(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut prev_lower) = (Vec::new(), String::new(), false);
    for c in s.chars().chain([' ']) {
        if c.is_alphanumeric() {
            if prev_lower && c.is_uppercase() && cur.len() >= 2 {
                out.push(fold(&cur));
                cur.clear();
            }
            prev_lower = c.is_lowercase();
            cur.push(c);
        } else {
            if cur.chars().count() >= 2 {
                out.push(fold(&cur));
            }
            cur.clear();
            prev_lower = false;
        }
    }
    out
}

fn looks_real(w: &str, raw_diff: &HashSet<String>) -> bool {
    if raw_diff.contains(w) || in_list(TECH, w) || w.chars().any(|c| c.is_ascii_digit()) {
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

fn stem_match(word: &str, term: &str) -> bool {
    word == term
        || (word.len() >= 4 && term.len() >= 4 && {
            let p = word.bytes().zip(term.bytes()).take_while(|(a, b)| a == b).count();
            p >= 4 && p * 2 >= word.len().min(term.len())
        })
}
