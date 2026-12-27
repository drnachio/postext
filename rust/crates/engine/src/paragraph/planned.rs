//! The optimal lines of a text that the kernel does not measure: a word of
//! joined letters whose style changes inside it, or that touches a code.
use super::Widths;
use super::general::Unit;
use super::ink::{Context, Ink};
use crate::{Alignment, Result, Typesetter};
use postext_linebreak::{Breaker, ItemKind, Items, KP_INFINITY, Options, RAGGED_SPACE_RATIO};
use postext_measure::rich::{
    kashida::{KashidaPointCache, mark_kashida_capacity},
    tokenize::{Token, joining_script_in},
};
use std::vec::IntoIter;

/// Badness of a division of a word.
const DIVISION: f64 = 50.;
/// Give of the glue that closes a paragraph.
const CLOSING: f64 = 9_007_199_254_740_991.;
// Flags of the items of the breaker.
const FLAGGED: u8 = 1;
const ZONED: u8 = 2;
const WORD_SPACE: u8 = 8;

/// The token that each line stops before, and whether it adds a hyphen.
pub(super) type Ends = IntoIter<(usize, bool)>;

/// Whether joined letters meet the edge of a run without a space between.
fn met(ctx: &Context<'_>) -> bool {
    let units = &ctx.input.units;
    let joins = |at: usize| joining_script_in(&units[at..at + 1]);
    ctx.input.spans.iter().map(|s| s.start as usize).filter(|&at| at > 0 && at < units.len()).any(|at| {
        let blank = |u: u16| char::from_u32(u.into()).is_some_and(char::is_whitespace);
        !blank(units[at - 1]) && !blank(units[at]) && (joins(at - 1) || joins(at))
    })
}

/// The room that kashida gives to each word. Runs of one word count as one,
/// in the face of the longest.
fn give(worker: &mut Typesetter, ctx: &Context<'_>, tokens: &[Unit]) -> Option<Vec<f64>> {
    let mut out = vec![0.; tokens.len()];
    let Some((preset, count, length)) = ctx.style.kashida.filter(|_| ctx.style.align == Alignment::Justify) else {
        return Some(out);
    };
    let mut words = vec![];
    let mut places = vec![];
    let mut i = 0;
    while i < tokens.len() {
        let from = i;
        let first = &tokens[i].piece;
        let mut longest = first;
        i += 1;
        while i < tokens.len()
            && tokens[i - 1].end.is_none()
            && !tokens[i].piece.space
            && tokens[i].piece.level == first.level
        {
            if tokens[i].piece.units.len() > longest.units.len() {
                longest = &tokens[i].piece;
            }
            i += 1;
        }
        let units = first.units.start..tokens[i - 1].piece.units.end;
        if first.space || ctx.input.is_rigid(units.start) || ctx.input.fixed(units.start) {
            continue;
        }
        places.push(from);
        words.push(Token {
            start: units.start as u32,
            len: units.len() as u32,
            bold: false,
            italic: false,
            font_slot: longest.slot as u8,
            is_space: false,
            width: 0.,
            hyphen_width: 0.,
            bp_start: 0,
            bp_count: 0,
            kashida: 0.,
            script_context: 0,
            script_rtl: false,
            own_pieces: false,
            own_spacing: 0.,
        });
    }
    let mut points = KashidaPointCache::new();
    mark_kashida_capacity(
        &mut worker.registry,
        &mut worker.words,
        &mut points,
        &ctx.faces.specs,
        &ctx.input.units,
        &mut words,
        preset,
        count,
        length,
    )
    .then(|| {
        words.iter().zip(places).for_each(|(word, at)| out[at] = word.kashida);
        out
    })
}

