//! Styled lettering and its exact relationship with the script.
//! Text positions in this module use UTF-16. Individual runs also
//! include their UTF-8 byte range for direct borrowing.
mod angle;
mod body;
mod breaks;
mod catalogue;
mod drawing;
mod fit;
mod geometry;
pub mod panel;
mod penalty;
pub mod placement;
mod prepare;
mod rank;
mod setting;
pub mod sheet;
mod style;
mod tail;

/// Attribution and redistribution terms for contour and line scoring arithmetic.
/// Include these notices in application documentation or other materials
/// accompanying distributed binaries.
pub const CONTOUR_NOTICES: &str = include_str!("../../data/CONTOUR_NOTICES.txt");

use crate::utf16::Utf16 as _;
pub use body::{Body, BodyBuilder};
pub use breaks::{BreakPoint, BreakPolicy, Breaker, CjkLineBreakLevel};
pub use catalogue::{Catalogue, Character, StyleRequest};
pub use drawing::{LetterDraw, LetterPaint, LetterPainter};
pub use fit::{Axes, fit_superellipse};
pub use geometry::{Boundary, append_path, path_data};
pub use postext_measure::{CjkCompositionCfg, CjkHanging, CjkParaStartBracket, CjkPunctWidth};
pub use prepare::{Preparer, TextPolicy};
pub use rank::{LineChoice, LineMeasure, LineSearch, LineSettings, RankedLine};
pub use setting::{
    CjkRegion, LetterBlock, LetterFace, LetterLine, LetterMeasure, LetterOptions, LetterRun, LetterWorker, RubyBlock,
    SetText,
};
pub use style::{BodyKind, Dash, Outline, Presets, Style, TailKind, TailStyle};
pub use tail::{Tail, TailOptions};

use super::{Utterance, read::inline_text};
use crate::{
    Error, Inline, Result,
    markup::{Isolate, Text},
    source::byte_of,
};
use std::{ops::Range, sync::Arc};

/// Baseline shift of a lettering run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Baseline {
    /// Superscript.
    Super,
    /// Subscript.
    Sub,
}

/// Explicit orientation inside vertical lettering.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Orientation {
    /// A tate-chu-yoko group, with a one-based local group id.
    Combined(usize),
    /// Upright glyphs.
    Upright,
    /// Sideways glyphs.
    Sideways,
}

/// Reading associated with a ruby base.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reading {
    /// One-based reading id inside the line.
    pub id: usize,
    /// Annotation text.
    pub text: Arc<str>,
    /// Prevent line breaks inside a group.
    pub group: bool,
}

/// Inline appearance after resolving lettering policy.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Marks {
    /// Use the heavier face.
    pub bold: bool,
    /// Use the italic face.
    pub italic: bool,
    /// Optional super- or subscript.
    pub baseline: Option<Baseline>,
    /// Per-run orientation.
    pub orientation: Option<Orientation>,
    /// Reading, independent of emphasis and orientation.
    pub ruby: Option<Reading>,
}

impl Marks {
    fn marked(&self) -> bool {
        self.bold || self.italic || self.baseline.is_some() || self.orientation.is_some()
    }
    fn same_markup(&self, b: &Self) -> bool {
        self.bold == b.bold
            && self.italic == b.italic
            && self.baseline == b.baseline
            && self.orientation == b.orientation
    }
    fn write(&self, s: &str, out: &mut String) {
        let decoration = match (self.bold, self.italic) {
            (true, true) => "***",
            (true, false) => "**",
            (false, true) => "*",
            _ => "",
        };
        let script = match self.baseline {
            Some(Baseline::Super) => "^",
            Some(Baseline::Sub) => "~",
            None => "",
        };
        out.push_str(decoration);
        if let Some(o) = self.orientation {
            out.push_str(match o {
                Orientation::Upright => ":upright[",
                Orientation::Sideways => ":sideways[",
                Orientation::Combined(_) => ":tcy[",
            });
        }
        out.push_str(script);
        for c in s.chars() {
            if matches!(c, '*' | '_' | '^' | '~' | '@' | '`') {
                out.push('\\');
            }
            out.push(c);
        }
        out.push_str(script);
        if self.orientation.is_some() {
            out.push(']');
        }
        out.push_str(decoration);
    }
}

