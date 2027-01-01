//! The exchange API's unplaced lines. Keep their coordinates local. No
//! chapter, page number or source address belongs to a standalone string.
use super::{Record, Sheet, line, rect, value::Value};
use crate::{
    BlockId, Error, Fragment, Paragraph, ParagraphStyle, PlacedLine, Rect, Result, Snapshot, Transform,
    markup::Text,
    vdt::{LineRole, Role},
};
use std::sync::Arc;

pub(crate) fn lines(
    book: &Snapshot,
    paragraph: &Paragraph,
    style: &ParagraphStyle,
    (text, objects): (&Text, crate::paragraph::Objects<'_>),
    indents: &[f64],
    rich: bool,
    space: f64,
) -> Result<Vec<Value>> {
    let axes = Transform::IDENTITY;
    let page = book.page(0).ok_or_else(|| Error::Layout("missing paragraph surface".into()))?;
    let sheet = Sheet { book, page, axes, frame: None, looks: &[] };
    let fragment = Fragment {
        hidden: false,
        opening: None,
        parent: None,
        callout: None,
        caption: None,
        caption_background: None,
        resource_note: None,
        generated: None,
        title: None,
        title_lines: Arc::default(),
        written: None,
        block: BlockId::default(),
        role: Role::Paragraph,
        column: 0,
        floating: false,
        bounds: Rect::new(0., 0., 0., paragraph.depth),
        lines: Arc::default(),
        object: None,
        first_line: 0,
        last: true,
        transform: axes,
        language: style.text.language.clone(),
        anchor: None,
    };
    let mut words = line::Words::new(Some(text));
    words.unplaced = Some(objects);
    let address = text.spans.iter().any(|s| s.address());
    let spaces = (!rich && !style.optimal).then(|| text.value.encode_utf16().collect::<Vec<_>>());
    let height = style.text.leading;
    let mut result = Vec::with_capacity(paragraph.lines.len());
    for (i, l) in paragraph.lines.iter().enumerate() {
        let x = indents.get(i).or_else(|| indents.last()).copied().unwrap_or_default();
        let bounds = Rect::new(x, i as f64 * height, l.natural, height);
        let placed = PlacedLine::new(bounds, l.clone(), LineRole::Body);
        let mut out = Record::default();
        let trailing = spaces.as_ref().and_then(|s| s.get(l.plain.end)) == Some(&32) && !l.last && !l.hyphenated;
        if trailing {
            out.set("text", format!("{} ", l.text));
        } else {
            out.set("text", l.text.as_ref());
        }
        let baseline = if style.writing.vertical() { l.alphabetic_baseline() } else { height * 0.8 };
        out.set("bbox", rect(bounds)).set("baseline", bounds.y + baseline);
        line::content(&mut out, sheet, &fragment, &placed, &words, style);
        out.flag("tabbed", !l.tabs().is_empty());
        // Ink for vowel marks is a property of the final placement.
        out.0.shift_remove("markInk");
        // The layout pass may choose a ragged line instead of stretching
        // its spaces beyond the configured limit. At this earlier point
        // callers still inspect the cost of justifying that line.
        if let Some(ratio) = l.ragged_space_ratio {
            out.0.shift_remove("raggedSpaceRatio");
            out.0.shift_remove("ragged");
            out.set("justifiedSpaceRatio", ratio);
        }
        if let Some(ratio) = l.space_ratio.or(l.ragged_space_ratio).filter(|_| space > 0. && !l.cells) {
            let mut count = 0;
            let mut own = 0.;
            for seg in out.0.get("segments").and_then(Value::as_array).into_iter().flatten() {
                if seg["kind"].as_str() == Some("space") {
                    count += 1;
                    own += seg["width"].as_f64().unwrap_or_default();
                }
            }
            if count > 0 {
                let limit = ratio + 1. - own / (count as f64 * space);
                if (ratio - limit).abs() > 1e-9 {
                    out.set("justifiedSpaceLimitRatio", limit);
                }
            }
        }
        if !rich && !style.optimal && l.hard_hyphen {
            out.0.shift_remove("hardHyphen");
            out.set("hyphenated", false);
        }
        // The URL flag requests its break opportunities only. A link
        // destination belongs to the later placement pass.
        if address && let Some(parts) = out.0.get_mut("segments").and_then(Value::as_array_mut) {
            for part in parts.iter_mut().filter_map(Value::as_object_mut) {
                part.shift_remove("href");
            }
        }
        result.push(Value::from(out));
    }
    Ok(result)
}
