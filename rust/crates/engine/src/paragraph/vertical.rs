//! Upright cells inside a paragraph set by the word breaker. Numbers
//! need the full paragraph for their neighbours, even across styles.
use super::cjk::{region, upright_digits};
use super::ink::{Context, Ink, Piece};
use crate::{ParagraphStyle, Result, Typesetter};
use postext_measure::CjkRegion;
use postext_measure::cjk::classes::{
    cjk_class_of, is_upright_mark_pair_u16, is_vertical_cell, is_word_inner_mark, may_hold_vertical_cell_u16,
    upright_digit_candidates, upright_digit_runs, vertical_cell_ems,
};
use postext_measure::cjk::units::Apart;

/// Whether plain, greedy lines need the rich-text treatment of spaces.
/// A candidate matters even when surrounding text turns it sideways.
pub(super) fn needs_cells(text: &str, style: &ParagraphStyle) -> bool {
    if text.chars().any(|c| !c.is_ascii() && is_vertical_cell(c as u32)) {
        return true;
    }
    let digits = upright_digits(style);
    let region = region(style);
    if !(digits > 0 && text.bytes().any(|b| b.is_ascii_digit())
        || region == CjkRegion::Japan && text.as_bytes().windows(2).any(|p| matches!(p, [b'!' | b'?', b'!' | b'?'])))
    {
        return false;
    }
    let units: Vec<_> = text.encode_utf16().collect();
    upright_digit_candidates(&units, digits).next().is_some()
        || region == CjkRegion::Japan && (0..units.len()).any(|i| is_upright_mark_pair_u16(&units, i, region))
}

// Shared by the word and CJK breakers. A western word can contain
// marks that would otherwise stand upright in their own cells.
pub(super) fn stands_upright(cp: u32, text: &[u16], at: usize, end: usize, enclosed: bool) -> bool {
    is_vertical_cell(cp)
        && !is_word_inner_mark(
            cp,
            at.checked_sub(1).map(|p| u32::from(text[p])),
            text.get(end).copied().map(u32::from),
            enclosed,
        )
}

/// The numbers of a text with references. The label of a reference is
/// read by itself, and the words around it look past it.
fn apart_numbers(s: &[u16], digits: u8, apart: &[Apart]) -> Vec<(usize, u8)> {
    let mut rest = s.to_vec();
    let mut runs = Vec::new();
    for a in apart.iter().filter(|a| a.whole) {
        let (start, end) = (a.start as usize, a.end as usize);
        runs.extend(upright_digit_runs(&s[start..end], digits).map(|(at, len)| (start + at, len)));
        rest[start..end].fill(0x200B);
    }
    runs.extend(upright_digit_runs(&rest, digits));
    runs.sort_unstable();
    runs
}

pub(crate) struct Cell {
    pub start: usize,
    pub end: usize,
    pub ems: f64,
    pub combined: bool,
}

#[derive(Default)]
pub(crate) struct Cells(Vec<Cell>);

impl Cells {
    pub(super) fn new(ctx: &Context<'_>) -> Self {
        let style = ctx.style;
        if !style.writing.vertical() {
            return Self::default();
        }
        let input = ctx.input;
        let s = &input.units;
        let digits = upright_digits(style);
        let region = region(style);
        if input.oriented.is_empty() && !may_hold_vertical_cell_u16(s, digits, region) {
            return Self::default();
        }
        let enclosed = style.cjk["enclosedAsCjk"] != false;
        let mut cells = Self::default();
        cells.fill(s, &input.clusters, region, digits, enclosed, Some(input));
        cells
    }

    /// The same cell plan for a resolved design run, with styling
    /// already split at explicit orientations.
    pub(crate) fn design(
        &mut self,
        s: &[u16],
        clusters: &[u32],
        region: CjkRegion,
        digits: u8,
        enclosed: bool,
    ) -> &[Cell] {
        self.fill(s, clusters, region, digits, enclosed, None);
        &self.0
    }

