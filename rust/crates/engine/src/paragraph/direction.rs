//! Resolve paragraph levels and the direction of generated marks and CJK lines.
//! Preserve punctuation compression, spacing and the solver's breaks.
use super::ink::{Context, Ink, Piece};
use crate::{Result, Typesetter, style::annotations::ISOLATE};
use postext_bidi::{Isolate, WorkBuf, line_levels, resolve_paragraph};
use postext_measure::rich::tokenize::needs_bidi_u16;

pub(super) fn control(c: char) -> bool {
    matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
}

#[derive(Default)]
pub(super) struct Cache(Option<Box<Levels>>);

#[derive(Default)]
pub(super) struct Levels {
    base: u8,
    work: WorkBuf,
    projected: Vec<u16>,
    classes: Vec<u8>,
    paragraph: Vec<u8>,
    line: Vec<u8>,
    scratch: Vec<Piece>,
}

impl Cache {
    pub fn prepare(&mut self, ctx: &Context<'_>) -> Option<&mut Levels> {
        let text = &ctx.input.units;
        // Columns of characters read down whatever the direction of the page.
        if (!ctx.style.rtl || ctx.style.writing.vertical())
            && !needs_bidi_u16(text)
            && !text.iter().any(|u| matches!(u,0x0660..=0x0669|0x202a|0x202d|0x2066|0xd800..=0xdbff))
        {
            return None;
        }
        Some(self.resolve(ctx))
    }

    /// Grapheme segmentation needs the original levels, before the
    /// line-specific reset of whitespace and separators.
    pub fn paragraph(&mut self, ctx: &Context<'_>) -> &[u8] {
        &self.resolve(ctx).paragraph
    }

    fn resolve(&mut self, ctx: &Context<'_>) -> &mut Levels {
        let levels = self.0.get_or_insert_with(Default::default);
        let mut text = &ctx.input.units;
        if !ctx.input.inline.is_empty() {
            levels.projected.clone_from(text);
            if postext_measure::rich::project_inline_direction(&mut levels.projected, &ctx.input.inline) {
                text = &levels.projected;
            }
        }
        levels.base = resolve_paragraph(
            text,
            i8::from(ctx.style.rtl),
            &isolates(ctx),
            ctx.style.arabic_numbers,
            &mut levels.work,
            &mut levels.classes,
            &mut levels.paragraph,
        );
        levels
    }
}

/// Passages with a direction of their own: `:ltr[…]`, `:rtl[…]`, a citation
/// or an entry of the bibliography that reads against its paragraph, and the
/// printed address of a link, whose slashes stay where they are written.
pub(super) fn isolates(ctx: &Context<'_>) -> Vec<Isolate> {
    let map = &ctx.input.map;
    let at = |display: usize| map.partition_point(|&m| (m as usize) < display) as u32;
    let mut out: Vec<Isolate> = vec![];
    let mut open = None;
    for span in ctx.text.spans.iter() {
        let passage = if span.address() { None } else { span.attrs.get(ISOLATE).map(String::as_str) };
        let rtl = match passage {
            Some(name) => name.starts_with("rtl"),
            None if span.address() => false,
            None => continue,
        };
        let same = std::mem::replace(&mut open, passage) == passage;
        let (start, end) = (at(span.range.start), at(span.range.end).min(ctx.input.units.len() as u32));
        // Emphasis divides a passage into several runs.
        match out.last_mut().filter(|last| same && last.end == start && last.rtl == rtl) {
            Some(last) => last.end = end,
            None => out.push(Isolate { start, end, rtl }),
        }
    }
    out
}

impl Levels {
    pub fn whole(&mut self, end: usize) -> &[u8] {
        line_levels(self.base, &self.paragraph, &self.classes, 0, end, &mut self.line);
        &self.line
    }
    pub fn apply(
        &mut self,
        worker: &mut Typesetter,
        ink: &mut Ink,
        ctx: &Context<'_>,
        pieces: &mut Vec<Piece>,
    ) -> Result<()> {
        let start = pieces[0].units.start;
        let end = pieces.last().unwrap().units.end;
        line_levels(self.base, &self.paragraph, &self.classes, start, end, &mut self.line);
        let vertical = ctx.style.writing.vertical();
        let levels = &self.line;
        let output = &mut self.scratch;
        output.clear();
        let edges = &ctx.input.clusters;
        for mut piece in pieces.drain(..) {
            if piece.units.is_empty() {
                // Automatic gaps belong at the boundary, outside any
                // embedding specific to just one of the neighbours.
                let at = piece.units.start - start;
                piece.level = if at > 0 && at < levels.len() { levels[at - 1].min(levels[at]) } else { self.base };
                output.push(piece);
                continue;
            }
            if ctx.input.example(piece.units.start).is_some() {
                let level = levels[piece.units.start - start];
                set_level(&mut piece, level, vertical);
                output.push(piece);
                continue;
            }
            let original = piece.width;
            let offset = output.len();
            let mut first = piece.units.start;
            let last = piece.units.end;
            let mut level = levels[first - start];
            for i in first + 1..last {
                if levels[i - start] == level || (!edges.is_empty() && edges.binary_search(&(i as u32)).is_err()) {
                    continue;
                }
                let mut part = piece.clone();
                part.units = first..i;
                set_level(&mut part, level, vertical);
                output.push(part);
                first = i;
                level = levels[i - start];
            }
            piece.units.start = first;
            set_level(&mut piece, level, vertical);
            output.push(piece);
            if output.len() > offset + 1 {
                distribute(worker, ink, ctx, &mut output[offset..], original)?;
            }
        }
        std::mem::swap(output, pieces);
        Ok(())
    }
}

/// In the text of a design each stretch of one direction has the advance of
/// its own letters. In a paragraph the parts of a word share that of the word.
/// Returns what the line gains.
pub(super) fn exact(worker: &mut Typesetter, ink: &mut Ink, ctx: &Context<'_>, pieces: &mut [Piece]) -> Result<f64> {
    let cut = |a: &Piece, b: &Piece| !a.space && !b.space && a.units.end == b.units.start && a.level != b.level;
    let mut grown = 0.;
    for i in 0..pieces.len() {
        if i > 0 && cut(&pieces[i - 1], &pieces[i]) || pieces.get(i + 1).is_some_and(|next| cut(&pieces[i], next)) {
            let width = ink.measure(worker, ctx, &pieces[i])?;
            grown += width - pieces[i].width;
            pieces[i].width = width;
        }
    }
    Ok(grown)
}

fn set_level(piece: &mut Piece, level: u8, vertical: bool) {
    piece.level = level;
    if vertical && level & 1 != 0 && !piece.space && !piece.combined {
        piece.rotation = 1;
    }
}

/// A merged segment may include weak digits or adjacent scripts. Restore
/// natural advances at the new boundaries. Preserve the solver's total
/// and apply any extra spacing at the last visible boundary.
fn distribute(
    worker: &mut Typesetter,
    ink: &mut Ink,
    ctx: &Context<'_>,
    pieces: &mut [Piece],
    width: f64,
) -> Result<()> {
    let mut total = 0.;
    for piece in pieces.iter_mut() {
        piece.width = ink.measure(worker, ctx, piece)?;
        total += piece.width;
    }
    if let Some(last) = pieces.iter_mut().rfind(|p| p.width > 0.) {
        let extra = width - total;
        if last.width + extra >= 0. {
            last.width += extra;
        } else {
            for piece in pieces {
                piece.width *= width / total;
            }
        }
    }
    Ok(())
}
