//! Kanbun marks (返り点, 送り仮名 and 竪点) beside the character they belong
//! to. Set in the line they widen it. They follow the character's reading
//! and never change how that reading is laid out.
use super::ruby::{Placement, Side};
use super::units::{CjkUnit, UFLAG_KUNTEN, UFLAG_NOTE, UFLAG_RUBY, UnitKind};

/// The measured marks of one passage. They go with its last character.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kunten {
    /// UTF-16 interval of the passage.
    pub start: u32,
    pub end: u32,
    /// Size of the text and of the marks.
    pub em: f64,
    pub size: f64,
    /// Advance of the return marks.
    pub kaeri: Option<f64>,
    /// Advance of the inflection.
    pub okuri: Option<f64>,
    /// A rule joins the character to the next one.
    pub tate: bool,
    /// The marks stand in the line and not only between lines.
    pub inline: bool,
}

/// The marks against their character, along the line from its start.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Placed {
    /// First unit of the character.
    pub start: u32,
    /// Index of the marks in the input.
    pub index: usize,
    pub kaeri: f64,
    pub okuri: f64,
    /// Start and length of the rule.
    pub tate: (f64, f64),
}

/// Gives each passage's marks to its last character.
pub(super) fn attach(units: &mut [CjkUnit], marks: &[Kunten]) {
    for mark in marks {
        let to = units.partition_point(|u| u.text_start < mark.end);
        let last = units[..to].iter_mut().rfind(|u| u.kind != UnitKind::Space);
        if let Some(u) = last.filter(|u| u.text_start >= mark.start && !u.flag(UFLAG_NOTE)) {
            u.flags |= UFLAG_KUNTEN;
        }
    }
}

impl Kunten {
    /// `reading` is the end of the reading on each side, over and under.
    fn place(&self, start: u32, index: usize, base: f64, width: f64, reading: [Option<f64>; 2]) -> (Placed, f64) {
        let mut out = Placed { start, index, ..Placed::default() };
        let mut advance = 0.;
        if let Some(kaeri) = self.kaeri {
            out.kaeri =
                if self.inline { base } else { (base - self.size).max(reading[1].unwrap_or(f64::NEG_INFINITY)) };
            advance = if self.inline { kaeri } else { 0. };
        }
        if self.tate {
            let half = self.em / 2.;
            out.tate = if self.inline {
                advance = advance.max(half);
                (base + (advance - half) / 2., half)
            } else {
                (base - self.em / 8., self.em / 4.)
            };
        }
        let mut reach = base + advance;
        if let Some(okuri) = self.okuri {
            out.okuri = (base - self.em / 2.).max(reading[0].unwrap_or(f64::NEG_INFINITY));
            reach = reach.max(out.okuri + okuri);
        }
        (out, if self.inline { (reach - width).max(0.) } else { 0. })
    }
}

/// Places the marks once the readings have their size. The advance they add
/// joins the width of the character and is kept beside it.
pub(super) fn size(
    units: &mut [CjkUnit],
    marks: &[Kunten],
    tracking: f64,
    reading: impl Fn(&CjkUnit) -> Option<(Placement, f64, f64, Side)>,
    out: &mut Vec<Placed>,
) {
    out.clear();
    if marks.is_empty() {
        return;
    }
    for u in units.iter_mut().filter(|u| u.flag(UFLAG_KUNTEN)) {
        let index = marks.partition_point(|m| m.end <= u.text_start);
        let Some(mark) = marks.get(index) else { continue };
        let mut base = u.width - tracking;
        let mut ends = [None; 2];
        if u.flag(UFLAG_RUBY)
            && let Some((p, width, length, side)) = reading(u)
        {
            base = p.inset + width + p.tracking * f64::from(u.graphemes.saturating_sub(1));
            match side {
                Side::Over => ends[0] = Some(p.dx + length),
                Side::Under => ends[1] = Some(p.dx + length),
                Side::Right => {}
            }
        }
        let (placed, extra) = mark.place(u.text_start, index, base, u.width, ends);
        u.full_width = extra;
        u.width += extra;
        out.push(placed);
    }
}

#[test]
fn return_marks_widen_the_line_and_marks_between_lines_do_not() {
    let marks =
        Kunten { end: 1, em: 10., size: 5., kaeri: Some(5.), okuri: Some(10.), inline: true, ..Kunten::default() };
    let (p, extra) = marks.place(0, 0, 10., 10., [None; 2]);
    assert_eq!((p.kaeri, p.okuri, extra), (10., 5., 5.));
    let (p, extra) = marks.place(0, 0, 10., 10., [Some(8.), None]);
    assert_eq!((p.okuri, extra), (8., 8.));
    let between = Kunten { inline: false, ..marks };
    let (p, extra) = between.place(0, 0, 10., 10., [None, Some(7.)]);
    assert_eq!((p.kaeri, extra), (7., 0.));
    let rule = Kunten { tate: true, kaeri: None, okuri: None, ..marks };
    let (p, extra) = rule.place(0, 0, 10., 10., [None; 2]);
    assert_eq!((p.tate, extra), ((10., 5.), 5.));
}
