use super::{Record, Sheet, block::face, hex, ink, line, rect, segment, styled};
use crate::paragraph::Cell;
use crate::tree::value::{Value, json};
use crate::utf16::Utf16 as _;
use crate::{
    BlockId, Color, Rect, Snapshot, SourceRange, Transform,
    markup::{Attributes, Text},
    quality::clamped,
    style::{TextStyle, dim},
    vdt::{
        BoxPaint, Callout, CutText, Decoration, DecorationSource, Fragment, HeadingBand, HeadingContent,
        HeadingElement, HeadingText, Image, LineRole, PartContent, PartElement, PlacedLine, RunningElement,
        RunningKind, RunningOwner,
    },
};
use postext_measure::rich::tokenize::joining_script_in;

/// The whole text of an element that did not fit.
fn cut(out: &mut Record, slot: &str, element: Option<&str>, cut: Option<&CutText>) {
    if let Some(c) = cut {
        let text = c.text.as_ref();
        out.set("truncated", json!({"elementId":element,"slot":slot,"mode":c.mode.code(),"text":text}));
    }
}

/// What the page draws for one of its slots, in the order of painting.
pub(super) fn running(sheet: Sheet<'_>, slot: &str, ours: impl Fn(&DecorationSource) -> bool) -> Vec<Value> {
    let list = &sheet.page.running;
    let mut out = vec![];
    let mut under = None;
    for (i, e) in list.iter().enumerate().filter(|(_, e)| ours(&e.source)) {
        // The box of a text is part of its text.
        let next = list.get(i + 1).filter(|n| n.source == e.source && n.kind == RunningKind::Text);
        if e.kind == RunningKind::Box && next.is_some_and(|n| n.ordinal == e.ordinal && n.owner == e.owner) {
            under = e.panel.as_deref();
            continue;
        }
        out.extend(element(sheet, slot, e, under.take()));
    }
    out
}

/// The lines of a ruled frame that holds nothing, which the page draws.
pub(super) fn ruled(sheet: Sheet<'_>, frame: &crate::ComposedFrame) -> Vec<Value> {
    let path = format!("{}/rules", frame.config_path);
    // The frames that a grid repeats have the same path.
    let ours = |e: &&RunningElement| {
        matches!(&e.owner, RunningOwner::Template(p) if **p == *path) && frame.rect.intersects(e.bounds)
    };
    // They stand on the axes of the text of the frame, at their own size.
    let write = |e: &RunningElement| {
        let area = sheet.axes.bounds(e.bounds);
        let place = rule(area, Color::CLEAR);
        let mut lines = element(sheet, "decoration", e, None);
        for line in lines.iter_mut().filter_map(Value::as_object_mut) {
            for key in ["bbox", "direction", "thicknessPx"] {
                line.insert(key, place.0[key].clone());
            }
        }
        lines
    };
    sheet.page.running.iter().filter(ours).flat_map(write).collect()
}

/// The band above or below the text of a page.
pub(super) fn margin(sheet: Sheet<'_>, head: bool) -> Option<Value> {
    let page = sheet.page;
    let ours = |s: &DecorationSource| match s {
        DecorationSource::Header(_) => head,
        DecorationSource::Footer(_) => !head,
        _ => false,
    };
    let blocks = running(sheet, if head { "header" } else { "footer" }, ours);
    if blocks.is_empty() {
        return None;
    }
    let area = page.content;
    let bounds = if head {
        Rect::new(area.x, page.trim.y, area.width, area.y - page.trim.y)
    } else {
        Rect::new(area.x, area.bottom(), area.width, page.trim.bottom() - area.bottom())
    };
    Some(json!({"bbox":rect(bounds),"blocks":blocks}))
}

fn element(sheet: Sheet<'_>, slot: &str, e: &RunningElement, under: Option<&BoxPaint>) -> Vec<Value> {
    let path = match &e.owner {
        RunningOwner::Document => format!("/{slot}/elements/{}", e.ordinal),
        RunningOwner::Heading(i) => format!("/headingStyles/{i}/{slot}/elements/{}", e.ordinal),
        RunningOwner::Template(path) if path.contains("/elements/") => path.to_string(),
        RunningOwner::Template(path) => format!("{path}/elements/{}", e.ordinal),
    };
    let design = sheet.book.styles().settings.pointer(&path);
    let family = design.and_then(|v| v["fontFamily"].as_str()).filter(|f| !f.is_empty());
    let items = &sheet.page.decorations[e.decorations.clone()];
    let mut list = vec![];
    match e.kind {
        RunningKind::Text => {
            let lines: Vec<_> =
                items.iter().filter_map(|d| if let Decoration::Text(l) = d { Some(l) } else { None }).collect();
            // The initial has a box of its own, after the text.
            let (letter, lines) = lines.split_at(usize::from(e.initial.is_some() && !lines.is_empty()));
            let mut out = Record::default();
            text_as(&mut out, sheet, e.bounds, lines, e.clip, Transform::IDENTITY, family);
            let panel = e.panel.as_deref().or(under);
            out.some("box", panel.map(|p| ink::frame(p, Transform::IDENTITY)));
            if slot != "decoration" {
                cut(&mut out, slot, e.source.element().map(AsRef::as_ref), e.cut.as_deref());
            }
            list.push(out);
            if let Some(area) = e.initial {
                let mut out = Record::default();
                text_as(&mut out, sheet, area, letter, false, Transform::IDENTITY, family);
                out.0.shift_remove("direction");
                out.flag("dropCap", true);
                list.push(out);
            }
        }
        RunningKind::Rule => {
            let color = items.iter().find_map(|d| if let Decoration::Fill(_, c) = d { Some(*c) } else { None });
            list.push(rule(e.bounds, color.unwrap_or(Color::CLEAR)));
        }
        RunningKind::Image => list.extend(
            items
                .iter()
                .filter_map(|d| if let Decoration::Image(i) = d { Some(image(sheet, i, i.bounds)) } else { None }),
        ),
        RunningKind::Drawing => {
            let shapes = items.iter().filter_map(|d| if let Decoration::Drawing(s) = d { Some(s) } else { None });
            list.extend(shapes.map(|s| match &e.markers {
                Some(marks) => ink::connector(s, marks, e.bounds),
                None => drawing(s, e.bounds, Transform::IDENTITY),
            }));
        }
        RunningKind::Box => {
            if let Some(panel) = &e.panel {
                list.extend(ink::surface(e.bounds, panel, Transform::IDENTITY));
            }
        }
    }
    let content = design.and_then(|v| v[if e.kind == RunningKind::Image { "resourceId" } else { "content" }].as_str());
    if let Some((text, out)) = content.zip(list.first_mut()) {
        match e.kind {
            RunningKind::Text => {
                let line = sheet.page.decorations[e.decorations.clone()].iter();
                let line = line.filter_map(|d| if let Decoration::Text(l) = d { Some(l) } else { None }).next();
                letters(out, sheet, design.unwrap_or(&serde_json::Value::Null), line);
                if !front(out, sheet.book, text) {
                    fenced(out, sheet, e, text, design.is_some_and(|v| v["inlineMarks"] == true));
                }
            }
            RunningKind::Image => {
                out.some("attr", attribute(text).filter(|key| fence(sheet, e, key).is_some()));
            }
            _ => (),
        }
    }
    let finish = |mut out: Record| {
        // The pictures of a running head are repeated on each page, and are
        // not read aloud.
        if slot != "decoration" {
            out.0.shift_remove("altText");
            out.0.shift_remove("altIsLabel");
        }
        let id = e.source.element().map(AsRef::as_ref);
        let letter = out.0.shift_remove("dropCap").is_some();
        out.some("elementId", id.map(|id| if letter { format!("{id}-dropcap") } else { id.to_owned() }));
        // The lines of a ruled frame are no elements of the template.
        if !path.contains("/rules/elements/") && !letter {
            out.set("configPath", path.clone());
        }
        out.some("href", e.href.as_deref());
        out.some("compositing", e.effect.as_deref().map(|m| ink::mixed(m, e.bounds)));
        out.flag("over", matches!(e.source, DecorationSource::Template { over: true, .. }));
        out.into()
    };
    list.into_iter().map(finish).collect()
}

