//! CJK character classes, line-break rules (clreq / GB/T 15834 / JLReq),
//! and UAX #50 vertical orientation tables (#2406 Phase 3B).

use crate::word_measure::{FontSpec, WordMeasureCache};
use postext_shaping::ShaperRegistry;

/// CJK region matching `CjkRegion` in TS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CjkRegion {
    Mainland = 0,
    Taiwan = 1,
    HongKong = 2,
    Japan = 3,
}

impl CjkRegion {
    #[inline]
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Taiwan,
            2 => Self::HongKong,
            3 => Self::Japan,
            _ => Self::Mainland,
        }
    }
}

/// Line-break strictness level matching `CjkLineBreakLevel` in TS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CjkLineBreakLevel {
    None = 0,
    Basic = 1,
    Gb = 2,
    Strict = 3,
    JaVeryStrict = 4,
    JaStrict = 5,
    JaLoose = 6,
}

impl CjkLineBreakLevel {
    #[inline]
    pub fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::None,
            1 => Self::Basic,
            2 => Self::Gb,
            3 => Self::Strict,
            4 => Self::JaVeryStrict,
            5 => Self::JaStrict,
            6 => Self::JaLoose,
            _ => Self::Gb,
        }
    }

    #[inline]
    pub fn is_japanese(self) -> bool {
        matches!(self, Self::JaVeryStrict | Self::JaStrict | Self::JaLoose)
    }
}

/// Character class matching `CjkClass` in `cjkClasses.ts`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum CjkClass {
    #[default]
    Ideograph = 0,
    Opening = 1,
    Closing = 2,
    Pause = 3,
    Stop = 4,
    Interpunct = 5,
    Iteration = 6,
    Dash = 7,
    Ellipsis = 8,
    Connector = 9,
    Solidus = 10,
    IdeoSpace = 11,
    Prefix = 12,
    Postfix = 13,
    Western = 14,
    Zwsp = 15,
}

impl CjkClass {
    /// A word edge protected by keep-all. The boundary of a punctuation
    /// mark still obeys the language's line-start and line-end rules.
    pub fn letter_edge(self) -> bool {
        matches!(self, Self::Ideograph | Self::Iteration | Self::Western | Self::Prefix | Self::Postfix)
    }
}

/// Refined break class matching `CjkBreakClass` in `cjkClasses.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CjkBreakClass {
    Ideograph = 0,
    Opening = 1,
    Closing = 2,
    Pause = 3,
    Stop = 4,
    Interpunct = 5,
    Iteration = 6,
    Dash = 7,
    Ellipsis = 8,
    Connector = 9,
    Solidus = 10,
    IdeoSpace = 11,
    Prefix = 12,
    Postfix = 13,
    Western = 14,
    Zwsp = 15,
    SmallKana = 16,
    Prolonged = 17,
    KanjiIteration = 18,
    Hyphen = 19,
    Dividing = 20,
    MiddleDot = 21,
    Inseparable = 22,
}

impl From<CjkClass> for CjkBreakClass {
    #[inline]
    fn from(c: CjkClass) -> Self {
        match c {
            CjkClass::Ideograph => Self::Ideograph,
            CjkClass::Opening => Self::Opening,
            CjkClass::Closing => Self::Closing,
            CjkClass::Pause => Self::Pause,
            CjkClass::Stop => Self::Stop,
            CjkClass::Interpunct => Self::Interpunct,
            CjkClass::Iteration => Self::Iteration,
            CjkClass::Dash => Self::Dash,
            CjkClass::Ellipsis => Self::Ellipsis,
            CjkClass::Connector => Self::Connector,
            CjkClass::Solidus => Self::Solidus,
            CjkClass::IdeoSpace => Self::IdeoSpace,
            CjkClass::Prefix => Self::Prefix,
            CjkClass::Postfix => Self::Postfix,
            CjkClass::Western => Self::Western,
            CjkClass::Zwsp => Self::Zwsp,
        }
    }
}

#[inline]
pub fn is_unit_square(cp: u32) -> bool {
    (0x3371..=0x337A).contains(&cp) || (0x3380..=0x33DF).contains(&cp) || cp == 0x33FF
}

#[inline]
pub fn is_fullwidth_digit(cp: u32) -> bool {
    (0xFF10..=0xFF19).contains(&cp)
}

#[inline]
pub fn is_fullwidth_alnum(cp: u32) -> bool {
    (0xFF10..=0xFF19).contains(&cp) || (0xFF21..=0xFF3A).contains(&cp) || (0xFF41..=0xFF5A).contains(&cp)
}

#[inline]
pub fn is_enclosed_alphanumeric(cp: u32) -> bool {
    (0x2460..=0x24FF).contains(&cp) || (0x2776..=0x2793).contains(&cp)
}

#[inline]
pub fn is_breaking_space_code(cp: u16) -> bool {
    if cp == 0x20 {
        return true;
    }
    if cp > 0x20 {
        if !(0x1680..0x3000).contains(&cp) {
            return false;
        }
        return cp == 0x1680
            || ((0x2000..=0x200A).contains(&cp) && cp != 0x2007)
            || cp == 0x2028
            || cp == 0x2029
            || cp == 0x205F;
    }
    (0x09..=0x0D).contains(&cp)
}

#[inline]
pub fn is_shared_mark_code(cp: u16) -> bool {
    matches!(cp, 0x201C | 0x201D | 0x2018 | 0x2019 | 0x2026 | 0x22EF | 0x2014 | 0x2015 | 0x00B7 | 0x2027)
}

#[inline]
pub fn is_pairable_code(cp: u16) -> bool {
    matches!(cp, 0x2014 | 0x2015 | 0x2026 | 0x22EF)
}

#[inline]
pub fn is_question_mark(cp: u16) -> bool {
    matches!(cp, 0xFF1F | 0xFF01 | 0x203C | 0x2047 | 0x2048 | 0x2049)
}

#[inline]
pub fn is_kanji_digit(cp: u16) -> bool {
    matches!(cp, 0x3007 | 0x4E00 | 0x4E8C | 0x4E09 | 0x56DB | 0x4E94 | 0x516D | 0x4E03 | 0x516B | 0x4E5D | 0x5341)
}

