//! BITS uses the same block writer, references, figure resolver and
//! inline rules as JATS. The section hierarchy and note scope differ.
mod lists;
mod meta;
mod structure;

use super::{
    document::{Heading, Item, Writer},
    front::Parts,
    xml::{attr, escape, group, node, tag, text},
};
use crate::Result;
use lists::title;
use serde_json::Value;
use structure::Piece;

struct Written {
    id: String,
    meta: String,
    body: String,
    back: String,
    toc: String,
}
impl Written {
    fn close(self, kind: &str) -> String {
        let body = if kind == "chapter" || kind == "part" { "body" } else { "named-book-part-body" };
        let inner = self.meta + &group(body, self.body) + &group("back", self.back);
        if body == "body" {
            tag("book-part", &[("id", &self.id), ("book-part-type", kind)], inner)
        } else {
            tag(kind, &[("id", &self.id)], inner)
        }
    }
    fn finish(self, kind: &str, body: &mut String, toc: &mut String) {
        *toc += &group("toc-entry", &self.toc);
        *body += &self.close(kind);
    }
}
enum Front {
    Text(String),
    Contents(String, String),
}
impl<'a> Writer<'a> {
    fn head(&self, p: &Piece<'_, '_>) -> Option<&Heading> {
        p.heading.and_then(|i| self.heads.get(&i.id))
    }
    fn piece(&mut self, p: &Piece<'_, 'a>) -> Result<Written> {
        self.note_base = self.notes.len();
        let (id, plain, label, title) = if let Some(part) = p.part {
            self.chapter = part.id.chapter;
            let number = part.attr("number").trim();
            let name = part.attr("title").trim();
            let seed = match part.attr("id") {
                "" if number.is_empty() => "part".into(),
                "" => format!("part-{number}"),
                name => name.to_owned(),
            };
            (self.ids.fresh(&seed), name.to_owned(), number.to_owned(), escape(name))
        } else if let Some(i) = p.heading
            && let Some(h) = self.heads.get(&i.id)
        {
            self.chapter = i.id.chapter;
            (
                h.xml_id.clone(),
                h.title.clone(),
                if p.front { String::new() } else { h.number.clone() },
                self.inline(&i.b.text, super::references::Address::Text(i.id))?,
            )
        } else {
            (self.ids.fresh("chapter"), String::new(), String::new(), String::new())
        };
        let mut parts = Parts::default();
        let body = self.flow(p.body, &mut parts)?;
        let mut meta =
            group("title-group", text("label", &label) + &group("title", title)) + &group("abstract", parts.summary);
        if !meta.is_empty() {
            for (lang, xml) in parts.translations {
                meta += &tag("trans-abstract", &[("xml:lang", &lang)], xml);
            }
            meta = node("book-part-meta", meta);
        }
        let notes = group("fn-group", parts.notes + &self.note_elements(self.note_base));
        let back = parts.back + &parts.sections + &notes;
        let toc = if p.front || (plain.is_empty() && p.part.is_none()) {
            String::new()
        } else {
            text("label", &label) + &node("title", escape(&plain)) + &tag("nav-pointer", &[("rid", &id)], "")
        };
        self.guard(meta.len() + body.len() + back.len() + toc.len())?;
        Ok(Written { id, meta, body, back, toc })
    }
    pub fn bits_document(&mut self, items: &[Item<'a>], fm: &Value, article: &Value) -> Result<(String, Value)> {
        let pieces = structure::split(items, &self.heads);
        let terms = self.plan_lists(items)?;
        let mut front = vec![];
        for p in pieces.iter().filter(|p| p.front || p.list == "toc") {
            if p.list == "toc" {
                let (id, name) = self.head(p).map_or_else(Default::default, |h| (h.xml_id.clone(), h.title.clone()));
                front.push(Front::Contents(id, name));
            } else if p.list.is_empty() {
                front.push(Front::Text(self.piece(p)?.close(p.named.unwrap_or("front-matter-part"))));
            }
        }
        let mut part: Option<Written> = None;
        let (mut body, mut toc) = (String::new(), String::new());
        let last = pieces.iter().rposition(|p| p.main);
        for (i, p) in pieces.iter().enumerate().filter(|(_, p)| !p.front && p.list.is_empty()) {
            if (p.part.is_some() || last.is_none_or(|n| i > n))
                && let Some(open) = part.take()
            {
                open.finish("part", &mut body, &mut toc);
            }
            let written = self.piece(p)?;
            if p.part.is_some() {
                part = Some(written);
            } else if let Some(open) = &mut part {
                written.finish("chapter", &mut open.body, &mut open.toc);
            } else {
                written.finish("chapter", &mut body, &mut toc);
            }
            self.guard(body.len() + part.as_ref().map_or(0, |p| p.body.len()))?;
        }
        if let Some(open) = part {
            open.finish("part", &mut body, &mut toc);
        }
        let mut prelims = String::new();
        for f in front {
            match f {
                Front::Contents(id, name) if !toc.is_empty() => {
                    let name = if name.is_empty() { title(&self.lang, "toc") } else { &name };
                    prelims += &tag("toc", &[("id", &id)], node("toc-title-group", text("title", name)) + &toc);
                }
                Front::Contents(..) => (),
                Front::Text(xml) => prelims += &xml,
            }
            self.guard(prelims.len())?;
        }
        self.citations.finish();
        let mut back =
            self.citations.xml(&mut self.ids, &self.lang, self.settings.references, false, &mut self.findings);
        if let Some(h) = pieces.iter().find(|p| p.list == "bibliography").and_then(|p| self.head(p))
            && let Some((_, tail)) = back.split_once("</title>")
        {
            back = format!("<ref-list id=\"{}\">{}{tail}", attr(&h.xml_id), text("title", &h.title));
        }
        let gloss = pieces
            .iter()
            .find(|p| p.list == "glossary")
            .and_then(|p| self.head(p))
            .map(|h| (h.xml_id.clone(), h.title.clone()));
        back += &self.glossary(&terms, gloss)?;
        back += &self.index_xml(items, &pieces, &prelims, &body)?;
        let (meta, xml) = self.book_meta(fm, if fm["article"].is_object() { article } else { &Value::Null });
        Ok((xml + &group("front-matter", prelims) + &group("book-body", body) + &group("book-back", back), meta))
    }
}
