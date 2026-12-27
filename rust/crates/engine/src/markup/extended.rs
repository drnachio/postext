use super::{At, Attributes, Block, BlockKind, Cursor, Options, edges, front, gfm, inline, verse::verse};
use crate::Offset;
use postext_parse::{
    arena::*,
    attrs::{AttrToken, scan_directive_attrs},
    edges::trim_line,
    utf16::LineSpan,
};
use serde_json::{Value, json};
use std::sync::Arc;
use std::{borrow::Cow, collections::BTreeMap};

/// What the text does not close or cannot mean, between two UTF-16 offsets.
pub(super) struct Issue {
    pub code: &'static str,
    /// The directive or the block it is about.
    pub name: Option<Arc<str>>,
    pub start: usize,
    pub end: usize,
}

impl Issue {
    pub fn new(code: &'static str, start: usize, end: usize) -> Self {
        Self { code, name: None, start, end }
    }

    pub fn of(self, name: &str) -> Self {
        Self { name: Some(name.into()), ..self }
    }

    /// What it is, and what to do.
    pub fn message(&self) -> String {
        let name = self.name.as_deref();
        match self.code {
            "strayFence" => format!(
                "a bare ::: after :::{} closes nothing (the directive is one line): the fence is dropped, delete it",
                name.unwrap_or("directive")
            ),
            "unclosedContainer" if name == Some("composedPage") => {
                "a ::::page is never closed by a fence of as many colons".into()
            }
            "unclosedContainer" => "a ::: block is never closed".into(),
            "unclosedMath" => "a $ opens maths that never closes".into(),
            code => code.into(),
        }
    }
}

#[derive(Default)]
pub(super) struct Extra {
    pub items: BTreeMap<u32, Vec<At>>,
    pub issues: Vec<Issue>,
    stack: Vec<(Arc<str>, usize, usize, usize)>,
    pub(super) diagrams: BTreeMap<String, usize>,
    /// The definitions of links, which print nothing.
    pub links: gfm::Definitions,
    /// The line after the last one that this reader took.
    pub(super) done: usize,
}

/// The works of a `:::references` block. `None` for one without text.
fn references(body: &str, format: Option<&String>) -> Option<Value> {
    let start = body.trim_start();
    if start.is_empty() {
        return None;
    }
    let format = format.map_or_else(
        || {
            let found = match start.as_bytes()[0] {
                b'@' => "bibtex",
                b'[' | b'{' => "csl-json",
                _ => "csl-yaml",
            };
            found.to_owned()
        },
        |s| s.to_lowercase(),
    );
    let read = match format.as_str() {
        "bibtex" | "biblatex" | "bib" => return Some(json!({"format":format,"source":body})),
        "csl-json" | "json" => serde_json::from_str::<Value>(body).map_err(|e| e.to_string()).and_then(|v| {
            let works = v.get("references").filter(|w| !w.is_null());
            if v.is_null() || works.is_some_and(|w| !w.is_array()) { Err("no list of works".into()) } else { Ok(v) }
        }),
        _ => front::yaml(body),
    };
    Some(read.unwrap_or_else(|e| {
        let reason = e.lines().next().unwrap_or_default();
        json!({"raw":body,"error":format!("unreadable {format} references: {reason}")})
    }))
}

pub(crate) fn tokens(blob: &str) -> Vec<AttrToken> {
    let mut tokens = Vec::new();
    // U+0085 is text here, and a space for the scanner.
    let read = if blob.contains('\u{85}') { blob.replace('\u{85}', "\u{80}").into() } else { Cow::Borrowed(blob) };
    scan_directive_attrs(&read, &mut tokens);
    tokens
}

pub(super) fn attrs(blob: &str) -> Attributes {
    let tokens = tokens(blob);
    let mut result = Attributes::new();
    for token in tokens {
        let key = if token.is_id_shorthand { "id" } else { &blob[token.key_start..token.key_end] };
        let value = if token.has_value { &blob[token.val_start..token.val_end] } else { "" };
        result.insert(key.to_owned(), value.to_owned());
    }
    result
}

/// The attributes in braces at the end of a line.
pub(crate) fn properties(raw: &str) -> Attributes {
    raw.split_once('{').and_then(|(_, s)| s.strip_suffix('}')).map(attrs).unwrap_or_default()
}

pub(super) fn at(lines: &[LineSpan], i: usize, j: usize, kind: BlockKind) -> At {
    let (a, b) = (lines[i], lines[j - 1]);
    let offset = Offset { utf8: a.byte_start as usize, utf16: a.u16_start as usize };
    let size = Offset { utf8: (b.byte_end - a.byte_start) as usize, utf16: (b.u16_end - a.u16_start) as usize };
    (offset, Block::new(kind, size))
}

fn body(src: &str, lines: &[LineSpan]) -> String {
    lines.iter().map(|l| l.slice(src)).collect::<Vec<_>>().join("\n")
}

