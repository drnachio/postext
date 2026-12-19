use super::latex_to_text;
use serde_json::{Value, json};
use unicode_script::{Script, UnicodeScript};

#[derive(PartialEq)]
enum Sep {
    Comma,
    Whitespace,
    And,
}
fn split(mut s: &str, sep: Sep) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut i) = (0usize, 0);
    while let Some(c) = s[i..].chars().next() {
        let mut end = i + c.len_utf8();
        let mut cut = false;
        if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth = depth.saturating_sub(1);
        } else if depth == 0 {
            if sep == Sep::Comma {
                cut = c == ',';
            } else if c.is_whitespace() {
                let tail = s[i..].trim_start();
                end = s.len() - tail.len();
                if sep == Sep::Whitespace {
                    cut = true;
                } else if tail.get(..3).is_some_and(|t| t.eq_ignore_ascii_case("and"))
                    && tail[3..].starts_with(char::is_whitespace)
                {
                    cut = true;
                    end = s.len() - tail[3..].trim_start().len();
                }
            }
        }
        if cut {
            let part = s[..i].trim();
            if !part.is_empty() {
                out.push(part);
            }
            s = &s[end..];
            i = 0;
        } else {
            i = end;
        }
    }
    if !s.trim().is_empty() {
        out.push(s.trim());
    }
    out
}
fn cjk(word: &str) -> bool {
    let mut east = false;
    for c in word.chars() {
        match c.script() {
            Script::Latin => return false,
            Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul => east = true,
            _ => (),
        }
    }
    east
}
fn named(family: &str, given: &str, particle: &str, suffix: &str) -> Value {
    let mut v = json!({"family":family});
    for (key, s) in [("given", given), ("non-dropping-particle", particle), ("suffix", suffix)] {
        if !s.is_empty() {
            v[key] = s.into();
        }
    }
    v
}
fn bib_name(raw: &str) -> Value {
    if let Some(org) = raw.strip_prefix('{').and_then(|s| s.strip_suffix('}'))
        && !org.contains(['{', '\n', '\r'])
        && !split(org, Sep::Comma).is_empty()
    {
        return json!({"literal":latex_to_text(raw)});
    }
    let parts = split(raw, Sep::Comma);
    if parts.len() >= 2 {
        let last = latex_to_text(parts[0]);
        let mut family = last.as_str();
        while let Some((first, rest)) = family.split_once(' ')
            && first.chars().all(char::is_lowercase)
        {
            family = rest;
        }
        let particle = last[..last.len() - family.len()].trim();
        let suffix = if parts.len() == 3 { latex_to_text(parts[1]) } else { String::new() };
        return named(family, &latex_to_text(parts[if parts.len() == 3 { 2 } else { 1 }]), particle, &suffix);
    }
    let words: Vec<_> = split(raw, Sep::Whitespace).into_iter().map(latex_to_text).collect();
    let Some((family, before)) = words.split_last() else { return json!({}) };
    if !before.is_empty() && words.iter().all(|w| cjk(w)) {
        return named(&words[0], &words[1..].join(" "), "", "");
    }
    let mut i = before.len();
    while i > 1 && before[i - 1].starts_with(char::is_lowercase) {
        i -= 1;
    }
    named(family, &before[..i].join(" "), &before[i..].join(" "), "")
}
pub(super) fn authors(s: &str) -> Value {
    Value::Array(
        split(s, Sep::And)
            .into_iter()
            .enumerate()
            .map(
                |(i, s)| {
                    if i > 0 && s.eq_ignore_ascii_case("others") { json!({"literal":"others"}) } else { bib_name(s) }
                },
            )
            .collect(),
    )
}
pub(super) fn normalize(v: &Value) -> Option<Value> {
    if v.is_object() {
        return Some(v.clone());
    }
    let s = v.as_str()?.trim();
    if s.is_empty() {
        return None;
    }
    if let Some((last, given)) = s.split_once(',')
        && !last.is_empty()
    {
        return Some(json!({"family":last.trim(),"given":given.trim()}));
    }
    if s.eq_ignore_ascii_case("others") {
        return Some(json!({"literal":"others"}));
    }
    let words: Vec<_> = s.split_whitespace().collect();
    let (family, before) = words.split_last()?;
    if !before.is_empty() && words.iter().all(|w| cjk(w)) {
        Some(named(words[0], &words[1..].join(" "), "", ""))
    } else {
        Some(named(family, &before.join(" "), "", ""))
    }
}