/// The attribute that a template prints on its own.
fn attribute(template: &str) -> Option<&str> {
    let key = template.trim().strip_prefix("{attr.")?.strip_suffix('}')?;
    let named = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    (key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && key.chars().all(named)).then_some(key)
}

/// A field of the front matter leads back to its value.
fn front(out: &mut Record, book: &Snapshot, template: &str) -> bool {
    let name = template.trim().strip_prefix('{').and_then(|c| c.strip_suffix('}'));
    let Some(name) = name.filter(|n| matches!(*n, "title" | "subtitle" | "author" | "publishDate")) else {
        return false;
    };
    let Some((first, span)) = book.chapter(0).and_then(|c| Some((c, c.front.fields.get(name)?))) else { return false };
    let (start, end) = (span.start.utf16, span.end.utf16);
    out.set("sourceStart", start).set("sourceEnd", end);
    let front = crate::article::Front::new(book.document(), Some(first), &book.styles().locale);
    let value = front.text(name);
    if start < end && value.utf16_len() == end - start {
        out.set("sourceText", &*value).set("sourceMap", (start..end).collect::<Vec<_>>());
    }
    true
}

/// The value of an attribute on the fence of a page, or on that of the
/// module that an element of its decoration belongs to, and its place.
fn fence<'a>(sheet: Sheet<'a>, e: &RunningElement, key: &str) -> Option<(&'a str, Option<SourceRange>)> {
    let page = sheet.page.composed.as_deref()?;
    let owner = || {
        let template = page.backdrop.as_ref()?.template.settings();
        let own = |m: &&serde_json::Value| {
            let at = |key: &str| m["decoration"][key].as_u64().map(|n| n as usize);
            at("start").zip(at("end")).is_some_and(|(a, b)| (a..b).contains(&e.ordinal))
        };
        page.module(template["modules"].as_array()?.iter().find(own)?["name"].as_str()?)
    };
    let module = if matches!(e.source, DecorationSource::Template { .. }) { owner() } else { None };
    if let Some((m, value)) = module.and_then(|m| Some((m, m.attrs.get(key)?))) {
        return Some((value, sheet.book.module_attribute(sheet.page.index, &m.name, key)));
    }
    Some((page.attrs.get(key)?, sheet.book.page_attribute(sheet.page.index, key)))
}

fn fenced(out: &mut Record, sheet: Sheet<'_>, e: &RunningElement, template: &str, marked: bool) {
    let Some(key) = attribute(template) else { return };
    let Some((value, Some(span))) = fence(sheet, e, key) else { return };
    let (start, end) = (span.start.utf16, span.end.utf16);
    out.set("attr", key).set("sourceStart", start).set("sourceEnd", end);
    // The marks of a text are not printed.
    let written = !marked || crate::markup::design_text(value).value.as_ref() == value;
    if written && start < end && value.utf16_len() == end - start {
        out.set("sourceText", value).set("sourceMap", (start..end).collect::<Vec<_>>());
    }
}

fn drawing(shapes: &[crate::Shape], bounds: Rect, axes: Transform) -> Record {
    if let [shape] = shapes { ink::path(shape, axes) } else { ink::group(shapes, bounds) }
}

pub(super) fn rule(bounds: Rect, color: Color) -> Record {
    let mut out = Record::default();
    let flat = bounds.width >= bounds.height;
    out.set("kind", "rule").set("bbox", rect(bounds)).set("color", hex(color));
    out.set("thicknessPx", if flat { bounds.height } else { bounds.width });
    out.set("direction", if flat { "horizontal" } else { "vertical" });
    out
}

