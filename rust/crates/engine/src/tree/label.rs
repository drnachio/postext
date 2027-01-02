//! The words of a figure on its picture, as 1.x keeps them with it.
use super::{Record, Sheet, hex, line, rect, resource, styled};
use crate::tree::value::{Value, json};
use crate::utf16::Utf16 as _;
use crate::{
    Point, Rect, Snapshot, Transform,
    markup::{LabelSite, Text},
    vdt::{Fragment, Image, PictureLabel},
};
use std::ops::Range;

pub(super) fn write(sheet: Sheet<'_>, f: &Fragment, image: &Image) -> Option<Vec<Value>> {
    let labels = image.labels.as_ref()?;
    let book = sheet.book;
    let block = book.block(labels.owner)?;
    let base = book.source(labels.owner)?.start.utf16;
    let authored = &block.figure.as_ref()?.labels;
    let family = family(book, labels.owner);
    let one = |(i, label): (usize, &crate::markup::FigureLabel)| {
        let mut out = Record::default();
        let (text, map) = written(book, labels.owner.chapter, base, &label.text);
        let icons = icons(&label.text);
        out.set("text", text).some("icons", (!icons.is_empty()).then_some(icons));
        match &label.site {
            LabelSite::Anchor(name) => out.set("at", json!({"anchor": name.as_ref()})),
            LabelSite::Point(p) => out.set("at", json!({"x": p.x, "y": p.y})),
        };
        out.some("style", label.style.as_deref());
        if let Some(path) = &label.path {
            out.set("path", path.data.as_ref()).set("pathAlign", path.align.as_ref()).set("pathFit", path.fit.as_ref());
        }
        let source = book.label_source(labels.owner, i)?;
        out.set("sourceStart", source.start.utf16).set("sourceEnd", source.end.utf16);
        out.some("id", family.as_ref().map(|family| id(family, i, label)));
        out.set("sourceMap", map);
        out.some("leader", label.leader);
        if let LabelSite::Anchor(name) = &label.site {
            out.set("anchorRef", format!("{}#{name}", image.id));
        }
        if let Some(at) = placed(sheet, labels.owner, label) {
            out.set("atSource", json!({"start": base + at.start, "end": base + at.end}));
        }
        let drawn = labels.items.iter().find(|l| l.index == i);
        if let Some(l) = drawn {
            let place = l.placement(image.bounds.origin()).then(f.transform).then(sheet.axes);
            out.set("rect", rect(place.bounds(l.extent())));
            out.set("layout", layout(sheet, f, image, l));
        }
        Some(Value::from(out))
    };
    authored.iter().enumerate().map(one).collect()
}

fn id(family: &str, index: usize, label: &crate::markup::FigureLabel) -> String {
    match &label.site {
        LabelSite::Anchor(name) => format!("{family}:label:{name}"),
        LabelSite::Point(_) => format!("{family}:label:@{index}"),
    }
}

/// The name that the label written at `source` has on a composed page.
pub(super) fn named(book: &Snapshot, source: crate::SourceRange) -> Option<String> {
    let owner = book.block_at(crate::Position { chapter: source.chapter, byte: source.start.utf8 })?;
    let mut labels = book.block(owner)?.figure.as_ref()?.labels.iter().enumerate();
    let (i, label) = labels.find(|&(i, _)| book.label_source(owner, i) == Some(source))?;
    Some(id(&family(book, owner)?, i, label))
}

