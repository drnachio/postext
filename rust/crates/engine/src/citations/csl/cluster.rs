use super::{Cite, Cluster};
use crate::citations::{cluster_item, key};

fn label(word: &str) -> Option<&'static str> {
    Some(match word {
        "p" | "pp" | "page" | "pages" | "pg" | "pág" | "págs" | "pag" | "s" | "σ" | "σσ" | "с" | "сс" | "стр"
        | "стор" | "页" | "頁" => "page",
        "chap" | "chaps" | "chapter" | "chapters" | "ch" | "cap" | "caps" | "capítulo" | "κεφ" | "гл" | "глава"
        | "розд" | "章" => "chapter",
        "sec" | "secs" | "section" | "sections" | "§" | "§§" | "sección" | "节" | "節" | "art" | "arts" => {
            "section"
        }
        "fig" | "figs" | "εικ" | "рис" | "мал" | "фиг" | "сл" | "figure" | "figures" | "图" | "圖" => {
            "figure"
        }
        "vol" | "vols" | "τόμ" | "τ" | "т" | "том" | "volume" | "volumes" | "卷" => "volume",
        "n" | "nn" | "σημ" | "прим" | "note" | "notes" | "注" | "註" => "note",
        "l" | "ll" | "line" | "lines" => "line",
        "para" | "paras" | "paragraph" | "paragraphs" | "¶" | "¶¶" => "paragraph",
        "col" | "cols" | "column" => "column",
        "bk" | "bks" | "book" | "libro" => "book",
        "pt" | "pts" | "part" | "parte" => "part",
        "v" | "vv" | "verse" | "verses" => "verse",
        "no" | "nos" | "number" => "issue",
        "op" | "opus" => "opus",
        "sv" | "s.v" => "sub-verbo",
        _ => return None,
    })
}

fn token(t: &str) -> Option<&str> {
    let mut tail = t;
    if t.starts_with(char::is_numeric) {
        loop {
            tail = tail.trim_start_matches(char::is_numeric);
            if let Some(after) = tail.strip_prefix(['.', ':'])
                && after.starts_with(char::is_numeric)
            {
                tail = after;
            } else {
                break;
            }
        }
        tail = tail.strip_prefix(|c: char| c.is_ascii_lowercase()).unwrap_or(tail);
    } else {
        let roman = if t.starts_with(|c: char| c.is_ascii_uppercase()) { "IVXLCDM" } else { "ivxlcdm" };
        tail = t.trim_start_matches(|c| roman.contains(c));
    }
    (tail.len() != t.len()
        && (tail.is_empty() || tail.starts_with(|c: char| c.is_whitespace() || ",;-–—&)".contains(c))))
    .then_some(tail)
}
fn join(t: &str) -> Option<&str> {
    let v = t.trim_start();
    if v.starts_with("---") {
        return None;
    }
    if let Some(tail) = v.strip_prefix("--").or_else(|| v.strip_prefix(['-', '–', '—', ',', '&'])) {
        return Some(tail.trim_start());
    }
    if t.len() == v.len() {
        return None;
    }
    let (word, tail) = v.split_once(char::is_whitespace)?;
    matches!(word, "and" | "y" | "e" | "et" | "και" | "и" | "і" | "та" | "й").then(|| tail.trim_start())
}
fn locator(cite: &mut Cite, rest: &str) {
    let rest = rest.trim();
    let Some(text) = rest.strip_prefix(',').map(str::trim) else {
        cite.suffix = rest.into();
        return;
    };
    let word = text.split(|c: char| !(c.is_alphabetic() || "§¶".contains(c))).next().unwrap_or("");
    let known = label(&word.to_lowercase());
    let t = if known.is_some() {
        let after = &text[word.len()..];
        after.strip_prefix('.').unwrap_or(after).trim_start()
    } else {
        text
    };
    if let Some(mut tail) = token(t)
        && (known.is_some() || t.starts_with(char::is_numeric))
    {
        while let Some(more) = join(tail).and_then(token) {
            tail = more;
        }
        cite.locator = t[..t.len() - tail.len()].trim().replace("--", "–");
        cite.label = known.unwrap_or("page").into();
        let suffix = tail.trim().trim_start_matches(',').trim_start();
        if !suffix.is_empty() {
            cite.suffix = format!(", {suffix}");
        }
    } else if !text.is_empty() {
        cite.suffix = format!(", {text}");
    }
}
impl Cluster {
    /// Read one complete Pandoc-style citation, preserving unknown keys,
    /// multilingual locator labels, affixes and suppression of the author.
    /// Returns None for prose and malformed clusters.
    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        if let Some(s) = raw.strip_prefix('@') {
            let id = key(s)?;
            let rest = s[id.len()..].trim_start();
            let mut item = Cite::new(id);
            if !rest.is_empty() {
                let v = rest.strip_prefix('[')?.strip_suffix(']')?;
                if v.contains('@') {
                    return None;
                }
                locator(&mut item, &format!(", {v}"));
            }
            return Some(Self { items: vec![item], narrative: true, note_index: 0 });
        }
        let mut items = vec![];
        for part in raw.strip_prefix('[')?.strip_suffix(']')?.split(';') {
            let (prefix, suppress_author, id, rest) = cluster_item(part.trim())?;
            let mut item = Cite { prefix: prefix.into(), suppress_author, ..Cite::new(id) };
            locator(&mut item, rest);
            items.push(item);
        }
        Some(Self { items, ..Self::default() })
    }
}