/// Exact BMP `\p{Extended_Pictographic}` ranges for `cp >= 0x2190`.
const EXT_PICT_BMP: &[(u16, u16)] = &[
    (0x2194, 0x2199),
    (0x21A9, 0x21AA),
    (0x231A, 0x231B),
    (0x2328, 0x2328),
    (0x23CF, 0x23CF),
    (0x23E9, 0x23F3),
    (0x23F8, 0x23FA),
    (0x24C2, 0x24C2),
    (0x25AA, 0x25AB),
    (0x25B6, 0x25B6),
    (0x25C0, 0x25C0),
    (0x25FB, 0x25FE),
    (0x2600, 0x2604),
    (0x260E, 0x260E),
    (0x2611, 0x2611),
    (0x2614, 0x2615),
    (0x2618, 0x2618),
    (0x261D, 0x261D),
    (0x2620, 0x2620),
    (0x2622, 0x2623),
    (0x2626, 0x2626),
    (0x262A, 0x262A),
    (0x262E, 0x262F),
    (0x2638, 0x263A),
    (0x2640, 0x2640),
    (0x2642, 0x2642),
    (0x2648, 0x2653),
    (0x265F, 0x2660),
    (0x2663, 0x2663),
    (0x2665, 0x2666),
    (0x2668, 0x2668),
    (0x267B, 0x267B),
    (0x267E, 0x267F),
    (0x2692, 0x2697),
    (0x2699, 0x2699),
    (0x269B, 0x269C),
    (0x26A0, 0x26A1),
    (0x26A7, 0x26A7),
    (0x26AA, 0x26AB),
    (0x26B0, 0x26B1),
    (0x26BD, 0x26BE),
    (0x26C4, 0x26C5),
    (0x26C8, 0x26C8),
    (0x26CE, 0x26CF),
    (0x26D1, 0x26D1),
    (0x26D3, 0x26D4),
    (0x26E9, 0x26EA),
    (0x26F0, 0x26F5),
    (0x26F7, 0x26FA),
    (0x26FD, 0x26FD),
    (0x2702, 0x2702),
    (0x2705, 0x2705),
    (0x2708, 0x270D),
    (0x270F, 0x270F),
    (0x2712, 0x2712),
    (0x2714, 0x2714),
    (0x2716, 0x2716),
    (0x271D, 0x271D),
    (0x2721, 0x2721),
    (0x2728, 0x2728),
    (0x2733, 0x2734),
    (0x2744, 0x2744),
    (0x2747, 0x2747),
    (0x274C, 0x274C),
    (0x274E, 0x274E),
    (0x2753, 0x2755),
    (0x2757, 0x2757),
    (0x2763, 0x2764),
    (0x2795, 0x2797),
    (0x27A1, 0x27A1),
    (0x27B0, 0x27B0),
    (0x27BF, 0x27BF),
    (0x2934, 0x2935),
    (0x2B05, 0x2B07),
    (0x2B1B, 0x2B1C),
    (0x2B50, 0x2B50),
    (0x2B55, 0x2B55),
    (0x3030, 0x3030),
    (0x303D, 0x303D),
    (0x3297, 0x3297),
    (0x3299, 0x3299),
];

#[inline]
fn in_ranges16(ranges: &[(u16, u16)], c: u16) -> bool {
    let mut lo = 0;
    let mut hi = ranges.len();
    while lo < hi {
        let mid = lo + ((hi - lo) >> 1);
        let (a, b) = ranges[mid];
        if c < a {
            hi = mid;
        } else if c > b {
            lo = mid + 1;
        } else {
            return true;
        }
    }
    false
}

/// Unicode 17.0 Extended_Pictographic in plane 1. Subtract 0x10000
/// to use the same compact range lookup as for the BMP. The two tables
/// agree with the Unicode property in the reference host.
const EXT_PICT_PLANE_1: &[(u16, u16)] = &[
    (0xF004, 0xF004),
    (0xF02C, 0xF02F),
    (0xF094, 0xF09F),
    (0xF0AF, 0xF0B0),
    (0xF0C0, 0xF0C0),
    (0xF0CF, 0xF0D0),
    (0xF0F6, 0xF0FF),
    (0xF170, 0xF171),
    (0xF17E, 0xF17F),
    (0xF18E, 0xF18E),
    (0xF191, 0xF19A),
    (0xF1AE, 0xF1E5),
    (0xF201, 0xF20F),
    (0xF21A, 0xF21A),
    (0xF22F, 0xF22F),
    (0xF232, 0xF23A),
    (0xF23C, 0xF23F),
    (0xF249, 0xF25F),
    (0xF266, 0xF321),
    (0xF324, 0xF393),
    (0xF396, 0xF397),
    (0xF399, 0xF39B),
    (0xF39E, 0xF3F0),
    (0xF3F3, 0xF3F5),
    (0xF3F7, 0xF3FA),
    (0xF400, 0xF4FD),
    (0xF4FF, 0xF53D),
    (0xF549, 0xF54E),
    (0xF550, 0xF567),
    (0xF56F, 0xF570),
    (0xF573, 0xF57A),
    (0xF587, 0xF587),
    (0xF58A, 0xF58D),
    (0xF590, 0xF590),
    (0xF595, 0xF596),
    (0xF5A4, 0xF5A5),
    (0xF5A8, 0xF5A8),
    (0xF5B1, 0xF5B2),
    (0xF5BC, 0xF5BC),
    (0xF5C2, 0xF5C4),
    (0xF5D1, 0xF5D3),
    (0xF5DC, 0xF5DE),
    (0xF5E1, 0xF5E1),
    (0xF5E3, 0xF5E3),
    (0xF5E8, 0xF5E8),
    (0xF5EF, 0xF5EF),
    (0xF5F3, 0xF5F3),
    (0xF5FA, 0xF64F),
    (0xF680, 0xF6C5),
    (0xF6CB, 0xF6D2),
    (0xF6D5, 0xF6E5),
    (0xF6E9, 0xF6E9),
    (0xF6EB, 0xF6F0),
    (0xF6F3, 0xF6FF),
    (0xF7DA, 0xF7FF),
    (0xF80C, 0xF80F),
    (0xF848, 0xF84F),
    (0xF85A, 0xF85F),
    (0xF888, 0xF88F),
    (0xF8AE, 0xF8AF),
    (0xF8BC, 0xF8BF),
    (0xF8C2, 0xF8CF),
    (0xF8D9, 0xF8FF),
    (0xF90C, 0xF93A),
    (0xF93C, 0xF945),
    (0xF947, 0xF9FF),
    (0xFA58, 0xFA5F),
    (0xFA6E, 0xFAFF),
    (0xFC00, 0xFFFD),
];

#[inline]
fn is_extended_pictographic(cp: u32) -> bool {
    match cp {
        0x2190..=0xFFFF => in_ranges16(EXT_PICT_BMP, cp as u16),
        0x10000..=0x1FFFF => in_ranges16(EXT_PICT_PLANE_1, (cp - 0x10000) as u16),
        _ => false,
    }
}

