//! Physical geometry used by screen previews and production output.
use super::{Color, pixels};
use crate::{Error, Point, Rect, Result};
use serde_json::Value;
use std::sync::Arc;

/// One crop or fold mark, from the end near the trim edge outwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CropMark {
    /// Inner end in physical sheet pixels.
    pub from: Point,
    /// Outer end, on the same axis.
    pub to: Point,
}

/// Resolved dimensions in document pixels. The authored page size
/// always refers to the trimmed page, excluding the marks and bleed.
#[derive(Clone, Debug, PartialEq)]
pub struct CutLines {
    /// Artwork past the trim on each side.
    pub bleed: f64,
    /// Distance from a trim edge to the start of its mark.
    pub offset: f64,
    /// Stroke length.
    pub length: f64,
    /// Stroke thickness.
    pub width: f64,
    /// Screen appearance. Production output uses registration ink.
    pub color: Color,
    /// Distance of each cover fold from the left trim edge.
    pub folds: Arc<[f64]>,
}

impl CutLines {
    pub(super) fn read(v: &Value, dpi: f64) -> Result<Option<Arc<Self>>> {
        if v != true && v["enabled"] != true {
            return Ok(None);
        }
        let dimension = |raw: &Value, default: f64| -> Result<f64> {
            let n = if raw.is_null() { default } else { pixels(raw, dpi, dpi * 8. / 72.)? };
            if n.is_finite() && n >= 0. {
                Ok(n)
            } else {
                Err(Error::Configuration("invalid cut line dimension".into()))
            }
        };
        let mm = dpi / 25.4;
        let folds =
            v["foldMarks"].as_array().into_iter().flatten().map(|n| dimension(n, 0.)).collect::<Result<Vec<_>>>()?;
        Ok(Some(Arc::new(Self {
            bleed: dimension(&v["bleed"], 3. * mm)?,
            offset: dimension(&v["markOffset"], 3. * mm)?,
            length: dimension(&v["markLength"], 5. * mm)?,
            width: dimension(&v["markWidth"], dpi / 288.)?,
            color: Color::read(&v["color"], Color::BLACK),
            folds: folds.into(),
        })))
    }
    /// Inset from the physical sheet to the final trim, on every side.
    pub fn inset(&self) -> f64 {
        self.bleed + self.offset + self.length
    }
    /// Eight corner marks, then two per fold. Widening the bleed never
    /// leaves a mark over the artwork.
    pub fn segments(&self, trim: Rect) -> impl Iterator<Item = CropMark> + '_ {
        let start = self.bleed.max(self.offset);
        let end = start + self.length;
        let vertical = move |x, y, sign: f64| CropMark {
            from: Point::new(x, y + sign * start),
            to: Point::new(x, y + sign * end),
        };
        [
            (trim.x, trim.y, -1., -1.),
            (trim.right(), trim.y, 1., -1.),
            (trim.x, trim.bottom(), -1., 1.),
            (trim.right(), trim.bottom(), 1., 1.),
        ]
        .into_iter()
        .flat_map(move |(x, y, h, v)| {
            [CropMark { from: Point::new(x + h * start, y), to: Point::new(x + h * end, y) }, vertical(x, y, v)]
        })
        .chain(
            self.folds
                .iter()
                .flat_map(move |&x| [vertical(trim.x + x, trim.y, -1.), vertical(trim.x + x, trim.bottom(), 1.)]),
        )
    }
}