/// The attributes after `::resource` with a slot or a link. One with nothing
/// but its name is the scanner's, and any other line is text.
fn placement(rest: &str) -> Option<Attributes> {
    let blob = edges::braces(rest)??;
    let mut tokens = Vec::new();
    if !postext_parse::attrs::parse_attr_blob_strict(blob, &mut tokens) {
        return None;
    }
    let key = |t: &AttrToken| if t.is_id_shorthand { "id" } else { &blob[t.key_start..t.key_end] };
    let first = |name| tokens.iter().find(|t| key(t) == name);
    let id = first("id").filter(|t| t.quoted && t.val_end > t.val_start)?;
    let known = tokens.iter().all(|t| matches!(key(t), "id" | "slot" | "link"));
    if tokens.len() < 2 || !known || first("link").is_some_and(|t| !t.quoted) {
        return None;
    }
    let mut found = attrs(blob);
    found.insert("id".into(), blob[id.val_start..id.val_end].into());
    Some(found)
}

/// The words and the attributes after `::bank`.
fn bank(rest: &str) -> Option<(&str, &str)> {
    let rest = edges::trim_end(rest);
    let blob = |s: &'_ str| -> Option<(usize, usize)> {
        if s.is_empty() {
            return Some((0, 0));
        }
        s.strip_prefix('{')?.strip_suffix('}').filter(|s| !s.contains('}')).map(|b| (1, 1 + b.len()))
    };
    if let Some((from, to)) = blob(rest) {
        return Some(("", &rest[from..to]));
    }
    let words = rest.strip_prefix('[').filter(|s| !s.contains(['\u{2028}', '\u{2029}']))?;
    words.rmatch_indices(']').find_map(|(end, _)| {
        let tail = &words[end + 1..];
        blob(tail).map(|(from, to)| (&words[..end], &tail[from..to]))
    })
}

impl Extra {
    pub(super) fn save(&mut self, i: usize, j: usize, entry: At) -> Option<usize> {
        self.items.entry(i as u32).or_default().push(entry);
        Some(j)
    }

    /// Whether the text belongs to an exercise itself, not to its solution or
    /// to a hint.
    fn asks(&self) -> bool {
        let family = |name: &&str| matches!(*name, "exercise" | "solution" | "hint");
        self.stack.iter().rev().map(|(name, ..)| &**name).find(family) == Some("exercise")
    }

    /// Close the innermost container without its fence, at the start of line `i`.
    fn abandon(&mut self, line: LineSpan, i: usize) {
        let here = Offset { utf8: line.byte_start as usize, utf16: line.u16_start as usize };
        if let Some((name, _, a, b)) = self.stack.pop() {
            self.issues.push(Issue::new("unclosedContainer", a, b).of(&name));
            self.save(i, i + 1, (here, Block::new(BlockKind::End(name), Offset::ZERO)));
        }
    }

    fn close(&mut self, lines: &[LineSpan], i: usize) -> Option<usize> {
        let (name, ..) = self.stack.pop()?;
        self.save(i, i + 1, at(lines, i, i + 1, BlockKind::End(name)))
    }

    fn open(&mut self, lines: &[LineSpan], i: usize, name: &str, colons: usize, attrs: Attributes) -> Option<usize> {
        let name: Arc<str> = name.into();
        let mut item = at(lines, i, i + 1, BlockKind::Begin(name.clone()));
        self.stack.push((name, colons, item.0.utf16, item.0.utf16 + item.1.length.utf16));
        item.1.attrs = attrs;
        self.save(i, i + 1, item)
    }

    pub fn consume(&mut self, src: &str, lines: &[LineSpan], i: usize, options: &Options<'_>) -> Option<usize> {
        let end = self.block(src, lines, i, options)?;
        self.done = end;
        Some(end)
    }

