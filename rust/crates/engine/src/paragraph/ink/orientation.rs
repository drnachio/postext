//! Decide what to paint inside an upright cell after the shared line
//! breaker has assigned its advance. The base scalar determines the rule.
//! The whole grapheme retains its original source interval.
use postext_measure::CjkRegion;
use postext_measure::cjk::classes::uax_vertical_orientation;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mark {
    /// Turn about the ink centre if the face has no alternate.
    Turn { stretch: bool },
    /// Use a vertical alternate, else translate the horizontal outline.
    Offset(f64, f64),
    /// Look up the first character and turn the second as a fallback.
    Bracket(char, char),
}

pub(super) fn dash(code: u16) -> bool {
    matches!(code, 0x2014 | 0x2015 | 0x2e3a | 0x2e3b | 0x2013 | 0xff0d)
}

fn small_kana(c: char) -> bool {
    matches!(c, 'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' | 'っ' | 'ゃ' | 'ゅ' | 'ょ' | 'ゎ' | 'ゕ' | 'ゖ'
        | 'ァ' | 'ィ' | 'ゥ' | 'ェ' | 'ォ' | 'ッ' | 'ャ' | 'ュ' | 'ョ' | 'ヮ' | 'ヵ' | 'ヶ'
        | 'ㇰ'..='ㇿ' | '\u{1b132}' | '\u{1b150}'..='\u{1b152}' | '\u{1b155}' | '\u{1b164}'..='\u{1b167}')
}

pub(super) fn mark(c: char, region: CjkRegion) -> Option<Mark> {
    use CjkRegion::{Japan, Mainland};
    use Mark::{Bracket, Offset, Turn};
    match c {
        '、' | '。' | '，' | '．' | '﹐' | '﹑' | '﹒' => {
            matches!(region, Mainland | Japan).then_some(Offset(0.6, -0.62))
        }
        '！' | '？' | '﹖' | '﹗' => (region == Mainland).then_some(Offset(0.5, -0.08)),
        '：' | '；' | '﹔' | '﹕' => match region {
            Mainland => Some(Offset(0.52, -0.22)),
            Japan => Some(Bracket(c, c)),
            _ => None,
        },
        '…' | '‥' | '⋯' | '·' | '‧' | '～' | '〜' | '〰' => Some(Turn { stretch: false }),
        '“' | '”' | '‘' | '’' => Some(match (region, c) {
            (Mainland, '“') => Bracket(c, '『'),
            (Mainland, '”') => Bracket(c, '』'),
            (Mainland, '‘') => Bracket(c, '「'),
            (Mainland, '’') => Bracket(c, '」'),
            (Japan, '“') => Bracket('〝', '〝'),
            (Japan, '”') => Bracket('〟', '〟'),
            _ => Bracket(c, c),
        }),
        _ if c.len_utf16() == 1 && dash(c as u16) => Some(Turn { stretch: true }),
        _ => match uax_vertical_orientation(c as u32) {
            2 if region == Japan => Some(if small_kana(c) { Offset(0.13, -0.13) } else { Offset(0., 0.) }),
            3 => Some(Bracket(c, c)),
            _ => None,
        },
    }
}

/// A fullwidth Japanese question or exclamation pair stands on one em.
/// The narrow outlines retain their true proportions. Keep both authored
/// scalars in the VDT, the source map and the PDF's Unicode mapping.
pub(super) fn narrow_pair(text: &str) -> Option<&'static str> {
    match text {
        "！！" => Some("!!"),
        "！？" => Some("!?"),
        "？！" => Some("?!"),
        "？？" => Some("??"),
        _ => None,
    }
}
