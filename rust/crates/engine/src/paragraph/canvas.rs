//! The words in which a browser's canvas shapes a string. A CJK character
//! ends the word before it and opens one that holds the marks after it, so
//! a face kerns `が、` but not `える`. Text is measured and painted in
//! those words, as in 1.x (`shaping/canvasWords.ts`).
use std::ops::Range;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

/// No CJK character is below this one.
const FIRST: char = '\u{2020}';
/// Characters that end the word before them.
const BASE: &[(u32, u32)] = &[
    (0x2020, 0x2021),
    (0x2030, 0x2030),
    (0x203B, 0x203C),
    (0x2042, 0x2042),
    (0x2047, 0x2049),
    (0x2051, 0x2051),
    (0x2100, 0x2100),
    (0x2103, 0x2103),
    (0x2105, 0x2105),
    (0x2109, 0x210A),
    (0x2113, 0x2113),
    (0x2116, 0x2116),
    (0x2121, 0x2121),
    (0x212B, 0x212B),
    (0x213B, 0x213B),
    (0x2150, 0x2152),
    (0x2156, 0x215A),
    (0x2160, 0x216B),
    (0x2170, 0x217B),
    (0x217F, 0x217F),
    (0x2189, 0x2189),
    (0x2194, 0x2195),
    (0x2307, 0x2307),
    (0x2312, 0x2312),
    (0x231A, 0x231B),
    (0x2329, 0x2329),
    (0x23BE, 0x23CC),
    (0x23CE, 0x23CE),
    (0x23E9, 0x23EC),
    (0x23F0, 0x23F0),
    (0x23F3, 0x23F3),
    (0x2423, 0x2423),
    (0x2460, 0x2492),
    (0x249C, 0x24FF),
    (0x25A0, 0x25A2),
    (0x25AA, 0x25AB),
    (0x25B1, 0x25B3),
    (0x25B6, 0x25B7),
    (0x25BC, 0x25BD),
    (0x25C0, 0x25C1),
    (0x25C6, 0x25C7),
    (0x25C9, 0x25C9),
    (0x25CB, 0x25CC),
    (0x25CE, 0x25D3),
    (0x25E2, 0x25E6),
    (0x25EF, 0x25EF),
    (0x25FD, 0x25FE),
    (0x2600, 0x2603),
    (0x2605, 0x2606),
    (0x260E, 0x260E),
    (0x2614, 0x2617),
    (0x261D, 0x261D),
    (0x2620, 0x2620),
    (0x2640, 0x2640),
    (0x2642, 0x2642),
    (0x2648, 0x2653),
    (0x2660, 0x266F),
    (0x2672, 0x267D),
    (0x267F, 0x267F),
    (0x2693, 0x2693),
    (0x2695, 0x2696),
    (0x26A0, 0x26A1),
    (0x26A7, 0x26A7),
    (0x26AA, 0x26AB),
    (0x26BD, 0x26BE),
    (0x26C4, 0x26C5),
    (0x26CE, 0x26CE),
    (0x26D3, 0x26D4),
    (0x26EA, 0x26EA),
    (0x26F2, 0x26F3),
    (0x26F5, 0x26F5),
    (0x26F9, 0x26FA),
    (0x26FD, 0x26FD),
    (0x2705, 0x2705),
    (0x2708, 0x2708),
    (0x270A, 0x270D),
    (0x2713, 0x2713),
    (0x271A, 0x271A),
    (0x2728, 0x2728),
    (0x273F, 0x2740),
    (0x2744, 0x2744),
    (0x274C, 0x274C),
    (0x274E, 0x274E),
    (0x2753, 0x2757),
    (0x2763, 0x2764),
    (0x2776, 0x277F),
    (0x2795, 0x2797),
    (0x27A1, 0x27A1),
    (0x27B0, 0x27B0),
    (0x27BF, 0x27BF),
    (0x2B1A, 0x2B1C),
    (0x2B50, 0x2B50),
    (0x2B55, 0x2B55),
    (0x2E80, 0x2FDF),
    (0x2FF0, 0x3004),
    (0x3006, 0x3029),
    (0x3030, 0x3030),
    (0x3036, 0x303A),
    (0x303C, 0x303F),
    (0x3041, 0x3096),
    (0x309F, 0x309F),
    (0x30A1, 0x30FA),
    (0x30FF, 0x30FF),
    (0x3105, 0x312F),
    (0x3190, 0x31E5),
    (0x31EF, 0x31EF),
    (0x3220, 0x325F),
    (0x327F, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xF900, 0xFAFF),
    (0xFE10, 0xFE12),
    (0xFE19, 0xFE19),
    (0xFE30, 0xFE52),
    (0xFE54, 0xFE66),
    (0xFE68, 0xFE6B),
    (0xFF01, 0xFF0C),
    (0xFF0E, 0xFF1A),
    (0xFF1D, 0xFF1D),
    (0xFF1F, 0xFF3D),
    (0xFF3F, 0xFF3F),
    (0xFF41, 0xFF6F),
    (0xFF71, 0xFF9D),
    (0xFFA0, 0xFFDC),
    (0xFFE0, 0xFFE2),
    (0xFFE4, 0xFFE6),
    (0xFFE8, 0xFFEE),
    (0x1F000, 0x1FAFF),
    (0x20000, 0x3FFFF),
];
/// Marks and modifier letters. They open a word but never end one.
const MODIFIERS: &[(u32, u32)] = &[
    (0x3005, 0x3005),
    (0x302A, 0x302D),
    (0x3031, 0x3035),
    (0x303B, 0x303B),
    (0x3099, 0x309E),
    (0x30FC, 0x30FE),
    (0xFF3E, 0xFF3E),
    (0xFF40, 0xFF40),
    (0xFF70, 0xFF70),
    (0xFF9E, 0xFF9F),
    (0xFFE3, 0xFFE3),
];