fn image(sheet: Sheet<'_>, i: &Image, bounds: Rect) -> Record {
    let mut out = Record::default();
    out.set("kind", "image").set("bbox", rect(bounds));
    out.set("fileId", i.file.as_deref().unwrap_or_default());
    let spec = sheet.book.document().resource(&i.id).map(|r| r.metadata());
    out.some("pdfFileId", spec.and_then(|s| s["svg"]["pdfFileId"].as_str()));
    let vector = spec.map(|s| s["kind"] == "svg");
    let vector = vector.unwrap_or_else(|| i.file.as_deref().is_some_and(|f| f.ends_with(".svg")));
    out.set("imageKind", if vector { "svg" } else { "bitmap" });
    if !i.decorative && !i.alt.trim().is_empty() {
        out.set("altText", i.alt.trim());
        let named = spec
            .is_some_and(|s| ["altText", "alt"].iter().any(|k| s[*k].as_str().is_some_and(|s| !s.trim().is_empty())));
        out.flag("altIsLabel", !named);
    }
    // Slices bring the part of the picture that each one shows.
    out.some("crop", i.crop.filter(|_| i.slices.is_none()).map(rect));
    out.some("tint", i.tint.map(hex));
    if let Some(slices) = &i.slices {
        let at = i.bounds.origin();
        let whole = Rect::new(0., 0., 1., 1.);
        let piece = |p: &Image| json!({"src":rect(p.crop.unwrap_or(whole)),"dst":rect(p.bounds.translate(at))});
        out.set("slices", slices.pieces.iter().map(piece).collect::<Vec<_>>());
        if let Some((axis, insets, room)) = clamped(i, sheet.book.styles().page.dpi) {
            let clamped = json!({"axis":axis.code(),"insetsMm":insets,"availableMm":room,"resourceId":i.id.as_ref()});
            out.set("sliceClamped", clamped);
        }
    }
    out
}

/// Words of one look in a line of a design.
struct Piece<'a> {
    run: &'a crate::GlyphRun,
    text: std::ops::Range<usize>,
    font: String,
    color: String,
    /// How far they stand from the baseline.
    shift: Option<f64>,
    width: f64,
}

impl Piece<'_> {
    fn follows(&self, run: &crate::GlyphRun, font: &str, color: &str, shift: Option<f64>) -> bool {
        self.text.end == run.text.start
            && self.run.level == run.level
            && (self.run.cell.marks ^ run.cell.marks) & (Cell::UPRIGHT | Cell::SIDEWAYS) == 0
            && self.run.chip.is_none()
            && run.chip.is_none()
            && self.font == font
            && self.color == color
            && self.shift == shift
    }
}

/// Lines of a design, each on its own row, from the start of their box.
pub(super) fn text(
    out: &mut Record,
    sheet: Sheet<'_>,
    bounds: Rect,
    lines: &[&PlacedLine],
    clip: bool,
    axes: Transform,
) {
    text_as(out, sheet, bounds, lines, clip, axes, None);
}

// Running text can request a face supplied later by the publication
// host. Keep it on the slot and the runs that inherited that request.
// The SDK and explicit glyph fallbacks keep the actual measured face.
fn text_as(
    out: &mut Record,
    sheet: Sheet<'_>,
    bounds: Rect,
    lines: &[&PlacedLine],
    clip: bool,
    axes: Transform,
    family: Option<&str>,
) {
    let font_of = |run: &crate::GlyphRun| {
        family
            .and_then(|name| super::block::requested_face(sheet.book, run, name))
            .unwrap_or_else(|| face(sheet.book, run))
    };
    let whole = bounds;
    let bounds = axes.bounds(bounds);
    out.set("kind", "text").set("bbox", rect(bounds)).set("clip", clip);
    // The look of the element, or else that of its first word.
    let first = lines.iter().flat_map(|l| l.line.runs.iter()).min_by_key(|r| r.text.start);
    if let Some(run) = first.filter(|_| !out.0.contains_key("fontString")) {
        out.set("fontString", font_of(run)).set("color", hex(run.color));
    }
    let own = |out: &Record, key: &str| out.0.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
    let look = (own(out, "fontString"), own(out, "color"));
    // Letters that join take no space between them.
    let joins = |l: &PlacedLine| joining_script_in(&l.line.text.encode_utf16().collect::<Vec<_>>());
    if lines.iter().any(|l| joins(l)) {
        out.0.shift_remove("letterSpacingPx");
    } else {
        out.some("letterSpacingPx", lines.iter().map(|l| l.line.letter_spacing).find(|n| *n != 0.));
    }
    let fonts = sheet.book.fonts();
    let rows = lines.iter().map(|l| {
        let line = &l.line;
        let line_ = line;
        let width = if line.space_ratio.is_some() { line.advance } else { line.natural };
        let area = axes.bounds(l.bounds);
        let baseline = if line.writing.vertical() && axes == Transform::IDENTITY {
            bounds.right() - area.right() + l.exchange_baseline(fonts)
        } else if line.writing.vertical() {
            area.y + l.exchange_baseline(fonts)
        } else {
            // A level frame of a vertical page is moved, not turned.
            area.y + (l.baseline() - l.bounds.y)
        };
        let mut row = Record::default();
        // A line can start further along than its box. On the axes of a page
        // that runs from right to left it starts from the other side.
        let inset = if line.writing.vertical() { l.bounds.y - whole.y } else { l.bounds.x - whole.x };
        let offset = inset + line.alignment;
        let offset = if axes.0[0] < 0. && !line.writing.vertical() { whole.width - offset - width } else { offset };
        row.set("text", l.text()).set("xOffset", offset).set("baselineY", baseline).set("width", width);
        // Words of one look and embedding level share a run. Keep
        // stretched spaces, positioned cells and chips separate.
        let stretched = line.space_ratio.is_some();
        let turned = line.rtl || line.runs.iter().any(|r| r.rtl());
        let mut runs: Vec<_> = line.runs.iter().collect();
        runs.sort_by_key(|r| r.text.start);
        let mut pieces: Vec<Piece<'_>> = vec![];
        for r in runs {
            let (font, color) = (font_of(r), hex(r.color));
            let shift = segment::shifted(line, r, false);
            match pieces.last_mut() {
                Some(p) if !stretched && !line.cells && p.follows(r, &font, &color, shift) => {
                    p.text.end = r.text.end;
                    p.width += r.advance;
                }
                _ => pieces.push(Piece { run: r, text: r.text.clone(), font, color, shift, width: r.advance }),
            }
        }
        let spaces = line.text.trim_end().chars().filter(|c| matches!(c, ' ' | '\u{a0}')).count();
        if stretched && spaces > 0 {
            row.set("wordSpacingPx", (line.advance - line.natural) / spaces as f64);
        }
        if turned {
            row.some("order", segment::paint_order(pieces.len(), axes.0[0] < 0., |i| pieces[i].run.start));
        }
        if pieces.len() > 1
            || pieces.iter().any(|p| {
                p.shift.is_some()
                    || p.run.rtl()
                    || p.run.chip.is_some()
                    || p.run.cell.has(
                        Cell::PLACED
                            | Cell::STRETCHED
                            | Cell::COMBINED
                            | Cell::SHIFTED
                            | Cell::UPRIGHT
                            | Cell::SIDEWAYS,
                    )
                    || (&p.font, &p.color) != (&look.0, &look.1)
            })
        {
            let piece = |p: Piece<'_>| {
                let mut out = Record::default();
                out.set("text", &line.text[p.text]).set("fontString", p.font).set("width", p.width);
                out.some("color", Some(p.color).filter(|c| *c != look.1)).some("baselineShift", p.shift);
                out.flag("rtl", p.run.rtl());
                if let Some(chip) = &p.run.chip {
                    out.set("chip", super::chip::label(sheet, chip, Some(p.run.color)));
                } else {
                    super::cell::ink(&mut out, p.run);
                    if p.run.cell.has(Cell::UPRIGHT | Cell::SIDEWAYS) {
                        out.set("orientation", if p.run.cell.has(Cell::UPRIGHT) { "upright" } else { "sideways" });
                    }
                }
                Value::from(out)
            };
            row.set("runs", pieces.into_iter().map(piece).collect::<Vec<_>>());
        }
        // A single word of a joining script that is wider than its line.
        row.flag("wordOverflow", line_.word_overflow && !line_.number_overflow);
        row.some("wordDivided", line::divided(line_));
        Value::from(row)
    });
    out.set("lines", rows.collect::<Vec<_>>());
    let down = !lines.is_empty() && lines.iter().all(|l| l.line.writing.vertical());
    if lines.iter().any(|l| l.line.rtl) || down && sheet.book.styles().body.rtl {
        out.set("direction", "rtl");
    }
    // A column of vertical text on a page that is read across.
    if axes == Transform::IDENTITY && lines.iter().any(|l| l.line.writing.vertical()) {
        out.set("vertical", vertical(sheet.book, lines));
    }
}

