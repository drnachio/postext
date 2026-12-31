//! Pages with a template. Each frame is a box in the order of the design,
//! followed by what stands in it.
mod appearance;
use super::{Record, Sheet, block, ink, rect, slot};
use crate::tree::value::{Value, json};
use crate::utf16::Utf16 as _;
use crate::{
    Rect, SourceRange,
    vdt::{ComposedFrame, ComposedPage, DecorationSource, PlacedLine},
};

/// The first number of the boxes that are frames. Those of the text number
/// their blocks and stay below it.
const FRAMES: usize = 1_800_000_000;

/// The style of the box of a frame that names none.
pub(super) const FRAME: &str = "__postext-frame";

fn attributes<'a>(
    keys: impl Iterator<Item = &'a String>,
    range: impl Fn(&str) -> Option<SourceRange>,
) -> crate::tree::value::Map {
    let place = |k: &'a String| {
        let r = range(k)?;
        Some((k.clone(), json!({"sourceStart":r.start.utf16,"sourceEnd":r.end.utf16})))
    };
    keys.filter_map(place).collect()
}

/// The record of the page and the blocks of its frames.
pub(super) fn write(sheet: Sheet<'_>, composed: &ComposedPage, names: &block::Names) -> (Value, Vec<Value>) {
    let Sheet { book, page, axes, .. } = sheet;
    let mut out = Record::default();
    // The pages that go on from one with a name have it here.
    out.some("id", composed.attrs.get("id").filter(|v| !v.is_empty()).map(String::as_str));
    out.some("label", composed.attrs.get("label").map(String::as_str));
    out.set("template", composed.template.as_ref()).set("fenceIndex", composed.index).set("role", "composed");
    if composed.half.is_none() {
        let side = if book.styles().page.recto(page.index) { "recto" } else { "verso" };
        out.some("variant", book.styles().templates().varies(&composed.template, side).then_some(side));
    }
    out.set("attrs", json!(composed.attrs.as_ref()));
    out.set("attrSources", attributes(composed.attrs.keys(), |k| book.page_attribute(page.index, k)));
    out.set("configPath", composed.config_path.as_ref());
    let log = book.page_reflow(page.index).map(|r| r.events);
    let mut events = log.iter().flatten().map(crate::ReflowEvent::exchange).collect::<Vec<_>>();
    if composed.outgoing.is_some() {
        for frame in composed.frames.iter().filter(|f| f.continues_to.is_none() && f.facing.is_none()) {
            if let Some(chapter) = frame.continues_to_chapter {
                events.push(serde_json::json!({"frame":frame.name.as_ref(),"kind":"continued","toChapter":chapter}));
            }
        }
    }
    out.set("log", events);
    if let Some(span) = book.page_source(page.index) {
        out.set("sourceStart", span.start.utf16).set("sourceEnd", span.end.utf16);
    }
    if composed.continuation > 0 {
        // The first side of a spread, as its sheet is written.
        let style = &book.styles().page;
        let turned = axes.0[0] < 0. || style.writing == crate::WritingMode::VerticalRl;
        let second = Some(u8::from(turned == style.right_binding).into());
        let own = |p: &crate::Page| {
            p.composed.as_ref().is_some_and(|c| c.first == composed.first && c.continuation == 0 && c.half != second)
        };
        out.some("continuationOf", (0..page.index).rev().find(|&i| book.page(i).is_some_and(own)));
    }
    if let Some(half) = composed.half {
        let style = &book.styles().page;
        let turned = axes.0[0] < 0. || style.writing == crate::WritingMode::VerticalRl || style.right_binding;
        out.set("spread", if (half == 0) != turned { "left" } else { "right" }).some("facingPage", page.facing_page());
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
        // It is drawn on the page itself. That of a spread goes on to the fold.
        let settings = composed.backdrop.as_ref().map(|back| &back.template.settings()["area"]);
        let mut area = match settings.and_then(|area| area.as_str()) {
            Some("trim") => page.trim,
            Some("bleed") => page.bleed,
            _ => page.content,
        };
        if let Some(side) = out.0.get("spread") {
            let (from, to) = if side == "left" { (area.x, page.bleed.right()) } else { (page.bleed.x, area.right()) };
            area = Rect::new(from, area.y, to - from, area.height);
        }
        out.set("decoration", json!({"bbox":rect(area),"blocks":decoration}));
    }
    let mut blocks = vec![];
    let frames = composed.frames.iter().enumerate().map(|(i, f)| frame(sheet, composed, (i, f), &mut blocks, names));
    let frames: Vec<_> = frames.collect();
    out.set("frames", frames);
    // The viewer adds paper, running heads and loose notes to this key.
    let layout_key = appearance::key(book.fonts(), &out.0, &blocks);
    out.some("layoutKey", layout_key);
    // What stands on the page outside its frames: the notes at its foot.
    for (at, f) in page.fragments.iter().enumerate() {
        if block::defined(f).is_none() && !composed.frames.iter().any(|b| b.fragments.contains(&at)) {
            let id = block::Names::fragment(sheet, at);
            blocks.push(block::write(sheet, at, f, id, None, names));
        }
    }
    (out.into(), blocks)
}