    fn fill(
        &mut self,
        s: &[u16],
        clusters: &[u32],
        region: CjkRegion,
        digits: u8,
        enclosed: bool,
        input: Option<&super::Input>,
    ) {
        let apart = input.map_or(&[][..], |i| &i.apart);
        let numbers = apart.iter().any(|a| a.whole).then(|| apart_numbers(s, digits, apart));
        let plain = numbers.is_none().then(|| upright_digit_runs(s, digits)).into_iter().flatten();
        let mut runs = numbers.into_iter().flatten().chain(plain).peekable();
        let cells = &mut self.0;
        cells.clear();
        let mut at = 0;
        let mut clusters = clusters.iter().copied().peekable();
        while at < s.len() {
            while clusters.next_if(|&end| end as usize <= at).is_some() {}
            let mut end = clusters.peek().map_or(at + 1, |&e| e as usize);
            if let Some((range, kind)) = input.and_then(|source| source.orientation(at)) {
                use postext_measure::cjk::units::{ORIENT_SIDEWAYS, ORIENT_TCY};
                let combined = *kind == ORIENT_TCY;
                if combined || *kind == ORIENT_SIDEWAYS {
                    end = end.max(range.end);
                }
                if *kind != ORIENT_SIDEWAYS {
                    cells.push(Cell { start: at, end, ems: 1., combined });
                }
                at = end;
                continue;
            }
            let cp = char::decode_utf16(s[at..end].iter().copied()).next().and_then(|c| c.ok()).map_or(0, u32::from);
            while runs.next_if(|&(start, _)| start < at).is_some() {}
            let combined = if let Some((_, len)) = runs.next_if(|&(start, _)| start == at) {
                end = end.max(at + usize::from(len));
                true
            } else if is_upright_mark_pair_u16(s, at, region) {
                end = end.max(at + 2);
                true
            } else {
                false
            };
            if combined {
                cells.push(Cell { start: at, end, ems: 1., combined });
            } else if stands_upright(cp, s, at, end, enclosed)
                && input.is_none_or(|source| source.advances.binary_search_by_key(&(at as u32), |v| v.0).is_err())
            {
                let ems = vertical_cell_ems(region, cjk_class_of(cp, enclosed));
                cells.push(Cell { start: at, end, ems, combined });
            }
            at = end;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    // The breaker sees one indivisible word with a measured advance.
    // Paint and hit testing see its actual runs. Never divide a cluster
    // or combine across a font, direction or inline object boundary.
    pub(super) fn split(
        &self,
        worker: &mut Typesetter,
        ink: &mut Ink,
        ctx: &Context<'_>,
        word: &Piece,
        out: &mut Vec<Piece>,
    ) -> Result<bool> {
        if self.is_empty() || word.space || !word.kashida.is_empty() {
            return Ok(false);
        }
        let mut start = word.units.start;
        let end = word.units.end;
        let from = self.0.partition_point(|c| c.start < start);
        let mut found = false;
        let sideways = |worker: &mut Typesetter, ink: &mut Ink, out: &mut Vec<Piece>, a, b| -> Result<()> {
            let mut part = Piece::new(a..b, word.slot, word.level, false, 0.);
            part.rotation = 1;
            part.hyphen = b == end && word.hyphen;
            part.width = ink.measure(worker, ctx, &part)?;
            out.push(part);
            Ok(())
        };
        for cell in &self.0[from..] {
            if cell.end > end {
                break;
            }
            found = true;
            if start < cell.start {
                sideways(worker, ink, out, start, cell.start)?;
            }
            let width = ctx.faces.specs[word.slot].px * cell.ems + ctx.spacing(word.slot).0;
            let mut part = Piece::new(cell.start..cell.end, word.slot, word.level, false, width);
            part.combined = cell.combined;
            if !ink.cell_pieces(worker, ctx, &mut part, out)? {
                out.push(part);
            }
            start = cell.end;
        }
        if found && (start < end || word.hyphen) {
            sideways(worker, ink, out, start, end)?;
        }
        Ok(found)
    }
}