/// How columns of text are painted on a page that is read across.
pub(super) fn vertical(book: &crate::Snapshot, lines: &[&PlacedLine]) -> Value {
    let mut centres = crate::tree::value::Map::default();
    for run in lines.iter().flat_map(|l| l.line.runs.iter()) {
        if let Some(font) = book.fonts().get(run.font) {
            centres.insert(font.descriptor().family.to_string(), book.fonts().family_center(run.font).into());
        }
    }
    let cjk = &book.styles().settings["cjk"];
    json!({"region":&cjk["region"],"uprightDigits":&cjk["uprightDigits"],"centralBaselines":centres})
}

/// The look of an element whose words do not tell it.
fn look(out: &mut Record, book: &Snapshot, base: Option<&TextStyle>) {
    if let Some(t) = base {
        out.set("fontString", styled(book, t, t.weight, t.italic, t.size)).set("color", hex(t.color));
        out.some("letterSpacingPx", Some(t.tracking).filter(|n| *n != 0.));
    }
}

/// An icon that the engine draws beside the words of a box.
fn icon(e: &HeadingElement) -> bool {
    matches!(&*e.id, "icon" | "marker" | "marker-rule" | "label-icon")
}

/// The blocks of a design, each with the place of its element in the list.
///
/// `written` are the elements as the book writes them, and `attrs` are the
/// attributes that they can name.
fn designed(
    sheet: Sheet<'_>,
    list: &[HeadingElement],
    lines: &[PlacedLine],
    title: bool,
    (written, attrs): (&[serde_json::Value], Option<&Attributes>),
) -> Vec<(Value, usize)> {
    let axes = sheet.axes;
    let mut out = vec![];
    for (at, e) in list.iter().enumerate() {
        let bounds = axes.bounds(e.bounds);
        let design = written.iter().find(|d| d["id"] == *e.id).unwrap_or(&serde_json::Value::Null);
        let drawn = icon(e) && design.is_null();
        let parts = match &e.content {
            HeadingContent::Text { origin, lines: range, panel, cut: lost, clip, .. } => {
                let mut out = Record::default();
                let lines = &lines[range.clone()];
                look(&mut out, sheet.book, e.base.as_deref());
                text(&mut out, sheet, e.bounds, &lines.iter().collect::<Vec<_>>(), *clip, axes);
                out.some("box", panel.as_deref().map(|p| ink::frame(p, axes)));
                letters(&mut out, sheet, design, lines.first());
                cut(&mut out, "heading", Some(&e.id), lost.as_deref().filter(|_| title));
                // An initial has no direction of its own.
                if *origin == HeadingText::Initial {
                    out.0.shift_remove("direction");
                }
                if drawn {
                    out.0.shift_remove("direction");
                    out.flag("artifact", &*e.id == "label-icon");
                }
                vec![out]
            }
            HeadingContent::Rule(color) => vec![rule(bounds, *color)],
            HeadingContent::Drawing(shapes) if shapes.is_empty() => vec![],
            HeadingContent::Box(panel) if drawn => vec![ink::ring(bounds, panel)],
            HeadingContent::Box(panel) => ink::surface(e.bounds, panel, axes),
            HeadingContent::Image(i) => {
                let mut out = image(sheet, i, bounds);
                // The picture is turned back on the axes of a vertical page.
                out.flag("upright", title && sheet.page.writing.vertical());
                // A picture that an attribute names.
                let key = design["resourceId"].as_str().and_then(attribute);
                out.some("attr", key.filter(|key| attrs.is_some_and(|a| a.contains_key(*key))));
                vec![out]
            }
            HeadingContent::Drawing(shapes) => vec![drawing(shapes, bounds, axes)],
        };
        out.extend(parts.into_iter().map(|mut out| {
            if !drawn {
                out.set("elementId", e.id.as_ref());
            } else if out.0["kind"] == "path" {
                out.set("drawnIcon", true);
            }
            out.some("href", e.href.as_deref());
            out.some("compositing", e.effect.as_deref().map(|m| ink::mixed(m, bounds)));
            (out.into(), at)
        }));
    }
    out
}

