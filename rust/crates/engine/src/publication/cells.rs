//! Digits and marks that share one upright cell of vertical text.
use postext_measure::cjk::classes::{CjkRegion, is_upright_mark_pair_u16, is_vertical_cell};
use serde_json::Value;

/// The region of the text and the most digits that stand in one cell.
pub(super) fn settings(cjk: &Value) -> (CjkRegion, usize) {
    let region = match cjk["region"].as_str() {
        Some("japan") => CjkRegion::Japan,
        Some("taiwan") => CjkRegion::Taiwan,
        Some("hongKong") => CjkRegion::HongKong,
        _ => CjkRegion::Mainland,
    };
    (region, cjk["uprightDigits"].as_u64().unwrap_or(2).min(255) as usize)
}

/// Byte intervals of the groups set upright in a cell.
pub(super) fn upright(s: &str, region: CjkRegion, digits: usize) -> Vec<(usize, usize)> {
    let mut groups = Vec::new();
    if digits == 0 && region != CjkRegion::Japan {
        return groups;
    }
    let chars = s.char_indices().collect::<Vec<_>>();
    let utf16 = if region == CjkRegion::Japan { s.encode_utf16().collect() } else { Vec::new() };
    let c = |i: usize| chars.get(i).map_or('\0', |&(_, c)| c);
    let at = |i: usize| chars.get(i).map_or(s.len(), |&(pos, _)| pos);
    let mut i = 0;
    let mut units = 0;
    while i < chars.len() {
        let mut end = i + 1;
        if c(i).is_ascii_digit() {
            while c(end).is_ascii_digit() {
                end += 1
            }
            let left = c(i.wrapping_sub(1));
            let right = c(end);
            let stop = |g: char| matches!(g, ',' | '.' | ':' | '/' | '-' | '–');
            let grouped =
                (stop(left) && c(i.wrapping_sub(2)).is_ascii_digit()) || (stop(right) && c(end + 1).is_ascii_digit());
            let latin = |g: char| g.is_alphabetic() && !is_vertical_cell(g as u32);
            let neighbour = |g: char| {
                !g.is_whitespace()
                    && !matches!(
                        g,
                        '\u{ad}' | '\u{200b}'
                            ..='\u{200d}' | '\u{2060}' | '\u{feff}' | '–' | '—' | '‘' | '’' | '“' | '”'
                    )
            };
            if end - i <= digits && !left.is_ascii_alphabetic() && !right.is_ascii_alphabetic() && !grouped {
                let before = chars[..i].iter().rev().map(|&(_, g)| g).find(|&g| neighbour(g));
                let after = chars[end..].iter().map(|&(_, g)| g).find(|&g| neighbour(g));
                if !before.is_some_and(latin) || !after.is_some_and(latin) {
                    groups.push((at(i), at(end)))
                }
            }
        } else if is_upright_mark_pair_u16(&utf16, units, region) {
            end += 1;
            groups.push((at(i), at(end)))
        }
        units += chars[i..end].iter().map(|(_, x)| x.len_utf16()).sum::<usize>();
        i = end;
    }
    groups
}
