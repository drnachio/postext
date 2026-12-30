//! Shared article, chapter, box and abstract flows.
use super::{
    document::{Item, Writer},
    figures::media_type,
    front::Parts,
    xml::{escape, group, node, tag, text},
};
use crate::{
    BlockId, BlockKind, Error, Inline, Result,
    markup::{ListKind, Text},
};
use std::collections::BTreeSet;
#[derive(Default)]
struct Flow {
    root: String,
    open: Vec<Section>,
    bytes: usize,
}
struct Section {
    level: u8,
    kind: String,
    id: String,
    title: String,
    body: String,
}
impl Flow {
    fn add(&mut self, xml: &str) {
        self.bytes = self.bytes.saturating_add(xml.len());
        self.append(xml);
    }
    fn append(&mut self, xml: &str) {
        if let Some(s) = self.open.last_mut() {
            s.body += xml;
        } else {
            self.root += xml;
        }
    }
    fn close(&mut self, level: u8) {
        while self.open.last().is_some_and(|s| s.level >= level) {
            let sec = self.open.pop().unwrap();
            if !sec.body.is_empty() {
                let xml = tag("sec", &[("sec-type", &sec.kind), ("id", &sec.id)], sec.title + &sec.body);
                self.append(&xml);
            }
        }
    }
    fn finish(mut self) -> String {
        self.close(0);
        self.root
    }
}
fn list_info(i: Item<'_>) -> (u8, bool, Option<u32>) {
    if let BlockKind::ListItem(kind, level, start) = i.b.kind {
        (level, matches!(kind, ListKind::Ordered), start)
    } else {
        (0, false, None)
    }
}
pub(super) fn end_of_group(items: &[Item<'_>], start: usize) -> usize {
    let mut depth = 0;
    for (j, i) in items.iter().enumerate().skip(start) {
        match i.b.kind {
            BlockKind::Begin(_) => depth += 1,
            BlockKind::End(_) => {
                if depth <= 1 {
                    return j;
                }
                depth -= 1;
            }
            _ => (),
        }
    }
    items.len()
}
fn headings(lang: &str) -> [&'static str; 4] {
    match lang.split('-').next().unwrap_or("") {
        "es" => ["Agradecimientos", "Disponibilidad de datos", "Material suplementario", "Conflicto de intereses"],
        "pt" => ["Agradecimentos", "Disponibilidade de dados", "Material suplementar", "Conflito de interesses"],
        "fr" => ["Remerciements", "Disponibilité des données", "Matériel supplémentaire", "Conflits d’intérêts"],
        "de" => ["Danksagung", "Verfügbarkeit der Daten", "Ergänzendes Material", "Interessenkonflikte"],
        "it" => ["Ringraziamenti", "Disponibilità dei dati", "Materiale supplementare", "Conflitto di interessi"],
        "ca" => ["Agraïments", "Disponibilitat de les dades", "Material suplementari", "Conflicte d’interessos"],
        _ => ["Acknowledgments", "Data availability", "Supplementary material", "Competing interests"],
    }
}
const PARTS: [&str; 6] =
    ["abstract", "acknowledgments", "acknowledgements", "data-availability", "supplementary", "conflict"];
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Main,
    /// Paragraphs and sections: an abstract, acknowledgments.
    Summary,
    /// Where the tag set has no room for sections.
    Paragraphs,
    Box,
    Appendix,
}
impl<'a> Writer<'a> {
    fn paragraph(&mut self, i: Item<'_>) -> Result<String> {
        self.chapter = i.id.chapter;
        let mut v = self.targets(i);
        if let Some(id) = self.index.get(&i.id) {
            v += &tag("target", &[("id", id)], "");
        }
        v += &self.inline(&i.b.text, super::references::Address::Text(i.id))?;
        // An item or a quotation without words is still a paragraph.
        let blank = v.trim().is_empty() && matches!(i.b.kind, BlockKind::Paragraph);
        Ok(if blank { String::new() } else { node("p", v) })
    }
    /// The anchors of a text. In a list or a quotation only a reference
    /// needs its element.
    fn targets(&self, i: Item<'_>) -> String {
        let mut out = String::new();
        for key in self.marks.get(&i.id).into_iter().flatten() {
            let always = matches!(i.b.kind, BlockKind::Paragraph) && !i.b.verse;
            if let Some(id) = self.anchors.get(key).filter(|_| always || self.cited.contains(key)) {
                out += &tag("target", &[("id", id)], "");
            }
        }
        out
    }
    fn list(&mut self, items: &[Item<'_>], j: &mut usize, depth: usize) -> Result<String> {
        if depth >= 48 {
            return Err(Error::Limit("scholarly list nesting"));
        }
        let level = list_info(items[*j]).0;
        let mut out = String::new();
        while *j < items.len() && list_info(items[*j]).0 == level {
            let (_, ordered, start) = list_info(items[*j]);
            let mut k = 0;
            let mut entries = String::new();
            while *j < items.len() {
                let (d, kind, _) = list_info(items[*j]);
                if d != level || ordered != kind {
                    break;
                }
                let mut inner = String::new();
                if ordered && let Some(n) = start.filter(|&n| n != 1) {
                    inner += &text("label", &format!("{}.", n.saturating_add(k)));
                }
                inner += &self.paragraph(items[*j])?;
                *j += 1;
                k += 1;
                while *j < items.len() && list_info(items[*j]).0 > level {
                    inner += &self.list(items, j, depth + 1)?;
                }
                entries += &node("list-item", inner);
                self.guard(entries.len())?;
            }
            out += &tag("list", &[("list-type", if ordered { "order" } else { "bullet" })], entries);
        }
        Ok(out)
    }
    fn heading(&mut self, flow: &mut Flow, i: Item<'_>, level: u8, mode: Mode) -> Result<()> {
        let title = self.inline(&i.b.text, super::references::Address::Text(i.id))?;
        if mode == Mode::Box || mode == Mode::Paragraphs {
            let target = self.heading_target(i);
            flow.add(&node("p", target + &node("bold", title)));
            return Ok(());
        }
        flow.close(level);
        let dest = self.heads.get(&i.id).ok_or(Error::InvalidPosition)?;
        let label = if self.authoring { String::new() } else { text("label", &dest.number) };
        flow.open.push(Section {
            level,
            kind: i.attr("sec-type").into(),
            id: dest.xml_id.clone(),
            title: label + &node("title", title),
            body: String::new(),
        });
        Ok(())
    }
    /// The id of a heading that opens no section, if something names it.
    fn heading_target(&self, i: Item<'_>) -> String {
        let marks = self.marks.get(&i.id).into_iter().flatten().map(String::as_str);
        let named = |key: &str| !key.is_empty() && self.cited.contains(key);
        match self.heads.get(&i.id) {
            Some(h) if marks.chain([i.attr("id")]).any(named) => tag("target", &[("id", &h.xml_id)], ""),
            _ => String::new(),
        }
    }
    /// The anchor of a box is in its first text. Its own id is another one.
    fn box_id(&mut self, key: &str) -> String {
        match self.boxes.get(key) {
            _ if key.is_empty() => String::new(),
            Some(id) => id.clone(),
            None => self.ids.fresh(key),
        }
    }
    /// The code of a listing. An article keeps the marks that end its
    /// lines, unless the listing itself says how they are read.
    fn listing(&self, i: Item<'_>) -> String {
        let code = &i.b.text;
        let marks = i.b.model.as_ref().and_then(|m| m["callouts"].as_array());
        let marks = marks.filter(|_| !self.bits && !i.b.attrs.contains_key("callouts"));
        let Some(marks) = marks else {
            return code.value.to_string();
        };
        let marks: BTreeSet<_> = marks.iter().filter_map(|m| m["line"].as_u64()).collect();
        let marked = |n: usize| marks.contains(&(n as u64));
        let mut at = 0;
        let mut out = vec![];
        for (n, line) in code.value.split('\n').enumerate() {
            let from = code.original(at).filter(|_| marked(n));
            let from = if line.is_empty() { from.and_then(|_| self.lone_mark(i.id, code, at)) } else { from };
            let written = from.and_then(|at| self.rest_of_line(i.id, at));
            out.push(written.unwrap_or_else(|| line.to_owned()));
            at += crate::Offset::len_of(line).utf16 + 1;
        }
        out.join("\n")
    }
    /// Where a line of code starts in its block when a mark is all it has.
    fn lone_mark(&self, id: BlockId, code: &Text, at: usize) -> Option<usize> {
        let block = self.book.chapters[id.chapter].range(id.index)?.start.utf16;
        let source = &self.book.document.chapter(id.chapter)?.source;
        let text = source.text();
        let line = |unit: usize| {
            let end = source.at_utf16(block + unit).ok()?.utf8;
            let start = text[..end].rfind('\n').map_or(0, |n| n + 1);
            Some((&text[start..end], source.at_byte(start).ok()?.utf16.checked_sub(block)?))
        };
        // The code can be in a quotation or an item: another line says how deep.
        let mut other = 0;
        let depth = code.value.split('\n').find_map(|l| {
            let from = other;
            other += crate::Offset::len_of(l).utf16 + 1;
            if l.is_empty() { None } else { Some(crate::Offset::len_of(line(code.original(from)?)?.0).utf16) }
        });
        Some(line(code.original(at)?)?.1 + depth.unwrap_or(0))
    }
    /// The source from a unit of a block to the end of its line.
    fn rest_of_line(&self, id: BlockId, unit: usize) -> Option<String> {
        let start = self.book.chapters[id.chapter].range(id.index)?.start.utf16 + unit;
        let source = &self.book.document.chapter(id.chapter)?.source;
        let from = source.at_utf16(start).ok()?.utf8;
        source.text()[from..].lines().next().map(str::to_owned)
    }
    /// The dash of a dialogue is tied to its text on the page. The file has
    /// the space that was written.
    pub(super) fn untied(&self, id: BlockId, input: &Text) -> Option<Text> {
        input.value.strip_prefix(['—', '–'])?.strip_prefix('\u{a0}')?;
        let written = self.rest_of_line(id, input.original(1)?)?;
        let mut text = input.clone();
        text.value = input.value.replacen('\u{a0}', " ", 1).into();
        written.starts_with(' ').then_some(text)
    }
    /// The figures and tables that a text cites and no block shows.
    fn follow(&mut self, b: &crate::Block) -> Result<String> {
        let mut out = String::new();
        for span in b.text.spans.iter().filter(|_| b.footnote.is_none()) {
            let key = match &span.role {
                Inline::Reference(key) => Some(&**key),
                Inline::Citation(raw) => self.sole_key(raw),
                _ => None,
            };
            let Some(key) = key.and_then(|k| self.named_resource(k)).map(|r| r.id().to_owned()) else { continue };
            if !self.explicit.contains_key(&key) {
                out += &self.resource(&key, None)?;
            }
            self.guard(out.len())?;
        }
        Ok(out)
    }
    fn pending_resources(&mut self, start: usize, skip_explicit: bool) -> Result<String> {
        let mut out = String::new();
        let mut j = start;
        while j < self.pending.len() {
            let key = self.pending[j].clone();
            j += 1;
            if skip_explicit && self.explicit.contains_key(&key) {
                continue;
            }
            out += &self.resource(&key, None)?;
            self.guard(out.len())?;
        }
        Ok(out)
    }
    fn blocks(&mut self, items: &[Item<'a>], mode: Mode, depth: usize, parts: &mut Parts) -> Result<Flow> {
        let mut flow = Flow::default();
        self.fill(&mut flow, items, mode, depth, parts)?;
        Ok(flow)
    }
    /// Write blocks where the flow stands: a heading in a frame or a module
    /// opens a section that goes on after it.
    fn fill(&mut self, flow: &mut Flow, items: &[Item<'a>], mode: Mode, depth: usize, parts: &mut Parts) -> Result<()> {
        if depth >= 48 {
            return Err(Error::Limit("scholarly block nesting"));
        }
        let plain = matches!(mode, Mode::Paragraphs | Mode::Summary);
        let mut deferred = Vec::new();
        let mut j = 0;
        while j < items.len() {
            self.guard(flow.bytes)?;
            let pos = j;
            let i = items[j];
            self.chapter = i.id.chapter;
            j += 1;
            if self.title == Some(i.id) {
                parts.title = self.inline(&i.b.text, super::references::Address::Text(i.id))?;
                continue;
            }
            match &i.b.kind {
                BlockKind::Begin(name) => {
                    let end = end_of_group(items, pos);
                    let children = &items[j..end];
                    j = (end + 1).min(items.len());
                    match name.as_ref() {
                        "solution" | "hint" => (),
                        name if mode == Mode::Main && PARTS.contains(&name) => deferred.push((i, children)),
                        "callout" if !plain => {
                            let inner = self.blocks(children, Mode::Box, depth + 1, parts)?.finish();
                            let caption = group("caption", text("title", i.attr("title")));
                            let id = self.box_id(i.attr("id"));
                            let body = if inner.is_empty() { "<p/>" } else { &inner };
                            flow.add(&tag(
                                "boxed-text",
                                &[("id", &id), ("content-type", i.attr("type"))],
                                caption + body,
                            ));
                        }
                        _ => self.fill(flow, children, mode, depth + 1, parts)?,
                    }
                }
                BlockKind::Heading(level) => self.heading(flow, i, *level, mode)?,
                BlockKind::Paragraph if i.b.footnote.is_none() && !crate::markup::section_break::stands(i.b) => {
                    if i.b.verse && !plain {
                        let mut anchors = self.targets(i);
                        let lines = self
                            .inline(&i.b.text, super::references::Address::Text(i.id))?
                            .split('\n')
                            .map(|l| node("verse-line", std::mem::take(&mut anchors) + l))
                            .collect::<String>();
                        flow.add(&node("verse-group", lines));
                    } else {
                        flow.add(&self.paragraph(i)?);
                    }
                }
                BlockKind::ListItem(..) => {
                    while j < items.len() && matches!(items[j].b.kind, BlockKind::ListItem(..)) {
                        j += 1;
                    }
                    if plain {
                        for &it in &items[pos..j] {
                            flow.add(&self.paragraph(it)?);
                        }
                    } else {
                        let mut n = pos;
                        while n < j {
                            flow.add(&self.list(&items[..j], &mut n, 0)?);
                        }
                    }
                }
                BlockKind::Quote => {
                    while j < items.len() && matches!(items[j].b.kind, BlockKind::Quote) {
                        j += 1;
                    }
                    let mut group = String::new();
                    for &q in &items[pos..j] {
                        group += &self.paragraph(q)?;
                    }
                    if plain {
                        flow.add(&group);
                    } else {
                        flow.add(&node("disp-quote", group));
                    }
                }
                BlockKind::Math(tex) => {
                    let value = self.display(tex);
                    if plain {
                        flow.add(&node("p", value));
                    } else {
                        flow.add(&value);
                    }
                }
                BlockKind::Code(language) if !plain => {
                    let value = tag(
                        if language.is_empty() { "preformat" } else { "code" },
                        &[("language", language), ("xml:space", "preserve")],
                        escape(&self.listing(i)),
                    );
                    flow.add(&value);
                }
                BlockKind::Resource(key) if !plain => flow.add(&self.resource(key, Some(i.b))?),
                BlockKind::Score(_) => {
                    self.warn("blockUnsupported", "A music score in the text is left out of the JATS file", None)
                }
                BlockKind::Diagram(kind) if !plain => {
                    flow.add(&tag("preformat", &[("preformat-type", kind)], escape(&i.b.text.value)))
                }
                BlockKind::Directive(name) if matches!(name.as_ref(), "page" | "strip") => {
                    self.warn("blockUnsupported", format!("A comic {name} is left out of the JATS file"), None)
                }
                _ => (),
            }
            // What stands after a text is what the text itself cites.
            let nested = matches!(i.b.kind, BlockKind::Begin(_));
            if !plain && !nested && !(mode == Mode::Box && matches!(i.b.kind, BlockKind::Heading(_))) {
                for it in &items[pos..j] {
                    flow.add(&self.follow(it.b)?);
                }
            }
        }
        if !deferred.is_empty() {
            self.write_parts(&deferred, parts, depth + 1)?;
        }
        self.guard(flow.bytes)
    }
    pub fn flow(&mut self, items: &[Item<'a>], parts: &mut Parts) -> Result<String> {
        let start = self.pending.len();
        let mut flow = self.blocks(items, Mode::Main, 0, parts)?;
        flow.add(&self.pending_resources(start, self.bits)?);
        if self.authoring {
            flow.close(0);
            flow.add(&parts.sections);
        }
        let body = flow.finish();
        self.guard(body.len())?;
        Ok(body)
    }
    fn supplement(&mut self, i: Item<'_>, body: &str) -> String {
        let key = if i.attr("id").is_empty() { "supp" } else { i.attr("id") };
        let href = ["href", "src", "file"].iter().find_map(|k| i.b.attrs.get(*k)).map_or("", String::as_str);
        let ext = href.split(['#', '?']).next().and_then(|v| v.rsplit_once('.')).map_or("", |(_, ext)| ext);
        let mime = media_type(&ext.to_lowercase());
        let (ty, sub) = if href.is_empty() {
            ("", "")
        } else if mime == "application/octet-stream" {
            ("application", "")
        } else {
            mime.split_once('/').unwrap()
        };
        let caption = group("caption", text("title", i.attr("title")) + body);
        tag(
            "supplementary-material",
            &[("id", &self.ids.fresh(key)), ("xlink:href", href), ("mimetype", ty), ("mime-subtype", sub)],
            text("label", i.attr("label")) + &caption,
        )
    }
    fn write_parts(&mut self, items: &[(Item<'a>, &[Item<'a>])], parts: &mut Parts, depth: usize) -> Result<()> {
        let mut sections: [String; 4] = Default::default();
        for &(i, children) in items {
            let BlockKind::Begin(name) = &i.b.kind else { continue };
            let mode = match name.as_ref() {
                "data-availability" => Mode::Appendix,
                "supplementary" => Mode::Paragraphs,
                "conflict" if !self.authoring => Mode::Paragraphs,
                _ => Mode::Summary,
            };
            let inner = self.blocks(children, mode, depth, parts)?.finish();
            let body = if inner.is_empty() { "<p/>" } else { &inner };
            match name.as_ref() {
                "abstract" => {
                    let lang = i.attr("lang");
                    let xml = text("title", i.attr("title")) + body;
                    if !lang.is_empty() && !lang.eq_ignore_ascii_case(&self.lang) {
                        parts.translations.push((lang.into(), xml));
                    } else if parts.summary.is_empty() {
                        parts.summary = xml;
                    } else {
                        parts.summary += &inner;
                    }
                }
                "acknowledgments" | "acknowledgements" => sections[0] += &inner,
                "data-availability" => sections[1] += &inner,
                "supplementary" => sections[2] += &self.supplement(i, &inner),
                "conflict" if self.authoring => sections[3] += &inner,
                "conflict" => {
                    parts.notes += &tag("fn", &[("fn-type", "coi-statement"), ("id", &self.ids.fresh("coi"))], body)
                }
                _ => (),
            }
        }
        let titles = headings(&self.lang);
        if !sections[0].is_empty() {
            parts.back += &node("ack", text("title", titles[0]) + &sections[0]);
        }
        for (i, key, identifier) in [
            (1, "data-availability", "data-availability"),
            (2, "supplementary-material", "supplementary-material"),
            (3, "COI-statement", "coi"),
        ] {
            if !sections[i].is_empty() {
                parts.sections += &tag(
                    "sec",
                    &[("sec-type", key), ("id", &self.ids.fresh(identifier))],
                    text("title", titles[i]) + &sections[i],
                );
            }
        }
        Ok(())
    }
}
