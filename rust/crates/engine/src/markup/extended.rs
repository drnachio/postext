use super::{At, Attributes, Block, BlockKind, Cursor, Options, front, gfm, inline, text::Builder};
use crate::Offset;
use postext_parse::{arena::*, attrs::scan_directive_attrs, utf16::LineSpan};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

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
    diagrams: BTreeMap<String, usize>,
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

pub(crate) fn tokens(blob: &str) -> Vec<postext_parse::attrs::AttrToken> {
    let mut tokens = Vec::new();
    scan_directive_attrs(blob, &mut tokens);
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

/// Attributes of a fence after its language, in braces or bare. Words that
/// are no attribute are the title.
fn described(info: &str) -> Attributes {
    let rest = if info.starts_with('{') {
        info
    } else {
        info.trim_start_matches(|c: char| !c.is_whitespace() && c != '{').trim()
    };
    let (mut found, title) = if let Some((title, blob)) = rest.strip_suffix('}').and_then(|s| s.rsplit_once('{')) {
        (attrs(blob), title.trim())
    } else if rest.contains(['=', '＝']) {
        (attrs(rest), "")
    } else {
        (Attributes::new(), rest)
    };
    if !title.is_empty() {
        found.entry("title".into()).or_insert_with(|| title.into());
    }
    found
}

pub(super) fn fence(line: &str) -> Option<(&str, &str, usize)> {
    let trimmed = line.trim_start_matches(' ');
    let indent = line.len() - trimmed.len();
    let marker = trimmed.chars().next()?;
    if indent > 3 || !matches!(marker, '~' | '\x60') {
        return None;
    }
    let info = trimmed.trim_start_matches(marker);
    let size = trimmed.len() - info.len();
    if size < 3 || marker == '\x60' && info.contains(marker) {
        return None;
    }
    Some((&trimmed[..size], info.trim(), indent))
}

fn at(lines: &[LineSpan], i: usize, j: usize, kind: BlockKind) -> At {
    let (a, b) = (lines[i], lines[j - 1]);
    let offset = Offset { utf8: a.byte_start as usize, utf16: a.u16_start as usize };
    let size = Offset { utf8: (b.byte_end - a.byte_start) as usize, utf16: (b.u16_end - a.u16_start) as usize };
    (offset, Block::new(kind, size))
}

fn lang(info: &str) -> &str {
    // A language does not stand in braces.
    info.split([' ', '{', '\t']).next().unwrap_or("")
}

fn code_text(src: &str, lines: &[LineSpan], range: std::ops::Range<usize>, indent: usize, start: u32) -> super::Text {
    let mut b = Builder::default();
    let first = range.start;
    for k in range {
        let raw = lines[k].slice(src);
        let cut = if indent == 4 && raw.starts_with('\t') {
            1
        } else {
            indent.min(raw.len() - raw.trim_start_matches(' ').len())
        };
        if k > first {
            b.plain("\n", (lines[k - 1].u16_end - start) as usize);
        }
        b.plain(&raw[cut..], (lines[k].u16_start - start) as usize + cut);
    }
    b.finish()
}

impl Extra {
    fn save(&mut self, i: usize, j: usize, entry: At) -> Option<usize> {
        self.items.entry(i as u32).or_default().push(entry);
        Some(j)
    }

    fn code(&mut self, src: &str, lines: &[LineSpan], i: usize, options: &Options<'_>) -> Option<usize> {
        let raw = lines[i].slice(src);
        if options.has(OPT_FENCES)
            && let Some((marker, info, indent)) = fence(raw)
        {
            let n = lines.len();
            let end = (i + 1..n)
                .find(|&k| {
                    let s = lines[k].slice(src);
                    s.len() - s.trim_start_matches(' ').len() <= 3
                        && s.trim().starts_with(marker)
                        && s.trim().trim_matches(marker.chars().next().unwrap()).is_empty()
                })
                .unwrap_or(n);
            let stop = (end + 1).min(n);
            let language = lang(info).to_ascii_lowercase();
            let mut item = at(lines, i, stop, BlockKind::Code(language.as_str().into()));
            item.1.attrs = described(info);
            let text = code_text(src, lines, i + 1..end, indent, lines[i].u16_start);
            let format = match language.as_str() {
                "graphviz" => "dot",
                "puml" => "plantuml",
                "kern" => "humdrum",
                s => s,
            };
            let allowed =
                options.config["diagrams"]["inputs"].as_array().is_none_or(|a| a.iter().any(|entry| entry == format));
            if end == n {
                self.issues.push(Issue::new("unclosedCodeBlock", item.0.utf16, item.0.utf16 + item.1.length.utf16));
                item.1.text = text;
            } else if !item.1.attrs.contains_key("listing")
                && options.has(OPT_SCORES)
                && matches!(format, "abc" | "musicxml" | "mei" | "humdrum")
            {
                item.1.kind = BlockKind::Score(format.into());
                item.1.model = Some(json!({"format":format,"source":&*text.value}).into());
            } else if !item.1.attrs.contains_key("listing")
                && options.has(OPT_DIAGRAMS)
                && allowed
                && matches!(format, "mermaid" | "plantuml" | "d2" | "dot")
            {
                let id = item.1.attrs.get("id").cloned().unwrap_or_else(|| {
                    let id = format!("diagram-{}", gfm::hash(&text.value));
                    let count = self.diagrams.entry(id.clone()).or_default();
                    *count += 1;
                    if *count == 1 { id } else { format!("{id}-{count}") }
                });
                item.1.kind = BlockKind::Resource(id.as_str().into());
                item.1.model = Some(json!({"kind":"diagram","format":format,"source":&*text.value,"id":id}).into());
            } else {
                item.1.text = text;
                super::callouts::read(&mut item.1, &options.config["codeStyle"]["callouts"]);
            }
            return self.save(i, stop, item);
        }
        let indented = |s: &str| s.starts_with("    ") || s.starts_with('\t');
        if options.has(OPT_INDENTED_CODE) && indented(raw) {
            let mut end = i + 1;
            for (k, span) in lines.iter().enumerate().skip(end) {
                let s = span.slice(src);
                if s.trim().is_empty() {
                    continue;
                }
                if !indented(s) {
                    break;
                }
                end = k + 1;
            }
            let mut item = at(lines, i, end, BlockKind::Code("".into()));
            item.1.text = code_text(src, lines, i..end, 4, lines[i].u16_start);
            return self.save(i, end, item);
        }
        None
    }

    pub fn consume(&mut self, src: &str, lines: &[LineSpan], i: usize, options: &Options<'_>) -> Option<usize> {
        let line = lines[i].slice(src);
        let t = line.trim();
        if (t.starts_with(['~', '\x60']) || options.has(OPT_INDENTED_CODE))
            && let Some(end) = self.code(src, lines, i, options)
        {
            return Some(end);
        }
        if options.has(OPT_GFM) {
            if t.starts_with('[') && gfm::definition(line).is_some() {
                return Some(i + 1);
            }
            if (t.contains('|') || t.get(..6).is_some_and(|p| p.eq_ignore_ascii_case("table:")))
                && let Some((kind, model, end)) = gfm::table(src, lines, i)
            {
                let mut item = at(lines, i, end, kind);
                item.1.model = Some(model.into());
                return self.save(i, end, item);
            }
            if (t.starts_with("![") || t.starts_with("[!["))
                && let Some((kind, model)) = gfm::image(t, options)
            {
                let mut item = at(lines, i, i + 1, kind);
                item.1.model = Some(model.into());
                return self.save(i, i + 1, item);
            }
        }
        if !t.starts_with("::") {
            return None;
        }
        if let Some(tail) = t.strip_prefix("::section")
            && (tail.trim().is_empty() || tail.trim_start().starts_with('{'))
        {
            self.issues.push(Issue::new("partStyleMidChapter", lines[i].u16_start as usize, lines[i].u16_end as usize));
            return Some(i + 1);
        }
        if t.starts_with("::resource") {
            let attrs = properties(t);
            let id = attrs.get("id")?;
            let mut item = at(lines, i, i + 1, BlockKind::Resource(id.as_str().into()));
            item.1.attrs = attrs;
            return self.save(i, i + 1, item);
        }
        if t.starts_with("::bank") && self.stack.iter().any(|(s, ..)| s.as_ref() == "exercise") {
            let mut item = at(lines, i, i + 1, BlockKind::Directive("bank".into()));
            item.1.attrs = properties(t);
            if let Some((_, tail)) = t.split_once('[')
                && let Some((words, _)) = tail.rsplit_once(']')
            {
                let offset = (lines[i].u16_at(src, line.find('[').unwrap() + 1) - lines[i].u16_start) as usize;
                inline::read(&mut item.1, words, offset, options);
            }
            return self.save(i, i + 1, item);
        }
        let rest = t.trim_start_matches(':');
        let colons = t.len() - rest.len();
        if colons < 3 {
            return None;
        }
        let name = rest.trim_start().split(['{', ' ', '\t']).next()?;
        if colons >= 4 {
            let opening = postext_parse::blocks::is_page_fence(t);
            let page = self.stack.iter().rposition(|(_, n, ..)| *n >= 4);
            let closing = rest.is_empty() && page.is_some_and(|p| self.stack[p].1 == colons);
            if !opening && !closing {
                return None;
            }
            // A new page closes the current page and all intervening
            // scopes at the start of its fence. The zero-length marker
            // distinguishes recovery from an explicitly authored close.
            if let Some(page) = page {
                let until = page + usize::from(closing);
                let here = Offset { utf8: lines[i].byte_start as usize, utf16: lines[i].u16_start as usize };
                while self.stack.len() > until {
                    let (name, _, a, b) = self.stack.pop().unwrap();
                    self.issues.push(Issue::new("unclosedContainer", a, b).of(&name));
                    self.save(i, i + 1, (here, Block::new(BlockKind::End(name), Offset::ZERO)));
                }
            }
        }
        if rest.is_empty() {
            if self.stack.last().is_some_and(|(_, n, ..)| *n == colons) {
                let (name, ..) = self.stack.pop().unwrap();
                return self.save(i, i + 1, at(lines, i, i + 1, BlockKind::End(name)));
            }
            return None;
        }
        if colons > 3 || native_container_name_id(name).is_some() || is_fallback_container_name(name) {
            let name: Arc<str> = if colons > 3 { "composedPage" } else { name }.into();
            let mut item = at(lines, i, i + 1, BlockKind::Begin(name.clone()));
            self.stack.push((name, colons, item.0.utf16, item.0.utf16 + item.1.length.utf16));
            item.1.attrs = properties(t);
            return self.save(i, i + 1, item);
        }
        if !matches!(name, "verse" | "page" | "strip" | "references" | "terms" | "figure") {
            return None;
        }
        let mut labels = 0;
        let close = (i + 1..lines.len())
            .find(|&k| {
                let t = lines[k].slice(src).trim();
                if name == "figure" && (t == ":::label" || t.starts_with(":::label{")) {
                    labels += 1;
                }
                if t != ":::" {
                    return false;
                }
                if labels == 0 {
                    return true;
                }
                labels -= 1;
                false
            })
            .unwrap_or(lines.len());
        let end = (close + 1).min(lines.len());
        if close == lines.len() {
            self.issues.push(Issue::new("unclosedContainer", lines[i].u16_start as usize, lines[i].u16_end as usize));
        }
        let properties = properties(t);
        if name == "verse" {
            let blocks = verse(src, lines, i, close, properties, options);
            self.items.insert(i as u32, blocks);
            return Some(end);
        }
        let body = (i + 1..close).map(|k| lines[k].slice(src)).collect::<Vec<_>>().join("\n");
        let kind = if name == "figure" {
            BlockKind::Resource(
                properties.get("resource").or_else(|| properties.get("ref")).map_or("", String::as_str).trim().into(),
            )
        } else {
            BlockKind::Directive(name.into())
        };
        let mut item = at(lines, i, end, kind);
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
        if name == "figure" {
            item.1.figure = super::figure::read(src, &lines[i..close], &properties, options);
        }
        item.1.attrs = properties;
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

/// How one written line of a poem opens and ends.
struct Row {
    line: usize,
    /// Leading spaces: a tab counts four and an ideographic space two.
    indent: usize,
    stepped: bool,
    /// A line of the stanza without text, written as a lone backslash.
    empty: bool,
    from: usize,
    /// Byte of the backslash that ends the line, if one does.
    to: Option<usize>,
}
impl Row {
    fn whole(line: usize) -> Self {
        Self { line, indent: 0, stepped: false, empty: false, from: 0, to: None }
    }
    fn read(raw: &str, line: usize) -> Option<Self> {
        let mut row = Self::whole(line);
        for c in raw.chars() {
            row.indent += match c {
                ' ' => 1,
                '\t' => 4,
                '\u{3000}' => 2,
                _ => break,
            };
            row.from += c.len_utf8();
        }
        let rest = &raw[row.from..];
        if rest.starts_with("\\+") {
            row.from += 1;
        } else if rest.starts_with("+ ") || rest.starts_with("+\t") {
            row.stepped = true;
            row.from += rest.len() - rest[1..].trim_start_matches([' ', '\t']).len();
        }
        let text = raw[row.from..].trim_end();
        let ended = text.ends_with('\\') && !text.ends_with("\\\\");
        row.empty = text.is_empty() || (ended && text[..text.len() - 1].trim().is_empty());
        row.to = ended.then(|| row.from + text.len() - 1);
        (!row.empty || ended).then_some(row)
    }
}

fn verse(src: &str, lines: &[LineSpan], i: usize, end: usize, attrs: Attributes, opts: &Options<'_>) -> Vec<At> {
    let start = i + 1;
    let layout = attrs.get("layout").map(String::as_str);
    let paired = layout == Some("bayt")
        || (layout != Some("lines")
            && (start..end).any(|k| {
                let s = lines[k].slice(src);
                s.contains("||") || s.contains(" \\\\ ")
            }));
    let mut groups = Vec::<Vec<usize>>::new();
    let mut new = true;
    for (k, line) in lines.iter().enumerate().take(end).skip(start) {
        if line.slice(src).trim().is_empty() {
            new = !paired;
            continue;
        }
        if new {
            groups.push(Vec::new());
            new = false;
        }
        groups.last_mut().unwrap().push(k);
    }
    // A line may turn out to print nothing, so the stanzas are counted last.
    let rows =
        |group: &[usize]| -> Vec<Row> { group.iter().filter_map(|&k| Row::read(lines[k].slice(src), k)).collect() };
    let groups: Vec<Vec<Row>> = if paired {
        groups.iter().map(|g| g.iter().map(|&k| Row::whole(k)).collect()).collect()
    } else {
        groups.iter().map(|g| rows(g)).filter(|g| !g.is_empty()).collect()
    };
    let count = groups.len();
    groups
        .into_iter()
        .enumerate()
        .map(|(index, group)| {
            let a = if index == 0 { i } else { group[0].line };
            let j = if index + 1 == count { (end + 1).min(lines.len()) } else { group.last().unwrap().line + 1 };
            let mut entry = at(lines, a, j, BlockKind::Paragraph);
            let mut result = Builder::default();
            let mut closed = None;
            for (n, row) in group.iter().enumerate() {
                let l = lines[row.line];
                let line = l.slice(src);
                let base = (l.u16_start - lines[a].u16_start) as usize;
                if n > 0 {
                    result.plain("\n", closed.take().unwrap_or(base - 1));
                }
                let cut = paired.then(|| line.find("||").or_else(|| line.find(" \\\\ ").map(|c| c + 1))).flatten();
                let emit = |from: usize, to: usize, out: &mut Builder| {
                    let value = &line[from..to];
                    let lead = value.len() - value.trim_start().len();
                    let offset = (l.u16_at(src, from + lead) - lines[a].u16_start) as usize;
                    inline::append(out, &mut vec![], value.trim(), offset, opts);
                };
                if let Some(cut) = cut {
                    emit(0, cut, &mut result);
                    result.plain("\t", (l.u16_at(src, cut) - lines[a].u16_start) as usize);
                    emit(cut + 2, line.len(), &mut result);
                } else {
                    emit(row.from, row.to.unwrap_or(line.len()), &mut result);
                    closed = row.to.map(|at| (l.u16_at(src, at) - lines[a].u16_start) as usize);
                }
            }
            entry.1.text = result.finish();
            entry.1.attrs = attrs.clone();
            entry.1.verse = true;
            let mut model = json!({"paired":paired,"stanza":index,"last":index+1==count});
            if !paired {
                model["auto"] = (layout != Some("lines")).into();
                model["lines"] = group.iter().map(|r| json!([r.indent, r.stepped, r.empty])).collect();
            }
            entry.1.model = Some(model.into());
            entry
        })
        .collect()
}
