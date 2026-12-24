//! Shared article, chapter, box and abstract flows.
use super::{
    document::{Item, Writer},
    figures::media_type,
    front::Parts,
    xml::{escape, group, node, tag, text},
};
use crate::{BlockKind, Error, Result, markup::ListKind};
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
    Paragraphs,
    Box,
    Appendix,
}
impl<'a> Writer<'a> {
    fn paragraph(&mut self, i: Item<'_>) -> Result<String> {
        let mut v = String::new();
        self.chapter = i.id.chapter;
        for a in i.b.annotations.iter().filter(|a| &*a.name == "anchor") {
            let key = a.attrs.get("id").map_or(&*a.label, String::as_str);
            if let Some(id) = self.anchors.get(key) {
                v += &tag("target", &[("id", id)], "");
            }
        }
        if let Some(id) = self.index.get(&i.id) {
            v += &tag("target", &[("id", id)], "");
        }
        v += &self.inline(&i.b.text, super::references::Address::Text(i.id))?;
        Ok(if v.trim().is_empty() { String::new() } else { node("p", v) })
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
            flow.add(&node("p", node("bold", title)));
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
    fn pending_resources(&mut self, start: usize, skip_explicit: bool) -> Result<String> {
        let mut out = String::new();
        let mut j = start;
        while j < self.pending.len() {
            let key = self.pending[j].clone();
            j += 1;
            if skip_explicit && self.explicit.contains(&key) {
                continue;
            }
            out += &self.resource(&key, None)?;
            self.guard(out.len())?;
        }
        Ok(out)
    }
    fn blocks(&mut self, items: &[Item<'a>], mode: Mode, depth: usize, parts: &mut Parts) -> Result<Flow> {
        if depth >= 48 {
            return Err(Error::Limit("scholarly block nesting"));
        }
        let plain = mode == Mode::Paragraphs;
        let mut flow = Flow::default();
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
            let pending = self.pending.len();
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
                            let id = self.anchors.get(i.attr("id")).map_or("", String::as_str);
                            let body = if inner.is_empty() { "<p/>" } else { &inner };
                            flow.add(&tag(
                                "boxed-text",
                                &[("id", id), ("content-type", i.attr("type"))],
                                caption + body,
                            ));
                        }
                        _ => flow.add(&self.blocks(children, mode, depth + 1, parts)?.finish()),
                    }
                }
                BlockKind::Heading(level) => self.heading(&mut flow, i, *level, mode)?,
                BlockKind::Paragraph if i.b.footnote.is_none() && !crate::markup::section_break::stands(i.b) => {
                    if i.b.verse && !plain {
                        let lines = self
                            .inline(&i.b.text, super::references::Address::Text(i.id))?
                            .split('\n')
                            .map(|l| node("verse-line", l))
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
                        escape(&i.b.text.value),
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
            if !plain && self.pending.len() > pending {
                flow.add(&self.pending_resources(pending, true)?);
            }
        }
        if !deferred.is_empty() {
            self.write_parts(&deferred, parts, depth + 1)?;
        }
        self.guard(flow.bytes)?;
        Ok(flow)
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
            let mode = if &**name == "data-availability" { Mode::Appendix } else { Mode::Paragraphs };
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
