//! Resource facts retained alongside the visible part of panel art.
use super::{ArtBox, Artwork, Fit, Properties, parse_point, settings::fit};
use crate::{Document, Point, Rect, Result, media::crop::rect};
use serde_json::Value;
use std::sync::Arc;

/// Image format in a comic panel.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PictureKind {
    /// Encoded pixel data.
    Bitmap,
    /// Scalable vector data with an optional PDF original.
    Svg,
}

/// Picture metadata supplied by the caller. Image bytes stay with the
/// resource provider. Cloning a prepared record shares its strings.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// Resource identifier.
    pub id: Arc<str>,
    /// Decoder selection.
    pub kind: PictureKind,
    /// Key for image lookup.
    pub file: Arc<str>,
    /// Optional bitmap encoding label.
    pub format: Option<Arc<str>>,
    /// Optional PDF original for vector output.
    pub pdf: Option<Arc<str>>,
    /// Source width.
    pub width: f64,
    /// Source height.
    pub height: f64,
    /// Accessible resource description.
    pub alt: Option<Arc<str>>,
    /// Fractional restriction on the source.
    pub crop: Option<Rect>,
    /// Fractional area to keep visible.
    pub safe_area: Option<Rect>,
}

impl Picture {
    /// Read an existing project resource declaration. Handles compact
    /// archives and expanded bitmap or SVG declarations.
    pub fn read(v: &Value) -> Option<Self> {
        let name = v["kind"].as_str()?;
        let kind = match name {
            "bitmap" => PictureKind::Bitmap,
            "svg" => PictureKind::Svg,
            _ => return None,
        };
        let m = if v[name].is_object() { &v[name] } else { v };
        Some(Self {
            id: v["id"].as_str()?.into(),
            kind,
            file: m["fileId"].as_str().or_else(|| v["file"].as_str())?.into(),
            format: if kind == PictureKind::Bitmap { m["format"].as_str().map(Arc::from) } else { None },
            pdf: if kind == PictureKind::Svg { m["pdfFileId"].as_str().map(Arc::from) } else { None },
            width: m["width"].as_f64().unwrap_or_default(),
            height: m["height"].as_f64().unwrap_or_default(),
            alt: v["altText"].as_str().map(Arc::from),
            crop: rect(&v["crop"]),
            safe_area: rect(&v["safeArea"]),
        })
    }

    /// Look up one picture in an open publication, without loading its file.
    pub fn lookup(doc: &Document, id: &str) -> Option<Self> {
        Self::read(doc.resource(id)?.metadata())
    }
}

/// A picture and its transformation in physical space.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedPicture {
    /// Metadata of the original.
    pub picture: Picture,
    /// Transform from source fractions to the page.
    pub placement: ArtBox,
}

/// Placement rules shared between an image and a possible foreground.
pub(super) struct Images {
    pub bounds: Rect,
    pub mirrored: bool,
    pub fit: Fit,
    pub focus: Option<Point>,
}

impl Images {
    pub fn new(bounds: Rect, props: &Properties, style: Fit, mirror: bool) -> Self {
        Self {
            bounds,
            mirrored: props.enabled("mirror").unwrap_or(mirror),
            fit: fit(props.values.get("fit").map(String::as_str), style),
            focus: props.get("focus").and_then(parse_point),
        }
    }

    pub fn place(&self, picture: Picture, overlay: bool, base: Option<ArtBox>) -> Result<PlacedPicture> {
        let placement = if let Some(source) = base {
            source
        } else {
            let original = picture.width > 0. && picture.height > 0.;
            Artwork {
                width: if original || overlay && picture.width != 0. { picture.width } else { self.bounds.width },
                height: if original || overlay && picture.height != 0. { picture.height } else { self.bounds.height },
                crop: picture.crop,
                safe_area: if overlay { None } else { picture.safe_area },
                focus: self.focus,
                mirrored: self.mirrored,
                fit: self.fit,
            }
            .place(self.bounds)?
        };
        Ok(PlacedPicture { picture, placement })
    }
}
