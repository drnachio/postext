//! CJK chooses breaks between independently framed code words. Only
//! neighbours that survived on one line share their final painted box.
use super::{CjkCompositionCfg, CjkSpanIn, Piece};
use crate::{
    exercises::print::EDGES,
    paragraph::{Chip, Input},
};
use postext_measure::cjk::LabelSpacing;
use std::{borrow::Cow, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;

pub(super) struct Labels<'a> {
    pub advances: Cow<'a, [(u32, f64)]>,
    pub edges: Vec<LabelSpacing>,
}

pub(super) fn prepare<'a>(input: &'a Input, spans: &mut Vec<CjkSpanIn>, c: &CjkCompositionCfg) -> Labels<'a> {
    let split = input.inline.len() > input.code.len();
    let mut advances = Cow::Borrowed(input.advances.as_slice());
    let mut edges = Vec::new();
    if split {
        let extra = input.inline.len() - input.code.len();
        let mut words = Vec::with_capacity(input.advances.len() + extra);
        let mut expanded = Vec::with_capacity(spans.len() + 2 * extra);
        for &s in spans.iter() {
            if let Some(ex) = input.example(s.start as usize)
                && ex.units == (s.start as usize..(s.start + s.len) as usize)
            {
                let mut end = s.start;
                for (range, width) in ex.words() {
                    let start = range.start as u32;
                    // The surrounding paragraph supplies the advance of a
                    // real space, including any kana or Latin adjustment.
                    if end < start {
                        expanded.push(CjkSpanIn { start: end, len: start - end, ..s });
                    }
                    expanded.push(CjkSpanIn { start, len: range.len() as u32, ..s });
                    words.push((start, width));
                    if c.latin_spacing_val > 0. {
                        edges.push(ex.spacing(range.clone(), c));
                    }
                    end = range.end as u32;
                }
            } else {
                expanded.push(s);
                if let Ok(i) = input.advances.binary_search_by_key(&s.start, |a| a.0) {
                    words.push(input.advances[i]);
                }
            }
        }
        *spans = expanded;
        advances = Cow::Owned(words);
    }
    if c.latin_spacing_val > 0. {
        for &(at, _) in &input.advances {
            // A blank is spaced as the answer it hides.
            let words = |c: &'a Arc<Chip>| match c.text() {
                "" => c.attrs.get(EDGES).map(String::as_str),
                text => Some(text),
            };
            if let Some(words) = input.chip(at as usize).and_then(words) {
                edges.push(LabelSpacing::new(at, words.graphemes(true), c));
            } else if !split && let Some(ex) = input.example(at as usize) {
                edges.push(ex.spacing(ex.units.clone(), c));
            }
        }
        if split && !input.chips.is_empty() {
            edges.sort_unstable_by_key(|e| e.start);
        }
    }
    Labels { advances, edges }
}

pub(super) fn join(input: &Input, pieces: &mut Vec<Piece>) -> f64 {
    if input.inline.len() <= input.code.len() {
        return 0.;
    }
    let mut adjustment = 0.;
    let mut written = 0;
    let mut read = 0;
    while read < pieces.len() {
        pieces.swap(written, read);
        written += 1;
        read += 1;
        let (prefix, rest) = pieces.split_at_mut(written);
        let first = &mut prefix[written - 1];
        if first.space || first.units.is_empty() {
            continue;
        }
        let Some(ex) = input.example(first.units.start) else { continue };
        while first.units.end < ex.units.end && read < written + rest.len() {
            let at = read - written;
            let gap = rest[at].space;
            let Some(next) = rest.get(at + usize::from(gap)) else { break };
            if next.space || next.units.end > ex.units.end || next.units.start < first.units.end {
                break;
            }
            let Some(join) = input.code_join(next.units.start) else { break };
            if gap {
                let space = &rest[at];
                // A synthetic gap can follow a hyphen before Han. The
                // frame retains its width, without adding a glyph or
                // an editing position to the code's measured runs.
                if !space.units.is_empty() {
                    first.cuts.push((space.units.start - first.units.start, space.width));
                }
                first.width += space.width;
            } else {
                // At a bare hyphen both inner edges disappear.
                adjustment += join;
                first.width += join;
            }
            first.width += next.width;
            first.units.end = next.units.end;
            read += 1 + usize::from(gap);
        }
    }
    pieces.truncate(written);
    adjustment
}