#[inline]
pub fn is_cjk_code_point(cp: u32, enclosed_as_cjk: bool) -> bool {
    if (0x4E00..=0x9FFF).contains(&cp) {
        return true;
    }
    if (0x3000..=0x4DBF).contains(&cp) {
        return !((0x3371..=0x33FF).contains(&cp) && is_unit_square(cp));
    }
    if (0x2460..=0x2793).contains(&cp) && is_enclosed_alphanumeric(cp) {
        return enclosed_as_cjk;
    }
    (0x1100..=0x11FF).contains(&cp)
        || (0x2E80..=0x2FDF).contains(&cp)
        || (0x2FF0..=0x2FFF).contains(&cp)
        || (0xA960..=0xA97F).contains(&cp)
        || (0xAC00..=0xD7FF).contains(&cp)
        || (0xF900..=0xFAFF).contains(&cp)
        || (0xFE10..=0xFE1F).contains(&cp)
        || (0xFE30..=0xFE6F).contains(&cp)
        || (0xFF00..=0xFFEF).contains(&cp)
        || (0x16FE0..=0x16FFF).contains(&cp)
        || (0x1B000..=0x1B16F).contains(&cp)
        || (0x1F200..=0x1F2FF).contains(&cp)
        || (0x20000..=0x3FFFF).contains(&cp)
}

#[inline]
pub fn char_class_mapped(cp: u32) -> Option<CjkClass> {
    match cp {
        0x3000 => Some(CjkClass::IdeoSpace),
        0x200B => Some(CjkClass::Zwsp),
        0xFF08 | 0x3014 | 0xFF3B | 0xFF5B | 0x3010 | 0x3016 | 0x300A | 0x3008 | 0x300C | 0x300E | 0x3018 | 0x301A
        | 0x301D | 0x201C | 0x2018 | 0x0028 | 0x005B | 0x007B | 0x00AB | 0x2039 | 0xFE35 | 0xFE37 | 0xFE39 | 0xFE3B
        | 0xFE3D | 0xFE3F | 0xFE41 | 0xFE43 | 0xFE47 | 0xFE59 | 0xFE5B | 0xFE5D | 0xFE17 | 0xFF5F | 0xFF62 | 0x2985 => {
            Some(CjkClass::Opening)
        }
        0xFF09 | 0x3015 | 0xFF3D | 0xFF5D | 0x3011 | 0x3017 | 0x300B | 0x3009 | 0x300D | 0x300F | 0x3019 | 0x301B
        | 0x301E | 0x301F | 0x201D | 0x2019 | 0x0029 | 0x005D | 0x007D | 0x00BB | 0x203A | 0xFE36 | 0xFE38 | 0xFE3A
        | 0xFE3C | 0xFE3E | 0xFE40 | 0xFE42 | 0xFE44 | 0xFE48 | 0xFE5A | 0xFE5C | 0xFE5E | 0xFE18 | 0xFF60 | 0xFF63
        | 0x2986 => Some(CjkClass::Closing),
        0x3001 | 0xFF0C | 0xFF1B | 0xFF1A | 0x002C | 0x003B | 0x003A | 0xFE50 | 0xFE51 | 0xFE54 | 0xFE55 | 0xFE10
        | 0xFE11 | 0xFE13 | 0xFE14 | 0xFF64 => Some(CjkClass::Pause),
        0x3002 | 0xFF0E | 0xFF01 | 0xFF1F | 0x002E | 0x0021 | 0x003F | 0x203C | 0x2047 | 0x2048 | 0x2049 | 0xFE52
        | 0xFE56 | 0xFE57 | 0xFE12 | 0xFE15 | 0xFE16 | 0xFF61 => Some(CjkClass::Stop),
        0x00B7 | 0x2027 | 0x30FB | 0xFF65 => Some(CjkClass::Interpunct),
        0x3005 | 0x303B | 0x309D | 0x309E | 0x30FD | 0x30FE | 0x30FC | 0xFF70 | 0x3031 | 0x3032 | 0x3033 | 0x3034
        | 0x3035 => Some(CjkClass::Iteration),
        0x2014 | 0x2015 | 0x2E3A | 0x2E3B | 0xFE31 | 0xFE32 | 0xFE58 => Some(CjkClass::Dash),
        0x2026 | 0x2025 | 0x22EF | 0xFE19 | 0xFE30 => Some(CjkClass::Ellipsis),
        0x2013 | 0xFF5E | 0x301C | 0x007E | 0x3030 | 0x30A0 => Some(CjkClass::Connector),
        0x002F | 0xFF0F => Some(CjkClass::Solidus),
        0x00A5 | 0x0024 | 0x20AC | 0x00A3 | 0x20A9 | 0xFFE5 | 0xFF04 | 0xFFE1 | 0xFFE6 | 0x00B1 | 0x2212 | 0xFF0B
        | 0xFE69 | 0x20BD | 0x20B9 => Some(CjkClass::Prefix),
        0x0025 | 0x2030 | 0x2031 | 0x00B0 | 0x2103 | 0x2109 | 0x2032 | 0x2033 | 0xFF05 | 0xFFE0 | 0xFE6A => {
            Some(CjkClass::Postfix)
        }
        _ => None,
    }
}

/// Exact match to `cjkClassOf` in `cjkClasses.ts`.
#[inline]
pub fn cjk_class_of(cp: u32, enclosed_as_cjk: bool) -> CjkClass {
    if (0x4E00..=0x9FFF).contains(&cp) || (0x3400..=0x4DBF).contains(&cp) {
        return CjkClass::Ideograph;
    }
    if let Some(cls) = char_class_mapped(cp) {
        return cls;
    }
    if (0x3371..=0x33FF).contains(&cp) && is_unit_square(cp) {
        return CjkClass::Postfix;
    }
    if is_cjk_code_point(cp, enclosed_as_cjk) {
        return CjkClass::Ideograph;
    }
    if is_extended_pictographic(cp) {
        return CjkClass::Ideograph;
    }
    CjkClass::Western
}

/// Exact match to `isCjkGrapheme` in `cjkClasses.ts`.
#[inline]
pub fn is_cjk_grapheme(cp: u32, enclosed_as_cjk: bool) -> bool {
    if cp < 0x80 {
        return false;
    }
    if (0x4E00..=0x9FFF).contains(&cp) || (0x3400..=0x4DBF).contains(&cp) {
        return true;
    }
    if is_cjk_code_point(cp, enclosed_as_cjk) {
        return true;
    }
    if matches!(
        cp,
        0x2014
            | 0x2015
            | 0x2E3A
            | 0x2E3B
            | 0x2026
            | 0x2025
            | 0x22EF
            | 0x00B7
            | 0x2027
            | 0x201C
            | 0x201D
            | 0x2018
            | 0x2019
            | 0x2013
            | 0x200B
    ) {
        return true;
    }
    is_extended_pictographic(cp)
}

