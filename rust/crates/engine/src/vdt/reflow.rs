//! What a composed page changed of the drawing of its template, so that its
//! content fits.
use crate::quality::FrameEdge;
use std::sync::Arc;

/// One change to a frame. Lengths are in millimetres and to a tenth, on the
/// axes of the template: `across` is along the lines of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct ReflowEvent {
    /// Name of the frame in its template.
    pub frame: Arc<str>,
    /// What happened to it.
    pub change: ReflowChange,
    /// The frame whose own change set this one off, or `gutter` for the band
    /// at the spine of a spread. For a connector, its name.
    pub cause: Option<Arc<str>>,
}

/// The kind of a [ReflowEvent] with its measures.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ReflowChange {
    /// Another height, or another width.
    Size {
        /// The width changed.
        across: bool,
        /// As the template draws it.
        from: f64,
        /// On the page.
        to: f64,
    },
    /// Another place.
    Move {
        /// Along the lines instead of down the page.
        across: bool,
        /// Distance from the edge of the sheet in the template.
        from: f64,
        /// The same on the page.
        to: f64,
    },
    /// Its pictures were made smaller.
    Pictures {
        /// Share of their size.
        scale: f64,
    },
    /// Its text was made smaller.
    Text {
        /// Share of its size.
        scale: f64,
    },
    /// What does not fit is printed past the foot.
    Overflow {
        /// Its height.
        excess: f64,
    },
    /// The rest of its content goes on elsewhere.
    Continued {
        /// Zero-based page.
        page: usize,
        /// Address of the frame there.
        to: Arc<str>,
        /// The chapter of that page, if it is another one.
        chapter: Option<usize>,
    },
    /// The frame named as the cause hides a part of its ink.
    Covered {
        /// In square millimetres.
        area: f64,
    },
    /// It runs past what holds it.
    Outside {
        /// The longest of the sides.
        excess: f64,
        /// The limit.
        past: FrameEdge,
    },
    /// A connector does not reach it, as it is not on the page.
    Unconnected,
}

impl ReflowEvent {
    /// Its name in the 1.x interchange vocabulary.
    pub fn code(&self) -> &'static str {
        match self.change {
            ReflowChange::Size { from, to, .. } if to > from => "grew",
            ReflowChange::Size { .. } => "resized",
            ReflowChange::Move { .. } => "moved",
            ReflowChange::Pictures { .. } => "imageScaled",
            ReflowChange::Text { .. } => "textScaled",
            ReflowChange::Overflow { .. } => "overflow",
            ReflowChange::Continued { .. } => "continued",
            ReflowChange::Covered { .. } => "covered",
            ReflowChange::Outside { .. } => "outside",
            ReflowChange::Unconnected => "connectorDropped",
        }
    }
}

/// A means of making the content of a frame fit, as it is tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitStep {
    /// The room between its height and its greatest height.
    Free,
    /// The room of the frames around it, which move or yield.
    Push,
    /// Smaller pictures.
    Pictures,
    /// The other frames of its group give up all they can.
    Redistribute,
    /// Smaller text.
    Text,
    /// The rest goes on to another page.
    Continue,
}

impl FitStep {
    /// Its name in the 1.x interchange vocabulary.
    pub fn code(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Push => "push",
            Self::Pictures => "scaleImages",
            Self::Redistribute => "redistribute",
            Self::Text => "shrinkText",
            Self::Continue => "continue",
        }
    }
}

/// A change to a template, or to the text, with which a frame that is short
/// of its content holds it. Heights are in millimetres. `path` is a JSON
/// pointer into the configuration.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum FitChange {
    /// Let its text get smaller.
    Text {
        /// Setting for the least scale.
        path: Arc<str>,
        /// The scale at which it fits.
        scale: f64,
        /// Setting that allows it, where the template does not.
        also: Option<Arc<str>>,
        /// Its longest word is wider than the frame: whether that scale sets
        /// it whole, or divided.
        word: Option<bool>,
    },
    /// Raise its greatest height.
    Highest {
        /// Setting for it.
        path: Arc<str>,
        /// The least one with which it fits.
        height: f64,
    },
    /// Lower the least height of a frame of its group.
    Lowest {
        /// Setting for it.
        path: Arc<str>,
        /// The greatest one with which it fits.
        height: f64,
        /// Name of that frame, which can be the same one.
        frame: Arc<str>,
    },
    /// Go on on the next page.
    Continue {
        /// Setting for the page it goes on to.
        path: Arc<str>,
    },
    /// Set the page with another template.
    Template {
        /// Its identifier.
        id: Arc<str>,
    },
    /// Write less.
    Shorter {
        /// About how many characters are too many.
        characters: usize,
    },
}

/// What a frame that is short of its content went through.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shortfall {
    pub frame: Arc<str>,
    pub steps: Box<[FitStep]>,
    pub changes: Box<[FitChange]>,
}

/// The short frames of a page, unless they were not looked into. It says
/// nothing of how the page looks, so two pages that differ in it are equal.
#[derive(Clone, Debug, Default)]
pub(crate) struct Shortfalls(pub Option<Arc<[Shortfall]>>);

impl PartialEq for Shortfalls {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Shortfalls {
    /// Whether both would tell the reader the same.
    pub fn tells(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl From<Option<Arc<[Shortfall]>>> for Shortfalls {
    fn from(list: Option<Arc<[Shortfall]>>) -> Self {
        Self(list)
    }
}