fn frame(
    sheet: Sheet<'_>,
    composed: &ComposedPage,
    (index, frame): (usize, &ComposedFrame),
    blocks: &mut Vec<Value>,
    names: &block::Names,
) -> Value {
    let Sheet { book, page, .. } = sheet;
    let style = &book.styles().page;
    let (outer, rotate) = frame.exchange_on(style, page.trim);
    let inner = Sheet { axes: frame.exchange_content_on(style, page.trim), frame: Some(frame), ..sheet };
    let place = rect(outer.bounds(frame.rect));
    let drawn = inner.place(frame.rect);
    let mut out = Record::default();
    out.set("id", frame.id.as_ref()).set("name", frame.name.as_ref()).set("rect", place);
    out.some(
        "declaredRect",
        frame.declared.map(|r| rect(frame.exchange_about(style, page.trim, r.center()).0.bounds(r))),
    );
    out.set("rotate", rotate).set("layer", frame.layer).set("scale", frame.scale).set("overflowPx", frame.overflow);
    out.some("repeat", repeated(&frame.name)).some("imageScale", frame.picture_scale);
    if frame.writing != style.writing {
        out.set("writingMode", if frame.writing.vertical() { "vertical-rl" } else { "horizontal-tb" });
        out.some("unmirrorX", (style.mirrored_flow && frame.writing.vertical()).then_some(page.trim.width));
    }
    if frame.writing != style.writing && frame.writing.vertical() && frame.facing.is_none() {
        for (key, value) in super::page::vertical(book, page, Some(frame)) {
            out.set(key, value);
        }
    }
    out.flag("push", frame.pushes).flag("collapsed", frame.collapsed);
    out.some("styleId", frame.style.as_deref()).set("configPath", frame.config_path.as_ref());
    out.some("continuedFrom", frame.continued_from.as_deref()).some("continuesTo", frame.continues_to.as_deref());
    out.some("continuedFromChapter", frame.continued_from_chapter);
    out.some("continuesToChapter", frame.continues_to_chapter);
    let source = book.exchange_frame_source(page.index, &frame.name);
    let incoming = source
        .map(|s| s.chapter)
        .or_else(|| page.fragments.get(frame.fragments.clone())?.first().map(|f| f.block.chapter))
        .and_then(|chapter| super::carried::from(book, chapter));
    if let Some(s) = source {
        let start = incoming.map_or(0, |j| j.start);
        out.set("sourceStart", s.start.utf16 + start).set("sourceEnd", s.end.utf16 + start);
    }
    if let Some(j) = incoming {
        out.set("sourceChapter", j.chapter).set("readIndex", names.index(composed.last) as f64 + 0.5);
    }
    let mut own = vec![];
    if frame.facing.is_some() {
        out.some("facingBlocks", facing(sheet, frame, drawn, names));
    } else {
        let mut made = held(inner, composed, (index, frame), names);
        if let Some(j) = incoming {
            let offset = j.offset(book, names);
            for block in &mut made {
                j.stamp(block, offset);
            }
        }
        own = made.iter().map(|b| b["id"].clone()).collect();
        blocks.extend(made);
    }
    out.set("blockIds", own);
    let rules = slot::ruled(inner, frame);
    if !rules.is_empty() {
        out.set("rules", rules);
    }
    out.into()
}

/// The frame of a grid that an instance repeats, and its number.
fn repeated(name: &str) -> Option<Value> {
    let (frame, item) = name.strip_suffix(']')?.rsplit_once('[')?;
    Some(json!({"frame":frame,"item":item.parse::<usize>().ok()?}))
}

/// The box of a frame and what stands in it.
fn held(
    sheet: Sheet<'_>,
    composed: &ComposedPage,
    (index, frame): (usize, &ComposedFrame),
    names: &block::Names,
) -> Vec<Value> {
    let Sheet { book, page, .. } = sheet;
    let overlay = panel(sheet, Some((composed, index)), frame);
    let source = book.exchange_frame_source(page.index, &frame.name).map(|s| (s.start.utf16, s.end.utf16));
    // One that holds only room or a break has a box too, though nothing in it
    // is drawn.
    if frame.fragments.is_empty() && overlay.is_empty() && source.is_none() {
        return vec![];
    }
    let (number, name, at) = names.frame(page.index, index).clone();
    let holder = Holder {
        name,
        number: FRAMES + number,
        index: at,
        source,
        first: 0,
        back: frame.content_transform.inverse().filter(|_| frame.scale != 1. || frame.rotate != 0.),
    };
    filled(sheet, frame, holder, overlay, names)
}

