//! Pictures whose insets do not fit in their box.
use crate::{
    Result, Snapshot,
    vdt::{Decoration, HeadingContent, Image},
};
use std::sync::Arc;

/// Side of a picture cut in nine whose insets had to shrink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliceAxis {
    /// Left and right.
    X,
    /// Top and bottom.
    Y,
    /// All of them.
    Both,
}
impl SliceAxis {
    /// Its name in configuration reports.
    pub fn code(self) -> &'static str {
        match self {
            Self::X => "x",
            Self::Y => "y",
            Self::Both => "both",
        }
    }
}

/// Insets of a picture cut in nine that are larger than the picture or its
/// box, on one page.
#[derive(Clone, Debug, PartialEq)]
pub struct SliceNotice {
    /// Element of the design, when it has a name.
    pub element: Option<Arc<str>>,
    /// The picture.
    pub resource: Arc<str>,
    /// Where the insets do not fit.
    pub axis: SliceAxis,
    /// Sum of the two insets in millimetres, to a tenth.
    pub insets_mm: f64,
    /// Room they had, in the same measure.
    pub available_mm: f64,
    /// Zero-based page.
    pub page: usize,
}

impl Snapshot {
    /// Pictures cut in nine whose insets were made smaller.
    pub fn slice_notices(&self) -> Result<Vec<SliceNotice>> {
        let mm = |v: f64| (v / self.styles().page.dpi * 254.).round() / 10.;
        let mut out: Vec<SliceNotice> = vec![];
        for page in self.pages() {
            let mut look = |element: Option<&Arc<str>>, image: &Image| {
                let Some(c) = image.slices.as_ref().and_then(|s| s.clamped) else { return };
                let axis = match (c.across, c.down) {
                    (true, true) => SliceAxis::Both,
                    (true, false) => SliceAxis::X,
                    _ => SliceAxis::Y,
                };
                let notice = SliceNotice {
                    element: element.cloned(),
                    resource: image.id.clone(),
                    axis,
                    insets_mm: mm(c.insets),
                    available_mm: mm(c.room),
                    page: page.index,
                };
                if !out.contains(&notice) {
                    out.push(notice);
                }
            };
            for (d, source) in page.decorations.iter().zip(page.decoration_sources.iter()) {
                if let Decoration::Image(image) = d {
                    look(source.element(), image);
                }
            }
            let art = page.fragments.iter().filter(|f| !f.hidden).filter_map(|f| f.callout.as_ref()?.art.as_ref());
            let art = art.flat_map(|a| a.elements.iter());
            for e in page.heading_bands.iter().flat_map(|b| b.elements.iter()).chain(art) {
                if let HeadingContent::Image(image) = &e.content {
                    look(Some(&e.id), image);
                }
            }
        }
        Ok(out)
    }
}
