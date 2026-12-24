use super::{Cite, Processor, Rich, Vertical};

fn wide(s: &str) -> String {
    let mut out = String::new();
    let mut after = false;
    for c in s.chars() {
        let t = match c {
            '(' => '（',
            ')' => '）',
            ',' => '，',
            ';' => '；',
            ':' => '：',
            _ => c,
        };
        if "（），；：".contains(t) {
            out.truncate(out.trim_end_matches([' ', '\u{a0}']).len());
            after = true;
        } else if after && matches!(c, ' ' | '\u{a0}') {
            continue;
        } else {
            after = false;
        }
        out.push(t);
    }
    out
}
/// Stands in an abbreviation whose stop keeps an ordinary space after it.
/// No text can hold this noncharacter, which has no other use.
pub(super) const UNBOUND: char = '\u{fdd0}';

fn nbsp(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut previous = 0;
    for (i, _) in s.match_indices(". ") {
        if !s[i + 2..].starts_with(|c: char| c.is_ascii_digit() || "IVXLCivxlc".contains(c)) {
            continue;
        }
        let head = &s[..i];
        let before = head.trim_end_matches(char::is_alphabetic);
        if !before.is_empty() && !before.ends_with(|c: char| c.is_whitespace() || c == '(') {
            continue;
        }
        if !(1..=6).contains(&head[before.len()..].chars().count()) {
            continue;
        }
        out += &s[previous..i + 1];
        out.push('\u{a0}');
        previous = i + 2;
    }
    out += &s[previous..];
    out
}
fn punctuate(mut v: String, close: &str) -> String {
    if close.is_empty() || !v.contains(close) {
        return v;
    }
    for c in [',', '.'] {
        v = v.replace(&format!("{close}{c}"), &format!("{c}{close}"));
    }
    for mark in ["?", "!"] {
        v = v.replace(&format!("{mark}.{close}"), &format!("{mark}{close}"));
    }
    v
}
pub(super) fn clean(p: &Processor, v: &mut Rich, bib: bool) {
    let et_al = p.term("et-al", "", false);
    let bind = et_al.replace(' ', "\u{a0}");
    let zh = !bib && p.tag.starts_with("zh") && !p.is_note() && !p.is_numeric();
    let quote = p.term("close-quote", "", false);
    let inside = p.option("punctuation-in-quote");
    v.trim();
    let mut quoted = false;
    for r in &mut v.0 {
        if r.href.is_some() {
            continue;
        }
        let mut text = std::mem::take(&mut r.text);
        if text.contains('"') {
            let mut out = String::new();
            for c in text.chars() {
                if c == '"' {
                    out += if quoted { quote } else { p.term("open-quote", "", false) };
                    quoted = !quoted;
                } else {
                    out.push(c);
                }
            }
            text = out;
        }
        if text.contains('\'') {
            let mut last = false;
            text = text
                .chars()
                .map(|c| {
                    let v = if last && c == '\'' { '’' } else { c };
                    last = c.is_alphanumeric();
                    v
                })
                .collect();
        }
        if !quote.is_empty() {
            if inside {
                text = punctuate(text, quote);
            } else if text.contains(quote) {
                for mark in ["?", "!"] {
                    text = text.replace(&format!("{mark}{quote}."), &format!("{mark}{quote}"));
                }
            }
        }
        if !bib && text.contains(". ") {
            text = nbsp(&text);
        }
        if text.contains(UNBOUND) {
            text.retain(|c| c != UNBOUND);
        }
        if zh {
            text = wide(&text);
        }
        if bib && text.contains(char::is_whitespace) {
            let mut space = false;
            text.retain(|c| {
                let omit = space && c.is_whitespace();
                space = c.is_whitespace();
                !omit
            });
            text = text.replace(char::is_whitespace, " ");
        }
        if bind != et_al && text.contains(et_al) {
            text = text.replace(et_al, &bind);
        }
        r.text = text;
    }
    v.0.retain(|v| !v.text.is_empty());
    let superchars = ['ª', 'º', 'ᵉ', 'ᵒ'];
    if v.runs().iter().any(|r| r.href.is_none() && r.text.contains(superchars)) {
        let mut converted = Rich::default();
        for r in std::mem::take(&mut v.0) {
            if r.href.is_some() || !r.text.contains(superchars) {
                converted.0.push(r);
                continue;
            }
            let mut start = 0;
            for (i, c) in r.text.match_indices(superchars) {
                if i > start {
                    converted.0.push(super::Run { text: r.text[start..i].into(), format: r.format, href: None });
                }
                let mut format = r.format;
                format.vertical = Vertical::Superscript;
                converted.0.push(super::Run {
                    text: match c {
                        "ª" => "a",
                        "ᵉ" => "e",
                        _ => "o",
                    }
                    .into(),
                    format,
                    href: None,
                });
                start = i + c.len();
            }
            if start < r.text.len() {
                converted.0.push(super::Run { text: r.text[start..].into(), format: r.format, href: None });
            }
        }
        *v = converted;
    }
}
pub(super) fn locator(p: &Processor, html: &mut Rich, cite: &Cite) {
    if html.is_empty() || cite.locator.is_empty() {
        return;
    }
    let chinese = p.tag.starts_with("zh") || p.style.chinese;
    let word = match cite.label() {
        "page" if !chinese => "p.",
        "chapter" => "chap.",
        "section" => "sec.",
        "figure" => "fig.",
        "volume" => "vol.",
        "note" => "n.",
        "line" => "l.",
        "paragraph" => "para.",
        "column" => "col.",
        "verse" => "v.",
        _ => "",
    };
    let loc = if word.is_empty() { cite.locator.clone() } else { format!("{word}\u{a0}{}", cite.locator) };
    if html.0.last().is_some_and(|r| r.format.vertical == Vertical::Superscript) {
        let mut v = Rich::text(if chinese { loc } else { format!("({loc})") });
        if let Some(first) = v.0.first_mut() {
            first.format.vertical = Vertical::Superscript;
        }
        html.push(v);
    } else if let Some(c @ (']' | ')')) = html.last() {
        html.pop();
        html.literal(&format!(", {loc}{c}"));
    } else {
        html.append(Rich::text(loc), " ");
    }
}
pub(super) fn affixes(cite: &Cite, v: &mut Rich, composite: bool) {
    if v.is_empty() {
        return;
    }
    if !cite.prefix.is_empty() {
        let mut prefix = cite.prefix_runs();
        if !prefix.last().is_some_and(char::is_whitespace) {
            prefix.literal(" ");
        }
        prefix.push(std::mem::take(v));
        *v = prefix;
    }
    if !composite {
        suffix(cite, v);
    }
}
pub(super) fn suffix(cite: &Cite, v: &mut Rich) {
    if !cite.suffix.is_empty() {
        if cite.suffix.starts_with(char::is_alphanumeric) {
            v.literal(" ");
        }
        v.push(cite.suffix_runs());
    }
}
