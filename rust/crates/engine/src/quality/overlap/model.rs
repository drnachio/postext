use crate::SourceRange;
use std::sync::Arc;

/// What a frame runs past.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameEdge {
    /// The trim, where words are cut.
    Trim,
    /// The bleed, which a fill or a picture may reach.
    Bleed,
    /// The frame that holds it.
    Frame(Arc<str>),
    /// The group that holds it.
    Group(Arc<str>),
}

/// Two things that share a place on a composed page. Areas are in square
/// millimetres and lengths in millimetres, both to a tenth.
#[derive(Clone, Debug, PartialEq)]
pub enum Overlap {
    /// Ink of the frame lies under an opaque part of another.
    Covered {
        /// The frame painted later.
        by: Arc<str>,
        /// Where it is configured.
        by_path: Arc<str>,
        /// Hidden area.
        area: f64,
        /// First words that are hidden.
        text: Option<String>,
        /// First picture that is hidden.
        picture: Option<Arc<str>>,
    },
    /// The frame runs past what holds it.
    Outside {
        /// The limit.
        past: FrameEdge,
        /// The longest of the sides.
        excess: f64,
        /// Top, right, bottom and left, in the reading axes of the page.
        sides: [Option<f64>; 4],
    },
    /// Words of the decoration of the template lie on the words of the
    /// frame, or under its fill or its pictures.
    Decoration {
        /// Element of the decoration.
        element: Arc<str>,
        /// Where it is configured.
        element_path: String,
        /// Its first words.
        words: String,
        /// First words of the frame, unless only a fill or a picture is over it.
        text: Option<String>,
        /// Shared area.
        area: f64,
    },
    /// Two elements of the decoration that were asked to keep apart.
    Elements {
        /// The one that asks, and where it is configured.
        element: Arc<str>,
        /// Where it is configured.
        element_path: String,
        /// The other element.
        other: Arc<str>,
        /// Where the other one is configured.
        other_path: String,
        /// Shared area.
        area: f64,
        /// The shortest way out: `up`, `down`, `left` or `right`.
        direction: &'static str,
        /// Its length, in millimetres.
        distance: f64,
        /// The same length in points.
        distance_pt: f64,
    },
}

/// A change of the template that clears an overlap. Paths are JSON pointers
/// in the configuration, and lengths are millimetres.
#[derive(Clone, Debug, PartialEq)]
pub enum OverlapChange {
    /// Paint the frame that covers under the other.
    Layer {
        /// The setting.
        path: String,
        /// Its new value.
        value: f64,
    },
    /// Let the words go round the frame that covers them.
    Push {
        /// The setting.
        path: String,
    },
    /// Move a frame, in the reading axes of the page. It lands clear of the
    /// others.
    Move {
        /// The frame.
        frame: Arc<str>,
        /// To the right.
        dx: f64,
        /// Down.
        dy: f64,
    },
    /// Hold the frame to the room it has.
    MaxHeight {
        /// The setting.
        path: String,
        /// Its new value.
        value: f64,
    },
    /// Let the story go on to the next page.
    ContinueNextPage {
        /// The setting.
        path: String,
    },
    /// Make the frame that holds it taller.
    MinHeight {
        /// The setting.
        path: String,
        /// Its new value.
        value: f64,
        /// The frame that grows.
        frame: Arc<str>,
    },
}

/// Something on a composed page that the fitting of its frames cannot see,
/// as no frame is short of room.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlapNotice {
    /// Template of the page.
    pub template: Arc<str>,
    /// Zero-based ordinal of the page fence within its chapter.
    pub fence: usize,
    /// The frame, unless both parts belong to the decoration.
    pub frame: Option<Arc<str>>,
    /// Where the frame is configured.
    pub path: Option<Arc<str>>,
    /// What was found.
    pub overlap: Overlap,
    /// Ways to clear it, if there are any.
    pub changes: Vec<OverlapChange>,
    /// Source of the frame.
    pub source: Option<SourceRange>,
    /// Zero-based page.
    pub page: usize,
}

impl OverlapNotice {
    /// Warning kind in the 1.x interchange vocabulary.
    pub fn code(&self) -> &'static str {
        match self.overlap {
            Overlap::Covered { .. } => "frameCovered",
            Overlap::Outside { .. } => "frameOutsideArea",
            Overlap::Decoration { .. } => "decorationOverlap",
            Overlap::Elements { .. } => "decorationPairOverlap",
        }
    }
}
