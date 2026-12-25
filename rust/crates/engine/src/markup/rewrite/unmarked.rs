//! Words of the glossary written in the text as any other word, where a use
//! of the entry was perhaps meant. Read from the lines of the manuscript,
//! without its code, formulas, headings, links and directives.
use super::{
    conditions,
    glossary::{Kind, field, kind, ordered},
    units,
};
use crate::{Document, Parser};
use serde_json::Value;
use std::{collections::BTreeSet, ops::Range};
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

/// The words of an entry in plain text.
pub(crate) struct Unmarked {
    /// The entry.
    pub id: String,
    /// The words as found.
    pub text: String,
    /// Their place in UTF-16 units of the chapter.
    pub range: Range<usize>,
}

/// One form of an entry.
struct Form {
    id: String,
    /// A letter in both cases, or a run of this many spaces.
    parts: Vec<Part>,
    length: usize,
    /// Whether a word may touch each side.
    open: [bool; 2],
}
enum Part {
    Letter([char; 2]),
    Space(usize),
}

/// Writing without spaces between the words.
fn unspaced(c: char) -> bool {
    matches!(c.script(), Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul)
}
fn joins(c: char) -> bool {
    let group = c.general_category_group();
    (c == '_' || matches!(group, GeneralCategoryGroup::Letter | GeneralCategoryGroup::Number)) && !unspaced(c)
}

impl Form {
    fn new(id: &str, words: &str, exact: bool) -> Self {
        let mut parts = vec![];
        let mut start = true;
        for c in words.chars() {
            if c.is_whitespace() {
                start = true;
                match parts.last_mut() {
                    Some(Part::Space(n)) => *n += 1,
                    _ => parts.push(Part::Space(1)),
                }
                continue;
            }
            let one = |mut other: Box<dyn Iterator<Item = char>>| {
                other.next().filter(|o| other.next().is_none() && o.len_utf16() == 1)
            };
            let cases = one(Box::new(c.to_lowercase())).zip(one(Box::new(c.to_uppercase())));
            let (a, b) = cases.filter(|_| !exact && start).unwrap_or((c, c));
            parts.push(Part::Letter([a, b]));
            start = false;
        }
        let open = [words.chars().next(), words.chars().next_back()].map(|c| c.is_some_and(unspaced));
        Self { id: id.into(), parts, length: units(words), open }
    }
    /// Where the form ends in the text if it starts here.
    fn find(&self, text: &[(char, usize)], from: usize) -> Option<usize> {
        let mut at = from;
        if !self.open[0] && from > 0 && joins(text[from - 1].0) {
            return None;
        }
        for part in &self.parts {
            match part {
                Part::Letter(cases) => {
                    if !cases.contains(&text.get(at)?.0) {
                        return None;
                    }
                    at += 1;
                }
                Part::Space(least) => {
                    let run = text[at..].iter().take_while(|(c, _)| c.is_whitespace()).count();
                    if run < *least {
                        return None;
                    }
                    at += run;
                }
            }
        }
        (self.open[1] || !text.get(at).is_some_and(|(c, _)| joins(*c))).then_some(at)
    }
}

/// The forms of the entries of the whole book, the longest ones first.
fn forms(doc: &Document) -> Vec<Form> {
    let mut out: Vec<Form> = vec![];
    let mut seen = BTreeSet::new();
    let mut known = BTreeSet::new();
    let clean = |s: Option<String>| {
        let raw = s?;
        // The spaces of plain words count.
        if raw.contains('$') {
            return None;
        }
        let marked = raw.contains(|c: char| c.is_ascii_punctuation() && !matches!(c, '-' | '/' | '.' | ',' | '\''));
        let text = if marked { Parser::snippet(&raw, &Value::Null).value.trim().into() } else { raw.trim().to_owned() };
        (!text.is_empty() && !text.contains('$')).then_some(text)
    };
    for chapter in doc.chapters() {
        let raw = chapter.source.text();
        if !raw.contains("terms") {
            continue;
        }
        for (id, e) in ordered(&raw).into_iter().filter(|(_, e)| e.is_object()) {
            if !known.insert(id.clone()) || e["check"] == false || matches!(e["check"].as_str(), Some("false" | "no")) {
                continue;
            }
            let get = |key: &str| field(&e, key);
            let (exact, base, plural) = match kind(&e) {
                Kind::Acronym => (true, get("short"), get("shortPlural")),
                Kind::Term => {
                    let base = get("term").or_else(|| get("long")).unwrap_or_else(|| id.clone());
                    (false, Some(base), get("plural").or_else(|| get("longPlural")))
                }
                Kind::Symbol => continue,
            };
            let Some(base) = clean(base) else { continue };
            let plural = clean(plural).unwrap_or_else(|| format!("{base}s"));
            for words in [base, plural] {
                if seen.insert((exact, words.clone())) {
                    out.push(Form::new(&id, &words, exact));
                }
            }
        }
    }
    out.sort_by_key(|f| std::cmp::Reverse(f.length));
    out
}

