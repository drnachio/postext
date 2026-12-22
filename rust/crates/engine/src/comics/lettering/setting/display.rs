//! Borrowable lettering geometry. All lengths are in page pixels.
//! Prepared offsets stay in logical order even on a mirrored frame.
use super::super::{BreakPoint, LineChoice, LineMeasure, LineSearch, LineSettings, Orientation, Style};
use super::{LetterMeasure, LetterOptions};
use crate::{CancellationToken, Error, FontId, Point, Rect, Result};
use postext_measure::{CjkRegion, cjk::classes::is_cjk_code_point, rich::tokenize::joins_letters};
use std::{ops::Range, sync::Arc};

/// Physical face and authored variant for a displayed span.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LetterFace {
    /// Index in the supplied worker's font library.
    pub id: FontId,
    /// Size in pixels, reduced for scripts and readings.
    pub size: f64,
    /// Requested OpenType weight before selecting the nearest available cut.
    pub weight: u16,
    /// Requested slant.
    pub italic: bool,
}

/// One directional run in logical order.
#[derive(Clone, Debug, PartialEq)]
pub struct LetterRun {
    /// Byte range in the enclosing displayed string. Isolate controls are omitted.
    pub bytes: Range<usize>,
    /// Original UTF-16 interval in the prepared utterance, including controls.
    pub units: Range<usize>,
    /// Resolved font.
    pub face: LetterFace,
    /// Baseline distance from the visual start of this line or column.
    pub offset: f64,
    /// Total advance including tracking.
    pub width: f64,
    /// Resolved bidi level. Odd levels advance right to left.
    pub level: u8,
    /// A forced orientation or combined digit cell.
    pub orientation: Option<Orientation>,
    /// Offset from the normal baseline in pixels.
    pub shift: f64,
    /// Shift applied before painting a compressed cell.
    pub inset: Option<f64>,
    /// Scale of the ink along the writing axis.
    pub scale: Option<f64>,
    /// The next script shares this run's origin.
    pub stacked: bool,
    pub(super) slot: usize,
}

/// A horizontal row or upright column, with stably addressable runs.
#[derive(Clone, Debug, PartialEq)]
pub struct LetterLine {
    /// Visible text in logical order.
    pub text: Arc<str>,
    /// Half-open UTF-16 range into the prepared string.
    pub units: Range<usize>,
    /// Origin along the inline axis, relative to the block.
    pub offset: f64,
    /// Y position for horizontal text. In columns, distance from the
    /// right edge measured in the turned coordinate system.
    pub baseline: f64,
    /// Total advance, including trailing tracking.
    pub width: f64,
    /// Logical order, including a default-face run for plain lines.
    pub runs: Box<[LetterRun]>,
    /// Run indices in paint order. Empty denotes the identity.
    pub order: Box<[usize]>,
    /// Whether the original interchange form carries a run array.
    pub explicit: bool,
}
impl LetterLine {
    /// Iterate from the visual start, including page mirroring.
    pub fn visual(&self) -> impl ExactSizeIterator<Item = &LetterRun> {
        (0..self.runs.len()).map(|i| &self.runs[self.order.get(i).copied().unwrap_or(i)])
    }
}

/// A fitted text element, relative to the same origin as its ink.
#[derive(Clone, Debug, PartialEq)]
pub struct LetterBlock {
    /// Outer box before rotation or shear.
    pub bounds: Rect,
    /// Authored family.
    pub family: Arc<str>,
    /// Main font.
    pub face: LetterFace,
    /// Text fill as a resolved color.
    pub color: Arc<str>,
    /// Applied letter spacing.
    pub tracking: f64,
    /// Paragraph base direction.
    pub rtl: bool,
    /// Region in vertical writing. Horizontal blocks have no region.
    pub vertical: Option<CjkRegion>,
    /// Maximum automatic upright digit group.
    pub upright_digits: u8,
    /// Vertical centre in em units.
    pub central: f64,
    /// Optional shaping language used during measurement.
    pub language: Option<Arc<str>>,
    /// Whether enclosed symbols participate in CJK composition.
    pub enclosed: bool,
    /// Reading order.
    pub lines: Box<[LetterLine]>,
}

