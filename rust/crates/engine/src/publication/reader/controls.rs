//! Exercises that the reader answers in an HTML page, an EPUB or a course.
//! The script is an output resource of the publication. The engine writes
//! the records that it reads, and never runs it.
use super::{N, Reader, Xml};
use crate::{
    BlockId, Error, Page, Rect, Result, Transform,
    exercises::{AnswerBox, AnswerPolicy, Exercise, Pen, SlotKind, words},
    markup::Text,
    publication::svg,
    quality::{OverlayRegion, PlacedOverlay},
    vdt::{Object, Table},
};
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// The script of a course, which asks the player around the page for the
/// answers that an LMS keeps.
pub(super) const COURSE: &str = include_str!("../../../data/course/exercises.js");
pub(super) const CSS: &str = include_str!("controls.css");
/// The start of the same script in a page that nobody plays. The page has
/// a handle for its own scripts.
const ALONE: &str = "  function go() {
    var handle = runtime.attach(document, {});
    if (typeof window !== 'undefined') window.PostextExercises = { getAnswers: handle.getAnswers, applyFeedback: handle.applyFeedback };
  }
";
/// The start of the script in a page with several versions. The exercises
/// of a version that leaves the page are put back as they were written.
const SEVERAL: &str = "  var off = null;
  function go() {
    if (off) off();
    off = runtime.attach(document, {});
    if (typeof window !== 'undefined') window.PostextExercises = { getAnswers: off.getAnswers, applyFeedback: off.applyFeedback };
  }
  document.addEventListener('postext:versionleave', function () { if (off) off(); off = null; });
  document.addEventListener('postext:version', go);
";
/// Keeps the controls over a page that is narrower than its paper.
const FIT: &str = "(function () {
  function fit() {
    var boards = document.querySelectorAll('.pt-board');
    for (var i = 0; i < boards.length; i++) {
      var width = boards[i].parentNode.clientWidth;
      if (width) boards[i].style.transform = 'scale(' + width / boards[i].offsetWidth + ')';
    }
  }
  window.addEventListener('resize', fit);
  window.addEventListener('load', fit);
  document.addEventListener('postext:version', fit);
  fit();
})();
";

/// The script of an HTML page or an EPUB.
pub(super) fn script(several: bool) -> String {
    let runtime = COURSE.split_once("  function host() {").map_or(COURSE, |(runtime, _)| runtime);
    let last = COURSE.rfind("  if (document.readyState").unwrap_or(COURSE.len());
    [runtime, if several { SEVERAL } else { ALONE }, &COURSE[last..]].concat()
}

/// The script of one HTML page, as its element.
pub(super) fn element(source: &str, fixed: bool) -> String {
    let source = source.replace("</script", "<\\/script");
    format!("<script>{source}{}</script>", if fixed { FIT } else { "" })
}

pub(super) fn data(v: &Value) -> String {
    // Valid as both HTML raw text and XML character data.
    v.to_string()
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// The exercises that a part of a publication answers for.
pub(super) struct Answers<'a> {
    chapter: usize,
    /// Those of a unit of a course, or all of the chapter.
    owned: Option<&'a BTreeSet<usize>>,
    /// Where the browser keeps the answers. A page of its own needs none.
    key: Option<Cow<'a, str>>,
}

impl Answers<'_> {
    fn has(&self, e: &Exercise) -> bool {
        e.start.chapter == self.chapter && self.owned.is_none_or(|own| own.contains(&e.id))
    }
}