/// The bytes of a group, which cannot hold its closing character.
fn group(text: &str, open: char, close: char) -> Option<usize> {
    let end = text.strip_prefix(open)?.find(close)?;
    Some(open.len_utf8() + end + close.len_utf8())
}

/// How much at the start of the text is not prose.
fn skipped(text: &str) -> Option<usize> {
    let after = |mark: &str| text.strip_prefix(mark);
    let brackets = |s: &str| group(s, '[', ']');
    match text.as_bytes()[0] {
        b'`' => {
            let run = text.len() - text.trim_start_matches('`').len();
            (1..=run).rev().find_map(|n| Some(text[n..].find(&text[..n])? + 2 * n))
        }
        b':' => {
            let rest = after(":gls").or_else(|| after(":Gls"))?;
            let rest = rest.strip_prefix("pl").unwrap_or(rest);
            let rest = &rest[brackets(rest).unwrap_or(0)..];
            Some(text.len() - rest.len() + group(rest, '{', '}')?)
        }
        b'!' | b'[' => {
            let mark = usize::from(text.starts_with('!'));
            let words = brackets(&text[mark..])?;
            let rest = &text[mark + words..];
            let address = group(rest, '(', ')').or_else(|| brackets(rest)).map(|n| mark + words + n);
            address.or_else(|| text.starts_with("[^").then_some(words))
        }
        b'{' => group(text, '{', '}'),
        b'<' => {
            let comment = || Some(after("<!--")?.find("-->")? + 7);
            let address = || {
                let rest = ["<http:", "<https:", "<mailto:"].iter().find_map(|s| after(s))?;
                let end = rest.find(|c: char| c == '>' || c.is_whitespace()).filter(|n| rest[*n..].starts_with('>'))?;
                Some(text.len() - rest.len() + end + 1)
            };
            let tag = || {
                let name = text[1..].strip_prefix('/').unwrap_or(&text[1..]);
                name.starts_with(|c: char| c.is_ascii_alphabetic()).then(|| group(text, '<', '>')).flatten()
            };
            comment().or_else(address).or_else(tag)
        }
        b'h' => {
            let rest = after("http://").or_else(|| after("https://"))?;
            let end = rest.find(|c: char| c == ')' || c.is_whitespace()).unwrap_or(rest.len());
            (end > 0).then(|| text.len() - rest.len() + end)
        }
        b'$' => {
            let display = after("$$").and_then(|s| Some(s.find("$$")? + 4));
            display.or_else(|| Some(text[1..].find('$').filter(|n| *n > 0)? + 2))
        }
        b'\\' => Some(after("\\(")?.find("\\)")? + 4),
        _ => None,
    }
}

/// The characters of a line with their places in units. What is not prose
/// is a space for each unit.
fn prose(line: &str) -> Vec<(char, usize)> {
    let mut out = Vec::with_capacity(line.len());
    let mut at = 0;
    let mut unit = 0;
    while let Some(c) = line[at..].chars().next() {
        if let Some(length) = skipped(&line[at..]) {
            let count = units(&line[at..at + length]);
            out.extend((unit..unit + count).map(|n| (' ', n)));
            at += length;
            unit += count;
        } else {
            out.push((c, unit));
            at += c.len_utf8();
            unit += c.len_utf16();
        }
    }
    out
}

