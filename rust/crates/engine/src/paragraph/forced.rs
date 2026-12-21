//! A forced break consumes one source unit. It neither ends a paragraph
//! nor resets the running line index used by measures and insets.
use super::Result;

pub(super) const BREAKS: [char; 3] = ['\n', '\u{2028}', '\u{2029}'];

#[derive(Clone, Copy)]
pub(super) struct Segment<'a> {
    pub raw: &'a str,
    pub offset: usize,
    pub last: bool,
    pub start: usize,
    pub looseness: i32,
}

pub(super) struct Outcome<L> {
    pub lines: Vec<L>,
    pub runt: bool,
    pub emergency: bool,
}
impl<L> Outcome<L> {
    fn record(&mut self, (runt, emergency): (bool, bool)) {
        self.runt = runt;
        self.emergency |= emergency;
    }
}

pub(super) fn set<'a, L>(
    text: &'a str,
    wanted: i32,
    mut compose: impl FnMut(Segment<'a>, &mut Vec<L>) -> Result<(bool, bool)>,
) -> Result<Outcome<L>> {
    let mut result = Outcome { lines: Vec::new(), runt: false, emergency: false };
    let mut offset = 0;
    let mut trials = vec![];
    let mut parts = text.split(BREAKS).peekable();
    while let Some(raw) = parts.next() {
        let start = result.lines.len();
        let last = parts.peek().is_none();
        let separate = wanted != 0 && (!last || offset != 0);
        let piece = Segment { raw, offset, last, start, looseness: if separate { 0 } else { wanted } };
        let status = compose(piece, &mut result.lines)?;
        if separate {
            trials.push((piece, result.lines.len() - start, result.emergency));
        }
        result.record(status);
        if !last {
            offset += raw.encode_utf16().count() + 1;
        }
    }
    if trials.is_empty() {
        return Ok(result);
    }

    // Try the last segment first. Earlier pieces take up only what
    // remains of the requested difference in the total line count.
    let mut remaining = wanted;
    let mut scratch = vec![];
    for (piece, len, earlier_emergency) in trials.iter_mut().rev() {
        if *len == 0 {
            continue;
        }
        scratch.clear();
        let status = compose(Segment { looseness: remaining, ..*piece }, &mut scratch)?;
        let delta = scratch.len() as i64 - *len as i64;
        if delta.signum() == i64::from(remaining.signum()) {
            piece.looseness = remaining;
            remaining = (i64::from(remaining) - delta) as i32;
            if remaining == 0 {
                if piece.last {
                    // The common case. The tail has already been measured at
                    // the right position and no following inset can move.
                    result.lines.truncate(piece.start);
                    result.lines.append(&mut scratch);
                    result.emergency = *earlier_emergency;
                    result.record(status);
                    return Ok(result);
                }
                break;
            }
        }
    }
    if remaining == wanted {
        return Ok(result);
    }
    // A changed line count can alter the insets used by every later
    // segment. Rebuild them at their actual first line and source.
    let mut changed = trials.into_iter().skip_while(|(piece, ..)| piece.looseness == 0).peekable();
    if let Some((piece, _, earlier_emergency)) = changed.peek() {
        result.lines.truncate(piece.start);
        result.emergency = *earlier_emergency;
    }
    for (mut piece, ..) in changed {
        piece.start = result.lines.len();
        let status = compose(piece, &mut result.lines)?;
        result.record(status);
    }
    Ok(result)
}