impl LetterBlock {
    pub(super) fn translate(&mut self, by: Point) {
        self.bounds = self.bounds.translate(by);
        if self.vertical.is_none() {
            for l in &mut self.lines {
                l.baseline += by.y
            }
        }
    }
}

/// A reading placed above a horizontal base or to its right in vertical text.
#[derive(Clone, Debug, PartialEq)]
pub struct RubyBlock {
    /// Identifier in the prepared text.
    pub id: usize,
    /// Base UTF-16 interval in the prepared text.
    pub units: Range<usize>,
    /// Reading with its own local text and positioned geometry.
    pub block: LetterBlock,
}

/// One typeset alternative ready for contour fitting.
#[derive(Clone, Debug, PartialEq)]
pub struct SetText {
    /// Ranked line breaks and quality measures.
    pub choice: LineChoice,
    /// Main lettering at the local origin.
    pub block: LetterBlock,
    /// Separate small readings in source order.
    pub readings: Vec<RubyBlock>,
    /// One ink rectangle per nonempty line followed by readings.
    pub ink: Vec<Rect>,
    /// Tight enclosing rectangle of all the ink boxes.
    pub ink_box: Rect,
    /// Baseline pitch.
    pub pitch: f64,
}
impl SetText {
    /// Move all text and ink in the same local coordinate system.
    pub fn translated(mut self, by: Point) -> Result<Self> {
        if !by.x.is_finite() || !by.y.is_finite() {
            return Err(Error::Layout("invalid lettering origin".into()));
        }
        self.block.translate(by);
        for r in &mut self.readings {
            r.block.translate(by)
        }
        for b in &mut self.ink {
            *b = b.translate(by)
        }
        self.ink_box = self.ink_box.translate(by);
        Ok(self)
    }
}

fn metrics(text: &str) -> (f64, f64) {
    if text.chars().any(joins_letters) {
        (0.82, 0.42)
    } else if text.chars().any(|c| is_cjk_code_point(u32::from(c), false)) {
        (0.88, 0.12)
    } else if text.bytes().any(|b| b"gjpqyQ,;()[]{}".contains(&b)) {
        (0.74, 0.21)
    } else {
        (0.74, 0.05)
    }
}

fn ink_of(block: &LetterBlock) -> Vec<Rect> {
    let em = block.face.size;
    let b = block.bounds;
    block
        .lines
        .iter()
        .filter(|l| !l.text.is_empty())
        .map(|line| {
            if block.vertical.is_some() {
                let cx = b.right() - (line.baseline - block.central * em);
                Rect::new(cx - em / 2., b.y + line.offset, em, line.width)
            } else {
                let (asc, desc) = metrics(&line.text);
                Rect::new(
                    b.x + line.offset,
                    line.baseline - asc * em,
                    (line.width - block.tracking).max(0.),
                    (asc + desc) * em,
                )
            }
        })
        .collect()
}

fn bounds(ink: &[Rect]) -> Rect {
    let Some(b) = ink.first() else { return Rect::new(0., 0., 0., 0.) };
    let (mut x, mut y, mut right, mut bottom) = (b.x, b.y, b.right(), b.bottom());
    for r in &ink[1..] {
        x = x.min(r.x);
        y = y.min(r.y);
        right = right.max(r.right());
        bottom = bottom.max(r.bottom());
    }
    Rect::new(x, y, right - x, bottom - y)
}