/// A line without the few spaces that Markdown lets it start with.
fn flush_left(line: &str) -> Option<&str> {
    let text = line.trim_start();
    (line[..line.len() - text.len()].chars().count() <= 3).then_some(text)
}
fn setext(line: &str) -> bool {
    let rule = |s: &str| s.trim_end_matches('=').is_empty() || s.trim_end_matches('-').is_empty();
    flush_left(line).map(str::trim_end).is_some_and(|s| !s.is_empty() && rule(s))
}
fn heading(line: &str) -> bool {
    flush_left(line).is_some_and(|s| {
        let rest = s.trim_start_matches('#');
        (1..=6).contains(&(s.len() - rest.len())) && (rest.is_empty() || rest.starts_with(char::is_whitespace))
    })
}
/// What follows the label of a definition.
fn labelled(line: &str) -> Option<&str> {
    let (label, rest) = flush_left(line)?.strip_prefix('[')?.split_once(']')?;
    rest.strip_prefix(':').filter(|_| !label.is_empty())
}
fn link_definition(line: &str) -> bool {
    !line.trim_start().starts_with("[^") && labelled(line).is_some_and(|s| s.starts_with(char::is_whitespace))
}

/// The places of a chapter that write the words of an entry in plain text.
/// `front` is where its text starts, in bytes and in units.
pub(crate) fn unmarked(doc: &Document, text: &str, front: crate::Offset) -> Vec<Unmarked> {
    let mut out = vec![];
    let forms = forms(doc);
    let Some(body) = text.get(front.utf8..).filter(|_| !forms.is_empty()) else { return out };
    let shown = conditions(body, doc.config());
    let mut start = 0;
    let mut fence: Option<String> = None;
    // What a line leaves open until the mark that closes it.
    let mut until: Option<&str> = None;
    let mut terms = false;
    let mut lines = shown.text.split('\n').peekable();
    while let Some(line) = lines.next() {
        let at = start;
        start += units(line) + 1;
        let trimmed = line.trim_start();
        if let Some(mark) = &fence {
            if trimmed.starts_with(mark.as_str()) {
                fence = None;
            }
            continue;
        }
        if terms {
            terms = !(line.trim().len() >= 3 && line.trim().bytes().all(|c| c == b':'));
            continue;
        }
        if let Some(mark) = until {
            if line.contains(mark) {
                until = None;
            }
            continue;
        }
        let run = |c| trimmed.len() - trimmed.trim_start_matches(c).len();
        if let Some((c, n)) = ['`', '~'].into_iter().map(|c| (c, run(c))).find(|(_, n)| *n >= 3) {
            fence = Some(c.to_string().repeat(n));
            continue;
        }
        if let Some(name) = trimmed.strip_prefix(":::") {
            let rest = name.trim_start().strip_prefix("terms");
            terms = rest.is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("$$") {
            until = (!rest.contains("$$")).then_some("$$");
            continue;
        }
        if heading(line) || link_definition(line) {
            continue;
        }
        if !line.trim().is_empty() && !setext(line) && lines.peek().is_some_and(|next| setext(next)) {
            start += lines.next().map_or(0, units) + 1;
            continue;
        }
        let mut words = prose(line);
        let note =
            labelled(line).filter(|_| trimmed.starts_with("[^")).map_or(0, |s| units(&line[..line.len() - s.len()]));
        words.iter_mut().take_while(|w| w.1 < note).for_each(|w| w.0 = ' ');
        if let Some(open) = words.windows(4).rposition(|w| w.iter().map(|c| c.0).eq("<!--".chars())) {
            words.truncate(open);
            until = Some("-->");
        }
        let mut i = 0;
        while i < words.len() {
            let Some((form, end)) = forms.iter().find_map(|f| Some((f, f.find(&words, i)?))) else {
                i += 1;
                continue;
            };
            let last = words[end - 1];
            let place = at + words[i].1..at + last.1 + last.0.len_utf16();
            out.push(Unmarked {
                id: form.id.clone(),
                text: words[i..end].iter().map(|w| w.0).collect(),
                range: front.utf16 + shown.original(place.start)..front.utf16 + shown.original(place.end),
            });
            i = end;
        }
    }
    out
}