#[inline]
pub fn is_letter_or_number(cp: u32) -> bool {
    if cp < 0x80 {
        return (cp as u8).is_ascii_alphanumeric();
    }
    // Exclude circled Latin letters (So, not \p{L}) which Rust `is_alphabetic` includes via Other_Alphabetic.
    if (0x24B6..=0x24E9).contains(&cp) {
        return false;
    }
    char::from_u32(cp).is_some_and(|ch| ch.is_alphabetic() || ch.is_numeric())
}

#[inline]
pub fn is_western_word_char(cp: Option<u32>, enclosed_as_cjk: bool) -> bool {
    let Some(c) = cp else {
        return false;
    };
    if is_cjk_code_point(c, enclosed_as_cjk) {
        return false;
    }
    is_letter_or_number(c)
}

#[inline]
pub fn is_word_inner_mark(cp: u32, prev: Option<u32>, next: Option<u32>, enclosed_as_cjk: bool) -> bool {
    (cp == 0x2019 || cp == 0x00B7)
        && is_western_word_char(prev, enclosed_as_cjk)
        && is_western_word_char(next, enclosed_as_cjk)
}

#[inline]
pub fn is_cjk_here(cp: u32, prev: Option<u32>, next: Option<u32>, enclosed_as_cjk: bool) -> bool {
    is_cjk_grapheme(cp, enclosed_as_cjk) && !is_word_inner_mark(cp, prev, next, enclosed_as_cjk)
}

/// Exact match to `HAN_RE` in `cjkPunctuation.ts`:
/// `/^[々〇〡-〩〸-〻぀-ゟ゠-ヿ㄀-ㄯㆠ-ㆿㇰ-ㇿ㐀-䶿一-鿿豈-﫿\u{20000}-\u{3FFFF}]/u`
#[inline]
pub fn is_latin_spacing_han(cp: u32) -> bool {
    (0x4E00..=0x9FFF).contains(&cp)
        || (0x3400..=0x4DBF).contains(&cp)
        || (0x3040..=0x30FF).contains(&cp)
        || matches!(cp, 0x3005 | 0x3007 | 0x3021..=0x3029 | 0x3038..=0x303B)
        || (0x3100..=0x312F).contains(&cp)
        || (0x31A0..=0x31BF).contains(&cp)
        || (0x31F0..=0x31FF).contains(&cp)
        || (0xF900..=0xFAFF).contains(&cp)
        || (0x20000..=0x3FFFF).contains(&cp)
}

/// Exact match to `isLatinSpacingLatin` (`LATIN_RE = /[\p{L}\p{N}]/u`).
#[inline]
pub fn is_latin_spacing_latin(cp: u32) -> bool {
    is_letter_or_number(cp)
}

#[inline]
fn is_small_kana(cp: u32) -> bool {
    matches!(
        cp,
        0x3041
            | 0x3043
            | 0x3045
            | 0x3047
            | 0x3049
            | 0x3063
            | 0x3083
            | 0x3085
            | 0x3087
            | 0x308E
            | 0x3095
            | 0x3096
            | 0x30A1
            | 0x30A3
            | 0x30A5
            | 0x30A7
            | 0x30A9
            | 0x30C3
            | 0x30E3
            | 0x30E5
            | 0x30E7
            | 0x30EE
            | 0x30F5
            | 0x30F6
            | 0x31F0..=0x31FF
            | 0xFF67..=0xFF6F
            | 0x1B132
            | 0x1B150..=0x1B152
            | 0x1B155
            | 0x1B164..=0x1B167
    )
}

#[inline]
fn is_ja_hyphen(cp: u32) -> bool {
    matches!(cp, 0x2010 | 0x2013 | 0x30A0 | 0x301C | 0xFF5E)
}

#[inline]
fn is_ja_dividing(cp: u32) -> bool {
    matches!(
        cp,
        0xFF01 | 0xFF1F | 0x0021 | 0x003F | 0x203C | 0x2047 | 0x2048 | 0x2049 | 0xFE56 | 0xFE57 | 0xFE15 | 0xFE16
    )
}

#[inline]
fn is_ja_middle_dot_pause(cp: u32) -> bool {
    matches!(cp, 0xFF1A | 0xFF1B | 0x003A | 0x003B | 0xFE54 | 0xFE55 | 0xFE13 | 0xFE14)
}

/// Exact match to `breakClassOf` in `cjkClasses.ts`.
#[inline]
pub fn break_class_of(cp: Option<u32>, cls: CjkClass, level: CjkLineBreakLevel) -> CjkBreakClass {
    let base = CjkBreakClass::from(cls);
    if !level.is_japanese() {
        return base;
    }
    let Some(c) = cp else {
        return base;
    };
    match cls {
        CjkClass::Ideograph => {
            if is_small_kana(c) {
                CjkBreakClass::SmallKana
            } else {
                base
            }
        }
        CjkClass::Iteration => {
            if c == 0x30FC || c == 0xFF70 {
                CjkBreakClass::Prolonged
            } else if c == 0x3005 {
                CjkBreakClass::KanjiIteration
            } else if (0x3033..=0x3035).contains(&c) {
                CjkBreakClass::Inseparable
            } else {
                base
            }
        }
        CjkClass::Connector => {
            if c == 0x2014 || c == 0x2015 {
                CjkBreakClass::Dash
            } else if is_ja_hyphen(c) {
                CjkBreakClass::Hyphen
            } else {
                base
            }
        }
        CjkClass::Western => {
            if is_ja_hyphen(c) {
                CjkBreakClass::Hyphen
            } else {
                base
            }
        }
        CjkClass::Stop => {
            if is_ja_dividing(c) {
                CjkBreakClass::Dividing
            } else {
                base
            }
        }
        CjkClass::Pause => {
            if is_ja_middle_dot_pause(c) {
                CjkBreakClass::MiddleDot
            } else {
                base
            }
        }
        CjkClass::Interpunct => CjkBreakClass::MiddleDot,
        _ => base,
    }
}

#[inline]
pub fn is_inseparable_pair(ca: u32, cb: u32) -> bool {
    if cb == 0x3035 {
        return ca == 0x3033 || ca == 0x3034;
    }
    ca == cb && matches!(ca, 0x2014 | 0x2015 | 0x2026 | 0x2025)
}