/// The words of a label and where each unit stands. A row ended by two
/// backslashes keeps them, with the spaces around them.
fn written(book: &Snapshot, chapter: usize, base: usize, text: &Text) -> (String, Vec<usize>) {
    let source = book.document().chapter(chapter).map(|c| &c.source);
    let between = |from: usize, to: usize| {
        let at = |unit: usize| source?.at_utf16(base + unit).ok().map(|o| o.utf8);
        source?.slice(at(from)?..at(to)?).ok()
    };
    let (mut out, mut map, mut unit) = (String::with_capacity(text.value.len()), vec![], 0_usize);
    for c in text.value.chars() {
        let around = || Some((text.original(unit.checked_sub(1)?)? + 1, text.original(unit + 1)?));
        let own = around()
            .filter(|_| matches!(c, '\n' | '\u{2028}'))
            .and_then(|(from, to)| Some((from..to, between(from, to)?)));
        if let Some((range, own)) = own.filter(|(_, own)| own.trim() == "\\\\") {
            out.push_str(&own);
            map.extend(range.map(|u| base + u));
        } else {
            out.push(if c == '\n' { '\u{2028}' } else { c });
            map.extend((unit..unit + c.len_utf16()).filter_map(|u| text.original(u)).map(|u| base + u));
        }
        unit += c.len_utf16();
    }
    (out, map)
}

/// Where the inline symbols of a label stand in its words.
fn icons(text: &Text) -> Vec<Value> {
    let icon = |s: &crate::markup::Span| match &s.role {
        crate::Inline::Object(kind, alt) if &**kind == "icon" => {
            Some(json!({"at": s.range.start, "alt": alt.as_ref()}))
        }
        _ => None,
    };
    text.spans.iter().filter_map(icon).collect()
}

/// How the ids of the labels of a figure start on a page with a template:
/// the page, and the slot of the figure or of the frame around it.
fn family(book: &Snapshot, figure: crate::BlockId) -> Option<String> {
    let source = &book.document().chapter(figure.chapter)?.source;
    let chapter = book.chapter(figure.chapter)?;
    let page = chapter.page_sources(source).flatten().find(|p| p.blocks.contains(&figure.index))?;
    let piece = page.pieces.iter().find(|p| p.indices.contains(&figure.index))?;
    let piece = piece.inner.iter().find(|p| p.indices.contains(&figure.index)).unwrap_or(piece);
    Some(format!("cp{}:{}", page.index, piece.slot))
}

/// The value of the attribute that places a label, from the start of the
/// figure in UTF-16 units.
fn placed(sheet: Sheet<'_>, figure: crate::BlockId, label: &crate::markup::FigureLabel) -> Option<Range<usize>> {
    let book = sheet.book;
    let source = book.source_units(figure, label.source.clone())?;
    let words = book.source_units(figure, label.words.clone())?;
    let text = book.document().chapter(source.chapter)?.source.slice(source.bytes()).ok()?;
    // The words can say the same, before the attributes of a line and after
    // those of a fence.
    let skip = words.end.utf8.checked_sub(source.start.utf8)?;
    let line = text.starts_with("::label");
    let from = if line { skip } else { 0 };
    let head = text.get(from..)?;
    let at = from + ["{at=", " at="].iter().filter_map(|key| head.find(key)).min()? + 4;
    let rest = text.get(at..)?;
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''));
    let start = at + usize::from(quote.is_some());
    let end = start + text[start..].find(|c: char| quote.map_or(c == '}' || c.is_whitespace(), |q| c == q))?;
    let units = |byte: usize| label.source.start + text[..byte].utf16_len();
    Some(units(start)..units(end))
}

