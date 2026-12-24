use super::{AnswerPolicy, N, Reader, Unit, Xml, data, json, words};
use crate::{
    BlockId, Error, Page, Rect, Result,
    exercises::{AnswerBox, Exercise, Pen, SlotKind},
    markup::Text,
    publication::svg,
    vdt::{Object, Table},
};
use std::collections::BTreeMap;
use std::fmt::Write;

fn slot(out: &mut String, id: usize, key: &str, label: &str, position: &str) -> Result<()> {
    write!(
        out,
        r#"<span class="pt-ex-slot{position}" data-pt-ex="{id}" data-pt-slot="{}">{}</span>"#,
        Xml(key),
        Xml(label)
    )?;
    Ok(())
}

fn placed(rect: Rect) -> String {
    format!(
        r#" pt-placed" style="left:{}px;top:{}px;width:{}px;height:{}px"#,
        N(rect.x),
        N(rect.y),
        N(rect.width),
        N(rect.height)
    )
}

impl Reader<'_> {
    fn visible_exercises<'a>(&'a self, p: &Page, chapter: usize) -> BTreeMap<usize, (&'a Exercise, Rect)> {
        let mut visible = BTreeMap::new();
        for f in p.fragments.iter().filter(|f| f.block.chapter == chapter) {
            if let Some(e) = self.book.view.exercises().at(f.block) {
                let (_, r) = visible.entry(e.id).or_insert_with(|| (e, f.paint_bounds()));
                *r = r.union(f.paint_bounds());
            }
        }
        visible
    }
    pub(super) fn exercise_payload(&self, out: &mut String, n: usize, unit: &Unit) -> Result<()> {
        let view = self.book.view;
        let parsed = view.chapter(unit.chapter).ok_or(Error::InvalidPosition)?;
        let d = &view.exercises().digital;
        let record = |e: &Exercise| {
            let at = e.source(parsed).map(|s| s.start.utf16.saturating_sub(parsed.front.body.utf16));
            e.interchange(d.answers, at)
        };
        let records: Vec<_> = if self.fixed {
            self.visible_exercises(view.page(n).ok_or(Error::InvalidPosition)?, unit.chapter)
                .values()
                .map(|(e, _)| record(e))
                .collect()
        } else {
            view.exercises().chapter(unit.chapter).iter().filter(|e| unit.owned.contains(&e.id)).map(record).collect()
        };
        if records.is_empty() {
            return Ok(());
        }
        let mut v = d.interchange();
        let style = view.styles();
        let scale = if self.fixed { 1. } else { 96. / style.page.dpi };
        v["pxPerPt"] = json!(style.page.dpi * scale / 72.);
        v["bodyPx"] = json!(style.body.text.size * scale);
        v["text"] = json!(style.body.text.color.hex());
        v["exercises"] = json!(records);
        if !self.fixed {
            v["flow"] = json!(true)
        }
        writeln!(
            out,
            r#"<script type="application/json" class="pt-exercises" data-storage-key="pt-ex:{}:{}">{}</script>"#,
            Xml(&self.book.meta.identifier),
            Xml(&unit.scope(self.fixed)),
            data(&v)
        )?;
        Ok(())
    }
    pub(in crate::publication::reader) fn exercise_group(
        &self,
        out: &mut String,
        e: &Exercise,
        position: &str,
    ) -> Result<()> {
        let label = words(&self.book.meta.language)["exercise"]["exercise"].as_str().unwrap_or("Exercise");
        let id = e.id;
        writeln!(
            out,
            r#"<div class="pt-exercise pt-ex-box{position}" role="group" aria-label="{} {}" data-pt-box="{id}" data-pt-ex="{id}" data-pt-exercise="{id}">"#,
            Xml(label),
            Xml(&e.number)
        )?;
        Ok(())
    }
    pub(in crate::publication::reader) fn exercise_end(&self, out: &mut String, e: &Exercise) -> Result<()> {
        let d = &self.book.view.exercises().digital;
        if d.interactive && d.answers == AnswerPolicy::Include && !e.key.is_empty() {
            let label = words(&self.book.meta.language)["exercise"]["showSolution"].as_str().unwrap_or("Show solution");
            writeln!(
                out,
                r#"<details class="pt-ex-static" data-pt-ex="{}"><summary>{}</summary><p>{}</p></details>"#,
                e.id,
                Xml(label),
                Xml(&e.key)
            )?;
        }
        out.push_str("</div>\n");
        Ok(())
    }
    pub(in crate::publication::reader) fn exercise_marker(&self, out: &mut String, id: BlockId) -> Result<bool> {
        let Some(e) = self.book.view.exercises().at(id) else { return Ok(false) };
        let mut any = false;
        for s in &e.slots {
            if s.area.is_some() || matches!(s.kind, SlotKind::Pair | SlotKind::Cell | SlotKind::Word) {
                continue;
            }
            for p in s.places.iter().filter(|p| p.block == id && p.span.is_none()) {
                slot(out, e.id, &p.key, &p.label, "")?;
                out.push(' ');
                any = true;
            }
        }
        Ok(any)
    }
    pub(in crate::publication::reader) fn exercise_span(
        &self,
        out: &mut String,
        i: usize,
        k: usize,
        t: &Text,
        (span, text): (&crate::markup::Span, &str),
    ) -> Result<bool> {
        let read = self.book.items[i].read;
        let Some(e) = self.book.view.exercises().at(read.id) else { return Ok(false) };
        // A chip of print names the answer it stands for.
        let printed = |s: &crate::markup::Span| s.attrs.contains_key(crate::exercises::print::SLOT);
        if t.spans.iter().any(printed) {
            let Some(key) = span.attrs.get(crate::exercises::print::SLOT) else { return Ok(false) };
            let places = e.slots.iter().flat_map(|s| &s.places);
            let Some(p) = places.into_iter().find(|p| p.key == **key) else { return Ok(false) };
            slot(out, e.id, &p.key, &p.label, "")?;
            return Ok(true);
        }
        let Some(original) = k.checked_sub(t.spans.len().saturating_sub(read.block.text.spans.len())) else {
            return Ok(false);
        };
        let mut offset = 0;
        let mut any = false;
        for s in &e.slots {
            let mut first = true;
            for p in s.places.iter().filter(|p| p.block == read.id && p.span == Some(original)) {
                if s.kind == SlotKind::Mark {
                    let Some(at) = text[offset..].find(&p.label) else { continue };
                    write!(out, "{}", Xml(&text[offset..offset + at]))?;
                    offset += at + p.label.len();
                } else if s.kind == SlotKind::Choice {
                    out.push_str(if first { "(" } else { " / " });
                    first = false;
                    offset = text.len();
                } else {
                    offset = text.len()
                }
                slot(out, e.id, &p.key, &p.label, "")?;
                any = true;
            }
            if !first {
                out.push(')')
            }
        }
        if any {
            write!(out, "{}", Xml(&text[offset..]))?
        }
        Ok(any)
    }
    pub(in crate::publication::reader) fn exercise_table(
        &self,
        out: &mut String,
        i: usize,
        t: &Table,
        a: &AnswerBox,
    ) -> Result<()> {
        let view = self.book.view;
        let Some(e) = view.exercises().at(a.exercise) else { return self.table(out, i, t) };
        let scale = 96. / view.styles().page.dpi;
        let em = view.styles().body.text.size;
        let r = t.bounds;
        write!(
            out,
            r#"<div id="{}" class="pt-answer pt-ex-box" data-pt-box="{}" data-pt-ex="{}" data-pt-w="{}" data-pt-h="{}" style="width:{}em;aspect-ratio:{}/{}">"#,
            self.book.items[i].key,
            a.id,
            e.id,
            N(r.width * scale),
            N(r.height * scale),
            N(r.width / em),
            N(r.width),
            N(r.height)
        )?;
        write!(
            out,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100%" height="100%" viewBox="0 0 {} {}" aria-hidden="true">"#,
            N(r.width),
            N(r.height)
        )?;
        for c in t.cells.iter().filter(|c| c.fill.a > 0) {
            let b = c.bounds;
            write!(
                out,
                r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"#,
                N(b.x - r.x),
                N(b.y - r.y),
                N(b.width),
                N(b.height),
                c.fill.hex()
            )?;
        }
        for layer in a.layers.iter() {
            let ink = layer.color.hex();
            match layer.pen {
                Pen::Fill => write!(out, r#"<path fill="{ink}" d=""#)?,
                Pen::Stroke(width) => {
                    write!(out, r#"<path stroke="{ink}" stroke-width="{}" fill="none" d=""#, N(width))?
                }
                Pen::Dashed(width, [on, off]) => write!(
                    out,
                    r#"<path stroke="{ink}" stroke-width="{}" stroke-dasharray="{} {}" fill="none" d=""#,
                    N(width),
                    N(on),
                    N(off)
                )?,
            }
            svg::contours(out, &layer.path)?;
            out.push_str("\"/>")
        }
        out.push_str("</svg>");
        for c in t.cells.iter().filter(|c| !c.content.is_empty()) {
            let b = c.bounds;
            write!(
                out,
                r#"<span class="pt-cell" style="left:{}%;top:{}%;width:{}%;height:{}%">{}</span>"#,
                N(100. * (b.x - r.x) / r.width),
                N(100. * (b.y - r.y) / r.height),
                N(100. * b.width / r.width),
                N(100. * b.height / r.height),
                Xml(&c.content)
            )?;
        }
        out.push_str("</div>\n");
        Ok(())
    }
    pub(in crate::publication::reader) fn fixed_controls(&self, out: &mut String, p: &Page) -> Result<()> {
        let Some(unit) = self.unit.as_ref() else { return Ok(()) };
        let view = self.book.view;
        if !view.exercises().digital.interactive {
            return Ok(());
        }
        let visible = self.visible_exercises(p, unit.chapter);
        if visible.is_empty() {
            return Ok(());
        }
        // Retain layout pixels inside the layer. The same transform covers
        // controls, ink and runtime-generated hit targets at any player zoom.
        let (w, h) = self.viewport(p);
        write!(
            out,
            r#"<div class="pt-board" style="width:{}px;height:{}px;transform:scale({},{})">"#,
            N(p.bounds.width),
            N(p.bounds.height),
            N(w / p.bounds.width),
            N(h / p.bounds.height)
        )?;
        for (_, (e, r)) in visible {
            self.exercise_group(out, e, &placed(r))?;
            out.push_str("</div>");
            for f in view.fields(e.start)? {
                if f.location.page != p.index || f.slot.area.is_some() || f.slot.kind == SlotKind::Pair {
                    continue;
                }
                let name = f.slot.places.iter().find(|p| p.key == f.key).map_or("", |p| p.label.as_str());
                slot(out, e.id, f.key, name, &placed(f.bounds))?;
            }
        }
        for f in p.fragments.iter() {
            if let Some(Object::Table(t)) = f.object.as_deref()
                && let Some(a) = &t.answer
                && a.exercise.chapter == unit.chapter
                && let Some(e) = view.exercises().at(a.exercise)
            {
                write!(
                    out,
                    r#"<div class="pt-ex-box{}" data-pt-box="{}" data-pt-ex="{}"></div>"#,
                    placed(f.transform.bounds(t.bounds)),
                    a.id,
                    e.id
                )?;
            }
        }
        out.push_str("</div>");
        Ok(())
    }
}