impl LetterMeasure<'_> {
    pub(super) fn face(&self, slot: usize) -> LetterFace {
        let Style { weight, italic, .. } = self.options.style;
        LetterFace {
            id: self.faces.ids[slot & 3],
            size: self.faces.fonts[slot].px,
            weight: if slot & 1 == 0 { *weight } else { (*weight).max(700) },
            italic: italic.unwrap_or(false) ^ (slot & 2 != 0),
        }
    }

    pub(super) fn block(
        &mut self,
        rows: impl ExactSizeIterator<Item = Range<usize>>,
        cancel: Option<&CancellationToken>,
    ) -> Result<LetterBlock> {
        let LetterOptions { style, mirrored, vertical, region, upright_digits, .. } = self.options;
        let face = self.face(0);
        let central = self.worker.fonts.lettering_center(face.id);
        let pitch = style.size * style.line_height;
        let baseline = if vertical { pitch / 2. + central * style.size } else { pitch * 0.8 };
        let explicit = self.explicit;
        let mut lines = Vec::with_capacity(rows.len());
        let mut widest = 0_f64;
        for (i, range) in rows.enumerate() {
            if let Some(t) = cancel {
                t.check()?
            }
            let mut line = self.line(range, explicit)?;
            line.baseline = i as f64 * pitch + baseline;
            widest = widest.max(line.width - if line.text.is_empty() { 0. } else { self.tracking });
            lines.push(line);
        }
        let start_right = !vertical && self.rtl != mirrored;
        for line in &mut lines {
            let ink = line.width - if line.text.is_empty() { 0. } else { self.tracking };
            let extra = (widest - ink).max(0.);
            line.offset = if style.align_start { if start_right { extra } else { 0. } } else { extra / 2. };
        }
        let height = lines.len() as f64 * pitch;
        let bounds = if vertical { Rect::new(0., 0., height, widest) } else { Rect::new(0., 0., widest, height) };
        Ok(LetterBlock {
            bounds,
            face,
            family: style.family.clone(),
            color: style.color.clone(),
            tracking: self.tracking,
            rtl: self.rtl,
            vertical: vertical.then_some(region),
            upright_digits,
            central,
            language: self.options.language.map(Arc::from),
            enclosed: self.options.breaks.enclosed_as_cjk,
            lines: lines.into_boxed_slice(),
        })
    }

    pub(in super::super) fn set(&mut self, choice: &LineChoice, cancel: Option<&CancellationToken>) -> Result<SetText> {
        let block = self.block(choice.lines.iter().map(|l| l.units.clone()), cancel)?;
        let mut ink = ink_of(&block);
        let readings = self.rubies(&block, &ink, cancel)?;
        ink.extend(readings.iter().map(|r| r.block.bounds));
        Ok(SetText {
            choice: choice.clone(),
            ink_box: bounds(&ink),
            ink,
            block,
            readings,
            pitch: self.options.style.size * self.options.style.line_height,
        })
    }

    /// Keep a typed search and its face measurements across placement
    /// trials. Supply the break list for this exact prepared text.
    pub fn search(self, points: &[BreakPoint]) -> Result<LineSearch<'_, Self>> {
        let mut settings = LineSettings::from_style(self.options.style, self.options.locale, self.options.vertical);
        settings.japanese = self.options.breaks.japanese;
        LineSearch::with_measure(self.input.text(), points, settings, self)
    }
}
impl LineMeasure for LetterMeasure<'_> {
    fn advance(&mut self, range: Range<usize>) -> Result<f64> {
        self.width(range)
    }
}

impl LineSearch<'_, LetterMeasure<'_>> {
    /// Typeset up to the requested number of alternatives, best first.
    /// Returned geometry owns its text and shares the selected line breaks.
    pub fn typeset(&mut self, aspect: f64, limit: Option<f64>, count: usize) -> Result<Vec<SetText>> {
        self.rank(aspect, limit)?;
        self.selected(count, None)
    }

    /// Like [Self::typeset] with cooperative cancellation during
    /// search, line construction and ruby placement.
    pub fn typeset_with(
        &mut self,
        aspect: f64,
        limit: Option<f64>,
        count: usize,
        cancel: &CancellationToken,
    ) -> Result<Vec<SetText>> {
        self.rank_with(aspect, limit, cancel)?;
        self.selected(count, Some(cancel))
    }
    fn selected(&mut self, count: usize, cancel: Option<&CancellationToken>) -> Result<Vec<SetText>> {
        let (measure, choices) = self.parts();
        choices.iter().take(count).map(|c| measure.set(c, cancel)).collect()
    }
}