/// A contiguous sequence with a single appearance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// Half-open UTF-8 range.
    pub bytes: Range<usize>,
    /// Half-open UTF-16 range.
    pub units: Range<usize>,
    /// Shared appearance of this run.
    pub marks: Marks,
}

/// Inline script or transformed lettering, in logical order. Directional
/// isolates and explicit breaks participate in the offset map. Unlike
/// paragraph capitalization, lettering may expand a single scalar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LetterText {
    value: String,
    original: Vec<usize>,
    runs: Vec<Run>,
}

impl LetterText {
    pub(super) fn with_capacity(size: usize, units: usize) -> Self {
        Self { value: String::with_capacity(size), original: Vec::with_capacity(units), runs: vec![] }
    }

    /// Build a plain logical line with identity source mapping.
    pub fn plain(text: &str) -> Self {
        let mut out = Self::with_capacity(text.len(), text.len());
        let mut at = 0;
        for c in text.chars() {
            out.push(c, &Marks::default(), [at, at + 1]);
            at += c.len_utf16();
        }
        out
    }

    /// Read a dialogue item. Source positions refer to the owning fence.
    pub fn read(item: &Utterance) -> Result<Self> {
        Self::from_text(&item.text, &item.isolates, item.content.start, 0)
    }

    /// Append a styled span with one source position per UTF-16 code
    /// unit. Positions may repeat, for example on generated labels.
    /// An invalid map leaves the previous text intact.
    pub fn append(&mut self, text: &str, marks: &Marks, source: &[usize]) -> Result<()> {
        if source.len() != text.utf16_len() {
            return Err(Error::InvalidPosition);
        }
        let mut at = 0;
        for ch in text.chars() {
            self.push(ch, marks, [source[at], source[at + ch.len_utf16() - 1]]);
            at += ch.len_utf16();
        }
        Ok(())
    }

    /// Logical text, including explicit line feeds.
    pub fn text(&self) -> &str {
        &self.value
    }

    /// One source position for each UTF-16 unit. Replacements can repeat
    /// the same original offset. Positions are local to the script.
    pub fn sources(&self) -> &[usize] {
        &self.original
    }

    /// Contiguous runs in logical order.
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    /// Appearance of the unit, or none past the final character.
    pub fn marks(&self, unit: usize) -> Option<&Marks> {
        self.runs.get(self.runs.partition_point(|r| r.units.end <= unit)).map(|r| &r.marks)
    }

    /// Whether this range needs explicit style markup. Ruby is carried
    /// separately from the formatted line.
    pub fn has_marks(&self, range: Range<usize>) -> bool {
        !range.is_empty()
            && self.runs.iter().any(|r| r.units.start < range.end && range.start < r.units.end && r.marks.marked())
    }

    /// Reconstruct display markup for a line using a half-open UTF-16
    /// range. Rejects positions inside surrogate pairs.
    pub fn markup(&self, range: Range<usize>) -> Result<String> {
        if range.start > range.end || range.end > self.original.len() {
            return Err(Error::InvalidPosition);
        }
        if range.is_empty() {
            byte_of(&self.value, range.start).ok_or(Error::InvalidPosition)?;
            return Ok(String::new());
        }
        let mut out = String::with_capacity(range.len());
        let mut i = self.runs.partition_point(|r| r.units.end <= range.start);
        while let Some(first) = self.runs.get(i).filter(|r| r.units.start < range.end) {
            let mut last = first;
            i += 1;
            while let Some(run) =
                self.runs.get(i).filter(|r| r.units.start < range.end && r.marks.same_markup(&first.marks))
            {
                last = run;
                i += 1;
            }
            let byte = |r: &Run, k: usize| -> Result<usize> {
                if k <= r.units.start {
                    return Ok(r.bytes.start);
                }
                if k >= r.units.end {
                    return Ok(r.bytes.end);
                }
                Ok(r.bytes.start
                    + byte_of(&self.value[r.bytes.clone()], k - r.units.start).ok_or(Error::InvalidPosition)?)
            };
            let a = byte(first, range.start)?;
            let b = byte(last, range.end)?;
            first.marks.write(&self.value[a..b], &mut out);
        }
        Ok(out)
    }

