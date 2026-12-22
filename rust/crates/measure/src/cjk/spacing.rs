//! An inline label takes part in spacing according to its two visible
//! edges, even when the paragraph carries only a replacement scalar.
use super::classes::{CjkClass, cjk_class_of, is_cjk_grapheme, is_latin_spacing_han, is_latin_spacing_latin};
use super::punct::CjkCompositionCfg;

pub(super) fn western_letter(cp: u32, enclosed: bool) -> bool {
    is_latin_spacing_latin(cp) && !is_cjk_grapheme(cp, enclosed) && !is_latin_spacing_han(cp)
}

pub(super) fn western_edge(cp: u32, last: bool, c: &CjkCompositionCfg, letters: impl FnOnce() -> bool) -> bool {
    if is_latin_spacing_latin(cp) {
        return true;
    }
    if !c.latin_spacing_edge_western || matches!(cp, 0x00a0 | 0x202f) {
        return false;
    }
    let class = cjk_class_of(cp, c.enclosed_as_cjk);
    let blocked = if last {
        matches!(class, CjkClass::Opening | CjkClass::Prefix)
    } else {
        matches!(class, CjkClass::Closing | CjkClass::Pause | CjkClass::Stop | CjkClass::Postfix)
    };
    !blocked && letters()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Edge {
    Han,
    Latin,
    Other,
}

/// Spacing classification of one inline text box. The two sides can
/// differ. This has no effect on the object's line-breaking class.
#[derive(Clone, Copy, Debug)]
pub struct LabelSpacing {
    /// UTF-16 offset of the box in the paragraph.
    pub start: u32,
    sides: [Edge; 2],
}

impl LabelSpacing {
    /// Pass the label's extended graphemes in logical order. The caller
    /// keeps the original text. Neither graphemes nor faces are retained.
    pub fn new<'a>(start: u32, graphemes: impl Iterator<Item = &'a str>, c: &CjkCompositionCfg) -> Self {
        let mut first = None;
        let mut last = None;
        let mut letters = false;
        for g in graphemes {
            if let Some(ch) = g.chars().next() {
                first.get_or_insert(ch);
                last = Some(ch);
                if c.latin_spacing_edge_western && !letters {
                    letters = western_letter(ch as u32, c.enclosed_as_cjk);
                }
            }
        }
        let edge = |ch, end| {
            let Some(ch) = ch else { return Edge::Other };
            let cp = ch as u32;
            if is_latin_spacing_han(cp) {
                Edge::Han
            } else if !is_cjk_grapheme(cp, c.enclosed_as_cjk) && western_edge(cp, end, c, || letters) {
                Edge::Latin
            } else {
                Edge::Other
            }
        };
        Self { start, sides: [edge(first, false), edge(last, true)] }
    }

    pub(super) fn side(&self, last: bool) -> Edge {
        self.sides[usize::from(last)]
    }
}
