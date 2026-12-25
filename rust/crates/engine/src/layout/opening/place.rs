//! Position source-bearing initial letters on the first fragment only.
use crate::{
    Diagnostic, InitialNotice, Opening, Page, Paragraph, ParagraphStyle, ParsedChapter, PlacedLine, Rect, vdt::LineRole,
};
use std::ops::Range;
use std::sync::Arc;

pub(in crate::layout) fn place(
    lines: &mut Vec<PlacedLine>,
    p: &Paragraph,
    style: &ParagraphStyle,
    range: Range<usize>,
    bounds: Rect,
) -> Option<Arc<Opening>> {
    if range.start != 0 || range.is_empty() {
        return None;
    }
    let mut opening = p.opening.clone()?;
    if let Some(cap) = &opening.initial {
        let first = bounds.y + p.lines[0].baseline;
        let x = if style.rtl {
            bounds.right() - cap.letter.offset - cap.letter.advance
        } else {
            bounds.x + cap.letter.offset
        };
        if let Some(line) = &cap.hanging {
            let at = if style.rtl { x + cap.letter.advance } else { x - line.advance };
            let b = Rect::new(at, first - line.baseline, line.advance, line.height);
            lines.push(PlacedLine::new(b, line.clone(), LineRole::Hanging));
        }
        let base = first + (cap.sink - 1) as f64 * style.text.leading;
        let line = &cap.letter;
        let b = Rect::new(x, base - line.baseline, line.advance, line.height);
        lines.push(PlacedLine::new(b, line.clone(), LineRole::Initial));
        if opening.notice.is_none() && range.end < cap.sink && range.end < p.lines.len() {
            Arc::make_mut(&mut opening).notice = Some(InitialNotice::Split);
        }
    }
    Some(opening)
}

pub(in crate::layout) fn findings(
    doc: &crate::Document,
    pages: &[Arc<Page>],
    chapters: &[Arc<ParsedChapter>],
    out: &mut Vec<Diagnostic>,
) {
    for page in pages {
        for f in page.fragments.iter() {
            let Some(note) = f.opening.as_deref().and_then(|v| v.notice) else { continue };
            let message = match note {
                InitialNotice::InBox => "A drop cap was requested inside an inset.",
                InitialNotice::VerticalText => {
                    "This frame uses vertical writing. Its opening letter remains in the line."
                }
                InitialNotice::JoiningScript => "The initial would break a cursive connection.",
                InitialNotice::NoLetter => "The paragraph has no separable opening letter or number.",
                InitialNotice::EmptyBody => "The opening letter would leave the paragraph empty.",
                InitialNotice::Reserve => "The paragraph reserves space below the last line for the initial.",
                InitialNotice::Shrink(_) => "The initial was reduced to fit a short paragraph.",
                InitialNotice::Skip => "The short paragraph keeps its initial in the line.",
                InitialNotice::Split => "The opening lines span more than one frame or column.",
            };
            let mut d = Diagnostic::warning("dropCap", message);
            d = d.with("reason", note.reason());
            if let Some(handling) = note.handling() {
                d = d.with("handling", handling);
            }
            if let InitialNotice::Shrink(lines) = note {
                d = d.with("lines", lines);
            }
            let letter = f.opening.as_deref().and_then(|o| o.initial.as_ref()).map_or("", |i| i.letter.text.as_ref());
            let first = f.lines.iter().find(|l| l.role == LineRole::Body).map_or("", |l| l.text());
            d = d.with("text", format!("{letter}{first}"));
            d.page = Some(page.index);
            let chapter = &chapters[f.block.chapter];
            d.source = chapter.range(f.block.index).and_then(|block| {
                let start = f.opening.as_deref()?.initial.as_ref().map_or(0, |i| i.exchange_source.start);
                let end = if f.last { block.utf16().len() } else { f.lines.last()?.line.source.end };
                block.units(doc, start..end)
            });
            out.push(d);
        }
    }
}