#[inline]
pub fn is_line_start_prohibited(cls: CjkClass, level: CjkLineBreakLevel, cp: Option<u32>) -> bool {
    match level {
        CjkLineBreakLevel::None => false,
        CjkLineBreakLevel::JaVeryStrict | CjkLineBreakLevel::JaStrict | CjkLineBreakLevel::JaLoose => {
            let bc = break_class_of(cp, cls, level);
            match bc {
                CjkBreakClass::Closing | CjkBreakClass::Pause | CjkBreakClass::Stop => true,
                CjkBreakClass::Hyphen
                | CjkBreakClass::Connector
                | CjkBreakClass::Dividing
                | CjkBreakClass::MiddleDot
                | CjkBreakClass::Interpunct
                | CjkBreakClass::Iteration
                | CjkBreakClass::Postfix => level != CjkLineBreakLevel::JaLoose,
                CjkBreakClass::SmallKana | CjkBreakClass::Prolonged | CjkBreakClass::KanjiIteration => {
                    level == CjkLineBreakLevel::JaVeryStrict
                }
                _ => false,
            }
        }
        CjkLineBreakLevel::Strict => matches!(
            cls,
            CjkClass::Dash
                | CjkClass::Ellipsis
                | CjkClass::Solidus
                | CjkClass::Pause
                | CjkClass::Stop
                | CjkClass::Closing
                | CjkClass::Connector
                | CjkClass::Interpunct
                | CjkClass::Iteration
                | CjkClass::Postfix
        ),
        CjkLineBreakLevel::Gb => matches!(
            cls,
            CjkClass::Solidus
                | CjkClass::Pause
                | CjkClass::Stop
                | CjkClass::Closing
                | CjkClass::Connector
                | CjkClass::Interpunct
                | CjkClass::Iteration
                | CjkClass::Postfix
        ),
        CjkLineBreakLevel::Basic => matches!(
            cls,
            CjkClass::Pause
                | CjkClass::Stop
                | CjkClass::Closing
                | CjkClass::Connector
                | CjkClass::Interpunct
                | CjkClass::Iteration
                | CjkClass::Postfix
        ),
    }
}

#[inline]
pub fn is_line_end_prohibited(cls: CjkClass, level: CjkLineBreakLevel, cp: Option<u32>) -> bool {
    match level {
        CjkLineBreakLevel::None => false,
        CjkLineBreakLevel::JaVeryStrict | CjkLineBreakLevel::JaStrict | CjkLineBreakLevel::JaLoose => {
            let bc = break_class_of(cp, cls, level);
            bc == CjkBreakClass::Opening || (bc == CjkBreakClass::Prefix && level != CjkLineBreakLevel::JaLoose)
        }
        CjkLineBreakLevel::Strict | CjkLineBreakLevel::Gb => {
            matches!(cls, CjkClass::Solidus | CjkClass::Opening | CjkClass::Prefix)
        }
        CjkLineBreakLevel::Basic => matches!(cls, CjkClass::Opening | CjkClass::Prefix),
    }
}

#[inline]
pub fn is_label_end_prohibited(cp: Option<u32>, level: CjkLineBreakLevel, enclosed_as_cjk: bool) -> bool {
    if !enclosed_as_cjk || matches!(level, CjkLineBreakLevel::None | CjkLineBreakLevel::JaLoose) {
        return false;
    }
    cp.is_some_and(is_enclosed_alphanumeric)
}

#[inline]
pub fn cjk_break_allowed(
    a_cls: CjkClass,
    a_cjk: bool,
    b_cls: CjkClass,
    b_cjk: bool,
    level: CjkLineBreakLevel,
    a_cp: Option<u32>,
    b_cp: Option<u32>,
) -> bool {
    if a_cls == CjkClass::Zwsp || b_cls == CjkClass::Zwsp {
        return true;
    }
    if !a_cjk && !b_cjk {
        return false;
    }
    if b_cls == CjkClass::IdeoSpace {
        return false;
    }
    if level.is_japanese()
        && let (Some(ca), Some(cb)) = (a_cp, b_cp)
        && is_inseparable_pair(ca, cb)
    {
        return false;
    }
    !is_line_start_prohibited(b_cls, level, b_cp) && !is_line_end_prohibited(a_cls, level, a_cp)
}

// ---------------------------------------------------------------------------
// UAX #50 Vertical Orientation & Vertical Run Measurement (`writingMode.ts`)
// ---------------------------------------------------------------------------

