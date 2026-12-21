//! Breaks inside ordinary slash-separated words (#1164). URLs and DOIs
//! have their own punctuation rules. All indices are UTF-16 boundaries.
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

const SLASH: u16 = b'/' as u16;

fn word(c: char) -> bool {
    matches!(c.general_category_group(), GeneralCategoryGroup::Letter | GeneralCategoryGroup::Mark)
        || super::number::digit(c)
}

// The original rule counts three individual UTF-16 units on either
// side. Surrogate halves are never letters. The grapheme pass also
// removes opportunities immediately before a combining mark.
pub(super) fn ordinary(head: &[u16], tail: impl Iterator<Item = char>) -> bool {
    if head.len() < 4 {
        return false;
    }
    let left = &head[head.len() - 4..head.len() - 1];
    let mut tail = tail.filter(|&c| !matches!(c, '\u{ad}' | '\u{200b}'));
    for (n, &u) in left.iter().rev().enumerate() {
        let (Some(a), Some(b)) = (char::from_u32(u32::from(u)), tail.next()) else {
            return false;
        };
        if !word(a) || b.len_utf16() != 1 || !word(b) || (n == 0 && super::number::digit(a) && super::number::digit(b))
        {
            return false;
        }
    }
    true
}

// Slash row of the plain Latin-1 pair table in measure/plain/lineBreaks.ts.
pub(super) fn plain_after(c: char) -> bool {
    matches!(c as u32, 0xa1..=0xaa | 0xac | 0xae..=0xba | 0xbc..=0xff)
}

// A word that cannot fit an empty line may use even a short
// side. Keep the two slashes in a protocol or doubled pair together.
pub(super) fn emergency(word: &[u16]) -> impl Iterator<Item = usize> + '_ {
    word.windows(3)
        .enumerate()
        .filter_map(|(i, part)| (part[1] == SLASH && part[0] != SLASH && part[2] != SLASH).then_some(i + 2))
}

// The rich solver charges a discretionary mark as its own glyph.
// A kerning pair with the last letter must not change its cost.
pub(super) fn marked_width(
    worker: &mut crate::Typesetter,
    ink: &mut super::ink::Ink,
    ctx: &super::Context<'_>,
    piece: &super::ink::Piece,
) -> crate::Result<f64> {
    let mut head = piece.clone();
    head.hyphen = false;
    let mut mark = piece.clone();
    mark.units.start = mark.units.end;
    Ok(ink.measure(worker, ctx, &head)? + ink.measure(worker, ctx, &mark)?)
}
