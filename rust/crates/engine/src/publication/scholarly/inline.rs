use super::{
    MathMode, Profile,
    document::{Footnote, Writer},
    metadata::s,
    references::Address,
    xml::{escape, group, node, tag, text},
};
use crate::{
    Error, Inline, Parser, Result,
    markup::{Attributes, Span, Text},
    math::{Formula, numbering},
    vdt::reference,
};
use std::sync::Arc;

fn marked(span: &Span, value: &str) -> String {
    let cleaned = value.replace(['\u{2028}', '\t'], " ").replace(['\u{fffc}', '\u{200b}'], "");
    if cleaned.is_empty() {
        return String::new();
    }
    let mut v = escape(&cleaned);
    let mark = if let Inline::Mark(name) = &span.role { &**name } else { "" };
    for (enabled, name) in [
        (matches!(span.role, Inline::Code), "monospace"),
        (matches!(mark, "sc" | "smallcaps"), "sc"),
        (span.marks.strike, "strike"),
        (span.marks.underline, "underline"),
        (matches!(mark, "sup" | "sub"), mark),
        (span.marks.italic, "italic"),
        (span.marks.bold, "bold"),
    ] {
        if enabled {
            v = node(name, v);
        }
    }
    v
}
fn complete_tex(tex: &str, display: bool) -> String {
    let body = if tex.starts_with("\\begin{") {
        tex.to_owned()
    } else if display {
        format!("\\[{tex}\\]")
    } else {
        format!("\x24{tex}\x24")
    };
    format!(
        "\\documentclass[12pt]{{minimal}}\n\\usepackage{{amsmath}}\n\\usepackage{{amssymb}}\n\\usepackage{{amsfonts}}\n\\begin{{document}}\n{body}\n\\end{{document}}"
    )
}
impl Writer<'_> {
    fn formula(&mut self, raw: &str, display: bool) -> String {
        let tex = self.book.outline.numbering.unlabelled(raw);
        // Its readers do not know the macros of the book.
        let tex = self.macros.expand(&tex).map_or_else(|_| tex.to_string(), |t| t.into_owned());
        self.formula_count += 1;
        let n = self.formula_count;
        let mode = if self.authoring { MathMode::MathMl } else { self.settings.math };
        let source = if self.settings.profile == Profile::Pmc { complete_tex(&tex, display) } else { tex.clone() };
        let tex_xml = tag("tex-math", &[("id", &self.ids.fresh(&format!("tex{n}")))], escape(&source));
        if mode == MathMode::Tex {
            return tex_xml;
        }
        let id = self.ids.fresh(&format!("mml{n}"));
        let math = match Formula::parse(&tex, display) {
            Ok(m) => m.prefixed_mathml().replacen(
                " xmlns:mml=\"http://www.w3.org/1998/Math/MathML\"",
                &format!(" id=\"{id}\""),
                1,
            ),
            Err(err) => {
                self.warn("mathTexOnly", format!("This formula was retained as TeX: {err}"), Some(&tex));
                return if self.authoring { escape(&tex) } else { tex_xml };
            }
        };
        if mode == MathMode::Both { node("alternatives", math + &tex_xml) } else { math }
    }
    /// The words of a label, or a gap as shown in this edition.
    fn label(&mut self, span: &Span, kind: &str, words: &str) -> String {
        let answer;
        let words = if kind == "gap" {
            let teacher = crate::exercises::DigitalSettings::is_teacher(self.book.document.config());
            answer = crate::exercises::gap_label(words, teacher);
            &answer
        } else {
            words
        };
        let mut out = String::new();
        for (own, raw) in crate::paragraph::chip::label_text(words).runs() {
            let mut own = own.clone();
            own.marks.bold |= span.marks.bold;
            own.marks.italic |= span.marks.italic;
            own.marks.strike |= span.marks.strike;
            own.marks.underline |= span.marks.underline;
            out += &match &own.role {
                Inline::Math(tex) => node("inline-formula", self.formula(tex, false)),
                Inline::Reference(key) => self.reference(key, &own.attrs),
                _ => marked(&own, raw),
            };
        }
        out
    }
    pub fn display(&mut self, tex: &str) -> String {
        let first = numbering::labels(tex).map(|(_, key)| key).find(|key| self.formulas.contains_key(*key));
        let id = first
            .map(|key| self.formulas[key].clone())
            .unwrap_or_else(|| self.ids.fresh(&format!("disp{}", self.formula_count + 1)));
        let label = first
            .and_then(|key| self.book.outline.numbering.get(key))
            .map_or_else(String::new, |t| text("label", &t.label));
        tag("disp-formula", &[("id", &id)], label + &self.formula(tex, true))
    }
    fn footnote(&mut self, key: &Arc<str>) -> Result<String> {
        let Some(&block) = self.book.outline.notes.get(&(self.chapter, key.clone())) else {
            return Ok(escape(&format!("[^{key}]")));
        };
        let order = if let Some(&order) = self.note_keys.get(&block) {
            order
        } else {
            let i = self.notes.len();
            let id = self.ids.fresh(&format!("fn{}", i + 1));
            self.note_keys.insert(block, i);
            self.notes.push(Footnote {
                id: id.clone(),
                label: (i + 1 - self.note_base).to_string(),
                content: String::new(),
            });
            let b = self.book.chapters[block.chapter].block(block.index).ok_or(Error::InvalidPosition)?;
            let content = self.inline(&b.text, Address::Text(block))?;
            if self.authoring {
                return Ok(tag("fn", &[("id", &id)], node("p", content)));
            }
            self.notes[i].content = content;
            i
        };
        let note = &self.notes[order];
        Ok(tag("xref", &[("ref-type", "fn"), ("rid", &note.id)], text("sup", &note.label)))
    }
    pub fn note_elements(&self, first: usize) -> String {
        let mut inner = String::new();
        for n in &self.notes[first..] {
            inner += &tag("fn", &[("id", &n.id)], text("label", &n.label) + &node("p", &n.content));
        }
        inner
    }
    pub fn footnotes(&self, first: usize) -> String {
        group("fn-group", self.note_elements(first))
    }
    pub fn named_resource(&self, key: &str) -> Option<&crate::Resource> {
        let doc = self.book.document;
        doc.resource(key).or_else(|| doc.resource(reference::unprefixed(key).unwrap_or(key)))
    }
    /// The one key of a citation that names no work.
    pub fn sole_key<'k>(&self, raw: &'k str) -> Option<&'k str> {
        let mut keys = crate::citations::keys(raw);
        let key = keys.next()?;
        (keys.next().is_none() && !self.citations.contains(key)).then_some(key)
    }
    fn embedded<'k>(&self, key: &'k str) -> Option<(&'k str, &'static str)> {
        std::iter::once(key)
            .chain(reference::unprefixed(key))
            .find_map(|name| self.explicit.get(name).copied().flatten().map(|ty| (name, ty)))
    }
    fn reference(&mut self, key: &str, attrs: &Attributes) -> String {
        let authored = attrs.get("text").map(String::as_str);
        let style = attrs.get("style").map_or("", String::as_str);
        let bare = reference::unprefixed(key).unwrap_or(key);
        let target = if let Some(r) = self.book.document.resource(key).or_else(|| self.book.document.resource(bare)) {
            let name = r.id();
            if self.requested.insert(name.into()) {
                self.pending.push(name.into());
            }
            let ty = match s(&r.metadata()["kind"]) {
                "table" => "table",
                "bitmap" | "svg" | "diagram" | "score" | "video" => "fig",
                _ => "other",
            };
            Some((name, ty))
        } else {
            // Inline definitions already have a block. Never enqueue a
            // second copy of the figure when a reference precedes it.
            self.embedded(key)
        };
        if let Some((name, ty)) = target {
            let label = self
                .book
                .outline
                .resources
                .get(name)
                .map_or_else(|| authored.unwrap_or(name).into(), |n| n.reference(attrs));
            return tag("xref", &[("ref-type", ty), ("rid", &self.ids.assign("res", name))], escape(&label));
        }
        let numbers = &self.book.outline.numbering;
        if let Some(t) = numbers.get(key).or_else(|| numbers.get(bare)) {
            let label = escape(authored.unwrap_or(if style == "number" { &t.number } else { &t.label }));
            if let Some(id) = self.formulas.get(key).or_else(|| self.formulas.get(bare)) {
                return tag("xref", &[("ref-type", "disp-formula"), ("rid", id)], label);
            }
            return label;
        }
        if let Some(t) =
            self.heading_keys.get(key).or_else(|| self.heading_keys.get(bare)).and_then(|b| self.heads.get(b))
        {
            let label = authored.unwrap_or(if style == "title" || t.number.is_empty() { &t.title } else { &t.number });
            return tag("xref", &[("ref-type", "sec"), ("rid", &t.xml_id)], escape(label));
        }
        if let Some(id) = self.anchors.get(key) {
            return tag("xref", &[("rid", id)], escape(authored.unwrap_or(key)));
        }
        self.warn(
            "refUnresolved",
            format!("Nothing in the article has the id \"{key}\": the reference is written as text"),
            Some(key),
        );
        escape(authored.unwrap_or(key))
    }
    fn cite(&mut self, raw: &str, address: Address<'_>, span: usize) -> String {
        if let Some(key) = self.sole_key(raw) {
            let bare = reference::unprefixed(key).unwrap_or(key);
            if self.embedded(key).is_some()
                || [key, bare].iter().any(|k| {
                    self.book.document.resource(k).is_some()
                        || self.heading_keys.contains_key(*k)
                        || self.book.outline.numbering.get(k).is_some()
                })
            {
                return self.reference(key, &Attributes::new());
            }
        }
        self.citations.xref(raw, &mut self.ids, address, span)
    }
    fn link(&self, href: &str, value: String) -> String {
        if href.is_empty() {
            return value;
        }
        if let Some(key) = href.strip_prefix('#') {
            let id = self
                .anchors
                .get(key)
                .or_else(|| self.heading_keys.get(key).and_then(|b| self.heads.get(b)).map(|h| &h.xml_id))
                .or_else(|| self.terms.get(key.strip_prefix("gls-")?).map(|pair| &pair.0));
            if let Some(id) = id {
                return tag("xref", &[("rid", id)], value);
            }
            return value;
        }
        tag("ext-link", &[("ext-link-type", "uri"), ("xlink:href", href)], value)
    }
    pub fn inline(&mut self, input: &Text, address: Address<'_>) -> Result<String> {
        if self.recursion >= 48 {
            return Err(Error::Limit("scholarly inline depth"));
        }
        let untied = if let Address::Text(id) = address { self.untied(id, input) } else { None };
        let input = untied.as_ref().unwrap_or(input);
        self.recursion += 1;
        let mut out = String::new();
        let mut href = "";
        let mut run = String::new();
        for (i, (span, raw)) in input.runs().enumerate() {
            self.guard(out.len() + run.len())?;
            let next = span.hyperlink().unwrap_or("");
            if next != href {
                out += &self.link(href, std::mem::take(&mut run));
                href = next;
            }
            run += &match &span.role {
                Inline::Math(tex) => node("inline-formula", self.formula(tex, false)),
                Inline::Reference(key) => self.reference(key, &span.attrs),
                Inline::Footnote(key) => self.footnote(key)?,
                Inline::Citation(raw) => self.cite(raw, address, i),
                Inline::Object(kind, words) if matches!(&**kind, "chip" | "gap") => self.label(span, kind, words),
                Inline::Object(_, alt) => escape(alt),
                _ => marked(span, raw),
            };
        }
        self.recursion -= 1;
        out += &self.link(href, run);
        self.guard(out.len())?;
        Ok(out)
    }
    pub fn snippet(&mut self, raw: &str, sep: &str) -> Result<String> {
        self.snippet_at(raw, sep, Address::Other)
    }
    pub fn snippet_at(&mut self, raw: &str, sep: &str, address: Address<'_>) -> Result<String> {
        let mut out = String::new();
        for l in raw.replace("\\\\", "\n").replace("\\\n", "\n").lines() {
            let value = self.inline(&Parser::snippet(l.trim(), self.book.document.config()), address)?;
            if !out.is_empty() && !value.is_empty() {
                out += sep;
            }
            out += &value;
        }
        Ok(out)
    }
}