/// VerticalOrientation-18.0.0.txt merged non-`R` ranges: `(first, last, class)`
/// where `1 = U`, `2 = Tu`, `3 = Tr`. Everything else is `0 = R`.
const VO_RANGES: &[(u32, u32, u8)] = &[
    (0xA7, 0xA7, 1),
    (0xA9, 0xA9, 1),
    (0xAE, 0xAE, 1),
    (0xB1, 0xB1, 1),
    (0xBC, 0xBE, 1),
    (0xD7, 0xD7, 1),
    (0xF7, 0xF7, 1),
    (0x2EA, 0x2EB, 1),
    (0x1100, 0x11FF, 1),
    (0x1401, 0x167F, 1),
    (0x18B0, 0x18FF, 1),
    (0x2016, 0x2016, 1),
    (0x2018, 0x2019, 3),
    (0x201C, 0x201D, 3),
    (0x2020, 0x2021, 1),
    (0x2030, 0x2031, 1),
    (0x203B, 0x203C, 1),
    (0x2042, 0x2042, 1),
    (0x2047, 0x2049, 1),
    (0x2051, 0x2051, 1),
    (0x2065, 0x2065, 1),
    (0x20DD, 0x20E0, 1),
    (0x20E2, 0x20E4, 1),
    (0x2100, 0x2101, 1),
    (0x2103, 0x2109, 1),
    (0x210F, 0x210F, 1),
    (0x2113, 0x2114, 1),
    (0x2116, 0x2117, 1),
    (0x211E, 0x2123, 1),
    (0x2125, 0x2125, 1),
    (0x2127, 0x2127, 1),
    (0x2129, 0x2129, 1),
    (0x212E, 0x212E, 1),
    (0x2135, 0x213F, 1),
    (0x2145, 0x214A, 1),
    (0x214C, 0x214D, 1),
    (0x214F, 0x2189, 1),
    (0x218C, 0x218F, 1),
    (0x221E, 0x221E, 1),
    (0x2234, 0x2235, 1),
    (0x2300, 0x2307, 1),
    (0x230C, 0x231F, 1),
    (0x2324, 0x2328, 1),
    (0x2329, 0x232A, 3),
    (0x232B, 0x232B, 1),
    (0x237D, 0x239A, 1),
    (0x23BE, 0x23CD, 1),
    (0x23CF, 0x23CF, 1),
    (0x23D1, 0x23DB, 1),
    (0x23E2, 0x2422, 1),
    (0x2424, 0x24FF, 1),
    (0x25A0, 0x2619, 1),
    (0x2620, 0x2767, 1),
    (0x2776, 0x2793, 1),
    (0x2B12, 0x2B2F, 1),
    (0x2B50, 0x2B59, 1),
    (0x2B97, 0x2B97, 1),
    (0x2BB8, 0x2BD1, 1),
    (0x2BD3, 0x2BEB, 1),
    (0x2BF0, 0x2BFF, 1),
    (0x2E50, 0x2E51, 1),
    (0x2E80, 0x3000, 1),
    (0x3001, 0x3002, 2),
    (0x3003, 0x3007, 1),
    (0x3008, 0x3011, 3),
    (0x3012, 0x3013, 1),
    (0x3014, 0x301F, 3),
    (0x3020, 0x302F, 1),
    (0x3030, 0x3030, 3),
    (0x3031, 0x3040, 1),
    (0x3041, 0x3041, 2),
    (0x3042, 0x3042, 1),
    (0x3043, 0x3043, 2),
    (0x3044, 0x3044, 1),
    (0x3045, 0x3045, 2),
    (0x3046, 0x3046, 1),
    (0x3047, 0x3047, 2),
    (0x3048, 0x3048, 1),
    (0x3049, 0x3049, 2),
    (0x304A, 0x3062, 1),
    (0x3063, 0x3063, 2),
    (0x3064, 0x3082, 1),
    (0x3083, 0x3083, 2),
    (0x3084, 0x3084, 1),
    (0x3085, 0x3085, 2),
    (0x3086, 0x3086, 1),
    (0x3087, 0x3087, 2),
    (0x3088, 0x308D, 1),
    (0x308E, 0x308E, 2),
    (0x308F, 0x3094, 1),
    (0x3095, 0x3096, 2),
    (0x3097, 0x309A, 1),
    (0x309B, 0x309C, 2),
    (0x309D, 0x309F, 1),
    (0x30A0, 0x30A0, 3),
    (0x30A1, 0x30A1, 2),
    (0x30A2, 0x30A2, 1),
    (0x30A3, 0x30A3, 2),
    (0x30A4, 0x30A4, 1),
    (0x30A5, 0x30A5, 2),
    (0x30A6, 0x30A6, 1),
    (0x30A7, 0x30A7, 2),
    (0x30A8, 0x30A8, 1),
    (0x30A9, 0x30A9, 2),
    (0x30AA, 0x30C2, 1),
    (0x30C3, 0x30C3, 2),
    (0x30C4, 0x30E2, 1),
    (0x30E3, 0x30E3, 2),
    (0x30E4, 0x30E4, 1),
    (0x30E5, 0x30E5, 2),
    (0x30E6, 0x30E6, 1),
    (0x30E7, 0x30E7, 2),
    (0x30E8, 0x30ED, 1),
    (0x30EE, 0x30EE, 2),
    (0x30EF, 0x30F4, 1),
    (0x30F5, 0x30F6, 2),
    (0x30F7, 0x30FB, 1),
    (0x30FC, 0x30FC, 3),
    (0x30FD, 0x3126, 1),
    (0x3127, 0x3127, 2),
    (0x3128, 0x31B3, 1),
    (0x31B4, 0x31B7, 2),
    (0x31B8, 0x31BA, 1),
    (0x31BB, 0x31BB, 2),
    (0x31BC, 0x31EF, 1),
    (0x31F0, 0x31FF, 2),
    (0x3200, 0x32FE, 1),
    (0x32FF, 0x3357, 2),
    (0x3358, 0x337A, 1),
    (0x337B, 0x337F, 2),
    (0x3380, 0xA4CF, 1),
    (0xA960, 0xA97F, 1),
    (0xAC00, 0xD7FF, 1),
    (0xE000, 0xFAFF, 1),
    (0xFE10, 0xFE1F, 1),
    (0xFE30, 0xFE48, 1),
    (0xFE50, 0xFE52, 2),
    (0xFE53, 0xFE57, 1),
    (0xFE59, 0xFE5E, 3),
    (0xFE5F, 0xFE62, 1),
    (0xFE67, 0xFE6F, 1),
    (0xFF01, 0xFF01, 2),
    (0xFF02, 0xFF07, 1),
    (0xFF08, 0xFF09, 3),
    (0xFF0A, 0xFF0B, 1),
    (0xFF0C, 0xFF0C, 2),
    (0xFF0E, 0xFF0E, 2),
    (0xFF0F, 0xFF19, 1),
    (0xFF1A, 0xFF1B, 3),
    (0xFF1F, 0xFF1F, 2),
    (0xFF20, 0xFF3A, 1),
    (0xFF3B, 0xFF3B, 3),
    (0xFF3C, 0xFF3C, 1),
    (0xFF3D, 0xFF3D, 3),
    (0xFF3E, 0xFF3E, 1),
    (0xFF3F, 0xFF3F, 3),
    (0xFF40, 0xFF5A, 1),
    (0xFF5B, 0xFF60, 3),
    (0xFFE0, 0xFFE2, 1),
    (0xFFE3, 0xFFE3, 3),
    (0xFFE4, 0xFFE7, 1),
    (0xFFF0, 0xFFF8, 1),
    (0xFFFC, 0xFFFD, 1),
    (0x10980, 0x1099F, 1),
    (0x11580, 0x115FF, 1),
    (0x11A00, 0x11ABF, 1),
    (0x13000, 0x1467F, 1),
    (0x16FE0, 0x191DF, 1),
    (0x1AFF0, 0x1B131, 1),
    (0x1B132, 0x1B132, 2),
    (0x1B133, 0x1B14F, 1),
    (0x1B150, 0x1B152, 2),
    (0x1B153, 0x1B154, 1),
    (0x1B155, 0x1B155, 2),
    (0x1B156, 0x1B163, 1),
    (0x1B164, 0x1B168, 2),
    (0x1B169, 0x1B2FF, 1),
    (0x1CEC0, 0x1CEDC, 1),
    (0x1CEE0, 0x1CEF0, 1),
    (0x1CEFE, 0x1CFCF, 1),
    (0x1D000, 0x1D1FF, 1),
    (0x1D250, 0x1D281, 1),
    (0x1D2E0, 0x1D37F, 1),
    (0x1D800, 0x1DAAF, 1),
    (0x1F000, 0x1F1FF, 1),
    (0x1F200, 0x1F201, 2),
    (0x1F202, 0x1F7FF, 1),
    (0x1F900, 0x1FAFF, 1),
    (0x20000, 0x2FFFD, 1),
    (0x30000, 0x3FFFD, 1),
    (0xF0000, 0xFFFFD, 1),
    (0x100000, 0x10FFFD, 1),
];

