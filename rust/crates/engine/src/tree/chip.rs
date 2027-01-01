use super::{Record, Sheet, block::face, hex, styled};
use crate::tree::value::{Value, json};
use crate::{
    Color, GlyphRun, Line, ParagraphStyle,
    exercises::print::BLANK,
    forms::{Argument, Calculation},
    markup::{Span, Text},
    paragraph::{
        Chip, InlineBoxKind,
        chip::{LabelStyle, pick},
        swatch,
    },
    style::dim,
};
use std::ops::Range;

/// The direction of framed code among words that run to the left. It is
/// composed apart, and 1.x gives it the lowest level of its characters.
pub(super) fn level(text: &Text, range: Range<usize>, style: &ParagraphStyle) -> u8 {
    let units: Vec<u16> = text.value.encode_utf16().collect();
    let (mut classes, mut levels) = (vec![], vec![]);
    let mut work = postext_bidi::WorkBuf::default();
    let base = i8::from(style.rtl);
    postext_bidi::resolve_paragraph(&units, base, &[], style.arabic_numbers, &mut work, &mut classes, &mut levels);
    levels.get(range).and_then(|l| l.iter().min()).map_or(1, |&l| l)
}

/// A box in the line: a label, a sample of colour or a picture. `ink` is the
/// colour of the words around it.
pub(super) fn segment(
    out: &mut Record,
    sheet: Sheet<'_>,
    chip: &Chip,
    ink: Color,
    own: Option<(&Span, &ParagraphStyle)>,
) {
    match chip.kind {
        InlineBoxKind::Label => {
            let own = own.filter(|_| chip.style.as_ref() != "conum");
            let family = own.and_then(|(span, style)| pick(span, style)["fontFamily"].as_str());
            let mut label = label_in(sheet, chip, Some(ink), family);
            if let Some((span, style)) = own {
                // In a text that is bold itself, its letters have no weight of their own.
                let plain = style.text.weight >= 600 && !span.marks.bold && pick(span, style)["bold"] != true;
                for run in label["runs"].as_array_mut().into_iter().flatten().filter(|_| plain) {
                    run.as_object_mut().and_then(|r| r.shift_remove("bold"));
                }
                styled_parts(&mut label, sheet, chip, span, style);
            }
            out.set("kind", "chip").set("chip", label);
        }
        _ => {
            let mut swatch = Record::default();
            if chip.kind == InlineBoxKind::Swatch {
                if chip.background.a != 0 {
                    swatch.set("color", hex(chip.background));
                }
                // The parts that the author gives. A reader knows the rest.
                if let Some(given) = own.map(|(span, style)| swatch::resolve(span, style)) {
                    if given.gap > 0. || chip.attrs.get("size").is_some_and(|s| !s.trim().is_empty()) {
                        swatch.set("side", chip.width);
                    }
                    swatch.some("borderWidth", given.border).some("borderColor", given.stroke.map(hex));
                    swatch.some("radius", chip.attrs.get("radius").map(|_| given.radius));
                }
            } else {
                swatch.set("icon", icon(sheet, chip));
            }
            out.set("kind", "swatch").set("swatch", swatch);
        }
    }
}

/// The field that a label is, and the dots that its letters are drawn with.
fn styled_parts(out: &mut Value, sheet: Sheet<'_>, chip: &Chip, span: &Span, style: &ParagraphStyle) {
    let look = pick(span, style);
    if let Some(dots) = look.get("dotted").filter(|d| d.is_object()) {
        let em = chip.size;
        let length = |key: &str, own: f64| Some(dim(&dots[key], style.dpi, em, own)).filter(|v| *v > 0.).unwrap_or(own);
        let size = length("size", 0.05 * em);
        out["dotted"] = json!({"spacingPx":length("spacing", 0.1 * em).max(size),"sizePx":size});
    }
    let Some(field) = chip.form_field() else { return };
    let mut record = Record::default();
    record.set("name", field.name.as_str()).set("kind", field.kind.name());
    record.some("format", field.format.map(|f| f.name()));
    if let Some(sum) = &field.calculation {
        let mut calc = calculation(sum);
        calc["fields"] = sum.fields().into();
        record.set("calc", calc);
    }
    record.some("on", field.on);
    if !field.options.is_empty() {
        record.set("options", field.options);
    }
    record.flag("readonly", field.readonly).flag("required", field.required).flag("multiline", field.multiline);
    record.some("tooltip", field.tooltip);
    let mut text = style.text.clone();
    if let Some(family) = look["fontFamily"].as_str() {
        text.set_family(family);
    }
    let weight = if span.marks.bold || look["bold"] == true { text.bold_weight } else { text.weight };
    let italic = text.italic || span.marks.italic || look["italic"] == true;
    record.set("sizePx", chip.size).set("padPx", LabelStyle::new(look, style).pad);
    record.set("fontString", styled(sheet.book, &text, weight, italic, chip.size));
    out["field"] = record.into();
}

