//! What a die does to the leaf of a page.
use crate::{Color, PathElement, Rect};
use std::sync::Arc;

/// The holes of a page and the outline of its leaf, on this side of the
/// paper.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DieCut {
    /// Holes through the leaf.
    pub holes: Arc<[DieHole]>,
    /// Shape of the leaf, when it is not the trimmed rectangle.
    pub outline: Option<Arc<[PathElement]>>,
}

impl DieCut {
    /// The box of the outline, when the leaf has one of its own.
    pub fn outline_bounds(&self) -> Option<Rect> {
        crate::paint::outline::hull(self.outline.as_deref()?)
    }
}

/// One hole.
#[derive(Clone, Debug, PartialEq)]
pub struct DieHole {
    /// Id of the die, or `#cut` for a shape drawn in a template.
    pub die: Arc<str>,
    /// Closed contours in page coordinates.
    pub path: Arc<[PathElement]>,
    /// The box of the contours.
    pub bounds: Rect,
    /// Distance that text keeps from the edge. Zero when text can run over
    /// the hole.
    pub clearance: f64,
}

/// What a relief die does to the paper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relief {
    /// Raise it.
    Emboss,
    /// Press it in.
    Deboss,
}

/// The shape of a relief die. It has a printing plate of its own and is not
/// drawn on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct ReliefPlate {
    /// Kind of die.
    pub relief: Relief,
    /// Closed contours in page coordinates.
    pub path: Arc<[PathElement]>,
    /// Id of the design element.
    pub source: Arc<str>,
}

/// The stock of a page. A field left empty follows the paper of the book.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paper {
    /// Kind of paper, such as `coatedSilk`.
    pub stock: Option<Arc<str>>,
    /// Finish of the surface.
    pub finish: Option<Arc<str>>,
    /// Texture of the surface.
    pub texture: Option<Arc<str>>,
    /// Strength of the texture, from 0 to 2.
    pub texture_strength: Option<f64>,
    /// Grams in a square metre.
    pub grammage: Option<f64>,
    /// Cubic centimetres in a gram.
    pub bulk: Option<f64>,
    /// Tint of the sheet.
    pub shade: Option<Color>,
    /// Whether the other side shows through.
    pub show_through: Option<bool>,
}

/// Whether a zero-based page is the front of its leaf.
pub(crate) fn recto(page: usize) -> bool {
    page.is_multiple_of(2)
}

/// The page seen through a hole of a page and its front, unless it is past
/// the end of the book.
pub(crate) fn beneath(page: usize, front: bool, pages: usize) -> Option<usize> {
    if front { Some(page + 2).filter(|&p| p < pages) } else { page.checked_sub(2) }
}
