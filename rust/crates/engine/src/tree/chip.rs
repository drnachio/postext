use super::{Record, Sheet, block::face, hex};
use crate::{
    Color, GlyphRun, Line,
    exercises::print::BLANK,
    paragraph::{Chip, InlineBoxKind},
};
use serde_json::Value;
use std::ops::Range;

/// A box in the line: a label, a sample of colour or a picture. `ink` is the
/// colour of the words around it.
pub(super) fn segment(out: &mut Record, sheet: Sheet<'_>, chip: &Chip, ink: Color) {
    match chip.kind {
        InlineBoxKind::Label => {
            out.set("kind", "chip").set("chip", label(sheet, chip, Some(ink)));
        }
        _ => {
            let mut swatch = Record::default();
            if chip.kind == InlineBoxKind::Swatch {
                if chip.background.a != 0 {
                    swatch.set("color", hex(chip.background));
                }
                swatch.set("side", chip.width).set("borderWidth", chip.border).set("radius", chip.radius);
                swatch.set("borderColor", hex(chip.stroke));
            } else {
                swatch.set("icon", icon(sheet, chip));
            }
            out.set("kind", "swatch").set("swatch", swatch);
        }
    }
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
fn arabic(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}')
}

/// A label. Its colour is left out when it is that of the words around it.
pub(super) fn label(sheet: Sheet<'_>, chip: &Chip, ink: Option<Color>) -> Value {
    framed(sheet, chip, chip.label.as_ref().map(|l| (&*l.line, &*l.line.runs)), ink)
}

/// The frame of a chip, with the runs of a line that stand in it.
pub(super) fn framed(sheet: Sheet<'_>, chip: &Chip, words: Option<(&Line, &[GlyphRun])>, ink: Option<Color>) -> Value {
    let mut out = Record::default();
    let number = chip.style.as_ref() == "conum";
    out.set("styleId", if number { "__postext-conum" } else { chip.style.as_ref() });
    let mut runs: Vec<_> = words.iter().flat_map(|w| w.1).collect();
    runs.sort_by_key(|r| r.text.start);
    // Words of one look are one text.
    let mixed = words.is_some_and(|w| w.0.text.chars().any(arabic));
    let mut parts: Vec<(Range<usize>, String, &GlyphRun, f64)> = vec![];
    for run in runs {
        let font = face(sheet.book, run);
        match parts.last_mut() {
            Some(p)
                if p.0.end == run.text.start
                    && p.1 == font
                    && p.2.color == run.color
                    && (!mixed || p.2.rtl() == run.rtl()) =>
            {
                p.0.end = run.text.end;
                p.3 += run.advance;
            }
            _ => parts.push((run.text.clone(), font, run, run.advance)),
        }
    }
    let runs = parts.into_iter().filter_map(|(at, font, run, width)| {
        let mut out = Record::default();
        out.set("text", &words?.0.text[at]).set("fontString", font).set("width", width);
        out.flag("italic", run.italic).flag("bold", run.weight >= 600);
        Some(Value::from(out))
    });
    out.set("runs", runs.collect::<Vec<_>>());
    out.set("marginLeft", chip.left).set("marginRight", chip.right).set("boxWidth", chip.width);
    out.set("ascent", chip.ascent).set("descent", chip.descent).set("paddingX", chip.padding);
    out.set("borderWidth", chip.border).set("borderRadius", chip.radius);
    if chip.background.a != 0 {
        out.set("background", hex(chip.background));
    }
    if chip.border > 0. {
        out.set("borderColor", hex(chip.stroke));
    }
    if let Some(run) = words.and_then(|w| w.1.first()).filter(|r| Some(r.color) != ink) {
        out.set("color", hex(run.color));
    }
    out.some("underline", chip.rule.as_ref().map(|r| r.kind()));
    if let Some(name) = chip.attrs.get(BLANK) {
        out.set("blank", true).some("blankLabel", Some(name.as_str()).filter(|n| !n.is_empty()));
    }
    out.into()
}