/// Whether the answers of a text are chips of print.
fn printed(t: &Text) -> bool {
    t.spans.iter().any(|s| s.attrs.contains_key(crate::exercises::print::SLOT))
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

/// A region that turns or grows with its frame. The style moves the origin
/// of the box and not that of the page.
fn turned(rect: Rect, map: Transform) -> String {
    let mut out = placed(rect);
    if map != Transform::IDENTITY {
        let to = map.apply(rect.origin()) - rect.origin();
        let [a, b, c, d, ..] = map.0;
        let _ = write!(
            out,
            ";transform-origin:0 0;transform:matrix({},{},{},{},{},{})",
            N(a),
            N(b),
            N(c),
            N(d),
            N(to.x),
            N(to.y)
        );
    }
    out
}

impl Reader<'_> {
    fn slot(&self, out: &mut String, id: usize, key: &str, label: &str, position: &str) -> Result<()> {
        write!(out, r#"<span class="pt-ex-slot{position}" data-pt-ex="{id}" data-pt-slot="{}">"#, Xml(key))?;
        let mut label = Xml(label).to_string();
        if !label.is_empty() && label.bytes().all(|b| b == b'_') {
            // The line to write on is read as a blank.
            let name = words(&self.book.meta.language)["exercise"]["blank"].as_str().unwrap_or("blank");
            label = format!(r#"<span role="img" aria-label="{}">{label}</span>"#, Xml(name));
        }
        // A placed control lies over printed words. It keeps them for its name.
        if position.is_empty() || label.is_empty() {
            write!(out, "{label}</span>")?;
        } else {
            write!(out, r#"<span class="pt-name">{label}</span></span>"#)?;
        }
        Ok(())
    }
    /// Whether the exercises are written for the script.
    pub(super) fn answers(&self) -> bool {
        #[cfg(feature = "course")]
        if self.unit.is_some() {
            return true;
        }
        self.practice
    }
    /// Whether the readers of a view answer its exercises.
    pub(super) fn practice(view: &crate::Snapshot) -> bool {
        view.exercises().digital.interactive && !view.exercises().all().is_empty()
    }
    /// The chapter of a page.
    pub(super) fn page_chapter(&self, n: usize) -> usize {
        let chapter = |n| Some(self.book.view.page(n)?.fragments.first()?.block.chapter);
        // An empty page goes with the opening after it, as in 1.x.
        (n..self.book.view.page_count()).find_map(chapter).or_else(|| (0..n).rev().find_map(chapter)).unwrap_or(0)
    }
    /// The exercises of a page or a chapter.
    fn scope(&self, n: usize) -> Answers<'_> {
        #[cfg(feature = "course")]
        if let Some(unit) = &self.unit {
            let key = format!("pt-ex:{}:{}", self.book.meta.identifier, unit.scope(self.fixed));
            return Answers { chapter: unit.chapter, owned: Some(&unit.owned), key: Some(key.into()) };
        }
        let chapter = if self.fixed { self.page_chapter(n) } else { n };
        // The files of an EPUB share one store, and an exercise can go on
        // in the next one.
        let key = self.epub.then(|| format!("pt-ex:{}:{chapter}", self.book.meta.identifier).into());
        Answers { chapter, owned: None, key }
    }
    /// The exercises laid over this page, with the box of each one on it.
    fn overlaid(&self, p: &Page, scope: &Answers<'_>) -> Vec<(PlacedOverlay<'_>, Rect)> {
        if p.composed.is_none() || self.book.view.exercises().all().iter().all(|e| e.overlay.is_none()) {
            return Vec::new();
        }
        let all = self.book.view.overlays().0.into_iter();
        let own = all.filter(|o| scope.has(o.exercise));
        own.filter_map(|o| {
            let here = |r: &&OverlayRegion| r.page == p.index;
            let bounds = if o.page == p.index {
                o.bounds
            } else {
                let mut boxes = o.regions.iter().filter(here).map(|r| r.transform.bounds(r.bounds));
                let first = boxes.next()?;
                boxes.fold(first, Rect::union)
            };
            Some((o, bounds))
        })
        .collect()
    }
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
    /// The records of the exercises of a page or a chapter, for the script.
    /// Returns whether there is any.
    pub(super) fn exercise_payload(&self, out: &mut String, n: usize) -> Result<bool> {
        self.exercise_records(out, n, n..n + 1)
    }
    /// The records of a chapter whose pages stand together.
    pub(super) fn exercise_records(&self, out: &mut String, n: usize, pages: std::ops::Range<usize>) -> Result<bool> {
        let view = self.book.view;
        let unit = &self.scope(n);
        let parsed = view.chapter(unit.chapter).ok_or(Error::InvalidPosition)?;
        let d = &view.exercises().digital;
        let record = |e: &Exercise| {
            let at = e.source(parsed).map(|s| s.start.utf16.saturating_sub(parsed.front.body.utf16));
            view.exercise_record(e, d.answers, at)
        };
        let records: Vec<_> = if self.fixed {
            let mut all = BTreeMap::new();
            for n in pages {
                let page = view.page(n).ok_or(Error::InvalidPosition)?;
                let printed = self.visible_exercises(page, unit.chapter);
                for (id, (e, _)) in printed {
                    all.entry(id).or_insert_with(|| record(e));
                }
                for (o, _) in self.overlaid(page, unit) {
                    all.entry(o.exercise.id).or_insert_with(|| {
                        let mut record = record(o.exercise);
                        crate::exercises::wire::located(&mut record, &o, view.styles().page.dpi);
                        record
                    });
                }
            }
            all.into_values().collect()
        } else {
            let printed = view.exercises().chapter(unit.chapter).iter().filter(|e| e.overlay.is_none());
            printed.filter(|e| unit.has(e)).map(record).collect()
        };
        if records.is_empty() {
            return Ok(false);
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
        out.push_str(r#"<script type="application/json" class="pt-exercises""#);
        if let Some(key) = &unit.key {
            write!(out, r#" data-storage-key="{}""#, Xml(key))?;
        }
        writeln!(out, ">{}</script>", data(&v))?;
        Ok(true)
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
        self.exercise_key(out, e, "")?;
        out.push_str("</div>\n");
        Ok(())
    }
    /// The answers and the worked solution, for a reader without scripts.
    fn exercise_key(&self, out: &mut String, e: &Exercise, position: &str) -> Result<()> {
        let d = &self.book.view.exercises().digital;
        let mut lines = std::iter::once(&e.key).chain(&e.solution).filter(|s| !s.trim().is_empty()).peekable();
        if !d.interactive || d.answers != AnswerPolicy::Include || lines.peek().is_none() {
            return Ok(());
        }
        let label = words(&self.book.meta.language)["exercise"]["showSolution"].as_str().unwrap_or("Show solution");
        write!(
            out,
            r#"<details class="pt-ex-static{position}" data-pt-ex="{}"><summary>{}</summary>"#,
            e.id,
            Xml(label)
        )?;
        for line in lines {
            write!(out, "<p>{}</p>", Xml(line))?;
        }
        out.push_str("</details>\n");
        Ok(())
    }
    pub(in crate::publication::reader) fn exercise_marker(
        &self,
        out: &mut String,
        id: BlockId,
        t: &Text,
    ) -> Result<bool> {
        let Some(e) = self.book.view.exercises().at(id) else { return Ok(false) };
        let mut any = false;
        if printed(t) {
            return Ok(any);
        }
        for s in &e.slots {
            // The words to sort stand in their bank. Their group is the answer.
            let apart = matches!(s.kind, SlotKind::Pair | SlotKind::Cell | SlotKind::Word | SlotKind::Category);
            if s.area.is_some() || apart {
                continue;
            }
            for p in s.places.iter().filter(|p| p.block == id && p.span.is_none()) {
                self.slot(out, e.id, &p.key, &p.label, "")?;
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
        if printed(t) {
            let Some(key) = span.attrs.get(crate::exercises::print::SLOT) else { return Ok(false) };
            let places = e.slots.iter().flat_map(|s| s.places.iter().map(move |p| (s.kind, p)));
            let Some((kind, p)) = places.into_iter().find(|(_, p)| p.key == **key) else {
                // One box for the sign of a true or false statement. The
                // letter in the brackets of a question is not an answer.
                let one = e.slots.iter().any(|s| s.kind == SlotKind::TrueFalse && s.key == **key);
                if one {
                    self.slot(out, e.id, key, "", "")?;
                }
                return Ok(one);
            };
            // A chip to choose keeps its own sign. A blank takes the answer
            // of the reader, whatever print has in it.
            let sign = matches!(kind, SlotKind::Choice | SlotKind::TrueFalse);
            if !sign {
                super::objects::read_over(out, span, |out| self.slot(out, e.id, &p.key, &p.label, ""))?;
                return Ok(true);
            }
            write!(out, r#"<span class="pt-ex-slot" data-pt-ex="{}" data-pt-slot="{}">"#, e.id, Xml(&p.key))?;
            let empty = matches!(&span.role, crate::Inline::Object(_, label) if label.trim().is_empty());
            if !empty && !self.inline_object(out, i, span)? {
                super::inline::marked(out, span, text, false, self.place(i), true)?;
            }
            out.push_str("</span>");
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
                self.slot(out, e.id, &p.key, &p.label, "")?;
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
        write!(out, r#"<div id="{}""#, self.book.items[i].key)?;
        self.assets.directives.at(i).attribute(out, "pt-answer pt-ex-box")?;
        write!(
            out,
            r#" data-pt-box="{}" data-pt-ex="{}" data-pt-w="{}" data-pt-h="{}" style="width:{}em;aspect-ratio:{}/{}">"#,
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
        let mut last = None;
        for (operation, c) in e.read(a.id, &t.cells).into_iter().filter(|(_, c)| !c.content.is_empty()) {
            if last.replace(operation).is_some_and(|n| n != operation) {
                out.push(' ');
            }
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
        let view = self.book.view;
        let unit = &self.scope(p.index);
        if !view.exercises().digital.interactive {
            return Ok(());
        }
        let visible = self.visible_exercises(p, unit.chapter);
        let over = self.overlaid(p, unit);
        if visible.is_empty() && over.is_empty() {
            return Ok(());
        }
        // Retain layout pixels inside the layer. The same transform covers
        // controls, ink and runtime-generated hit targets at any player zoom.
        let zoom = self.zoom(p);
        write!(
            out,
            r#"<div class="pt-board" style="width:{}px;height:{}px;transform:scale({},{})">"#,
            N(p.bounds.width),
            N(p.bounds.height),
            N(zoom),
            N(zoom)
        )?;
        for (_, (e, r)) in visible {
            self.exercise_group(out, e, &placed(r))?;
            out.push_str("</div>");
            // Under the last part of its box.
            if self.epub && view.locations(e.start).last().is_none_or(|at| at.page == p.index) {
                let size = view.styles().body.text.size * 0.7;
                let look = format!(";height:auto;z-index:2;font:400 {}px/1.3 sans-serif;background:#fff", N(size));
                let under = Rect::new(r.x, r.bottom(), r.width, 0.);
                self.exercise_key(out, e, &(placed(under) + &look))?;
            }
            for f in view.fields(e.start)? {
                if f.location.page != p.index || f.slot.area.is_some() || f.slot.kind == SlotKind::Pair {
                    continue;
                }
                let name = f.slot.places.iter().find(|p| p.key == f.key).map_or("", |p| p.label.as_str());
                self.slot(out, e.id, f.key, name, &format!("{};font-size:{}px", placed(f.bounds), N(f.size)))?;
            }
        }
        let body = view.styles().body.text.size;
        for (o, bounds) in over {
            let e = o.exercise;
            self.exercise_group(out, e, &placed(bounds))?;
            out.push_str("</div>");
            for r in o.regions.iter().filter(|r| r.page == p.index) {
                let position = turned(r.bounds, r.transform);
                if let Some(area) = e.slots[r.slot].area {
                    write!(
                        out,
                        r#"<div class="pt-ex-box{position}" data-pt-box="{area}" data-pt-ex="{}"></div>"#,
                        e.id
                    )?;
                } else {
                    let size = body.min(r.bounds.height * 0.72).max(8.);
                    self.slot(out, e.id, &r.key, "", &format!("{position};font-size:{}px", N(size)))?;
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The two scripts share everything but the part that finds the player.
    #[test]
    fn a_page_of_its_own_does_not_look_for_a_player() {
        let own = script(false);
        assert!(COURSE.contains("  function host() {") && COURSE.contains("  if (document.readyState"));
        assert!(!own.contains("function host()") && own.contains("function go()"));
        assert!(own.len() > COURSE.len() / 2);
        assert_eq!(own.matches('{').count(), own.matches('}').count());
        assert!(!element(&own, true).trim_end_matches("</script>").contains("</script"));
    }
}
