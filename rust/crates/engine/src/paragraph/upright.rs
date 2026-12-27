//! The letters of Arabic are never slanted. Its type has no italics, and a
//! word of a slanted run is set in the upright face of the same weight.
use super::input::Input;
use crate::{Emphasis, ParagraphStyle, utf16::Utf16 as _};
use postext_measure::SpanIn;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory as _};
use unicode_script::{Script, UnicodeScript as _};
use unicode_segmentation::UnicodeSegmentation as _;

fn arabic(c: char) -> bool {
    !c.is_ascii() && c.script() == Script::Arabic
}

/// Whether the letters of `text` are Arabic, by its letters or else by those
/// before it. Without either, nothing is known.
fn class(text: &str) -> Option<bool> {
    if text.chars().any(arabic) {
        return Some(true);
    }
    // Numerals and marks are no letters, though Unicode counts some of them
    // among the alphabetic characters.
    text.chars().any(|c| c.general_category_group() == GeneralCategoryGroup::Letter).then_some(false)
}

/// The stretches of a slanted text, and whether each stands upright.
pub(crate) fn stretches(text: &str) -> Vec<(&str, bool)> {
    let mut now = text.graphemes(true).find_map(class).unwrap_or(false);
    let mut out: Vec<(&str, bool)> = vec![];
    let mut start = 0;
    for (at, g) in text.grapheme_indices(true) {
        now = class(g).unwrap_or(now);
        let end = at + g.len();
        match out.last_mut() {
            Some(last) if last.1 == now => last.0 = &text[start..end],
            _ => {
                start = at;
                out.push((g, now));
            }
        }
    }
    out
}

impl ParagraphStyle {
    /// A slanted text whose emphasis is no slant. Its second slot is the
    /// upright face, for the words that take no slant.
    pub(super) fn leans(&self) -> bool {
        self.text.italic && self.emphasis != Emphasis::Italic
    }
    /// Whether its words are slanted, with or without emphasis.
    pub(crate) fn slants(&self, emphasized: bool) -> bool {
        self.text.italic != (emphasized && self.emphasis == Emphasis::Italic)
    }
}

impl Input {
    /// Take the slant off the Arabic words. The slot of emphasis turns that
    /// of the base, also where the base is slanted itself.
    pub(super) fn stand_arabic(&mut self, style: &ParagraphStyle) {
        if style.leans() {
            // Emphasis has the strong slot or that of the base.
            let strong = style.emphasis == Emphasis::Bold;
            for s in self.spans.iter_mut().filter(|s| s.font_slot & 2 != 0) {
                s.font_slot = s.font_slot & !2 | u8::from(strong);
            }
        }
        let slanted = |s: &SpanIn| style.variant(s.font_slot as usize & 3).1;
        if !self.spans.iter().any(slanted) {
            return;
        }
        let text = String::from_utf16_lossy(&self.units);
        if !text.chars().any(arabic) {
            return;
        }
        let mut out = Vec::with_capacity(self.spans.len() + 4);
        for span in self.spans.drain(..) {
            let start = span.start as usize;
            let words = String::from_utf16_lossy(&self.units[start..start + span.len as usize]);
            if !slanted(&span) || !words.chars().any(arabic) {
                out.push(span);
                continue;
            }
            let mut at = span.start;
            for (words, stands) in stretches(&words) {
                let (start, len) = (at, words.utf16_len() as u32);
                at += len;
                let mut part = SpanIn { start, len, ..span };
                if stands {
                    part.italic = part.italic == style.leans();
                    part.font_slot ^= 2;
                    if !style.text.italic {
                        self.upright.push(start as usize..(start + len) as usize);
                    }
                }
                out.push(part);
            }
        }
        self.spans = out;
        self.upright.sort_by_key(|r| r.start);
    }
}