/// The text that a line sets again after itself.
fn first_copy(line: &str) -> &str {
    let copies = |own: &str| line.split(own).all(|rest| matches!(rest, "" | " "));
    line.match_indices(' ').map(|(at, _)| &line[..at]).find(|own| !own.is_empty() && copies(own)).unwrap_or(line)
}

/// The words of a title as a design prints them: in capitals, if so, and with
/// its breaks as lines.
pub(super) fn shown(title: &str, printed: &str) -> String {
    let title = title.replace('\u{2028}', "\n");
    let bare = |s: &str| s.chars().filter(|c| !c.is_whitespace() && !matches!(c, '-' | '\u{ad}')).collect::<String>();
    let whole = bare(printed);
    let own = whole.split('\u{2026}').next().unwrap_or_default();
    if bare(&title).contains(own) {
        return title;
    }
    match crate::paragraph::capitalized(&title) {
        Ok(upper) if bare(&upper).contains(own) => upper,
        _ => title,
    }
}

/// The words of the manuscript that a design prints, and the place of each
/// character. Those that a line leaves out or adds are not looked at. `value`
/// is an attribute that the design prints as it is written, and `titled` tells
/// that the design prints the title of the block.
fn written(
    out: &mut Value,
    book: &Snapshot,
    id: BlockId,
    (printed, value): (&[&str], Option<&str>),
    titled: bool,
    span: SourceRange,
) {
    let bare = |s: &str| {
        let letters = s.chars().filter(|c| !c.is_whitespace() && !matches!(c, '-' | '\u{ad}' | '\u{2026}'));
        let letters: String = letters.collect();
        // Capitals of Greek have no accents.
        let greek = letters.chars().any(|c| matches!(c, '\u{370}'..='\u{3ff}' | '\u{1f00}'..='\u{1fff}'));
        let upper = if greek { crate::paragraph::capitalized(&letters).unwrap_or(letters) } else { letters };
        upper.chars().flat_map(char::to_lowercase).collect::<String>()
    };
    let own: String = printed.iter().map(|l| bare(l)).collect();
    if own.is_empty() {
        return;
    }
    let source = book.document().chapter(id.chapter).and_then(|c| c.source.slice(span.bytes()).ok());
    if let Some(source) = source.filter(|s| bare(s) == own || value == Some(&**s)) {
        out["sourceText"] = source.into();
        out["sourceMap"] = (span.start.utf16..span.end.utf16).collect::<Vec<_>>().into();
        return;
    }
    if !titled {
        return;
    }
    let (Some(whole), Some(title)) = (book.resolved_text(id), book.block(id).map(|b| &b.text)) else { return };
    let (Some(base), words) = (book.source(id), bare(&title.value)) else { return };
    // A reference in an edited title expands to its label. Its extra
    // letters are part of the title, not a number prepended by the book.
    // Read the resolved runs, including their Markdown substitutions.
    if whole.spans.iter().any(|s| matches!(s.role, crate::Inline::Reference(_)))
        && !whole.value.ends_with(title.value.as_ref())
    {
        let added = whole.spans.iter().take_while(|s| s.replacement.as_ref().is_some_and(|r| r.is_empty()));
        let prefix = added.last().map_or(0, |span| span.range.end);
        let start = crate::source::byte_of(&whole.value, prefix).unwrap_or(0);
        let words = &whole.value[start..];
        let numbered = prefix > 0 && bare(&whole.value) == own;
        if numbered || bare(words) == own {
            let from = if numbered { 0 } else { prefix };
            let origin = Some(line::Made::Part(span.start.utf16));
            let mut map = line::Words::expanded(whole).map(from, base.start.utf16, origin);
            if numbered && let Some(&first) = map.get(prefix) {
                map[..prefix].fill(first);
                out["sourcePrefixLen"] = prefix.into();
            }
            out["sourceMap"] = map.into();
            out["sourceText"] = if numbered { whole.value.as_ref() } else { words }.into();
            return;
        }
    }
    // A short title can also be some letters of another word.
    let mut edges = vec![0];
    for word in printed.iter().flat_map(|l| l.split_whitespace()) {
        let last = edges.last().copied().unwrap_or(0);
        edges.push(last + bare(word).len());
    }
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphabetic());
    let edge =
        |at: usize| edges.contains(&at) || !letter(own[..at].chars().next_back()) || !letter(own[at..].chars().next());
    let place = own.match_indices(&words).map(|(at, _)| at).find(|&at| edge(at) && edge(at + words.len()));
    // The capital that opens the text is painted apart.
    if words.is_empty() || !(place.is_some() || words.ends_with(&own) || words.starts_with(&own)) {
        return;
    }
    let prefix = whole.units().saturating_sub(title.units());
    // The number of the title, and the first letter after it.
    let at = place.unwrap_or(0);
    let opening = own[at..].chars().next().map_or(own.len(), |c| at + c.len_utf8());
    let numbered = prefix > 0 && bare(&whole.value).starts_with(&own[..opening]) && !own.starts_with(&words);
    let origin = Some(line::Made::Part(span.start.utf16));
    // What the design writes around the title stands at the ends of it.
    let shown = printed.concat();
    // The lines of a title that wraps have no spaces between them.
    let ink = |s: &str| s.chars().filter(|c| !c.is_whitespace() && !matches!(c, '-' | '\u{ad}')).collect::<String>();
    let ends = || shown.char_indices().map(|(i, _)| i).chain([shown.len()]);
    let around = place.and_then(|at| {
        let from = ends().rfind(|&i| bare(&shown[..i]).len() == at)?;
        let to = ends().find(|&i| bare(&shown[..i]).len() == at + words.len())?;
        let own = ink(&shown[from..to]);
        let upper = || crate::paragraph::capitalized(&title.value).ok().filter(|t| t.utf16_len() == title.units());
        let words =
            if own == ink(&title.value) { title.value.to_string() } else { upper().filter(|t| own == ink(t))? };
        Some((from, to, words))
    });
    if let Some((from, to, words)) = around.filter(|_| !numbered && own != words) {
        let units = |s: &str| s.utf16_len();
        // The title can end where a line does, with no space painted there.
        let broken = |at: usize| {
            let mut line = 0;
            let ends = printed.iter().any(|l| {
                line += l.len();
                line == at
            });
            ends && (1..shown.len()).contains(&at) && !shown[..at].ends_with(char::is_whitespace)
        };
        let space = |at| if broken(at) { " " } else { "" };
        let (head, tail) = ([&shown[..from], space(from)].concat(), [space(to), &shown[to..]].concat());
        let (before, after) = (units(&head), units(&tail));
        let mut map = vec![span.start.utf16; before];
        map.extend(line::Words::new(Some(title)).map(0, base.start.utf16, origin));
        map.resize(map.len() + after, span.end.utf16);
        let shown = [head, words, tail].concat();
        out["sourceMap"] = map.into();
        out["sourceText"] = shown.into();
        if before > 0 {
            out["sourcePrefixLen"] = before.into();
        }
        return;
    }
    let (text, prefix) = if numbered { (whole, prefix) } else { (title, 0) };
    let mut map = line::Words::new(Some(text)).map(0, base.start.utf16, origin);
    // The number leads to the first letter of the title.
    if let Some(&first) = map.get(prefix) {
        map[..prefix].fill(first);
    }
    out["sourceMap"] = map.into();
    out["sourceText"] = text.value.as_ref().into();
    if prefix > 0 {
        out["sourcePrefixLen"] = prefix.into();
    }
}