fn calculation(sum: &Calculation) -> Value {
    let args = sum.arguments().iter().map(|a| match a {
        Argument::Field(name) => name.as_str().into(),
        Argument::Number(n) => (*n).into(),
        Argument::Call(inner) => calculation(inner),
    });
    json!({"op":sum.operation().name(),"args":args.collect::<Vec<_>>()})
}

/// A picture of the publication, a glyph or a sample of a line.
fn icon(sheet: Sheet<'_>, chip: &Chip) -> Record {
    let mut out = Record::default();
    out.set("alt", chip.alt.as_deref().unwrap_or_default());
    out.set("widthPx", chip.width).set("heightPx", chip.ascent + chip.descent);
    if chip.descent > 0. {
        out.set("dropPx", chip.descent);
    }
    let palette = &sheet.book.styles().body.palette;
    let tint = chip.attrs.get("color").map(|c| c.trim());
    out.some("color", tint.and_then(|c| Color::from_hex(c).or_else(|| palette.get(c).copied())).map(hex));
    if let Some(id) = chip.attrs.get("resource").map(|id| id.trim()) {
        out.set("kind", "resource").set("resourceId", id);
        if let Some(picture) = &chip.picture {
            let spec = sheet.book.document().resource(id).map(|r| r.metadata());
            out.some("fileId", picture.file.as_deref());
            out.some("format", spec.and_then(|s| s["bitmap"]["format"].as_str()));
            out.flag("svg", spec.is_some_and(|s| s["kind"] == "svg"));
        }
    } else if let Some(run) = chip.label.as_ref().and_then(|l| l.line.runs.first()) {
        out.set("kind", "glyph").set("fontString", face(sheet.book, run));
        out.some("glyph", chip.label.as_ref().map(|l| l.text()));
    } else if let Some(rule) = &chip.rule {
        out.set("kind", "line").set("line", rule.kind()).set("strokePx", chip.border);
    }
    out
}

/// Letters that run from right to left.
/// A letter written to the left. Digits are not.
fn arabic(c: char) -> bool {
    !matches!(c, '\u{660}'..='\u{669}' | '\u{6f0}'..='\u{6f9}')
        && matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}')
}

/// A label. Its colour is left out when it is that of the words around it.
pub(super) fn label(sheet: Sheet<'_>, chip: &Chip, ink: Option<Color>) -> Value {
    label_in(sheet, chip, ink, None)
}

fn label_in(sheet: Sheet<'_>, chip: &Chip, ink: Option<Color>, family: Option<&str>) -> Value {
    framed(sheet, chip, chip.label.as_ref().map(|l| (&*l.line, &*l.line.runs)), ink, family)
}

/// An inline code family replaces the surrounding CSS list. Keep the
/// original cascade on a run set in the body or a real fallback face.
pub(super) fn code(sheet: Sheet<'_>, chip: &Chip, line: &Line, runs: &[GlyphRun], style: &ParagraphStyle) -> Value {
    let family = style.inline_code.as_ref().map(|c| c.family.as_ref());
    framed(sheet, chip, Some((line, runs)), Some(style.text.color), family)
}

/// Preserve the source map and original colour spelling of a resolved
/// label. Only metrics and positions belong to the typesetting pass.
pub(super) fn supplied(segment: &mut Record, part: &serde_json::Value) {
    if let Some(label) = segment.0.get_mut("chip") {
        let c = &part["chip"];
        if let Some(offsets) = c.get("sourceOffsets").filter(|v| v.is_array()) {
            label["sourceOffsets"] = Value::from(offsets);
        }
        for key in ["borderColor", "background", "color"] {
            if let Some(color) = c["box"][key].as_str()
                && label[key].as_str().is_some_and(|v| v.eq_ignore_ascii_case(color))
            {
                label[key] = color.into();
            }
        }
    }
    let picture = &part["swatch"]["icon"]["picture"];
    if picture.is_object()
        && let Some(icon) = segment.0.get_mut("swatch").and_then(|v| v.get_mut("icon")).filter(|v| v.is_object())
    {
        if picture["svg"] == true {
            icon["svg"] = true.into();
        }
        if let Some(fmt) = picture["format"].as_str() {
            icon["format"] = fmt.into();
        }
    }
}

