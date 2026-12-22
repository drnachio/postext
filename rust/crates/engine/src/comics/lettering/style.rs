//! Lettering in document pixels. A preset describes one physical size.
//! Styling from a project can override it without coupling the geometry
//! to a font resolver or to a particular drawing backend.
use super::{
    super::{Placement, Writing},
    TextPolicy,
};
use crate::{Error, Result};
use std::sync::Arc;

/// Boundary used to surround the measured ink.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BodyKind {
    /// Smooth fitted superellipse.
    #[default]
    Oval,
    /// Rectangular reserve and rounded painted corners.
    Rounded,
    /// Square corners.
    Rectangle,
    /// No painted boundary. Reserve ink and halo only.
    None,
    /// Scalloped thought bubble.
    Cloud,
    /// Pointed outline. A tail can replace a spike.
    Burst,
    /// Smooth oscillation around the core.
    Wavy,
    /// Alternating peaks around the core.
    Electric,
}

/// Connector from a body to a speaker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TailKind {
    /// Tapered, with a controllable bend.
    #[default]
    Curved,
    /// Straight taper.
    Wedge,
    /// Three separate thought bubbles.
    Bubbles,
    /// Angular connector for radio speech.
    Zigzag,
    /// No connector.
    None,
}

/// Parameters used to build a body independently of text shaping.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outline {
    /// Which outline to construct.
    pub shape: BodyKind,
    /// Clearance around the ink in pixels.
    pub padding: f64,
    /// Superellipse exponent. Defaults to 2.2.
    pub roundness: Option<f64>,
    /// Relative amplitude of the oval's seeded displacement.
    pub wobble: f64,
    /// Radius for rounded rectangles.
    pub radius: Option<f64>,
    /// Extra clearance when there is no painted boundary.
    pub halo: f64,
    /// Number of peaks, rounded to the nearest integer. Below five,
    /// choose a count based on the perimeter.
    pub burst_points: Option<f64>,
    /// Absolute depth takes precedence over relative depth.
    pub burst_depth: Option<f64>,
    /// Depth as a fraction of the mean semi-axis, capped at 1.3 em.
    pub burst_depth_ratio: Option<f64>,
}

/// Parameters used to construct a connector.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TailStyle {
    /// Shape of the connector.
    pub kind: TailKind,
    /// Width at its base in pixels.
    pub width: f64,
    /// Fraction of the distance from body to target. Defaults to 0.55.
    pub reach: Option<f64>,
    /// Minimum space before the target in pixels. Defaults to half an em.
    pub gap: Option<f64>,
}

/// Border dash and gap lengths.
#[derive(Clone, Debug, PartialEq)]
pub enum Dash {
    /// Three stroke widths on and two off, with a 0.5 px minimum unit.
    Standard,
    /// Explicit alternating lengths, in pixels.
    Pattern(Arc<[f64]>),
}

/// Resolved style for a single dialogue line, caption or effect.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// Style name, independent of the speaker.
    pub id: Arc<str>,
    /// Body geometry.
    pub outline: Outline,
    /// Interior colour.
    pub fill: Arc<str>,
    /// Outline colour.
    pub stroke: Arc<str>,
    /// Thickness of a single outline in pixels.
    pub stroke_width: f64,
    /// Optional dashed stroke.
    pub dash: Option<Dash>,
    /// Paint a second outline.
    pub double: bool,
    /// Separation of the two strokes.
    pub double_gap: Option<f64>,
    /// Preferred width divided by height.
    pub aspect: Option<f64>,
    /// How to connect the speaker.
    pub tail: TailStyle,
    /// Aim at the head instead of the mouth.
    pub head: bool,
    /// Suggested panel position. None allows automatic placement.
    pub position: Option<Placement>,
    /// Allow a flat edge against a panel boundary.
    pub butt: bool,
    /// Typeface to resolve in the caller's font catalog.
    pub family: Arc<str>,
    /// Em size in document pixels.
    pub size: f64,
    /// Baseline distance in em.
    pub line_height: f64,
    /// Numeric OpenType weight.
    pub weight: u16,
    /// Explicit face choice, if supplied.
    pub italic: Option<bool>,
    /// Ink colour.
    pub color: Arc<str>,
    /// Use the locale-aware capitalization rules.
    pub uppercase: bool,
    /// Tracking in pixels.
    pub letter_spacing: f64,
    /// Align to logical start. Otherwise center.
    pub align_start: bool,
    /// Preserve the original emphasis.
    pub preserve_emphasis: bool,
    /// Allow word division.
    pub hyphenate: bool,
    /// Orientation override, or automatic.
    pub writing: Option<Writing>,
    /// Preferred maximum number of characters per vertical column.
    pub max_column_chars: usize,
    /// Override locale-specific terminal punctuation.
    pub drop_final_stop: Option<bool>,
    /// Use double hyphens in place of em dashes.
    pub double_dash: bool,
    /// Colour of the unboxed ink's halo.
    pub halo_color: Option<Arc<str>>,
    /// Text rotation in degrees.
    pub rotate: f64,
    /// Text shear angle in degrees.
    pub skew: f64,
}

impl Style {
    /// Resolve a style's dash pattern. Explicit patterns are shared.
    pub fn dashes(&self) -> Option<Arc<[f64]>> {
        match self.dash.as_ref()? {
            Dash::Pattern(a) => (!a.is_empty()).then(|| Arc::clone(a)),
            Dash::Standard => {
                let w = self.stroke_width.max(0.5);
                Some(Arc::new([3. * w, 2. * w]))
            }
        }
    }