fn within(table: &[(u32, u32)], c: char) -> bool {
    let c = c as u32;
    table.get(table.partition_point(|&(_, end)| end < c)).is_some_and(|&(start, _)| start <= c)
}
/// The ideographs of most texts, known without a look in the tables.
pub(super) fn ideograph(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}
fn base(c: char) -> bool {
    c >= FIRST && (ideograph(c) || within(BASE, c))
}
pub(super) fn cjk(c: char) -> bool {
    c >= FIRST && (ideograph(c) || within(BASE, c) || within(MODIFIERS, c))
}
fn joins(c: char) -> bool {
    if ideograph(c) {
        return false;
    }
    c == '\u{200d}'
        || c.general_category_group() == GeneralCategoryGroup::Mark
        || matches!(c.general_category(), GeneralCategory::ModifierLetter | GeneralCategory::ModifierSymbol)
}
fn scripted(c: char) -> bool {
    ideograph(c) || !matches!(c.script(), Script::Common | Script::Inherited)
}

/// Whether a run may hold more than one word. Spaces are pieces already.
pub(super) fn may_cut(s: &str) -> bool {
    !s.is_ascii() && s.chars().any(cjk) && s.chars().nth(1).is_some()
}

/// Byte ranges of the words of `s`.
pub(super) fn words(s: &str) -> impl Iterator<Item = Range<usize>> {
    let mut chars = s.char_indices().peekable();
    let delimiter = |c| matches!(c, ' ' | '\t');
    std::iter::from_fn(move || {
        let (start, first) = chars.next()?;
        if delimiter(first) {
            return Some(start..start + 1);
        }
        if !cjk(first) {
            while chars.next_if(|&(_, c)| !delimiter(c) && !base(c)).is_some() {}
        } else {
            let mut named = scripted(first);
            while let Some(&(_, c)) = chars.peek() {
                if !joins(c) {
                    if !cjk(c) || named && scripted(c) {
                        break;
                    }
                    named |= scripted(c);
                }
                chars.next();
            }
        }
        Some(start..chars.peek().map_or(s.len(), |&(at, _)| at))
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_ideographs_are_what_the_tables_say() {
        use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};
        use unicode_script::{Script, UnicodeScript};
        for c in '\u{4e00}'..='\u{9fff}' {
            assert!(super::ideograph(c) && super::within(super::BASE, c), "{c}");
            assert_eq!((c.script(), c.general_category()), (Script::Han, GeneralCategory::OtherLetter), "{c}");
        }
    }

    #[test]
    fn a_word_holds_one_character_and_the_marks_after_it() {
        let cut = |s: &'static str| super::words(s).map(|r| &s[r]).collect::<Vec<_>>();
        assert_eq!(cut("える"), ["え", "る"]);
        assert_eq!(cut("が、「水」と"), ["が、「", "水」", "と"]);
        assert_eq!(cut("「水ー々"), ["「水ー々"]);
        assert_eq!(cut("Wang Wei"), ["Wang", " ", "Wei"]);
        assert_eq!(cut("500円玉2"), ["500", "円", "玉", "2"]);
        assert_eq!(cut("が\u{3099}き"), ["が\u{3099}", "き"]);
    }
}