/// What the box of a frame is among the blocks of its page.
pub(super) struct Holder {
    pub name: String,
    pub number: usize,
    /// Its place among the blocks of the chapter.
    pub index: Option<usize>,
    pub source: Option<(usize, usize)>,
    /// The fragment of the page that the frame counts its own from.
    pub first: usize,
    /// From the page to the axes of the frame, before its scale and turn.
    pub back: Option<crate::Transform>,
}

/// The box of a frame, drawn with `overlay`, and the blocks in it.
pub(super) fn filled(
    sheet: Sheet<'_>,
    frame: &ComposedFrame,
    holder: Holder,
    mut overlay: Vec<Value>,
    names: &block::Names,
) -> Vec<Value> {
    let Sheet { page, .. } = sheet;
    if frame.fragments.is_empty() && overlay.is_empty() && holder.source.is_none() {
        return vec![];
    }
    let Holder { name, number, index, source, first, back } = holder;
    // The lines between the columns of a group belong to the box around it.
    let groups = page.fragments[first + frame.fragments.start..first + frame.fragments.end].iter();
    let rules = groups.filter(|f| block::columns(f)).filter_map(|f| f.callout.as_ref()).flat_map(|c| c.column_rules());
    overlay.extend(rules.map(|(r, color)| slot::rule(sheet.axes.bounds(*r), *color).into()));
    let drawn = rect(sheet.place(frame.rect));
    let mut out = Record::default();
    if let Some((start, end)) = source {
        out.set("sourceStart", start).set("sourceEnd", end);
    }
    out.set("id", name.as_str()).set("type", "callout").set("bbox", drawn.clone()).set("lines", json!([]));
    out.set("pageIndex", page.index).set("columnIndex", 0).set("containerId", number);
    out.some("contentIndex", index);
    let columns = page.columns.get(frame.columns.clone()).unwrap_or_default();
    let body = columns.iter().map(|c| c.flow_bounds).reduce(crate::Rect::union).unwrap_or(frame.rect);
    let inner = super::inner(sheet.place(frame.rect), sheet.place(body));
    out.set("callout", json!({"styleId":frame.style.as_deref().unwrap_or(FRAME),"innerRect":inner}));
    out.set("designOverlay", json!({"bbox":drawn,"blocks":overlay}));
    let mut blocks = vec![out.into()];
    // What goes back to the axes of the frame is at its own size already. The
    // frame still tells how its text is written.
    let own_size = back.and(sheet.frame).map(|frame| ComposedFrame { scale: 1., ..frame.clone() });
    let within = Sheet { frame: own_size.as_ref().or(sheet.frame), ..sheet };
    let shown = frame.fragments.clone().map(|n| first + n).filter(|&at| !block::columns(&page.fragments[at]));
    let shown: Vec<_> = shown.collect();
    for (n, &at) in shown.iter().enumerate() {
        let mut f = std::borrow::Cow::Borrowed(&page.fragments[at]);
        if let Some(back) = back {
            let own = f.transform.then(back);
            f.to_mut().transform = if own.0.iter().zip([1., 0., 0., 1., 0., 0.]).all(|(a, b)| (a - b).abs() < 1e-6) {
                crate::Transform::IDENTITY
            } else {
                own
            };
        }
        blocks.push(block::write(within, at, &f, format!("{name}-c{n}"), Some(number), names));
    }
    // A paragraph that goes on in the next column ends with its last part.
    for n in (2..blocks.len()).rev() {
        let same = |f: &crate::Fragment| f.callout.is_none() && f.object.is_none();
        let [a, b] = [&page.fragments[shown[n - 2]], &page.fragments[shown[n - 1]]];
        if a.block == b.block && b.first_line > 0 && same(a) && same(b) && a.generated == b.generated {
            blocks[n - 1]["sourceEnd"] = blocks[n]["sourceEnd"].clone();
        }
    }
    blocks
}

/// Copies of the blocks of a frame that crosses the spine, for the page that
/// shows its other half. `drawn` is the frame on that page.
fn facing(sheet: Sheet<'_>, frame: &ComposedFrame, drawn: Rect, names: &block::Names) -> Option<Vec<Value>> {
    let Sheet { book, page, .. } = sheet;
    let (owner, own, _) = book.frame_owner(page.index, &frame.name)?;
    let composed = owner.composed.as_deref()?;
    let index = composed.frames.iter().position(|f| std::ptr::eq(f, own))?;
    let axes = own.exchange_content_on(&book.styles().page, owner.trim);
    let there = Sheet { page: owner, axes, frame: Some(own), ..sheet };
    let shift = drawn.origin() - there.place(own.rect).origin();
    let there = Sheet { axes: axes.then(crate::Transform::translation(shift)), ..there };
    let mut blocks = held(there, composed, (index, own), names);
    for b in &mut blocks {
        b["id"] = format!("{}-facing", b["id"].as_str().unwrap_or_default()).into();
        b["pageIndex"] = page.index.into();
    }
    super::page::link_boxes(&mut blocks);
    Some(blocks)
}

