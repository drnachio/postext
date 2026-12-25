//! Pages with a template. Each frame is a box in the order of the design,
//! followed by what stands in it.
use super::{Record, Sheet, block, ink, rect, slot};
use crate::{
    Rect, SourceRange,
    vdt::{ComposedFrame, ComposedPage, DecorationSource, FrameSurface, PlacedLine},
};
use serde_json::{Value, json};

/// The first number of the boxes that are frames. Those of the text number
/// their blocks and stay below it.
const FRAMES: usize = 1_800_000_000;

fn attributes<'a>(
    keys: impl Iterator<Item = &'a String>,
    range: impl Fn(&str) -> Option<SourceRange>,
) -> serde_json::Map<String, Value> {
    let place = |k: &'a String| {
        let r = range(k)?;
        Some((k.clone(), json!({"sourceStart":r.start.utf16,"sourceEnd":r.end.utf16})))
    };
    keys.filter_map(place).collect()
}

/// The record of the page and the blocks of its frames.
pub(super) fn write(sheet: Sheet<'_>, composed: &ComposedPage, names: &mut block::Names) -> (Value, Vec<Value>) {
    let Sheet { book, page, axes, .. } = sheet;
    let mut out = Record::default();
    out.set("template", composed.template.as_ref()).set("fenceIndex", composed.index).set("role", "composed");
    out.set("attrs", json!(composed.attrs.as_ref()));
    out.set("attrSources", attributes(composed.attrs.keys(), |k| book.page_attribute(page.index, k)));
    out.set("configPath", composed.config_path.as_ref());
    let log = book.page_reflow(page.index).map(|r| r.events);
    out.set("log", log.iter().flatten().map(crate::ReflowEvent::exchange).collect::<Vec<_>>());
    if let Some(span) = book.page_source(page.index) {
        out.set("sourceStart", span.start.utf16).set("sourceEnd", span.end.utf16);
    }
    if composed.continuation > 0 {
        out.set("continuationOf", page.index - composed.continuation);
    }
    if let Some(half) = composed.half {
        out.set("spread", if half == 0 { "left" } else { "right" }).some("facingPage", page.facing_page());
        out.set("sheetClip", rect(axes.bounds(page.bleed)));
    }
    let modules: Vec<_> = composed
        .modules()
        .map(|m| {
            let mut out = Record::default();
            out.set("name", m.name.as_ref()).set("template", m.template.as_ref());
            out.set("configPath", m.config_path.as_ref()).some("rect", m.flow_rect.map(rect));
            if !m.attrs.is_empty() {
                out.set("attrs", json!(m.attrs.as_ref()));
                let sources = attributes(m.attrs.keys(), |k| book.module_attribute(page.index, &m.name, k));
                out.set("attrSources", sources);
            }
            Value::from(out)
        })
        .collect();
    if !modules.is_empty() {
        out.set("modules", modules);
    }
    let decoration = slot::running(sheet, "decoration", |s| matches!(s, DecorationSource::Template { .. }));
    if !decoration.is_empty() {
        out.set("decoration", json!({"bbox":rect(axes.bounds(page.content)),"blocks":decoration}));
    }
    let mut blocks = vec![];
    let frames = composed.frames.iter().enumerate().map(|(i, f)| frame(sheet, composed, (i, f), &mut blocks, names));
    let frames: Vec<_> = frames.collect();
    out.set("frames", frames);
    (out.into(), blocks)
}