    pub(super) fn push(&mut self, c: char, marks: &Marks, source: [usize; 2]) {
        let c = if c == '\u{2028}' { '\n' } else { c };
        let at = self.original.len();
        let byte = self.value.len();
        self.value.push(c);
        self.original.extend_from_slice(&source[..c.len_utf16()]);
        if let Some(run) = self.runs.last_mut().filter(|r| r.marks == *marks) {
            run.bytes.end = self.value.len();
            run.units.end = self.original.len();
        } else {
            self.runs.push(Run { bytes: byte..self.value.len(), units: at..self.original.len(), marks: marks.clone() });
        }
    }

    fn from_text(text: &Text, isolates: &[Isolate], base: usize, depth: u8) -> Result<Self> {
        if depth > 64 {
            return Err(Error::Limit("nested lettering chips"));
        }
        let mut out = Self::with_capacity(text.value.len(), text.units());
        let source = |at: usize| base + text.original(at).unwrap_or_default();
        let mut pending = isolates.iter().peekable();
        let mut stack = Vec::new();
        let mut control = |out: &mut Self, at: usize| {
            while stack.last() == Some(&at) {
                stack.pop();
                out.push('\u{2069}', &Marks::default(), [source(at.saturating_sub(1)); 2]);
            }
            while let Some(d) = pending.next_if(|d| d.range.start == at) {
                stack.push(d.range.end);
                out.push(if d.rtl { '\u{2067}' } else { '\u{2066}' }, &Marks::default(), [source(at); 2]);
            }
        };
        let mut ruby = 0;
        // A direction opener and a reading share the annotation
        // counter. The independent combine-upright counter does not.
        let mut directions = isolates.iter().peekable();
        let mut combined = 0;
        for (span, part) in text.runs() {
            let mut at = span.range.start;
            control(&mut out, at);
            let mut marks = Marks { bold: span.marks.bold, italic: span.marks.italic, ..Default::default() };
            let replacement = match &span.role {
                Inline::Object(kind, _) if matches!(&**kind, "swatch" | "icon") => continue,
                Inline::Object(kind, label) if &**kind == "chip" => {
                    let (t, d) = inline_text(label);
                    let sub = Self::from_text(&t, &d, 0, depth + 1)?;
                    for run in sub.runs() {
                        for c in sub.text()[run.bytes.clone()].chars() {
                            out.push(c, &run.marks, [source(at); 2]);
                        }
                    }
                    continue;
                }
                Inline::Footnote(_) | Inline::Citation(_) => continue,
                Inline::Math(t) => Some(t.as_ref()),
                Inline::Reference(_) => Some(span.attrs.get("text").map_or("", String::as_str)),
                _ => None,
            };
            match &span.role {
                Inline::Ruby(reading, group) if !reading.is_empty() => {
                    while directions.next_if(|d| d.range.start <= at).is_some() {
                        ruby += 1;
                    }
                    ruby += 1;
                    marks.ruby = Some(Reading { id: ruby, text: reading.clone(), group: *group });
                }
                Inline::Mark(name) => match &**name {
                    "sub" => marks.baseline = Some(Baseline::Sub),
                    "sup" => marks.baseline = Some(Baseline::Super),
                    "tcy" => {
                        combined += 1;
                        marks.orientation = Some(Orientation::Combined(combined));
                    }
                    "upright" => marks.orientation = Some(Orientation::Upright),
                    "sideways" => marks.orientation = Some(Orientation::Sideways),
                    _ => {}
                },
                _ => {}
            }
            for c in replacement.unwrap_or(part).chars() {
                if !isolates.is_empty() && at != span.range.start {
                    control(&mut out, at);
                }
                let original = source(at);
                let next = if replacement.is_none() && c.len_utf16() == 2 { source(at + 1) } else { original };
                out.push(c, &marks, [original, next]);
                if replacement.is_none() {
                    at += c.len_utf16();
                }
            }
        }
        control(&mut out, text.units());
        Ok(out)
    }
}
