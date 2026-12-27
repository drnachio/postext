//! A word of joined letters whose style changes inside it. Each run keeps its
//! own face, and its letters take the forms that they have in the whole word.
use super::{Context, Part, Piece};
use crate::utf16::Utf16 as _;
use crate::{Result, ShapeOptions, ShapedGlyph, Typesetter};
use postext_measure::rich::tokenize::{inside_joining_word, is_breaking_space_u16, joins_next};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation as _;

/// Most characters read at each side of a run.
const REACH: usize = 32;

/// What stands in the same word before a run and after it. A side where no
/// letters join is empty.
#[derive(Default)]
pub(super) struct Sides([String; 2]);

impl Sides {
    pub fn of(ctx: &Context<'_>, piece: &Piece, part: &Part) -> Self {
        let Piece { units, slot, .. } = piece;
        if units.is_empty() || piece.space || slot & !3 != 0 || piece.paint_as.is_some() {
            return Self::default();
        }
        let mut sides = Self::default();
        if part.text.start == 0
            && !piece.lead
            && let Some([head, _]) = meets(ctx, units.start)
        {
            sides.0[0] = head;
        }
        if !piece.hyphen
            && let Some([_, tail]) = meets(ctx, units.end)
        {
            let raw = ctx.input.units[units.clone()].iter().copied();
            if part.text.end == char::decode_utf16(raw).map(|c| c.map_or(3, char::len_utf8)).sum::<usize>() {
                sides.0[1] = tail;
            }
        }
        sides
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(String::is_empty)
    }

    /// The glyphs that `text` has in the word. A ligature over an edge would
    /// have a single style, so there the letters only join.
    pub fn shape(
        &self,
        worker: &mut Typesetter,
        (part, text): (&Part, &str),
        options: &ShapeOptions,
        glyphs: &mut Vec<ShapedGlyph>,
    ) -> Result<()> {
        let [head, tail] = &self.0;
        worker.shape_graphemes_into(part.font, &format!("{head}{text}{tail}"), options, glyphs)?;
        let mut from = head.utf16_len();
        let mut to = from + text.utf16_len();
        let starts = |at: usize| glyphs.iter().any(|g| g.cluster as usize == at);
        if !(head.is_empty() || starts(from)) || !(tail.is_empty() || starts(to)) {
            (from, to) = (0, text.utf16_len());
            worker.shape_within(part.font, text, [!head.is_empty(), !tail.is_empty()], options, glyphs)?;
        }
        glyphs.retain(|g| (from..to).contains(&(g.cluster as usize)));
        glyphs.iter_mut().for_each(|g| g.cluster -= from as u32);
        Ok(())
    }
}

/// The word at both sides of an edge between two plain runs whose letters
/// join there, or have the same face.
fn meets(ctx: &Context<'_>, at: usize) -> Option<[String; 2]> {
    let input = ctx.input;
    let units = &input.units;
    if at == 0 || at >= units.len() || units[at - 1].max(units[at]) < 0x600 {
        return None;
    }
    // Only an edge between two styles divides such a word.
    let next = input.spans.binary_search_by_key(&(at as u32), |s| s.start).ok().filter(|&n| n > 0)?;
    let whole = |at: usize| {
        input.fixed(at)
            || input.is_rigid(at)
            || input.apart.iter().any(|a| (a.start as usize..a.end as usize).contains(&at))
    };
    if input.spans[next - 1..=next].iter().any(|s| s.font_slot & !3 != 0) || whole(at - 1) || whole(at) {
        return None;
    }
    let edge = |u: &u16| is_breaking_space_u16(*u);
    let start = units[..at].iter().rposition(edge).map_or(0, |i| i + 1);
    let end = units[at..].iter().position(edge).map_or(units.len(), |i| at + i);
    let read = |range: Range<usize>| {
        char::decode_utf16(units[range].iter().copied()).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
    };
    let mut head: Vec<_> = read(start.max(at.saturating_sub(REACH))..at).collect();
    if head.first() == Some(&char::REPLACEMENT_CHARACTER) {
        head.remove(0);
    }
    let head: String = head.into_iter().collect();
    let tail: String = read(at..end.min(at + REACH)).take_while(|c| *c != char::REPLACEMENT_CHARACTER).collect();
    let last = head.grapheme_indices(true).next_back().map_or(0, |(i, _)| i);
    // Letters of one face are one text, also where the first does not join.
    let [one, two] = [next - 1, next].map(|n| ctx.style.variant(input.spans[n].font_slot as usize));
    let same = one == two && inside_joining_word(&units[start..end], at - start);
    (same || joins_next(&format!("{}{tail}", &head[last..]))).then_some([head, tail])
}