#[inline]
pub fn uax_vertical_orientation(cp: u32) -> u8 {
    if (0x3380..=0xA4CF).contains(&cp) {
        return 1;
    }
    let mut lo = 0;
    let mut hi = VO_RANGES.len();
    while lo < hi {
        let mid = lo + ((hi - lo) >> 1);
        let (first, last, cls) = VO_RANGES[mid];
        if cp < first {
            hi = mid;
        } else if cp > last {
            lo = mid + 1;
        } else {
            return cls;
        }
    }
    0
}

/// Whether `cp` stands in a vertical cell of its own (every orientation except `sideways`).
/// Exact match to `isVerticalCell` in `writingMode.ts`.
#[inline]
pub fn is_vertical_cell(cp: u32) -> bool {
    if cp < 0x80 {
        return false;
    }
    if (0x4E00..=0x9FFF).contains(&cp) || (0x3400..=0x4DBF).contains(&cp) {
        return true;
    }
    // Corner, exclaim, colon, turned, and Hans quote marks are always non-sideways cells.
    if matches!(
        cp,
        0x3001
            | 0x3002
            | 0xFF0C
            | 0xFF0E
            | 0xFE50
            | 0xFE51
            | 0xFE52
            | 0xFF01
            | 0xFF1F
            | 0xFE56
            | 0xFE57
            | 0xFF1A
            | 0xFF1B
            | 0xFE54
            | 0xFE55
            | 0x2014
            | 0x2015
            | 0x2E3A
            | 0x2E3B
            | 0x2026
            | 0x2025
            | 0x22EF
            | 0x00B7
            | 0x2027
            | 0x2013
            | 0xFF5E
            | 0x301C
            | 0x3030
            | 0xFF0D
            | 0x201C
            | 0x201D
            | 0x2018
            | 0x2019
    ) {
        return true;
    }
    uax_vertical_orientation(cp) != 0
}

#[inline]
pub fn vertical_cell_ems(region: CjkRegion, cls: CjkClass) -> f64 {
    if region == CjkRegion::Mainland && cls == CjkClass::Interpunct { 0.5 } else { 1.0 }
}

#[inline]
pub fn is_upright_mark_pair_u16(slice: &[u16], i: usize, region: CjkRegion) -> bool {
    if region != CjkRegion::Japan || i + 1 >= slice.len() {
        return false;
    }
    let a = slice[i];
    let b = slice[i + 1];
    let half = matches!(a, 0x21 | 0x3F) && matches!(b, 0x21 | 0x3F);
    let full = matches!(a, 0xFF01 | 0xFF1F) && matches!(b, 0xFF01 | 0xFF1F);
    if !half && !full {
        return false;
    }
    let is_blocker =
        |c: u16| matches!(c, 0x0021 | 0x003F | 0xFF01 | 0xFF1F | 0xFE57 | 0xFE56 | 0x203C | 0x2047 | 0x2048 | 0x2049);
    if i > 0 && is_blocker(slice[i - 1]) {
        return false;
    }
    if i + 2 < slice.len() && is_blocker(slice[i + 2]) {
        return false;
    }
    if full {
        return true;
    }
    let is_latin = |c: u16| {
        !is_breaking_space_code(c)
            && !matches!(c, 0xA0 | 0x2007 | 0x202F | 0xFEFF | 0x3000)
            && !is_vertical_cell(u32::from(c))
    };
    let before_latin = i > 0 && is_latin(slice[i - 1]);
    let after_latin = i + 2 < slice.len() && is_latin(slice[i + 2]);
    !before_latin && !after_latin
}

#[inline]
pub fn may_hold_vertical_cell_u16(slice: &[u16], upright_digits: u8, region: CjkRegion) -> bool {
    let mut prev_bang_q = false;
    for &c in slice {
        if c >= 0x80 {
            return true;
        }
        if upright_digits > 0 && (0x30..=0x39).contains(&c) {
            return true;
        }
        if region == CjkRegion::Japan {
            let bq = c == 0x21 || c == 0x3F;
            if bq && prev_bang_q {
                return true;
            }
            prev_bang_q = bq;
        }
    }
    false
}

/// Measures a vertical Western run (matching `verticalTextWidth` + `verticalTrackCount` + `numberCellEdges`).
pub struct VerticalRunStats {
    pub width: f64,
    pub track_count: u32,
    pub cell_start: bool,
    pub cell_end: bool,
}

#[inline]
fn is_ascii_digit_u16(c: u16) -> bool {
    (0x30..=0x39).contains(&c)
}

#[inline]
fn is_ascii_letter_u16(c: u16) -> bool {
    (0x41..=0x5A).contains(&c) || (0x61..=0x7A).contains(&c)
}

#[inline]
fn is_skipped_neighbour_u16(c: u16) -> bool {
    is_breaking_space_code(c)
        || matches!(c, 0x00A0 | 0x00AD | 0x2007 | 0x200B..=0x200D | 0x202F | 0x2060 | 0x3000 | 0xFEFF)
}

#[inline]
fn is_unicode_letter_u16(c: u16) -> bool {
    if c < 0x80 {
        return is_ascii_letter_u16(c);
    }
    if (0x24B6..=0x24E9).contains(&c) {
        return false;
    }
    char::from_u32(u32::from(c)).is_some_and(|ch| ch.is_alphabetic())
}

/// Short ASCII numbers eligible for upright setting in a vertical run.
/// Returns the start in UTF-16 and the number of digits. Dotted and
/// comma-separated groups, identifiers and longer runs stay together.
/// The line breaker needs candidates even if both neighbours are Latin.
pub fn upright_digit_candidates(slice: &[u16], limit: u8) -> impl Iterator<Item = (usize, u8)> + '_ {
    let n = slice.len();
    let mut at = if limit == 0 { n } else { 0 };
    std::iter::from_fn(move || {
        while at < n {
            if !is_ascii_digit_u16(slice[at]) {
                at += 1;
                continue;
            }
            let start = at;
            while at < n && is_ascii_digit_u16(slice[at]) {
                at += 1;
            }
            let len = at - start;
            if len > usize::from(limit) {
                continue;
            }
            let before = start.checked_sub(1).map(|i| slice[i]);
            let after = slice.get(at).copied();
            let grouped = (matches!(before, Some(0x2E | 0x2C)) && start >= 2 && is_ascii_digit_u16(slice[start - 2]))
                || (matches!(after, Some(0x2E | 0x2C)) && at + 1 < n && is_ascii_digit_u16(slice[at + 1]));
            if !before.is_some_and(is_ascii_letter_u16) && !after.is_some_and(is_ascii_letter_u16) && !grouped {
                return Some((start, len as u8));
            }
        }
        None
    })
}