fn layout(sheet: Sheet<'_>, f: &Fragment, image: &Image, label: &PictureLabel) -> Value {
    let vertical = label.vertical();
    // On a page that is painted through a mirror each label is a reflection.
    let mirrored = sheet.axes.0[0] < 0.;
    let flip = |r: Rect| if mirrored { Rect::new(-r.right(), r.y, r.width, r.height) } else { r };
    // The words of a vertical label run along the first axis of its frame.
    let turned = Transform([0., -1., 1., 0., 0., 0.]);
    let frame = |r: Rect| flip(if vertical { turned.bounds(r) } else { r });
    let place = |p: Point| Point::new(if mirrored { image.bounds.width - p.x } else { p.x }, p.y);
    let mut out = Record::default();
    let at = place(label.at);
    out.set("x", at.x).set("y", at.y);
    let turn = (label.turn + if vertical { 90. } else { 0. }) % 360.;
    if turn != 0. {
        out.set("rotate", if mirrored { -turn } else { turn });
    }
    let own = match (vertical, mirrored) {
        (true, false) => turned,
        (true, true) => turned.then(Transform([-1., 0., 0., 1., 0., 0.])),
        (false, true) => Transform([-1., 0., 0., 1., 0., 0.]),
        (false, false) => Transform::IDENTITY,
    };
    let own = Sheet { axes: own, ..sheet };
    let words = line::Words::new(Some(&label.text));
    let style = &label.face;
    let line = |l: &crate::PlacedLine| {
        let mut out = resource::field(own, f, l, &words, style, 0);
        // The symbol of a row of a key stands in the middle of its column.
        let symbol = l.line.runs.iter().filter(|r| !r.space).min_by_key(|r| r.text.start);
        let inset = symbol.and_then(|r| r.chip.as_ref()).map_or(0., |c| c.left.abs());
        // A label places its rows itself, whatever measure they were set in.
        let mut b = l.bounds;
        if label.legend
            && inset > 0.
            && let Some(first) =
                out["segments"].as_array_mut().and_then(|s| s.iter_mut().find(|s| s["kind"] == "swatch"))
        {
            first["swatch"]["icon"]["insetPx"] = inset.into();
            first["width"] = (first["width"].as_f64().unwrap_or_default() + 2. * inset).into();
            let start = b.x - if l.line.rtl { 0. } else { 2. * inset };
            b = Rect::new(start, b.y, b.width + 2. * inset, b.height);
        }
        out["bbox"] = rect(own.axes.bounds(b));
        if style.text.tracking != 0. {
            out["letterSpacing"] = style.text.tracking.into();
        }
        out
    };
    out.set("lines", label.lines.iter().map(line).collect::<Vec<_>>());
    out.set("box", rect(frame(label.bounds)));
    resource::faces(&mut out, sheet.book, "", style);
    if style.text.italic {
        // Emphasis in slanted words stands upright.
        let t = &style.text;
        out.set("italicFontString", styled(sheet.book, t, t.weight, false, t.size));
        out.set("boldItalicFontString", styled(sheet.book, t, t.bold_weight, false, t.size));
    }
    out.set("color", hex(style.text.color));
    out.some("halo", label.halo.map(|(color, width)| json!({"color": hex(color), "widthPx": width})));
    if let Some((area, paint)) = &label.plate {
        let mut plate = Record::default();
        if paint.fill.a > 0 {
            plate.set("color", hex(paint.fill));
        }
        plate.set("rect", rect(frame(*area)));
        if paint.border > 0. {
            plate.set("border", json!({"color": hex(paint.stroke), "widthPx": paint.border}));
        }
        if paint.radius > 0. {
            plate.set("radiusPx", paint.radius);
        }
        out.set("background", plate);
    }
    out.flag("legend", label.legend);
    if label.scale < 1. - 1e-6 {
        out.set("scale", label.scale);
    }
    out.flag("overflow", label.overflow).some("styleId", label.style.as_deref());
    if label.lines.iter().any(|l| l.line.rtl) {
        out.set("direction", "rtl");
    }
    if vertical {
        let lines: Vec<_> = label.lines.iter().collect();
        out.set("vertical", super::slot::vertical(sheet.book, &lines));
        out.flag("mirrored", mirrored);
    }
    if let Some(leader) = &label.line {
        let to = place(leader.to);
        let mut stroke = json!({"color": hex(leader.color), "widthPx": leader.width});
        if leader.dash.iter().any(|d| *d > 0.) {
            stroke["dash"] = json!(leader.dash.as_slice());
        }
        let mut line = Record::default();
        line.set("x", to.x).set("y", to.y).set("routing", if leader.elbow { "elbow" } else { "straight" });
        line.set("stroke", stroke).some("startCap", leader.caps[0]).some("endCap", leader.caps[1]);
        line.set("capSizePx", leader.size);
        if leader.opacity < 1. {
            line.set("opacity", leader.opacity);
        }
        line.set("gapPx", leader.gap);
        out.set("leader", line);
    }
    out.into()
}