/// Choose the ends of the lines all at once. Nothing when the text needs no
/// such choice, or when a word is wider than its line.
pub(super) fn ends(
    worker: &mut Typesetter,
    ink: &mut Ink,
    ctx: &Context<'_>,
    widths: &Widths<'_>,
    tokens: &[Unit],
) -> Result<Option<Ends>> {
    let p = ctx.style;
    let input = ctx.input;
    if !p.optimal || tokens.is_empty() || !(met(ctx) || super::script::labelled(worker, ctx)) {
        return Ok(None);
    }
    let Some(kashida) = give(worker, ctx, tokens) else { return Ok(None) };
    let ragged = p.align != Alignment::Justify;
    let space = ctx.faces.space;
    let (stretch, shrink) = if ragged { (0., 0.) } else { (space * (p.max_space - 1.), space * (1. - p.min_space)) };
    let mut items = Items::default();
    // The token that a line starts with after a break at each item.
    let mut after = vec![];
    for (i, token) in tokens.iter().enumerate() {
        let piece = &token.piece;
        if piece.space {
            let cost = input.costs.get(input.costs.partition_point(|c| (c.0 as usize) < piece.units.start));
            let cost = cost.filter(|c| (c.0 as usize) < piece.units.end).map_or(0., |c| c.1);
            items.push(ItemKind::Glue, piece.width, stretch, shrink, cost, WORD_SPACE, 0., 0., 0.);
            after.push((i + 1, false));
            continue;
        }
        items.push(ItemKind::Box, piece.width, kashida[i], 0., 0., 0, 0., 0., 0.);
        after.push((i + 1, false));
        let Some(next) = tokens.get(i + 1).filter(|t| !t.piece.space) else { continue };
        if let Some(join) = input.code_join(next.piece.units.start) {
            items.push(ItemKind::Glue, join, 0., 0., 0., 0, 0., 0., 0.);
            after.push((i + 1, false));
        } else if token.end.is_some() && input.breaks.binary_search_by_key(&(piece.units.end as u32), |b| b.at).is_ok()
        {
            let hyphen = token.end == Some(true);
            let own = !hyphen || input.authored_break(piece.units.end);
            let flags = if own { FLAGGED } else { FLAGGED | ZONED };
            let mut width = 0.;
            if hyphen {
                let mut with = piece.clone();
                with.hyphen = true;
                width = ink.measure(worker, ctx, &with)? - piece.width;
            }
            items.push(ItemKind::Penalty, width, 0., 0., DIVISION, flags, 0., 0., 0.);
            after.push((i + 1, hyphen));
        }
    }
    items.push(ItemKind::Glue, 0., CLOSING, 0., 0., 0, 0., 0., 0.);
    items.push(ItemKind::Penalty, 0., 0., 0., -KP_INFINITY, 0, 0., 0., 0.);
    after.extend([(tokens.len(), false); 2]);
    let mut options = Options {
        widths: widths.sizes.clone(),
        uniform_from: Some((widths.sizes.len() - 1) as u32),
        normal_space_width: space,
        max_stretch_ratio: if ragged { 1. } else { p.max_space },
        runt_penalty: p.runt.0,
        runt_min_width: least(ctx),
        runt_graded: p.runt.2,
        avoid_hyphen_at_lines: widths.avoid.to_vec(),
        looseness: widths.looseness,
        ragged_stretch: if ragged { RAGGED_SPACE_RATIO * p.text.size } else { 0. },
        hyphenation_zone: p.zone,
        ..Options::default()
    };
    options.rules.ladder_run = if p.ladder.1 > 0. { p.ladder.0 } else { 0 };
    options.rules.ladder_demerits = p.ladder.1;
    options.rules.last_word_demerits = p.last_word_cost;
    options.rules.extra_hyphen_penalty = p.hyphen_cost;
    let mut breaker = Breaker::new();
    let ends: Vec<_> = breaker.breakpoints(&items, &options).iter().map(|&at| after[at as usize]).collect();
    let mut from = 0;
    for (n, &(end, _)) in ends.iter().enumerate() {
        let line = tokens[from..end].iter().filter(|t| !t.piece.space);
        if line.map(|t| t.piece.width).sum::<f64>() > widths.at(n).0 + 0.5 {
            return Ok(None);
        }
        from = end;
    }
    Ok((!ends.is_empty()).then(|| ends.into_iter()))
}

/// Width under which the last line is a runt.
pub(super) fn least(ctx: &Context<'_>) -> f64 {
    if ctx.style.runt.0 > 0. { ctx.style.runt.1 * ctx.faces.space } else { 0. }
}