/// The design of a part in a list of contents.
pub(super) fn contents(sheet: Sheet<'_>, f: &Fragment) -> Option<Value> {
    let design = f.contents_design()?;
    let axes = f.transform.then(sheet.axes);
    let blocks = design.elements.iter().flat_map(|e| pieces(sheet, e, &design.lines, axes));
    let blocks: Vec<_> = blocks.map(Value::from).collect();
    Some(json!({"bbox":rect(axes.bounds(f.bounds)),"blocks":blocks}))
}

/// What an element of the design of a part draws.
fn pieces(sheet: Sheet<'_>, e: &PartElement, set: &[PlacedLine], axes: Transform) -> Vec<Record> {
    let bounds = axes.bounds(e.bounds);
    let mut list = match &e.content {
        PartContent::Text { lines, cut: lost, clip, .. } => {
            let mut out = Record::default();
            look(&mut out, sheet.book, e.base.as_deref());
            text(&mut out, sheet, e.bounds, &set[lines.clone()].iter().collect::<Vec<_>>(), *clip, axes);
            out.some("box", e.panel.as_deref().map(|p| ink::frame(p, axes)));
            cut(&mut out, "part", e.id.as_deref(), lost.as_deref());
            vec![out]
        }
        PartContent::Box(color) => ink::surface(e.bounds, &BoxPaint::solid(*color), axes),
        PartContent::Panel(paint) => ink::surface(e.bounds, paint, axes),
        PartContent::Drawing(shapes) => vec![drawing(shapes, bounds, axes)],
        PartContent::Rule(color) => vec![rule(bounds, *color)],
        PartContent::Image(i) => vec![image(sheet, i, axes.bounds(i.bounds))],
    };
    for out in &mut list {
        out.some("elementId", e.id.as_deref()).some("href", e.href.as_deref());
        out.some("compositing", e.effect.as_deref().map(|m| ink::mixed(m, bounds)));
    }
    list
}

/// The design of the page that opens a part, or of its back.
pub(super) fn part(sheet: Sheet<'_>) -> Option<Value> {
    let page = sheet.page;
    if let Some((elements, lines)) = page.part_back.as_deref() {
        let blocks = elements.iter().flat_map(|e| pieces(sheet, e, lines, sheet.axes));
        return Some(
            json!({"bbox":rect(sheet.axes.bounds(page.trim)),"blocks":blocks.map(Value::from).collect::<Vec<_>>()}),
        );
    }
    let band = page.part_band.as_deref()?;
    let f = &page.fragments[band.fragment];
    let span = page.part_opener().and_then(|_| sheet.book.part_title_source(page.index));
    let title = page.part_opener().map_or("", |p| p.title.as_ref());
    let element = |e: &PartElement| {
        let mut list = pieces(sheet, e, &f.lines, sheet.axes);
        if let (PartContent::Text { lines, .. }, Some(out)) = (&e.content, list.first_mut()) {
            let lines: Vec<_> = f.lines[lines.clone()].iter().map(|l| l.text()).collect();
            if let Some(name) = e.metadata {
                front(out, sheet.book, &format!("{{{name}}}"));
            } else if let Some(span) = span {
                titled(out, title, &lines, span);
            }
        }
        list
    };
    let blocks: Vec<_> = band.elements.iter().flat_map(element).map(Value::from).collect();
    Some(json!({"bbox":rect(sheet.axes.bounds(page.trim)),"blocks":blocks}))
}