/// What a frame draws around its text, in the order of painting.
pub(super) fn panel(sheet: Sheet<'_>, composed: Option<(&ComposedPage, usize)>, frame: &ComposedFrame) -> Vec<Value> {
    let axes = sheet.axes;
    let mut out: Vec<Record> = vec![];
    let written = |key: &str| {
        let block = sheet.book.block(frame.panel.as_ref().and_then(|p| p.fence).or(frame.fence)?)?;
        let value = block.attrs.get(key)?;
        Some((value, sheet.book.frame_attribute(sheet.page.index, &frame.name, key)?))
    };
    let line = |lines: &[&PlacedLine], shown: &str, bounds: Rect, key: &str| {
        let mut out = Record::default();
        slot::text(&mut out, sheet, bounds, lines, false, axes);
        // It reads as the page does, whatever the frame holds.
        out.0.shift_remove("direction");
        if axes.0[0] < 0. {
            out.set("direction", "rtl");
        }
        let Some((value, span)) = written(key) else { return out };
        out.set("attr", key);
        if key == "title" {
            out.set("sourceText", slot::shown(value, shown));
        } else if shown == value {
            out.set("sourceText", value.as_str());
        }
        // A title that lost its breaks has no place of its own there.
        if shown.trim().to_lowercase() == value.trim().to_lowercase() {
            out.set("sourceStart", span.start.utf16).set("sourceEnd", span.end.utf16);
            if shown == value && span.end.utf16 - span.start.utf16 == value.utf16_len() {
                out.set("sourceMap", (span.start.utf16..span.end.utf16).collect::<Vec<_>>());
            }
        }
        out
    };
    if let Some(panel) = &frame.panel {
        for s in panel.surfaces.iter().filter(|s| !s.rule && ink::seen(&s.paint)) {
            // The outline of a scaled frame grows with its box.
            let grown = match frame.scale {
                1. => axes,
                scale => crate::Transform::scale_about(frame.rect.origin(), 1. / scale).then(axes),
            };
            out.extend(ink::surface(s.bounds, &s.paint, grown));
        }
        if let Some(first) = panel.title.first() {
            let title: Vec<_> = panel.title.iter().collect();
            let mut bounds = title.iter().fold(first.bounds, |r, l| r.union(l.bounds));
            // The title spans all columns, even when the story uses only the first.
            let columns = composed.and_then(|_| sheet.page.columns.get(frame.columns.clone()));
            if let Some(column) = columns.and_then(|cols| cols.iter().map(|c| c.bounds).reduce(Rect::union)) {
                if first.line.writing.vertical() {
                    bounds.height = column.bottom() - bounds.y;
                } else if axes.0[0] < 0. {
                    bounds.width = bounds.right() - column.x;
                    bounds.x = column.x;
                } else {
                    bounds.width = column.right() - bounds.x;
                }
            }
            let words: Vec<_> = (0..title.len()).filter_map(|n| panel.exchange_title_text(n)).collect();
            // It starts at the edge of its box, whatever its direction.
            let mut title = line(&title, &words.join(" "), bounds, "title");
            for (row, text) in title.0["lines"].as_array_mut().into_iter().flatten().zip(words) {
                row["text"] = text.into();
                row["xOffset"] = 0.into();
            }
            if panel.repeated {
                title.set("artifact", true);
            }
            out.push(title);
        }
        if let Some(label) = &panel.label {
            let tab = panel.tab.map_or(label.bounds, |t| frame.exchange_surface(t));
            let label = line(&[label], label.text(), tab, "label");
            out.push(label);
        }
        for s in panel.surfaces.iter().filter(|s| s.rule) {
            out.push(slot::rule(axes.bounds(frame.exchange_surface(s.bounds)), s.paint.fill));
        }
    }
    for mark in composed.into_iter().flat_map(|(page, index)| page.continuation_marks(index)) {
        let lines: Vec<_> = frame.marks[mark.lines.clone()].iter().collect();
        let mut words = Record::default();
        slot::text(&mut words, sheet, mark.bounds, &lines, false, axes);
        words.set("artifact", true);
        if let Some(text) = &mark.template {
            words.set("pageMark", json!({"text":text.as_ref(),"page":if mark.incoming {"from"} else {"to"}}));
        }
        out.push(words);
    }
    out.into_iter().map(Value::from).collect()
}