// A space, punctuation or a neighbouring number does not decide the
// direction. The first upright cell or sideways letter does.
fn latin_neighbour(c: u16) -> Option<bool> {
    if is_skipped_neighbour_u16(c)
        || is_ascii_digit_u16(c)
        || matches!(c, 0x2013 | 0x2014 | 0x2018 | 0x2019 | 0x201C | 0x201D)
    {
        None
    } else if is_vertical_cell(u32::from(c)) {
        Some(false)
    } else {
        is_unicode_letter_u16(c).then_some(true)
    }
}

/// Candidate numbers except those surrounded by sideways letters.
/// Classify each side once across a sequence such as “pages 3, 5 and 7”.
/// Each cursor is monotone, including on long runs of spaced digits.
pub fn upright_digit_runs(slice: &[u16], limit: u8) -> impl Iterator<Item = (usize, u8)> + '_ {
    let mut left = 0;
    let mut right = 0;
    let mut left_latin = false;
    let mut right_latin = false;
    upright_digit_candidates(slice, limit).filter(move |&(start, len)| {
        for &c in &slice[left..start] {
            if let Some(value) = latin_neighbour(c) {
                left_latin = value;
            }
        }
        left = start + usize::from(len);
        if !left_latin {
            return true;
        }
        if right < left {
            right = left;
            right_latin = false;
            while right < slice.len() {
                if let Some(value) = latin_neighbour(slice[right]) {
                    right_latin = value;
                    break;
                }
                right += 1;
            }
        }
        !right_latin
    })
}

/// Computes exact `verticalTextWidth`, `verticalTrackCount`, and `numberCellEdges`
/// for a BMP Western run `slice` in vertical mode.
#[allow(clippy::too_many_arguments)]
pub fn measure_vertical_western_run(
    reg: &mut ShaperRegistry,
    word_cache: &mut WordMeasureCache,
    font: &FontSpec,
    vert_em: f64,
    slice: &[u16],
    region: CjkRegion,
    upright_digits: u8,
    enclosed_as_cjk: bool,
) -> Option<VerticalRunStats> {
    let n = slice.len();
    if n == 0 {
        return Some(VerticalRunStats { width: 0.0, track_count: 0, cell_start: false, cell_end: false });
    }
    if !may_hold_vertical_cell_u16(slice, upright_digits, region) {
        let w = word_cache.measure(reg, font, slice, false, false)?.advance;
        return Some(VerticalRunStats { width: w, track_count: n as u32, cell_start: false, cell_end: false });
    }

    // Build `tcy_len[i]` for automatic upright digit runs (matching `uprightDigitRuns`).
    let mut tcy_len = [0u8; 64];
    let mut tcy_vec: Vec<u8> = Vec::new();
    let tcy_slice: &mut [u8] = if n <= 64 {
        &mut tcy_len[..n]
    } else {
        tcy_vec.resize(n, 0);
        &mut tcy_vec[..n]
    };

    for (start, len) in upright_digit_runs(slice, upright_digits) {
        tcy_slice[start] = len;
    }

    let mut width = 0.0_f64;
    let mut track_count: u32 = 0;
    let mut first_is_tcy: Option<bool> = None;
    let mut last_is_tcy = false;
    let mut side_start: Option<usize> = None;

    let mut i = 0;
    while i < n {
        let d = usize::from(tcy_slice[i]);
        if d > 0 {
            if let Some(ss) = side_start.take() {
                width += word_cache.measure(reg, font, &slice[ss..i], false, false)?.advance;
                track_count += (i - ss) as u32;
                if first_is_tcy.is_none() {
                    first_is_tcy = Some(false);
                }
            }
            width += vert_em;
            track_count += 1;
            if first_is_tcy.is_none() {
                first_is_tcy = Some(true);
            }
            last_is_tcy = true;
            i += d;
            continue;
        }
        if region == CjkRegion::Japan && is_upright_mark_pair_u16(slice, i, region) {
            if let Some(ss) = side_start.take() {
                width += word_cache.measure(reg, font, &slice[ss..i], false, false)?.advance;
                track_count += (i - ss) as u32;
                if first_is_tcy.is_none() {
                    first_is_tcy = Some(false);
                }
            }
            width += vert_em;
            track_count += 1;
            if first_is_tcy.is_none() {
                first_is_tcy = Some(true);
            }
            last_is_tcy = true;
            i += 2;
            continue;
        }
        let c = slice[i];
        let prev = if i > 0 { Some(u32::from(slice[i - 1])) } else { None };
        let next = if i + 1 < n { Some(u32::from(slice[i + 1])) } else { None };
        let sideways = is_word_inner_mark(u32::from(c), prev, next, enclosed_as_cjk) || !is_vertical_cell(u32::from(c));
        if sideways {
            if side_start.is_none() {
                side_start = Some(i);
            }
            i += 1;
            continue;
        }
        if let Some(ss) = side_start.take() {
            width += word_cache.measure(reg, font, &slice[ss..i], false, false)?.advance;
            track_count += (i - ss) as u32;
            if first_is_tcy.is_none() {
                first_is_tcy = Some(false);
            }
        }
        let cls = cjk_class_of(u32::from(c), enclosed_as_cjk);
        width += vert_em * vertical_cell_ems(region, cls);
        track_count += 1;
        if first_is_tcy.is_none() {
            first_is_tcy = Some(false);
        }
        last_is_tcy = false;
        i += 1;
    }
    if let Some(ss) = side_start {
        width += word_cache.measure(reg, font, &slice[ss..n], false, false)?.advance;
        track_count += (n - ss) as u32;
        if first_is_tcy.is_none() {
            first_is_tcy = Some(false);
        }
        last_is_tcy = false;
    }

    // Notice `numberCellEdges` in `units.ts` only checks `has_digit_cand` (ASCII digits + `uprightDigits > 0`):
    // `if (digits === 0 || !run.some(digit)) return undefined;`
    let has_ascii_digit = slice.iter().any(|&c| is_ascii_digit_u16(c));
    let (cell_start, cell_end) = if upright_digits > 0 && has_ascii_digit {
        (first_is_tcy.unwrap_or(false), last_is_tcy)
    } else {
        (false, false)
    };

    Some(VerticalRunStats { width, track_count, cell_start, cell_end })
}
