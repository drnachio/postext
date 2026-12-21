//! Word intervals and optical fitting for U+3000 on horizontal lines.
use super::ink::{Context, Ink, Piece};
use crate::{Result, Typesetter};

/// The plain optimal solver can fit an entire word as one box. Recover
/// its measured parts after breaking. Keep the final remainder exact.
pub(super) fn split(
    worker: &mut Typesetter,
    ink: &mut Ink,
    ctx: &Context<'_>,
    pieces: &mut Vec<Piece>,
    mut piece: Piece,
) -> Result<()> {
    while piece.units.len() > 1 {
        let Some(n) = ctx.input.units[piece.units.start..piece.units.end - 1].iter().position(|&c| c == 0x3000) else {
            break;
        };
        let mut prefix = piece.clone();
        prefix.units.end = piece.units.start + n + 1;
        prefix.hyphen = false;
        prefix.width = ink.measure(worker, ctx, &prefix)?;
        piece.units.start = prefix.units.end;
        piece.width -= prefix.width;
        pieces.push(prefix);
    }
    pieces.push(piece);
    Ok(())
}

/// The formatted greedy breaker returns a contiguous word through
/// unused CJK opportunities. Keep the individual runs for drawing.
pub(super) fn join(ctx: &Context<'_>, pieces: &mut [Piece]) {
    let input = ctx.input;
    if input.boundaries.is_empty() || ctx.style.writing.vertical() {
        return;
    }
    for i in 1..pieces.len() {
        let (before, after) = pieces.split_at_mut(i);
        let last = &before[i - 1];
        let p = &mut after[0];
        let at = p.units.start;
        if last.units.end == at
            && at != 0
            && input.units[at - 1] == 0x3000
            && !last.space
            && !p.space
            && last.slot == p.slot
            && last.level == p.level
            && !last.hyphen
            && input.link_edges.binary_search(&(at as u32)).is_err()
        {
            p.continuation = true;
        }
    }
}
