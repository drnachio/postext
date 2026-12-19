//! Text used in bibliography fields. Only known TeX accents, symbols and
//! inline emphasis are interpreted. No macro execution or file expansion.
use unicode_normalization::char::compose;

fn accent(c: char) -> Option<char> {
    Some(match c {
        '\'' => '\u{301}',
        '\x60' => '\u{300}',
        '^' => '\u{302}',
        '"' => '\u{308}',
        '~' => '\u{303}',
        '=' => '\u{304}',
        '.' => '\u{307}',
        'u' => '\u{306}',
        'v' => '\u{30c}',
        'H' => '\u{30b}',
        'c' => '\u{327}',
        'k' => '\u{328}',
        'r' => '\u{30a}',
        'd' => '\u{323}',
        'b' => '\u{331}',
        _ => return None,
    })
}
fn accented(s: &str) -> Option<(char, char, &str)> {
    let c = s.chars().next()?;
    let mark = accent(c)?;
    let mut t = &s[1..];
    if c.is_ascii_alphabetic() && t.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) {
        return None;
    }
    t = t.trim_start();
    let braced = t.starts_with('{');
    if braced {
        t = t[1..].trim_start();
    }
    t = t.strip_prefix('\\').unwrap_or(t);
    let b = t.chars().next().filter(char::is_ascii_alphabetic)?;
    t = &t[1..];
    if braced {
        t = t.trim_start().strip_prefix('}')?;
    }
    Some((b, mark, t))
}
fn symbol(s: &str) -> Option<&'static str> {
    Some(match s {
        "ss" => "ß",
        "o" => "ø",
        "O" => "Ø",
        "aa" => "å",
        "AA" => "Å",
        "ae" => "æ",
        "AE" => "Æ",
        "oe" => "œ",
        "OE" => "Œ",
        "l" => "ł",
        "L" => "Ł",
        "i" => "ı",
        "j" => "ȷ",
        "textendash" => "–",
        "textemdash" => "—",
        "textquoteleft" => "‘",
        "textquoteright" => "’",
        "textquotedblleft" => "“",
        "textquotedblright" => "”",
        "dag" => "†",
        "ddag" => "‡",
        "S" => "§",
        "P" => "¶",
        "copyright" => "©",
        "textregistered" => "®",
        "texttrademark" => "™",
        "ldots" | "dots" => "…",
        "TeX" => "TeX",
        "LaTeX" => "LaTeX",
        "LaTeXe" => "LaTeX2ε",
        "BibTeX" => "BibTeX",
        "XeTeX" => "XeTeX",
        "LuaTeX" => "LuaTeX",
        "ConTeXt" => "ConTeXt",
        _ => return None,
    })
}
fn command<'a>(s: &'a str, out: &mut String) -> &'a str {
    if let Some((c, m, t)) = accented(s) {
        if let Some(ch) = compose(c, m) {
            out.push(ch);
        } else {
            out.push(c);
            out.push(m);
        }
        return t;
    }
    let len = s.bytes().take_while(u8::is_ascii_alphabetic).count();
    let (word, mut tail) = s.split_at(len);
    if let Some(value) = symbol(word) {
        out.push_str(value);
        tail = tail.strip_prefix("{}").unwrap_or(tail);
        return tail.strip_prefix(char::is_whitespace).unwrap_or(tail);
    }
    if tail.starts_with('{')
        && matches!(word, "emph" | "textit" | "textbf" | "textsc" | "mkbibemph" | "mkbibquote" | "enquote")
    {
        return tail;
    }
    if word.is_empty()
        && let Some(c) = tail.chars().next()
        && "&%$#_{}".contains(c)
    {
        if c != '{' && c != '}' {
            out.push(c);
        }
        return &tail[1..];
    }
    out.push('\\');
    out.push_str(word);
    tail
}

/// Plain, NFC-composed text of a BibTeX field. Unknown commands remain
/// visible. Use the original text for URLs and persistent identifiers.
pub fn latex_to_text(mut s: &str) -> String {
    let mut raw = String::with_capacity(s.len());
    while let Some(c) = s.chars().next() {
        s = &s[c.len_utf8()..];
        match c {
            '\\' => s = command(s, &mut raw),
            '{' | '}' => (),
            '~' if !raw.ends_with('\\') => raw.push(' '),
            '-' if s.starts_with("--") => {
                raw.push('—');
                s = &s[2..];
            }
            '-' if s.starts_with('-') => {
                raw.push('–');
                s = &s[1..];
            }
            c => raw.push(c),
        }
    }
    let mut space = false;
    raw.retain(|c| {
        let before = space;
        space = c == ' ';
        !(space && before)
    });
    if raw.starts_with(' ') || raw.ends_with(' ') || raw.contains(|c: char| c != ' ' && c.is_whitespace()) {
        raw.split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        raw
    }
}