/// The frame of a chip, with the runs of a line that stand in it.
fn framed(
    sheet: Sheet<'_>,
    chip: &Chip,
    words: Option<(&Line, &[GlyphRun])>,
    ink: Option<Color>,
    family: Option<&str>,
) -> Value {
    let mut out = Record::default();
    let number = chip.style.as_ref() == "conum";
    out.set("styleId", if number { "__postext-conum" } else { chip.style.as_ref() });
    let mut runs: Vec<_> = words.iter().flat_map(|w| w.1).collect();
    runs.sort_by_key(|r| r.text.start);
    // Words of one look are one text.
    let mixed = words.is_some_and(|w| w.0.text.chars().any(arabic));
    let mut parts: Vec<(Range<usize>, String, &GlyphRun, f64)> = vec![];
    // A family split over several files is still the specified family.
    // Compare its name, not the id of the file that supplied a glyph.
    let own = family.map(crate::font::instances::first);
    for run in runs {
        let font = match own {
            Some(family)
                if sheet.book.fonts().get(run.font).is_some_and(|f| f.descriptor().family.as_ref() == family) =>
            {
                super::single_family(&super::figures::tagged(family, run.figures), run.weight, run.italic, run.size)
            }
            _ => face(sheet.book, run),
        };
        match parts.last_mut() {
            Some(p)
                if p.0.end == run.text.start
                    && p.1 == font
                    && p.2.color == run.color
                    && (!run.script_size && !p.2.script_size
                        || words.is_some_and(|(l, _)| shift(l, p.2) == shift(l, run)))
                    && (!mixed || p.2.rtl() == run.rtl()) =>
            {
                p.0.end = run.text.end;
                p.3 += run.advance;
            }
            _ => parts.push((run.text.clone(), font, run, run.advance)),
        }
    }
    // A mark of direction has no letter of its own. It ends the words before it.
    for (at, ..) in &mut parts {
        let rest = words.map_or("", |w| &w.0.text[at.end..]);
        at.end += rest.len() - rest.trim_start_matches(['\u{200e}', '\u{200f}', '\u{61c}']).len();
    }
    // The order in which they are painted, when it is another.
    let mut order: Vec<_> = (0..parts.len()).collect();
    if mixed {
        order.sort_by(|&a, &b| parts[a].2.start.total_cmp(&parts[b].2.start));
        if sheet.axes.0[0] < 0. {
            order.reverse();
        }
    }
    let order = order.iter().enumerate().any(|(i, &n)| i != n).then_some(order);
    let runs = parts.into_iter().filter_map(|(at, font, run, width)| {
        let mut out = Record::default();
        out.set("text", &words?.0.text[at]).set("fontString", font).set("width", width);
        out.flag("italic", run.italic).flag("bold", run.weight >= 600).flag("rtl", run.rtl());
        out.some("baselineShift", shift(words?.0, run));
        out.flag("stacked", run.script_size && width == 0.);
        Some(Value::from(out))
    });
    let runs: Vec<_> = runs.collect();
    if order.is_none()
        && let Some((line, _)) = words
    {
        // Chip rules are relative to the label's baseline and its
        // text origin. Keep the same metrics as the native drawing.
        let mut strikes = Vec::new();
        for mark in line.marks() {
            if matches!(mark.kind, crate::LineMarkKind::Strike | crate::LineMarkKind::Underline) {
                let b = mark.bounds;
                strikes.push(
                    json!({"x":b.x,"y":b.y + b.height * 0.5 - line.baseline,"length":b.width,"thickness":b.height}),
                );
            }
        }
        if !strikes.is_empty() {
            out.set("strikes", strikes);
        }
    }
    out.set("runs", runs).some("order", order);
    out.set("marginLeft", chip.left).set("marginRight", chip.right).set("boxWidth", chip.width);
    out.set("ascent", chip.ascent).set("descent", chip.descent).set("paddingX", chip.padding);
    out.set("borderWidth", chip.border).set("borderRadius", chip.radius);
    if chip.background.a != 0 {
        out.set("background", hex(chip.background));
    }
    if chip.border > 0. {
        out.set("borderColor", hex(chip.stroke));
    }
    // A label keeps the colour of its style, also when it is that of the text.
    let first = words.and_then(|w| w.1.first()).map(|r| r.color).filter(|c| Some(*c) != ink);
    out.some("color", chip.ink.or(first).map(hex));
    out.some("underline", chip.rule.as_ref().map(|r| r.kind()));
    if let Some(name) = chip.attrs.get(BLANK) {
        out.set("blank", true).some("blankLabel", Some(name.as_str()).filter(|n| !n.is_empty()));
    }
    if !chip.readings().is_empty() {
        let reading = |r: &crate::PlacedLine| {
            let dy = r.bounds.y + r.line.baseline - chip.ascent;
            let set = r.line.runs.first().map(|run| face(sheet.book, run));
            json!({"text":r.text(),"dx":r.bounds.x,"dy":dy,"fontString":set})
        };
        out.set("readings", chip.readings().iter().map(reading).collect::<Vec<_>>());
    }
    out.into()
}

/// How far the letters of an index stand from the line of the label.
fn shift(line: &Line, run: &GlyphRun) -> Option<f64> {
    let first = line.glyphs.get(run.glyphs.start).filter(|_| run.script_size)?;
    Some(first.origin.y - line.baseline).filter(|v| *v != 0.)
}
