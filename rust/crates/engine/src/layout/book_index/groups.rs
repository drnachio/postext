//! The group of a main entry and what heads it: a letter, a row of the
//! kana, a number of strokes, or one word for the figures and the signs.
use super::words::{Words, upper};
use crate::language::{
    collate::{self, Collator, Han, japanese},
    tag::{normalized, parts},
};
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Grouping {
    Letter,
    Pinyin,
    Stroke,
    Row,
    Kana,
    None,
}

impl Grouping {
    pub fn new(key: Option<&str>, tag: &str) -> Self {
        match key {
            Some("letter") => Self::Letter,
            Some("pinyin") => Self::Pinyin,
            Some("stroke") => Self::Stroke,
            Some("gojuon") => Self::Row,
            Some("kana") => Self::Kana,
            Some("none") => Self::None,
            _ => {
                let tag = normalized(tag);
                let p = parts(&tag);
                match (p.language, p.script) {
                    ("ja", _) => Self::Row,
                    ("zh", "hant") => Self::Stroke,
                    ("zh", _) => Self::Pinyin,
                    _ => Self::Letter,
                }
            }
        }
    }

    pub fn han(self, tag: &str) -> Option<Han> {
        let tag = normalized(tag);
        let p = parts(&tag);
        match self {
            Self::Pinyin => Some(Han::Pinyin),
            Self::Stroke => Some(Han::Strokes),
            _ if p.language != "zh" => None,
            _ if p.script == "hant" => Some(Han::Strokes),
            _ => Some(Han::Pinyin),
        }
    }
}

/// Order of a group among the others, and its head.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Group {
    /// Signs, figures, letters, then what files after them.
    pub rank: u8,
    pub order: i32,
    pub label: String,
}

fn latin(label: &str) -> i32 {
    match label.as_bytes() {
        [c @ b'A'..=b'Z'] => i32::from(c - b'A'),
        _ => 26,
    }
}

/// The initial of a Hangul syllable, a tense one under its plain one.
fn hangul(c: char) -> Option<(i32, &'static str)> {
    const HEADS: [&str; 14] = ["ㄱ", "ㄴ", "ㄷ", "ㄹ", "ㅁ", "ㅂ", "ㅅ", "ㅇ", "ㅈ", "ㅊ", "ㅋ", "ㅌ", "ㅍ", "ㅎ"];
    const PLACES: [u8; 19] = [0, 0, 1, 2, 2, 3, 4, 5, 5, 6, 6, 7, 8, 8, 9, 10, 11, 12, 13];
    let at = PLACES[((c as u32).checked_sub(0xac00).filter(|_| c <= '\u{d7a3}')? / 588) as usize];
    Some((i32::from(at), HEADS[usize::from(at)]))
}

fn strokes(count: &str, traditional: bool) -> Option<Group> {
    const DIGITS: [&str; 10] = ["", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
    let n: usize = count.parse().ok()?;
    let mut label = String::new();
    if n >= 10 {
        label.push_str(if n < 20 { "" } else { DIGITS[n / 10 % 10] });
        label.push('十');
    }
    label.push_str(DIGITS[n % 10]);
    label.push(if traditional { '畫' } else { '画' });
    Some(Group { rank: 3, order: n as i32, label })
}

pub(super) struct Groups<'a> {
    pub grouping: Grouping,
    pub collator: &'a Collator,
    pub words: &'a Words,
    pub language: &'a str,
    /// Its characters are the simplified ones.
    pub simplified: bool,
}

impl Groups<'_> {
    pub fn of(&self, key: &str) -> Group {
        let first = key.trim().chars().next();
        // A wide letter files with the plain one.
        let first = first.and_then(|c| match c {
            '\u{ff01}'..='\u{ffee}' => c.nfkc().next(),
            _ => Some(c),
        });
        let Some(c) = first else { return Group { label: self.words.symbols.clone(), ..Group::default() } };
        let ideograph = c.script() == Script::Han;
        match c.general_category_group() {
            _ if ideograph => (),
            GeneralCategoryGroup::Letter => (),
            GeneralCategoryGroup::Number => {
                return Group { rank: 1, order: 0, label: self.words.numbers.clone() };
            }
            _ => return Group { label: self.words.symbols.clone(), ..Group::default() },
        }
        if self.grouping == Grouping::None {
            return Group { rank: 2, ..Group::default() };
        }
        if let Some((order, label)) = hangul(c) {
            return Group { rank: 2, order: order - 14, label: label.into() };
        }
        let han = if ideograph { self.grouping } else { Grouping::Letter };
        if han == Grouping::Pinyin
            && let Some(initial) = collate::ideograph_group(Han::Pinyin, c)
        {
            return Group { rank: 2, order: latin(initial), label: initial.into() };
        }
        if han == Grouping::Stroke
            && let Some(group) = collate::ideograph_group(Han::Strokes, c).and_then(|n| strokes(n, !self.simplified))
        {
            return group;
        }
        let capital = upper(c, self.language);
        let plain: String =
            capital.nfd().filter(|c| c.general_category_group() != GeneralCategoryGroup::Mark).collect();
        // An accent goes, unless it makes a letter of its own, as in Ñ.
        let label = if !plain.is_empty() && self.collator.same(&plain, &capital) { plain } else { capital };
        let order = if self.grouping == Grouping::Letter { 0 } else { latin(&label) };
        Group { rank: 2, order, label }
    }

    /// Kana follow the Latin letters. What is left without a reading comes
    /// last and has no head.
    pub fn reading(&self, reading: &japanese::Reading, key: &str) -> Group {
        let named = self.grouping != Grouping::None;
        match reading.lead() {
            (japanese::Group::Kana, _) if !named => Group { rank: 3, ..Group::default() },
            (japanese::Group::Kana, at) if self.grouping == Grouping::Row => {
                let (row, label) = japanese::row(at);
                Group { rank: 3, order: row as i32, label }
            }
            (japanese::Group::Kana, at) => Group { rank: 3, order: at as i32, label: japanese::letter(at) },
            (japanese::Group::Ideograph, _) => Group { rank: 4, ..Group::default() },
            (japanese::Group::Latin, _) if !named => Group { rank: 2, ..Group::default() },
            (japanese::Group::Latin, _) => {
                let letters = Groups { grouping: Grouping::Letter, ..*self };
                let Group { label, .. } = letters.of(key);
                Group { rank: 2, order: latin(&label), label }
            }
            (japanese::Group::Digit, _) => Group { rank: 1, order: 0, label: self.words.numbers.clone() },
            _ => Group { label: self.words.symbols.clone(), ..Group::default() },
        }
    }
}
