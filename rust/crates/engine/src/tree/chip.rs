use super::{Record, Sheet, block::face, hex};
use crate::paragraph::{Chip, InlineBoxKind};
use serde_json::Value;

/// A box in the line: a label, a sample of colour or a picture.
pub(super) fn segment(out: &mut Record, sheet: Sheet<'_>, chip: &Chip) {
    match chip.kind {
        InlineBoxKind::Label => {
            out.set("kind", "chip").set("chip", label(sheet, chip));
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
                let mut icon = Record::default();
                icon.set("alt", chip.alt.as_deref().unwrap_or_default());
                icon.set("widthPx", chip.width).set("heightPx", chip.ascent + chip.descent);
                if let Some(picture) = &chip.picture {
                    icon.set("kind", "resource").set("resourceId", picture.id.as_ref());
                    icon.some("fileId", picture.file.as_deref());
                } else if let Some(run) = chip.label.as_ref().and_then(|l| l.line.runs.first()) {
                    icon.set("kind", "glyph").set("fontString", face(sheet.book, run));
                    icon.some("glyph", chip.label.as_ref().map(|l| l.text()));
                }
                swatch.set("icon", icon);
            }
            out.set("kind", "swatch").set("swatch", swatch);
        }
    }
}

pub(super) fn label(sheet: Sheet<'_>, chip: &Chip) -> Value {
    let mut out = Record::default();
    let number = chip.style.as_ref() == "conum";
    out.set("styleId", if number { "__postext-conum" } else { chip.style.as_ref() });
    let line = chip.label.as_ref().map(|l| &l.line);
    let mut runs: Vec<_> = line.iter().flat_map(|l| l.runs.iter()).collect();
    runs.sort_by_key(|r| r.text.start);
    let runs = runs.into_iter().filter_map(|run| {
        let mut out = Record::default();
        out.set("text", &line?.text[run.text.clone()]);
        out.set("fontString", face(sheet.book, run)).set("width", run.advance);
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
    if let Some(run) = line.and_then(|l| l.runs.first()) {
        out.set("color", hex(run.color));
    }
    out.into()
}
