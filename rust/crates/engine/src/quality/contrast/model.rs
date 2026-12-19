use crate::{Color, Rect, SourceRange, color::OutputTransform};

/// Minimum text contrast level, using the large-text exception at 18 pt
/// or at 14 pt with a requested weight of at least 700.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContrastLevel {
    /// 4.5 for ordinary text and 3 for large text.
    AA,
    /// 7 for ordinary text and 4.5 for large text.
    AAA,
}
impl ContrastLevel {
    /// Required ratio for a run with this authored size and weight.
    pub fn threshold(self, size_pt: f64, weight: u16) -> f64 {
        let large = size_pt >= 18. - 1e-6 || size_pt >= 14. - 1e-6 && weight >= 700;
        match (self, large) {
            (Self::AA, true) => 3.,
            (Self::AAA, false) => 7.,
            _ => 4.5,
        }
    }
    /// Name used by the document interchange format.
    pub fn name(self) -> &'static str {
        match self {
            Self::AA => "AA",
            Self::AAA => "AAA",
        }
    }
}

/// Surfaces checked by a contrast review.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContrastMedia {
    /// Display RGB.
    Screen,
    /// Media-relative values on a specific printing condition.
    Print,
    /// Check both surfaces independently.
    Both,
}
impl ContrastMedia {
    /// Whether this check needs the printing condition.
    pub fn print(self) -> bool {
        self != Self::Screen
    }
    /// Whether the screen ratio can trigger a finding.
    pub fn screen(self) -> bool {
        self != Self::Print
    }
}

/// Per-invocation options. The edition supplies level, thresholds, allow
/// entries and default media. A print check needs a supplied transform, a
/// project ICC resource, or the matching bundled profile.
#[derive(Clone, Copy, Default)]
pub struct ContrastOptions<'a> {
    /// Explicit override of the media selected by the book.
    pub media: Option<ContrastMedia>,
    /// Reuse an existing transform for print measurements.
    pub transform: Option<&'a OutputTransform>,
    /// Include print when the edition's mode is automatic.
    pub preflight: bool,
}

/// An author's documented exception. Accepted pairs remain visible in
/// the report, separate from findings that require action.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AcceptedContrast {
    /// Optional foreground qualifier.
    pub fg: Option<Color>,
    /// Optional background qualifier.
    pub bg: Option<Color>,
    /// Optional style qualifier.
    pub style: Option<String>,
    /// Reason recorded by the author.
    pub reason: String,
}

/// Measurements for one combination of colors and text style.
#[derive(Clone, Debug, PartialEq)]
pub struct ContrastPair {
    /// Painted text over its backdrop.
    pub color: Color,
    /// Composited background behind the text.
    pub background: Color,
    /// Foreground before blending.
    pub raw_color: Color,
    /// Topmost ground fill before blending.
    pub raw_background: Color,
    /// Physical type size in points, rounded to one decimal.
    pub size_pt: f64,
    /// Requested font weight.
    pub weight: u16,
    /// Requested slant.
    pub italic: bool,
    /// First zero-based physical page.
    pub page: usize,
    /// Bounds of the first matching line on that page.
    pub rect: Rect,
    /// Original text, if the line originates in Markdown.
    pub source: Option<SourceRange>,
    /// Short sample of the matching text.
    pub text: String,
    /// Number of matching runs over the publication.
    pub count: usize,
    /// Required ratio for the configured level.
    pub required: f64,
    /// Full precision sRGB contrast ratio.
    pub screen: f64,
    /// Full precision ratio on the selected paper if print was measured.
    pub print: Option<f64>,
    /// Reasons that light strokes on this ground may fill in.
    pub reversed: Option<Reversal>,
    /// First matching exception in document order.
    pub accepted: Option<AcceptedContrast>,
}

/// Reasons to inspect text knocked out of an inked background.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reversal {
    /// Below the minimum for all reversed text.
    pub small: bool,
    /// Below the fine-type minimum and italic.
    pub italic: bool,
    /// Below the fine-type minimum and light.
    pub light: bool,
    /// Minimum point size requested by these rules.
    pub minimum_pt: f64,
    /// Process inks in the ground exceeding half a percent.
    pub inks: usize,
}

/// Reason to review a foreground and background pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ContrastProblem {
    /// Ratio lower than required on one or both surfaces.
    LowContrast {
        /// Full-precision ratios were compared before any rounding for display.
        failing: ContrastMedia,
    },
    /// Small or fine lettering may fill in on press.
    ReversedText(Reversal),
}

/// A finding aggregated by painted colors, threshold and approval.
#[derive(Clone, Debug, PartialEq)]
pub struct ContrastIssue {
    /// Specific failing test.
    pub problem: ContrastProblem,
    /// First occurrence and total run count across matching pairs.
    /// Size and weight identify the smallest matching text.
    pub pair: ContrastPair,
}

/// Complete contrast inventory with issue ordering suitable for a review panel.
#[derive(Clone, Debug, PartialEq)]
pub struct ContrastReport {
    /// Whether reporting was enabled for this edition.
    pub enabled: bool,
    /// Effective contrast policy.
    pub level: ContrastLevel,
    /// Media considered.
    pub media: ContrastMedia,
    /// All measurable pairs, including passing colors.
    pub pairs: Vec<ContrastPair>,
    /// Failing pairs and accepted exceptions in severity order.
    pub issues: Vec<ContrastIssue>,
    /// Lines whose background falls on an image with unknown luminance.
    pub unknown_backgrounds: usize,
}
