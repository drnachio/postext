//! Words of a drawn part that have no room on one line.
use crate::{Composer, ParagraphStyle, Result, WordDivision, vdt::PlacedLine};
use std::sync::Arc;

/// Mark the lines that end inside a word wider than its room.
pub(super) fn mark(
    worker: &mut Composer,
    text: &str,
    style: &ParagraphStyle,
    room: f64,
    lines: &mut [PlacedLine],
) -> Result<()> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let blank = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(char::is_whitespace);
    // The word looked at last, and whether it is wider than its room.
    let mut word = (0..0, false);
    for i in 1..lines.len() {
        let at = lines[i].line.source.start;
        if at == 0 || at >= units.len() || blank(&units[at - 1]) || blank(&units[at]) {
            continue;
        }
        if !word.0.contains(&at) {
            let from = units[..at].iter().rposition(blank).map_or(0, |n| n + 1);
            let to = units[at..].iter().position(blank).map_or(units.len(), |n| at + n);
            let alone = worker.plain(&String::from_utf16_lossy(&units[from..to]), style, 1e6)?;
            word = (from..to, alone.lines.iter().any(|l| l.natural > room));
        }
        if word.1 {
            let line = Arc::make_mut(&mut lines[i - 1].line);
            let kind = if line.hyphenated { WordDivision::Syllable } else { WordDivision::Character };
            line.word_divided = Some(kind);
        }
    }
    Ok(())
}
