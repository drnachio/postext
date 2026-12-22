//! Dedicated picture sheets retain the float reservation and the visible
//! image separately. The latter can extend beyond every column.
use super::{Fragment, Image, Object, Page, Snapshot};
use crate::{Document, Resource, Styles};

/// How far the picture on a dedicated sheet should extend.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum PlateArea {
    /// Fit inside the text area, retaining ordinary running matter.
    Content,
    /// Cover the finished page and opt into plate-specific running matter.
    Trim,
    /// Cover the bleed box. Without bleed this coincides with the trim.
    Bleed,
}

impl PlateArea {
    /// Stable spelling used in project placement and session responses.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Content => "content",
            Self::Trim => "trim",
            Self::Bleed => "bleed",
        }
    }
}

/// A full-page illustration borrowed from one revision of the document.
///
/// [Fragment::bounds] gives the reserved slot. Use [Image::bounds] and
/// [Image::crop] for the visible destination and fractional source.
/// Captions and notes remain selectable in [Fragment::lines].
#[derive(Clone, Copy, Debug)]
pub struct Plate<'a> {
    /// The authored or inherited target.
    pub area: PlateArea,
    /// Floating block, including the caption background if present.
    pub fragment: &'a Fragment,
    /// Picture after fitting and any crop to cover the physical edge.
    pub image: &'a Image,
    /// Magnification relative to the ordinary width-fitted picture.
    /// This includes any enlargement to reach the trim or bleed.
    pub scale: f64,
}

impl Page {
    pub(super) fn plate_entry<'a>(
        &'a self,
        doc: &'a Document,
        styles: &Styles,
    ) -> Option<(PlateArea, &'a Fragment, &'a Image, &'a Resource)> {
        if self.composed.is_some() || styles.page.writing.vertical() {
            return None;
        }
        let f = self.fragments.first()?;
        if !f.floating || f.parent.is_some() {
            return None;
        }
        let Object::Image(image) = f.object.as_deref()? else { return None };
        let resource = doc.resource(&image.id)?;
        let area = resource.placement_in(doc).plate_area()?;
        Some((area, f, image, resource))
    }
}

impl Snapshot {
    /// Access the actual plate on a zero-based sheet with no tree copy.
    /// An out-of-range index, a normal picture or a template merely
    /// named `plate` returns `None`.
    pub fn plate(&self, index: usize) -> Option<Plate<'_>> {
        let doc = self.document();
        let styles = self.styles();
        let (area, fragment, image, resource) = self.page(index)?.plate_entry(doc, styles)?;
        let scale = image.plate_scale(resource, fragment.bounds.width, styles.page.dpi);
        Some(Plate { area, fragment, image, scale })
    }
}
