//! Words of the scripts whose letters join into clusters, such as
//! Devanagari and Thai. The host of 1.x measured them. A native caller
//! needs each of their pieces, since a line may end inside such a word.
use super::{FontSpec, ShaperRegistry, classify_verified_bmp, is_run_break_bmp};
use crate::glyph_fallback::skipped;
use postext_shaping::{Direction, script_from_tag};
use unicode_script::{Script, UnicodeScript};

/// The left-to-right blocks beyond the verified repertoire, and joiners.
fn clustered(c: u16) -> bool {
    matches!(
        c,
        0x0900..=0x10ff
            | 0x1200..=0x17ff
            | 0x1900..=0x1cff
            | 0x200c
            | 0x200d
            | 0xa800..=0xa83f
            | 0xa880..=0xa95f
            | 0xa980..=0xabff
    )
}

/// Symbols and enclosed characters set as Western text. The host of 1.x
/// measured these words too.
fn symbol(c: u16) -> bool {
    matches!(c, 0x2100..=0x218f | 0x2300..=0x2bff) || crate::cjk::classes::is_unit_square(u32::from(c))
}

fn script(units: &[u16]) -> Option<Script> {
    let mut all = units.iter().filter_map(|&c| char::from_u32(u32::from(c))).map(|c| c.script());
    all.find(|s| !matches!(s, Script::Common | Script::Inherited | Script::Unknown))
}

/// Advance of a left-to-right word, or None when it holds anything else.
pub(super) fn advance(reg: &mut ShaperRegistry, font: &FontSpec, text: &[u16]) -> Option<f64> {
    let known = |c: u16| {
        clustered(c)
            || symbol(c)
            || c > 0x20 && !is_run_break_bmp(c) && classify_verified_bmp(c).is_some_and(|(_, rtl)| !rtl)
    };
    if !text.iter().any(|&c| clustered(c) || symbol(c)) || !text.iter().all(|&c| known(c)) {
        return None;
    }
    let mut width = 0.;
    let mut run: Option<(usize, usize, Option<Script>)> = None;
    let mut at = 0;
    while at <= text.len() {
        let mut end = at + 1;
        while end < text.len() && (skipped(text[end]) || text[end - 1] == 0x200d) {
            end += 1;
        }
        let cluster = text.get(at..end).unwrap_or_default();
        let face = font.cluster_face(reg, cluster.iter().copied().map(u32::from));
        let tag = script(cluster);
        if let Some((from, last, own)) = run {
            if !cluster.is_empty() && face == last && (own.is_none() || tag.is_none() || own == tag) {
                run = Some((from, last, own.or(tag)));
                at = end;
                continue;
            }
            let slot = font.stack()[last];
            let (dir, script) = (Direction::LeftToRight, own.and_then(|s| script_from_tag(s.as_iso15924_tag())));
            let (id, features) = (slot.font_id, slot.feat_id);
            let m = reg.measure_utf16(id, text, from, at, dir, script, font.lang_id, features, 0., 0., None, false);
            width += m.advance * font.px / f64::from(slot.upem);
        }
        run = Some((at, face, tag));
        at = end;
    }
    Some(width)
}
