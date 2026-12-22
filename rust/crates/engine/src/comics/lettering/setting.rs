//! Font-backed lettering. Resolved document settings are local to
//! each operation. The same worker can alternate languages and axes
//! without changing global shaping or punctuation state.
mod advance;
pub(super) use advance::run_width;
mod cells;
mod display;
mod face;
mod lines;
mod ruby;
pub use display::{LetterBlock, LetterFace, LetterLine, LetterRun, RubyBlock, SetText};

use super::{Baseline, BreakPolicy, CjkLineBreakLevel, LetterText, Orientation, Preparer, Style};
use crate::{Error, Result, Typesetter, language::tag};
use face::Faces;
pub use postext_measure::CjkRegion;
use postext_measure::{CjkComposer, CjkSpanIn, rich::tokenize::joining_script_in};
use std::ops::Range;

/// Settings for one resolved lettering style. All lengths are in
/// document pixels. The locale controls paragraph defaults, including
/// the fallback direction when no character has a strong bidi class.
#[derive(Clone, Copy, Debug)]
pub struct LetterOptions<'a> {
    /// Face, emphasis, spacing, alignment and writing preferences.
    pub style: &'a Style,
    /// Language of the lettering.
    pub locale: &'a str,
    /// Set upright columns from right to left.
    pub vertical: bool,
    /// Reverse the visual order of horizontal directional runs on a mirrored frame.
    pub mirrored: bool,
    /// Region used for vertical metrics.
    pub region: CjkRegion,
    /// Rules used to identify possible cuts.
    pub breaks: BreakPolicy,
    /// Optional CJK design rules for the final lines. Candidate widths
    /// retain full punctuation cells irrespective of compression settings.
    pub composition: Option<&'a postext_measure::CjkCompositionCfg>,
    /// Document-specific shaping language. Use the stand-alone
    /// font-file convention when none has been supplied.
    pub language: Option<&'a str>,
    /// Maximum automatic upright digit group in vertical writing.
    pub upright_digits: u8,
}
impl<'a> LetterOptions<'a> {
    /// Resolve stand-alone defaults for a writing orientation.
    pub fn new(style: &'a Style, locale: &'a str, vertical: bool) -> Self {
        let normalized = tag::normalized(locale);
        let tag = tag::parts(&normalized);
        let japanese = tag.language == "ja";
        let region = if japanese {
            CjkRegion::Japan
        } else if matches!(tag.region, "hk" | "mo") {
            CjkRegion::HongKong
        } else if tag.script == "hant" || tag.region == "tw" {
            CjkRegion::Taiwan
        } else {
            CjkRegion::Mainland
        };
        let breaks = BreakPolicy {
            japanese,
            level: if japanese { CjkLineBreakLevel::JaVeryStrict } else { CjkLineBreakLevel::Gb },
            ..BreakPolicy::default()
        };
        Self {
            style,
            locale,
            vertical,
            mirrored: false,
            region,
            breaks,
            composition: None,
            language: None,
            upright_digits: 2,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Format {
    slot: usize,
    orient: Option<Orientation>,
    script: Option<Baseline>,
}
#[derive(Clone)]
struct Span {
    range: Range<usize>,
    format: Format,
}

/// Reusable buffers for preparing, measuring and setting dialogue.
/// Font data and the word cache belong to the supplied [Typesetter].
#[derive(Default)]
pub struct LetterWorker {
    prepare: Preparer,
    text: Vec<u16>,
    bytes: Vec<u32>,
    spans: Vec<Span>,
    cjk: CjkComposer,
    cells: Vec<CjkSpanIn>,
    scratch: advance::Scratch,
    bidi: lines::Bidi,
}

impl LetterWorker {
    /// Apply the lettering policy using measured ellipsis and full stop
    /// advances. Authored offsets in the result remain in UTF-16.
    pub fn prepare(
        &mut self,
        worker: &mut Typesetter,
        raw: &LetterText,
        options: LetterOptions<'_>,
    ) -> Result<LetterText> {
        let style = options.style;
        let mut policy = style.policy(options.locale, options.vertical);
        if raw.text().contains(['.', '…', '‥']) {
            let faces = Faces::new(worker, options)?;
            let dot = self.scratch.plain(worker, &faces.fonts[0], &[0x2e], false)?;
            let ellipsis = self.scratch.plain(worker, &faces.fonts[0], &[0x2026], false)?;
            policy = policy.with_advances(dot, ellipsis);
        }
        Ok(self.prepare.prepare(raw, policy))
    }

    /// Resolve a prepared utterance once for all substring requests.
    /// An utterance can contain up to 32,768 UTF-16 units. Each
    /// request must start and end on scalar boundaries.
    pub fn measure<'a>(
        &'a mut self,
        worker: &'a mut Typesetter,
        input: &'a LetterText,
        options: LetterOptions<'a>,
    ) -> Result<LetterMeasure<'a>> {
        let style = options.style;
        let n = input.sources().len();
        if n > 32768 {
            return Err(Error::Limit("dialogue length"));
        }
        if options.upright_digits > 4 || !style.letter_spacing.is_finite() {
            return Err(Error::Layout("invalid lettering spacing".into()));
        }
        let faces = Faces::new(worker, options)?;
        self.text.clear();
        self.text.extend(input.text().encode_utf16());
        self.bytes.clear();
        self.bytes.reserve(n + 1);
        for (byte, c) in input.text().char_indices() {
            self.bytes.push(byte as u32);
            if c.len_utf16() > 1 {
                self.bytes.push(u32::MAX);
            }
        }
        self.bytes.push(input.text().len() as u32);
        self.spans.clear();
        for r in input.runs() {
            let marks = &r.marks;
            let format = Format {
                slot: usize::from(marks.bold)
                    | (usize::from(marks.italic) << 1)
                    | (usize::from(marks.baseline.is_some()) << 2),
                script: marks.baseline,
                orient: if options.vertical { marks.orientation } else { None },
            };
            if let Some(last) = self.spans.last_mut()
                && last.format == format
            {
                last.range.end = r.units.end;
            } else {
                self.spans.push(Span { range: r.units.clone(), format });
            }
        }
        let tracking = if joining_script_in(&self.text) { 0. } else { style.letter_spacing };
        let rtl = !options.vertical
            && input
                .text()
                .chars()
                .find_map(|c| match postext_bidi::class_code(c as u32) {
                    postext_bidi::L => Some(false),
                    postext_bidi::R | postext_bidi::AL => Some(true),
                    _ => None,
                })
                .unwrap_or_else(|| crate::language::right_to_left(options.locale));
        let rich = input.has_marks(0..self.text.len());
        let explicit = self.spans.iter().any(|s| s.format != Default::default());
        let has_ruby = input.runs().iter().any(|r| r.marks.ruby.is_some());
        Ok(LetterMeasure { worker, input, buffer: self, options, faces, tracking, rtl, rich, explicit, has_ruby })
    }
}

/// A scoped, font-backed measure of one prepared dialogue.
pub struct LetterMeasure<'a> {
    worker: &'a mut Typesetter,
    input: &'a LetterText,
    buffer: &'a mut LetterWorker,
    options: LetterOptions<'a>,
    faces: Faces,
    tracking: f64,
    rtl: bool,
    rich: bool,
    explicit: bool,
    has_ruby: bool,
}
impl LetterMeasure<'_> {
    /// Horizontal paragraph direction, before the page mirror.
    pub fn right_to_left(&self) -> bool {
        self.rtl
    }

    /// Whether the original prepared source includes inline styles.
    pub fn rich(&self) -> bool {
        self.rich
    }

    fn slice(&self, range: &Range<usize>) -> Result<&str> {
        let offsets = &self.buffer.bytes;
        let lo = *offsets.get(range.start).ok_or(Error::InvalidPosition)? as usize;
        let hi = *offsets.get(range.end).ok_or(Error::InvalidPosition)? as usize;
        self.input.text().get(lo..hi).ok_or(Error::InvalidPosition)
    }

    /// Advance of a candidate line in pixels. The initial measure of a
    /// whole utterance can include forced breaks.
    pub fn width(&mut self, range: Range<usize>) -> Result<f64> {
        let text = self.slice(&range)?;
        if text.is_empty() {
            return Ok(0.);
        }
        if !text.contains('\n')
            && crate::paragraph::cjk::design_cells(text, self.options.vertical)
            && let Some(width) = self.compose_cells(range.clone(), true)?
        {
            return Ok(width);
        }
        self.flow(range)
    }
}