    /// Preparation rules for a resolved writing orientation. Supply
    /// face-specific punctuation advances with [`TextPolicy::with_advances`].
    pub fn policy<'a>(&self, locale: &'a str, vertical: bool) -> TextPolicy<'a> {
        TextPolicy {
            locale,
            vertical,
            uppercase: self.uppercase,
            drop_final_stop: self.drop_final_stop,
            double_dash: self.double_dash,
            preserve_emphasis: self.preserve_emphasis,
            ..TextPolicy::default()
        }
    }
}

/// Input to the stand-alone lettering presets. Project styles can have
/// different defaults and must be resolved separately.
#[derive(Clone, Copy, Debug)]
pub struct Presets<'a> {
    /// Nominal size of ordinary speech, in pixels.
    pub size: f64,
    /// Language tag selecting script-specific defaults.
    pub locale: &'a str,
    /// Override the default text family (Comic Neue).
    pub family: Option<&'a str>,
    /// Override the effects family (Bangers).
    pub sfx_family: Option<&'a str>,
    /// Override script-specific leading, expressed in em.
    pub line_height: Option<f64>,
}

impl<'a> Presets<'a> {
    /// Request the standard lettering styles at the supplied em size.
    pub fn new(size: f64, locale: &'a str) -> Self {
        Self { size, locale, family: None, sfx_family: None, line_height: None }
    }
    /// Build the nine published styles in exchange order.
    pub fn styles(self) -> Result<[Style; 9]> {
        let em = self.size;
        let lang = self.locale.trim().split(['-', '_']).next().unwrap_or("");
        let is = |code: &str| lang.eq_ignore_ascii_case(code);
        let cjk = is("ja") || is("zh") || is("ko");
        let cased = !cjk && !is("ar") && !is("he") && !is("fa");
        let line_height = self.line_height.unwrap_or(if cjk {
            1.5
        } else if is("ar") {
            1.45
        } else {
            1.15
        });
        if em <= 0. || !(em * 3.).is_finite() || line_height <= 0. || !(line_height * em * 3.).is_finite() {
            return Err(Error::Layout("invalid lettering size or line height".into()));
        }
        let stroke = (em * 0.085).max(0.75);
        let black: Arc<str> = "#111111".into();
        let base = Style {
            id: "speech".into(),
            outline: Outline { roundness: Some(2.2), padding: 0.8 * em, ..Outline::default() },
            fill: "#ffffff".into(),
            stroke: black.clone(),
            stroke_width: stroke,
            dash: None,
            double: false,
            double_gap: None,
            aspect: None,
            tail: TailStyle { width: em, reach: Some(0.55), ..TailStyle::default() },
            head: false,
            position: None,
            butt: false,
            family: self.family.unwrap_or("Comic Neue").into(),
            size: em,
            line_height,
            weight: 400,
            italic: None,
            color: black,
            uppercase: cased,
            letter_spacing: 0.,
            align_start: false,
            preserve_emphasis: false,
            hyphenate: false,
            writing: None,
            max_column_chars: if is("zh") { 9 } else { 8 },
            drop_final_stop: None,
            double_dash: false,
            halo_color: None,
            rotate: 0.,
            skew: 0.,
        };
        let mut styles = std::array::from_fn(|_| base.clone());
        let [_, thought, whisper, shout, radio, inner, caption, note, sfx] = &mut styles;
        thought.id = "thought".into();
        thought.outline.shape = BodyKind::Cloud;
        thought.tail.kind = TailKind::Bubbles;
        thought.head = true;
        thought.italic = Some(cased);
        whisper.id = "whisper".into();
        whisper.dash = Some(Dash::Standard);
        whisper.color = "#555555".into();
        whisper.size = em * 0.92;
        shout.id = "shout".into();
        shout.outline.shape = BodyKind::Burst;
        shout.tail.kind = TailKind::Wedge;
        shout.stroke_width = stroke * 1.5;
        shout.weight = 700;
        shout.size = em * 1.15;
        shout.tail.width = 1.3 * em;
        shout.outline.padding = 0.7 * em;
        radio.id = "radio".into();
        radio.outline.shape = BodyKind::Electric;
        radio.tail.kind = TailKind::Zigzag;
        radio.italic = Some(cased);
        for style in [&mut *inner, &mut *caption, &mut *note] {
            style.outline.shape = BodyKind::Rectangle;
            style.tail.kind = TailKind::None;
            style.align_start = true;
        }
        inner.id = "inner".into();
        inner.fill = "#fff6d6".into();
        inner.italic = Some(cased);
        inner.aspect = Some(3.);
        caption.id = "caption".into();
        caption.fill = "#fff3c4".into();
        caption.position = Some(Placement::Keyword("top-start"));
        caption.butt = true;
        caption.aspect = Some(3.2);
        caption.outline.padding = 0.55 * em;
        note.id = "note".into();
        note.fill = caption.fill.clone();
        note.position = Some(Placement::Keyword("bottom-end"));
        note.butt = true;
        note.aspect = Some(4.);
        note.italic = Some(cased);
        note.size = em * 0.85;
        note.outline.padding = 0.45 * em;
        sfx.id = "sfx".into();
        sfx.outline.shape = BodyKind::None;
        sfx.tail.kind = TailKind::None;
        sfx.family = self.sfx_family.unwrap_or("Bangers").into();
        sfx.size = em * 3.;
        sfx.weight = 700;
        sfx.color = "#d23c1e".into();
        sfx.outline.halo = 0.12 * em * 3.;
        sfx.halo_color = Some(base.fill);
        sfx.outline.padding = 0.;
        sfx.line_height = 1.;
        sfx.rotate = -8.;
        sfx.max_column_chars = 5;
        Ok(styles)
    }
}
