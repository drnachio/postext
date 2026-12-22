//! Logical inputs before any shape is measured.
use super::super::{
    CjkLineBreakLevel, CjkRegion, LetterText, Style,
    placement::{PanelSide, Position, SearchOptions},
};
use crate::{
    Point,
    comics::{Role, Writing},
};
use std::{ops::Range, sync::Arc};

/// How neighbouring utterances from the same speaker attach.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JoinMode {
    /// Place them separately.
    Separate,
    /// Overlap their outlines.
    #[default]
    Butt,
    /// Leave space and draw a connecting neck.
    Connector,
}

/// Override of the panel's same-speaker policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Join {
    /// Apply the panel default.
    #[default]
    Auto,
    /// Join compatible pieces even under a separate-by-default policy.
    Always,
    /// Explicitly require separation, overlap or a neck.
    Mode(JoinMode),
}

/// Authored tail routing, before projecting speaker identities.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Voice {
    /// Use the speaker, if present.
    #[default]
    Speaker,
    /// Suppress this connector.
    Silent,
    /// Explicit destination in page pixels. An outside destination
    /// points towards a speaker beyond the panel.
    At(Point),
    /// A voice coming from a panel edge.
    Side(PanelSide),
}

/// Position, shape and direction overrides for one utterance.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ItemOptions {
    /// Speaker or actor identity.
    pub speaker: Option<Arc<str>>,
    /// Relation to a compatible previous utterance.
    pub join: Join,
    /// Tail destination.
    pub voice: Voice,
    /// Authored centre of this item.
    pub pin: Option<Point>,
    /// Authored edge placement.
    pub position: Option<Position>,
    /// Permit crossing a panel border in a later search pass.
    pub break_border: bool,
    /// Sound effect rotation in degrees.
    pub rotate: Option<f64>,
    /// Sound effect horizontal skew in degrees, clamped to ±60.
    pub skew: Option<f64>,
    /// Multiplier for type size, padding and halo.
    pub scale: Option<f64>,
    /// Override the default text axis.
    pub writing: Option<Writing>,
}

/// A script utterance with its resolved style. The UTF-16 coordinates
/// in `source` and in a mapped `text` must share an origin.
#[derive(Clone, Debug, PartialEq)]
pub struct LetterItem {
    /// Unique source identifier within the panel.
    pub id: Arc<str>,
    /// Reading priority.
    pub order: usize,
    /// Speech, narration, note or effect.
    pub role: Role,
    /// Logical text, inline marks and optional correspondence.
    pub text: LetterText,
    /// True when the text's source positions locate actual document units.
    pub mapped: bool,
    /// Enclosing source interval in UTF-16.
    pub source: Range<usize>,
    /// Resolved style before item overrides.
    pub style: Style,
    /// Individual placement and lettering choices.
    pub options: ItemOptions,
}

impl LetterItem {
    /// Start with unmapped text. Set [`Self::source`] and
    /// [`Self::mapped`] when providing a document correspondence.
    pub fn new(id: impl Into<Arc<str>>, order: usize, role: Role, text: LetterText, style: Style) -> Self {
        Self { id: id.into(), order, role, text, mapped: false, source: 0..0, style, options: ItemOptions::default() }
    }

    pub(super) fn resolved(&self, panel_vertical: bool) -> Style {
        let mut style = self.style.clone();
        if let Some(w) = self.options.writing {
            style.writing = Some(w);
            if w == Writing::Vertical && !panel_vertical && self.role != Role::Sound && style.line_height < 1.4 {
                style.line_height = 1.5;
            }
        }
        if let Some(k) = self.options.scale
            && k > 0.
            && k != 1.
        {
            style.size *= k;
            style.outline.padding *= k;
            style.outline.halo *= k;
        }
        style
    }

    pub(super) fn join_to(&self, prev: &Self, policy: JoinMode) -> JoinMode {
        let opts = &self.options;
        if self.role != Role::Speech
            || prev.role != Role::Speech
            || opts.pin.is_some()
            || opts.position.is_some()
            || opts.speaker.as_deref().is_none_or(str::is_empty)
            || opts.speaker != prev.options.speaker
            || self.style.id != prev.style.id
        {
            return JoinMode::Separate;
        }
        match opts.join {
            Join::Mode(mode) => mode,
            Join::Always if policy == JoinMode::Separate => JoinMode::Butt,
            _ => policy,
        }
    }

    pub(super) fn matches(&self, other: &Self, other_base: usize) -> bool {
        self.id == other.id
            && self.order == other.order
            && self.role == other.role
            && self.mapped == other.mapped
            && self.source.start == other.source.start - other_base
            && self.source.end == other.source.end - other_base
            && self.style == other.style
            && self.options == other.options
            && self.text.text() == other.text.text()
            && self.text.runs() == other.text.runs()
            && ((!self.mapped && self.text.sources() == other.text.sources())
                || self.mapped
                    && self.text.sources().iter().copied().eq(other.text.sources().iter().map(|x| x - other_base)))
    }
}

/// Per-call bounds to apply before sorting, shaping or retrying.
/// These can be lowered for an interactive preview or untrusted input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PanelLimits {
    /// Maximum number of utterances, including whitespace-only entries.
    pub items: usize,
    /// Maximum sum of input text lengths in UTF-16 units. Individual
    /// prepared utterances are also subject to the 32,768-unit text limit.
    pub units: usize,
    /// Maximum combined scoring work over primary and deferred passes.
    pub evaluations: usize,
}
impl Default for PanelLimits {
    fn default() -> Self {
        Self { items: 1024, units: 262144, evaluations: SearchOptions::default().max_evaluations }
    }
}

/// Measurement and placement policy for a panel.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelPolicy {
    /// Work bounds for this panel.
    pub limits: PanelLimits,
    /// Default for compatible adjacent speech.
    pub join: JoinMode,
    /// Extra penalty for cutting words in an alternative shape.
    pub strict: bool,
    /// First group number for this panel.
    pub group_base: usize,
    /// Improvement passes after each sequential placement.
    pub passes: usize,
    /// Mirror horizontal directional runs.
    pub mirrored: bool,
    /// Optional CJK break policy.
    pub line_break: Option<CjkLineBreakLevel>,
    /// Optional vertical metrics region.
    pub region: Option<CjkRegion>,
    /// Punctuation and spacing when composing the chosen lines.
    /// The panel orientation and dialogue language are resolved separately.
    pub composition: Option<postext_measure::CjkCompositionCfg>,
    /// Optional document shaping language.
    pub language: Option<Arc<str>>,
    /// Maximum automatic upright digit group in vertical text.
    pub upright_digits: u8,
}
impl Default for PanelPolicy {
    fn default() -> Self {
        Self {
            limits: PanelLimits::default(),
            join: JoinMode::Butt,
            strict: false,
            group_base: 0,
            passes: 3,
            mirrored: false,
            line_break: None,
            region: None,
            language: None,
            composition: None,
            upright_digits: 2,
        }
    }
}
