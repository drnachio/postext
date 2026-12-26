//! Boundaries of a shaped initial in the original attributed text.
use super::rules::{Punctuation, Rule};
use crate::utf16::Utf16 as _;
use crate::{InitialNotice, Inline, markup::Text};
use postext_measure::{cjk::classes::is_cjk_code_point, rich::tokenize::joins_next};
use std::ops::Range;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_segmentation::UnicodeSegmentation;

fn opening(c: char) -> bool {
    matches!(c.general_category(), GeneralCategory::OpenPunctuation | GeneralCategory::InitialPunctuation)
        || matches!(c, '¿' | '¡' | '"' | '\'' | '«' | '‹' | '„' | '‚')
}
fn cjk(c: char) -> bool {
    is_cjk_code_point(u32::from(c), false)
}
fn units(text: &str) -> usize {
    text.utf16_len()
}

pub(super) struct Parts<'a> {
    pub word: &'a str,
    pub rest: usize,
    pub text: &'a str,
    pub hanging: Option<&'a str>,
    pub sample: &'a str,
    pub plain: Range<usize>,
    pub removed: Range<usize>,
    pub space: bool,
}

impl<'a> Parts<'a> {
    pub fn from(text: &'a Text, rule: &Rule) -> Result<Self, InitialNotice> {
        let raw = &*text.value;
        let begin = raw.len() - raw.trim_start_matches(opening).len();
        let mut end = begin;
        let mut last = begin;
        for g in raw[begin..].graphemes(true).take(rule.characters) {
            if !g.chars().any(|c| {
                matches!(c.general_category_group(), GeneralCategoryGroup::Letter | GeneralCategoryGroup::Number)
            }) {
                break;
            }
            last = end;
            end += g.len();
        }
        if begin == end {
            return Err(InitialNotice::NoLetter);
        }
        if joins_next(&raw[last..]) {
            return Err(InitialNotice::JoiningScript);
        }
        let head = units(&raw[..end]);
        if text.spans.iter().take_while(|s| s.range.start < head).any(|s| {
            s.replacement.is_some()
                || !matches!(s.role, Inline::Text | Inline::Code | Inline::Link(_) | Inline::Mark(_))
        }) {
            return Err(InitialNotice::NoLetter);
        }
        let after = raw[end..].trim_start();
        if after.is_empty() {
            return Err(InitialNotice::EmptyBody);
        }
        let cap = if rule.punctuation == Punctuation::WithCap { 0 } else { begin };
        let prefix = if rule.punctuation == Punctuation::Text { units(&raw[..begin]) } else { 0 };
        let letter = &raw[cap..end];
        let ideograph = letter.chars().any(cjk);
        let word_end = if ideograph {
            end
        } else {
            end + raw[end..].find(|c: char| c.is_whitespace() || cjk(c)).unwrap_or(raw.len() - end)
        };
        let space_end = raw.len() - after.len();
        Ok(Self {
            word: &raw[..word_end],
            rest: prefix + units(&raw[end..word_end]),
            text: letter,
            hanging: (rule.punctuation == Punctuation::Hang && begin > 0).then_some(&raw[..begin]),
            sample: if ideograph { letter } else { "H" },
            plain: units(&raw[..cap])..head,
            removed: prefix..head + units(&raw[end..space_end]),
            space: space_end > end,
        })
    }
}