    fn block(&mut self, src: &str, lines: &[LineSpan], i: usize, options: &Options<'_>) -> Option<usize> {
        let line = lines[i].slice(src);
        let t = trim_line(line);
        if (t.starts_with(['~', '\x60']) || options.has(OPT_INDENTED_CODE))
            && let Some(end) = self.code(src, lines, i, options)
        {
            return Some(end);
        }
        if options.has(OPT_GFM) {
            if self.links.lines.binary_search(&(i as u32)).is_ok() {
                return Some(i + 1);
            }
            if (t.contains('|') || edges::trim(t).get(..6).is_some_and(|p| p.eq_ignore_ascii_case("table:")))
                && let Some((kind, model, end)) = gfm::table(src, lines, i, options)
            {
                let mut item = at(lines, i, end, kind);
                item.1.model = Some(model.into());
                return self.save(i, end, item);
            }
            if (t.starts_with("![") || t.starts_with("[!["))
                && let Some((kind, model)) = gfm::image(t, options, &self.links.titles)
            {
                let mut item = at(lines, i, i + 1, kind);
                item.1.model = Some(model.into());
                return self.save(i, i + 1, item);
            }
        }
        if !t.starts_with("::") {
            return None;
        }
        if let Some(rest) = t.strip_prefix("::resource") {
            let attrs = placement(rest)?;
            let mut item = at(lines, i, i + 1, BlockKind::Resource(attrs.get("id")?.as_str().into()));
            item.1.attrs = attrs;
            return self.save(i, i + 1, item);
        }
        if self.asks()
            && let Some((words, blob)) = t.strip_prefix("::bank").and_then(bank)
        {
            let mut item = at(lines, i, i + 1, BlockKind::Directive("bank".into()));
            item.1.attrs = attrs(blob);
            if !words.is_empty() {
                let from = line.find("::bank").unwrap_or(0) + "::bank[".len();
                let offset = (lines[i].u16_at(src, from) - lines[i].u16_start) as usize;
                options.exercise.set(true);
                inline::read(&mut item.1, words, offset, options);
                options.exercise.set(false);
            }
            return self.save(i, i + 1, item);
        }
        let page = self.stack.iter().rposition(|(_, n, ..)| *n >= 4);
        if let Some((colons, blob)) = edges::page(t) {
            // A new page closes the current page and all intervening
            // scopes at the start of its fence. The zero-length marker
            // distinguishes recovery from an explicitly authored close.
            while page.is_some_and(|page| self.stack.len() > page) {
                self.abandon(lines[i], i);
            }
            return self.open(lines, i, "composedPage", colons, blob.map(attrs).unwrap_or_default());
        }
        match edges::bare(t) {
            0 => (),
            3 if self.stack.last().is_some_and(|(_, n, ..)| *n == 3) => return self.close(lines, i),
            colons => {
                let page = page.filter(|&page| colons > 3 && self.stack[page].1 == colons)?;
                while self.stack.len() > page + 1 {
                    self.abandon(lines[i], i);
                }
                return self.close(lines, i);
            }
        }
        let (name, blob) = edges::directive(t)?;
        let properties = blob.map(attrs).unwrap_or_default();
        if native_container_name_id(name).is_some() || is_fallback_container_name(name) {
            return self.open(lines, i, name, 3, properties);
        }
        if name == "figure" {
            return self.figure(src, lines, i, options, properties);
        }
        if !matches!(name, "verse" | "page" | "strip" | "references" | "terms") {
            return None;
        }
        let close = (i + 1..lines.len()).find(|&k| edges::closes(lines[k].slice(src))).unwrap_or(lines.len());
        let end = (close + 1).min(lines.len());
        if close == lines.len() {
            self.issues.push(Issue::new("unclosedContainer", lines[i].u16_start as usize, lines[i].u16_end as usize));
        }
        if name == "verse" {
            options.exercise.set(self.asks());
            let blocks = verse(src, lines, i, close, properties, options);
            options.exercise.set(false);
            self.items.insert(i as u32, blocks);
            return Some(end);
        }
        let body = body(src, &lines[i + 1..close]);
        let mut item = at(lines, i, end, BlockKind::Directive(name.into()));
        if name == "references" {
            item.1.model = references(&body, properties.get("format")).map(Arc::new);
        } else if name == "terms" {
            match front::yaml(&body) {
                Ok(data) => item.1.model = Some(data.into()),
                Err(error) => {
                    self.issues.push(Issue::new(
                        "invalidDefinitions",
                        item.0.utf16,
                        item.0.utf16 + item.1.length.utf16,
                    ));
                    item.1.model = Some(json!({"raw":body,"error":error}).into());
                }
            }
        } else {
            item.1.model = Some(json!({"kind":name,"source":body}).into());
        }
        item.1.attrs = properties;
        self.save(i, end, item)
    }

    /// A figure holds words and labels, one a line. Another line ends one that
    /// is not closed, and is read on its own.
    fn figure(
        &mut self,
        src: &str,
        lines: &[LineSpan],
        i: usize,
        options: &Options<'_>,
        attrs: Attributes,
    ) -> Option<usize> {
        let (last, closed) = super::figure::extent(src, lines, i);
        let end = last + 1;
        if !closed {
            self.issues.push(Issue::new("unclosedContainer", lines[i].u16_start as usize, lines[i].u16_end as usize));
        }
        let key = attrs.get("resource").or_else(|| attrs.get("ref")).map_or("", |s| edges::trim(s));
        let mut item = at(lines, i, end, BlockKind::Resource(key.into()));
        let inner = i + 1..if closed { last } else { end };
        item.1.model = Some(json!({"kind":"figure","source":body(src, &lines[inner.clone()])}).into());
        item.1.figure = super::figure::read(src, &lines[i..inner.end], &attrs, options);
        item.1.attrs = attrs;
        self.save(i, end, item)
    }

    pub(super) fn finish(&mut self, cursor: &Cursor<'_>, items: &mut Vec<At>) {
        if self.stack.is_empty() {
            return;
        }
        let end = Offset::len_of(cursor.text);
        while let Some((name, _, a, b)) = self.stack.pop() {
            self.issues.push(Issue::new("unclosedContainer", a, b).of(&name));
            items.push((end, Block::new(BlockKind::End(name), Offset::ZERO)));
        }
    }
}