/// The outline of the letters of a text, or the dots that they are set in.
fn letters(out: &mut Record, sheet: Sheet<'_>, design: &serde_json::Value, line: Option<&PlacedLine>) {
    let Some(run) = line.filter(|l| !l.line.writing.vertical()).and_then(|l| l.line.runs.first()) else { return };
    let long = |v: &serde_json::Value, or: f64| dim(v, sheet.book.styles().page.dpi, run.size, or);
    let (dots, stroke) = (&design["dotted"], &design["stroke"]);
    if dots.is_object() {
        let positive = |n: f64, or: f64| if n > 0. { n } else { or };
        let size = positive(long(&dots["size"], 0.), 0.05 * run.size);
        let step = long(&dots["spacing"], 0.1 * run.size);
        let step = if step > 0. { step.max(size) } else { 0.1 * run.size };
        out.set("dotted", json!({"spacingPx":step,"sizePx":size}));
    }
    let width = long(&stroke["width"], 0.);
    if width > 0. {
        let mut line = Record::default();
        let ink = if stroke["color"].is_null() { &design["color"] } else { &stroke["color"] };
        let color = ink["hex"].as_str().or_else(|| ink.as_str()).map_or_else(|| hex(run.color), str::to_owned);
        line.set("widthPx", width).set("color", color).flag("hollow", stroke["hollow"] == true);
        out.set("stroke", Value::from(line));
    }
}

/// The title of a part and what its design writes before it, with the place
/// of each character.
fn titled(out: &mut Record, title: &str, printed: &[&str], span: SourceRange) {
    let bare = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let whole = printed.concat();
    // A break is written with the spaces around it.
    let units = |s: &str| s.utf16_len();
    let (mut lines, mut map, mut at) = (String::new(), vec![], span.start.utf16);
    let rows: Vec<_> = title.split(r"\\").collect();
    for (n, row) in rows.iter().enumerate() {
        let from = if n == 0 { row } else { row.trim_start_matches([' ', '\t']) };
        let last = n + 1 == rows.len();
        let text = if last { from } else { from.trim_end_matches([' ', '\t']) };
        let first = at + units(row) - units(from);
        lines.push_str(text);
        map.extend(first..first + units(text));
        if !last {
            lines.push('\n');
            map.push(first + units(text));
        }
        at += units(row) + 2;
    }
    if title.is_empty() && whole.is_empty() {
        out.set("sourceStart", span.start.utf16).set("sourceEnd", span.end.utf16);
        out.set("sourceText", "").set("sourceMap", Vec::<usize>::new());
        return;
    }
    let title = shown(&lines, &whole);
    let own = bare(&whole);
    let Some(before) = own.strip_suffix(&*bare(&title)).filter(|_| !title.is_empty()) else { return };
    // The number stands before the title with a space of its own.
    let mut left = before.chars().count();
    let mut prefix = String::new();
    for c in whole.chars() {
        if left == 0 && !c.is_whitespace() {
            break;
        }
        left -= usize::from(!c.is_whitespace());
        prefix.push(c);
    }
    let before = units(&prefix);
    let text = prefix + &title;
    out.set("sourceStart", span.start.utf16).set("sourceEnd", span.end.utf16);
    out.set("sourceMap", vec![span.start.utf16; before].into_iter().chain(map).collect::<Vec<_>>());
    out.set("sourceText", text);
    if before > 0 {
        out.set("sourcePrefixLen", before);
    }
}

/// The elements that the design of a title was written with.
fn authored<'a>(book: &'a Snapshot, title: BlockId, band: &HeadingBand) -> &'a [serde_json::Value] {
    let settings = &book.styles().settings;
    let find = |list: &'a serde_json::Value, key: &str, value: serde_json::Value| {
        list.as_array()?.iter().find(|v| v[key] == value)
    };
    let level = || match book.block(title)?.kind {
        crate::BlockKind::Heading(n) => find(&settings["headings"]["levels"], "level", n.into()),
        _ => None,
    };
    let named = band.style.as_deref().and_then(|id| find(&settings["headingStyles"], "id", id.into()));
    let design = named.filter(|v| v["advancedDesign"].is_object()).or_else(level);
    let elements = design.and_then(|v| v["advancedDesign"]["slot"]["elements"].as_array());
    elements.map_or(&[], Vec::as_slice)
}

pub(super) fn heading(sheet: Sheet<'_>, at: usize, f: &Fragment, band: &HeadingBand) -> Value {
    let attrs = sheet.book.block(f.block).map(|b| &b.attrs);
    let mut blocks = designed(sheet, &band.elements, &f.lines, true, (authored(sheet.book, f.block, band), attrs));
    let place = crate::vdt::Location { page: sheet.page.index, fragment: at };
    // A number that stands for the title is at the start of it.
    let counter =
        matches!(f.role, crate::vdt::Role::Heading(level) if super::block::numeral(sheet.book, f.block, level));
    let counter = sheet.book.source(f.block).filter(|_| counter).map(|s| s.start.utf16);
    for (block, i) in &mut blocks {
        let element = &band.elements[*i];
        let HeadingContent::Text { lines, origin, .. } = &element.content else { continue };
        let Some(span) = sheet.book.heading_element_source(place, *i) else { continue };
        if let Some(at) = counter.filter(|_| !matches!(origin, HeadingText::Attribute { .. })) {
            block["sourceStart"] = at.into();
            block["sourceEnd"] = at.into();
            continue;
        }
        // The number stands for a title that is not printed.
        let unprinted = matches!(origin, HeadingText::Title) && span.start == span.end;
        let span = sheet.book.source(f.block).filter(|_| unprinted).map_or(span, |s| SourceRange { end: s.start, ..s });
        block["sourceStart"] = span.start.utf16.into();
        block["sourceEnd"] = span.end.utf16.into();
        // A number leads to the line of the title, and to none of its letters.
        if unprinted || matches!(origin, HeadingText::Generated) && element.metadata.is_none() {
            continue;
        }
        let mut value = None;
        if let HeadingText::Attribute { key, marked } = origin {
            block["attr"] = key.as_ref().into();
            value = attrs.filter(|_| !marked).and_then(|a| a.get(key.as_ref())).map(String::as_str);
        }
        let mut text: Vec<_> = f.lines[lines.clone()].iter().map(|l| l.text()).collect();
        let own = authored(sheet.book, f.block, band).iter().find(|e| e["id"] == *element.id);
        if let ([line], true) = (&mut text[..], own.is_some_and(|e| e["repeat"].is_object())) {
            *line = first_copy(line);
        }
        let titled = matches!(origin, HeadingText::Title | HeadingText::Composite);
        written(block, sheet.book, f.block, (&text, value), titled, span);
        if matches!(origin, HeadingText::Title)
            && let Some(title) = block["sourceText"].as_str()
        {
            block["sourceText"] = shown(title, &text.concat()).into();
        }
    }
    // The letter that opens a text is listed after it.
    for n in 1..blocks.len() {
        let (letter, text) = (blocks[n - 1].1, blocks[n].1);
        let content = &band.elements[letter].content;
        if text == letter + 1 && matches!(content, HeadingContent::Text { origin: HeadingText::Initial, .. }) {
            blocks.swap(n - 1, n);
        }
    }
    let blocks: Vec<_> = blocks.into_iter().map(|(b, _)| b).collect();
    json!({"bbox":rect(sheet.axes.bounds(band.bounds)),"blocks":blocks})
}