fn frame(
    sheet: Sheet<'_>,
    composed: &ComposedPage,
    (index, frame): (usize, &ComposedFrame),
    blocks: &mut Vec<Value>,
    names: &mut block::Names,
) -> Value {
    let Sheet { book, page, .. } = sheet;
    let style = &book.styles().page;
    let (outer, rotate) = frame.exchange_on(style, page.trim);
    let inner = Sheet { axes: frame.exchange_content_on(style, page.trim), frame: Some(frame), ..sheet };
    let place = rect(outer.bounds(frame.rect));
    let drawn = rect(inner.place(frame.rect));
    let mut out = Record::default();
    out.set("id", frame.id.as_ref()).set("name", frame.name.as_ref()).set("rect", place);
    out.some("declaredRect", frame.declared.map(|r| rect(outer.bounds(r))));
    out.set("rotate", rotate).set("layer", frame.layer).set("scale", frame.scale).set("overflowPx", frame.overflow);
    out.some("styleId", frame.style.as_deref()).set("configPath", frame.config_path.as_ref());
    out.some("continuedFrom", frame.continued_from.as_deref()).some("continuesTo", frame.continues_to.as_deref());
    out.some("continuedFromChapter", frame.continued_from_chapter);
    out.some("continuesToChapter", frame.continues_to_chapter);
    let mut span = Record::default();
    if let Some(s) = book.exchange_frame_source(page.index, &frame.name) {
        span.set("sourceStart", s.start.utf16).set("sourceEnd", s.end.utf16);
        out.0.extend(span.0.clone());
    }
    let mut own = vec![];
    let overlay = panel(inner, composed, index, frame);
    if frame.facing.is_none() && (!frame.fragments.is_empty() || !overlay.is_empty()) {
        let number = FRAMES + names.frame(frame.fence);
        let mut held = Record(span.0);
        held.set("id", frame.id.as_ref()).set("type", "callout").set("bbox", drawn.clone()).set("lines", json!([]));
        held.set("pageIndex", page.index).set("columnIndex", 0).set("containerId", number);
        held.some("contentIndex", frame.fence.map(|b| names.index(book, b)));
        held.set("callout", json!({"styleId":frame.style.as_deref().unwrap_or("__postext-frame")}));
        held.set("designOverlay", json!({"bbox":drawn,"blocks":overlay}));
        own.push(frame.id.to_string());
        blocks.push(held.into());
        for (n, at) in frame.fragments.clone().enumerate() {
            let id = format!("{}-c{n}", frame.id);
            own.push(id.clone());
            blocks.push(block::write(inner, at, &page.fragments[at], id, Some(number), names));
        }
    }
    out.set("blockIds", own);
    out.into()
}

/// What a frame draws around its text, in the order of painting.
fn panel(sheet: Sheet<'_>, composed: &ComposedPage, index: usize, frame: &ComposedFrame) -> Vec<Value> {
    let axes = sheet.axes;
    let mut out: Vec<Record> = vec![];
    let written = |key: &str| {
        let block = sheet.book.block(frame.fence?)?;
        let value = block.attrs.get(key)?;
        Some((value, sheet.book.frame_attribute(sheet.page.index, &frame.name, key)?))
    };
    let line = |lines: &[&PlacedLine], bounds: Rect, key: &str| {
        let mut out = Record::default();
        slot::text(&mut out, sheet, bounds, lines, false, axes);
        if let Some((value, span)) = written(key) {
            out.set("attr", key).set("sourceText", value.as_str());
            out.set("sourceStart", span.start.utf16).set("sourceEnd", span.end.utf16);
            if span.end.utf16 - span.start.utf16 == value.encode_utf16().count() {
                out.set("sourceMap", (span.start.utf16..span.end.utf16).collect::<Vec<_>>());
            }
        }
        out
    };
    if let Some(panel) = &frame.panel {
        for s in panel.surfaces.iter() {
            out.extend(ink::surface(frame.exchange_surface(s.bounds), &s.paint, axes));
        }
        if let Some(first) = panel.title.first() {
            let title: Vec<_> = panel.title.iter().collect();
            let bounds = title.iter().fold(first.bounds, |r, l| r.union(l.bounds));
            let width = if first.line.writing.vertical() { bounds.width } else { first.line.measure.max(bounds.width) };
            out.push(line(&title, Rect { width, ..bounds }, "title"));
        }
        if let Some(label) = &panel.label {
            // The wording stands in the middle of its tab.
            let on = |s: &&FrameSurface| s.bounds.contains(label.bounds.center());
            let tab = panel.surfaces.iter().skip(1).rfind(on).map_or(label.bounds, |s| s.bounds);
            out.push(line(&[label], tab, "label"));
        }
    }
    for mark in composed.continuation_marks(index) {
        let lines: Vec<_> = frame.marks[mark.lines.clone()].iter().collect();
        let mut words = Record::default();
        slot::text(&mut words, sheet, mark.bounds, &lines, false, axes);
        words.set("artifact", true);
        out.push(words);
    }
    out.into_iter().map(Value::from).collect()
}
