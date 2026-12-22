//! Source-space restrictions and physical panel placement.
use crate::{
    Error, Point, Rect, Result,
    media::crop::{crop, full_picture, normalize, within},
};
use std::ops::RangeInclusive;

/// How the picture should fit its panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// Fill the panel while retaining any protected region.
    #[default]
    Cover,
    /// Keep the entire picture in view.
    Contain,
}

/// Inputs for panel artwork. Crop and safe area are fractions of the
/// original image, before any mirroring. Missing image dimensions use
/// the aspect of the destination.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Artwork {
    /// Original width.
    pub width: f64,
    /// Original height, in the same units as the width.
    pub height: f64,
    /// How to resolve mismatched aspect ratios.
    pub fit: Fit,
    /// Optional authored restriction on the source.
    pub crop: Option<Rect>,
    /// Protected part of the picture.
    pub safe_area: Option<Rect>,
    /// Preferred centre in image fractions.
    pub focus: Option<Point>,
    /// Reflect horizontally at paint time.
    pub mirrored: bool,
}

/// Physical transform and visible image selection. Apply the panel's
/// clipping polygon separately when painting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArtBox {
    /// Full original image bounds in layout pixels, including hidden parts.
    pub bounds: Rect,
    /// Visible fractional rectangle in the original unmirrored picture.
    pub source: Rect,
    /// Whether horizontal coordinates are reversed.
    pub mirrored: bool,
    /// Whether the panel has space outside the picture.
    pub letterbox: bool,
    /// A cover fit had to shrink to retain a protected area.
    pub fallback: bool,
}

impl ArtBox {
    /// Locate an anchor in page coordinates, without clipping it.
    pub fn point(&self, p: Point) -> Point {
        let x = if self.mirrored { 1. - p.x } else { p.x };
        Point::new(self.bounds.x + x * self.bounds.width, self.bounds.y + p.y * self.bounds.height)
    }
    /// Project a face or lettering exclusion to physical bounds.
    pub fn rect(&self, r: Rect) -> Rect {
        let a = self.point(r.origin());
        let b = self.point(Point::new(r.right(), r.bottom()));
        Rect::new(a.x.min(b.x), a.y.min(b.y), (b.x - a.x).abs(), (b.y - a.y).abs())
    }
}

fn flipped(r: Rect) -> Rect {
    Rect { x: 1. - r.x - r.width, ..r }
}

impl Artwork {
    /// Range of cell width/height ratios that cover the original image
    /// without cutting its safe area. Unconstrained images return
    /// `0..=INFINITY`. This check precedes the optional authored crop.
    pub fn feasible_aspects(&self) -> RangeInclusive<f64> {
        if self.width > 0.
            && self.height > 0.
            && let Some(s) = self.safe_area.and_then(normalize)
        {
            s.width * self.width / self.height..=self.width / (s.height * self.height)
        } else {
            0.0..=f64::INFINITY
        }
    }

    /// Check an anchor against the original protected area. A picture
    /// with no effective restriction has no outlying anchors.
    pub fn anchor_outside(&self, p: Point) -> bool {
        self.safe_area
            .and_then(normalize)
            .is_some_and(|s| p.x < s.x - 1e-9 || p.y < s.y - 1e-9 || p.x > s.right() + 1e-9 || p.y > s.bottom() + 1e-9)
    }

    /// Fit artwork and recover the physical position of the full image.
    /// A collapsed cell uses a minimum extent for geometry, and remains
    /// subject to the panel's empty clip.
    pub fn place(&self, cell: Rect) -> Result<ArtBox> {
        if !cell.is_valid()
            || !self.width.is_finite()
            || !self.height.is_finite()
            || self.focus.is_some_and(|p| !p.x.is_finite() || !p.y.is_finite())
        {
            return Err(Error::Layout("invalid comic artwork geometry".into()));
        }
        let result = if let Some(r) = self.crop.and_then(normalize) {
            let mut local = *self;
            local.width *= r.width;
            local.height *= r.height;
            local.safe_area = self.safe_area.and_then(normalize).and_then(|s| within(s, r));
            local.focus = self
                .focus
                .map(|p| Point::new((p.x - r.x) / r.width, (p.y - r.y) / r.height))
                .filter(|p| (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y));
            let mut image = local.fit_cell(cell)?;
            image.bounds = full_picture(image.bounds, if self.mirrored { flipped(r) } else { r });
            image.source = crop(Some(r), image.source);
            image
        } else {
            self.fit_cell(cell)?
        };
        if !result.bounds.is_valid() || !result.source.is_valid() {
            return Err(Error::Limit("comic artwork bounds"));
        }
        Ok(result)
    }

    fn fit_cell(&self, cell: Rect) -> Result<ArtBox> {
        let cw = cell.width.max(1e-6);
        let ch = cell.height.max(1e-6);
        let c = cw / ch;
        let a = if self.width > 0. && self.height > 0. { self.width / self.height } else { c };
        if !c.is_finite() || c <= 0. || !a.is_finite() || a <= 0. {
            return Err(Error::Limit("comic artwork aspect"));
        }
        let mut area = self.safe_area.and_then(normalize);
        let mut focus = self.focus;
        if self.mirrored {
            area = area.map(flipped);
            focus = focus.map(|p| Point::new(1. - p.x, p.y));
        }
        let (mut w, mut h) = if (c >= a) == (self.fit == Fit::Cover) { (1., a / c) } else { (c / a, 1.) };
        let mut fallback = false;
        if self.fit == Fit::Cover
            && let Some(s) = area
            && (s.width > w + 1e-9 || s.height > h + 1e-9)
        {
            fallback = true;
            (w, h) =
                if s.width * a / s.height >= c { (s.width, s.width * a / c) } else { (s.height * c / a, s.height) };
        }
        if !(w > 0. && h > 0. && w.is_finite() && h.is_finite()) {
            return Err(Error::Limit("comic artwork scale"));
        }
        let x = place(w, area.map(|r| (r.x, r.width)), focus.map(|p| p.x));
        let y = place(h, area.map(|r| (r.y, r.height)), focus.map(|p| p.y));
        let bounds = Rect::new(cell.x - (x / w) * cw, cell.y - (y / h) * ch, cw / w, ch / h);
        let left = x.max(0.);
        let top = y.max(0.);
        let source = Rect::new(left, top, (x + w).min(1.) - left, (y + h).min(1.) - top);
        Ok(ArtBox {
            bounds,
            source: if self.mirrored { flipped(source) } else { source },
            mirrored: self.mirrored,
            letterbox: w > 1. + 1e-6 || h > 1. + 1e-6,
            fallback,
        })
    }
}

fn place(size: f64, area: Option<(f64, f64)>, focus: Option<f64>) -> f64 {
    let room = 1. - size;
    if size >= 1. - 1e-9 {
        return room / 2.;
    }
    if let Some(f) = focus {
        let mut start = f - size / 2.;
        if let Some((a, s)) = area
            && s <= size
        {
            start = start.min(a).max(a + s - size);
        }
        return start.clamp(0., room);
    }
    if let Some((a, s)) = area
        && 1. - s > 1e-9
    {
        return (a * room / (1. - s)).clamp(0., room);
    }
    room / 2.
}