/// Everything that a box draws around its text.
pub(super) fn boxed(sheet: Sheet<'_>, f: &Fragment, c: &Callout) -> Value {
    let axes = sheet.axes;
    let mut blocks: Vec<Value> = vec![];
    let mut put = |list: Vec<Record>| blocks.extend(list.into_iter().map(Value::from));
    if ink::seen(&c.paint) {
        put(ink::surface(c.backing, &c.paint, axes));
    }
    if let Some((r, paint)) = &c.stripe {
        put(ink::surface(*r, paint, axes));
    }
    for (r, color) in c.highlights.iter() {
        put(ink::surface(*r, &BoxPaint::solid(*color), axes));
    }
    let attrs = sheet.book.block(f.block).map(|b| &b.attrs);
    // An icon is painted over the title and the tab.
    let art = c.art.as_deref();
    let styles = sheet.book.styles().settings["calloutStyles"].as_array();
    let style = styles.and_then(|l| l.iter().find(|v| v["id"] == *c.style));
    let own = style.and_then(|v| v["design"]["slot"]["elements"].as_array()).map_or(&[][..], Vec::as_slice);
    let engine = |e: &HeadingElement| icon(e) && own.iter().all(|d| d["id"] != *e.id);
    let (drawn, design) =
        art.map_or_else(Default::default, |a| a.elements.iter().cloned().partition::<Vec<_>, _>(engine));
    let art = |list: &[HeadingElement]| art.map_or(vec![], |a| designed(sheet, list, &a.lines, false, (own, attrs)));
    blocks.extend(art(&design).into_iter().map(|(b, _)| b));
    let authored = |key: &str| attrs.is_some_and(|b| b.contains_key(key));
    // The title of the answers is generated, and it opens them as a title does.
    let solutions = sheet
        .book
        .block(f.block)
        .is_some_and(|b| matches!(&b.kind, crate::BlockKind::Directive(name) if name.as_ref() == "solutions"))
        || &*c.style == "__postext-ex-exercise-solution-list";
    let mut words = |lines: &[&PlacedLine], role: LineRole, source: Option<&Text>| {
        let Some(first) = lines.first() else { return };
        let bounds = lines.iter().fold(first.bounds, |r, l| r.union(l.bounds));
        // An indent moves the start of the box.
        let across = if first.line.writing.vertical() {
            Rect { height: c.body.bottom() - bounds.y, ..bounds }
        } else if first.line.rtl {
            Rect { x: c.body.x, width: c.body.width, ..bounds }
        } else {
            Rect { width: c.body.right() - bounds.x, ..bounds }
        };
        let mut out = Record::default();
        let place = if role == LineRole::CalloutLabel { bounds } else { across };
        text(&mut out, sheet, place, lines, false, axes);
        let span = sheet.book.callout_source(f, role).filter(|_| source.is_some());
        // A title of the style is no text of the manuscript.
        let written = role == LineRole::CalloutTitle && (authored("title") || solutions);
        let (source, span) = (source, span.filter(|_| written));
        if written && source.is_some() {
            out.set("attr", "title");
            let printed = lines.iter().map(|l| l.text()).collect::<String>();
            out.set("sourceText", source.map(|t| shown(&t.value, &printed)));
        }
        if let Some(span) = span {
            out.set("sourceStart", span.start.utf16).set("sourceEnd", span.end.utf16);
            if c.origin(role).is_some_and(|o| o.direct) {
                out.set("sourceMap", (span.start.utf16..span.end.utf16).collect::<Vec<_>>());
            }
        }
        out.flag("artifact", source.is_none());
        blocks.push(out.into());
    };
    let title: Vec<_> = c.header.iter().collect();
    // A style's first title is read even when the manuscript has no
    // attribute for it. Only the repeated title is a running decoration.
    words(&title, LineRole::CalloutTitle, (f.first_line == 0).then_some(&*c.title));
    let onward: Vec<_> = c.onward.iter().collect();
    words(&onward, LineRole::Generated, None);
    if let Some(tab) = &c.label {
        let mut list = vec![];
        if let Some(paint) = &tab.paint {
            list = ink::surface(tab.bounds, paint, axes);
        } else if tab.background.a != 0 {
            list = ink::surface(tab.bounds, &BoxPaint::solid(tab.background), axes);
        }
        let mut out = Record::default();
        text(&mut out, sheet, tab.bounds, &[&tab.line], false, axes);
        list.push(out);
        if let Some((r, color)) = tab.rule {
            list.push(rule(axes.bounds(r), color));
        }
        blocks.extend(list.into_iter().map(Value::from));
    }
    blocks.extend(art(&drawn).into_iter().map(|(b, _)| b));
    blocks.extend(c.column_rules().map(|(r, color)| Value::from(rule(axes.bounds(*r), *color))));
    json!({"bbox":rect(axes.bounds(f.transform.bounds(f.bounds))),"blocks":blocks})
}
