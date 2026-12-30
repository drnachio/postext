//! Text beside a picture, a table or a box narrower than its column. This
//! part reads the settings and measures what the object takes from the lines
//! beside it. The placer finds those lines (`flow/floats/seats/beside.rs`).
use super::{Item, flow::contour};
use crate::{Rect, Styles, project::Placement, style::dim, vdt::Object};
use serde_json::Value;
use std::sync::Arc;

/// Narrowest text beside an object, in ems of the body.
const LEAST_EMS: f64 = 12.;
const LEAST_LINES: f64 = 2.;
const SHARE: f64 = 0.45;

/// What an object asks for.
#[derive(Clone, Debug)]
pub(crate) struct Request {
    /// It stands at the end of the measure. Otherwise at its start.
    pub end: bool,
    /// The width it asks for, a share or a length.
    pub width: Value,
    pub gap: f64,
    shape: Option<(contour::Spans, f64)>,
    /// It asks for text round an outline that is not known.
    unknown: bool,
    rules: Rules,
}

/// What the document asks of text beside an object.
#[derive(Clone, Copy, Debug)]
struct Rules {
    /// Its least width, in pixels or as a share of the column.
    least: f64,
    share: bool,
    lines: f64,
    grid: f64,
    cell: Option<f64>,
}

impl Rules {
    fn read(styles: &Styles) -> Self {
        let settings = &styles.settings["layout"]["wrap"];
        let text = &styles.body.text;
        let share = settings["minTextWidth"].as_f64().filter(|v| *v > 0. && *v <= 1.);
        let least = share.or_else(|| length(&settings["minTextWidth"], styles)).unwrap_or(LEAST_EMS * text.size);
        Self {
            least,
            share: share.is_some(),
            lines: settings["minLinesBeside"].as_u64().filter(|n| *n > 0).map_or(LEAST_LINES, |n| n as f64),
            grid: text.leading,
            cell: (styles.settings["cjk"]["grid"]["enabled"] == true && text.size > 0.).then_some(text.size),
        }
    }
}

/// The room that lines beside the object leave to it.
#[derive(Clone, Debug)]
pub(crate) struct Wrap {
    pub end: bool,
    pub gap: f64,
    /// Width taken from the lines, the gap included.
    pub width: f64,
    /// The least room, in pixels, that text beside it has to have.
    pub least: f64,
    shape: Option<(contour::Spans, f64)>,
    /// The insets are whole characters of this size.
    cell: Option<f64>,
    /// It asked for text round an outline that is not known.
    pub unknown: bool,
}

/// Why an object keeps its band without text beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    TooNarrow,
    FewLines,
    Vertical,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::TooNarrow => "tooNarrow",
            Self::FewLines => "fewLines",
            Self::Vertical => "verticalText",
        }
    }
}

fn side(value: Option<&str>) -> Option<bool> {
    match value {
        Some("left" | "start") => Some(false),
        Some("right" | "end") => Some(true),
        _ => None,
    }
}

fn share(value: &Value) -> Option<f64> {
    value.as_f64().filter(|w| *w > 0. && *w < 1.)
}

fn length(value: &Value, styles: &Styles) -> Option<f64> {
    let positive = value["value"].as_f64().is_some_and(|v| v >= 0.);
    let em = styles.body.text.size;
    positive.then(|| dim(value, styles.page.dpi, em, em).max(0.))
}

impl Request {
    /// A picture or a table that asks for text beside it.
    pub fn resource(spec: &Value, place: Placement<'_>, styles: &Styles) -> Option<Self> {
        if place.get("captionSide") == "inside" {
            return None;
        }
        let settings = &styles.settings["layout"]["wrap"];
        let asked = place.get("wrap").as_str();
        let outline = asked == Some("contour") && matches!(spec["kind"].as_str(), Some("bitmap" | "svg"));
        let end =
            if asked == Some("contour") { side(place.get("align").as_str()).unwrap_or(false) } else { side(asked)? };
        let own = place.get("width");
        let physical = matches!(own["unit"].as_str(), Some("mm" | "cm" | "in" | "pt"));
        let width = if share(own).is_some() || physical && own["value"].as_f64().is_some_and(|v| v > 0.) {
            own.clone()
        } else {
            share(&settings["defaultWidth"]).unwrap_or(SHARE).into()
        };
        let gap = length(place.get("wrapGap"), styles)
            .or_else(|| length(&settings["gap"], styles))
            .unwrap_or(styles.body.text.leading);
        let shape = outline
            .then(|| contour::rows(spec))
            .flatten()
            .map(|rows| (rows, length(&spec["contour"]["margin"], styles).unwrap_or(gap)));
        let unknown = outline && shape.is_none();
        Some(Self { end, width, gap, shape, unknown, rules: Rules::read(styles) })
    }

    /// A box, by the attributes of its fence.
    pub fn framed<'a>(attrs: impl Fn(&str) -> Option<&'a str>, styles: &Styles) -> Option<Self> {
        let settings = &styles.settings["layout"]["wrap"];
        let end = side(Some(attrs("wrap")?.trim().to_lowercase().as_str()))?;
        let own = attrs("width").and_then(|w| w.trim().parse::<f64>().ok()).filter(|w| *w > 0. && *w < 1.);
        let width = own.or_else(|| share(&settings["defaultWidth"])).unwrap_or(SHARE).into();
        let gap = attrs("wrapGap")
            .and_then(|v| super::inset::length(v, styles.page.dpi, styles.body.text.size))
            .or_else(|| length(&settings["gap"], styles))
            .unwrap_or(styles.body.text.leading);
        Some(Self { end, width, gap, shape: None, unknown: false, rules: Rules::read(styles) })
    }

    /// Whether the text beside an object `width` wide has room enough.
    pub fn fits(&self, column: f64, width: f64) -> bool {
        column - width - self.gap + 0.01 >= self.least(column)
    }

    fn least(&self, column: f64) -> f64 {
        if self.rules.share { self.rules.least * column } else { self.rules.least }
    }

    /// The width of a box in its column.
    pub fn share(&self, column: f64) -> f64 {
        column * self.width.as_f64().unwrap_or(SHARE)
    }

    /// The width of a picture or a table in its column.
    pub fn room(&self, column: f64, styles: &Styles) -> f64 {
        if self.width.is_object() {
            length(&self.width, styles).unwrap_or(column).min(column)
        } else {
            self.share(column)
        }
    }

    /// Refused when the text beside it would be too narrow, or the object
    /// too short for lines beside it. `floats` tells a float from an object in
    /// the text.
    pub fn granted(&self, column: f64, (width, depth): (f64, f64), floats: bool) -> Result<Wrap, Refusal> {
        let Rules { grid, lines: least, cell, .. } = self.rules;
        let lines =
            if floats { ((depth + grid - 0.01) / grid).ceil() } else { ((depth + self.gap - 0.01) / grid).ceil() };
        if !self.fits(column, width) {
            return Err(Refusal::TooNarrow);
        }
        if lines < least {
            return Err(Refusal::FewLines);
        }
        let whole = |w: f64| cell.map_or(w, |em| ((w - 0.01) / em).ceil() * em);
        Ok(Wrap {
            unknown: self.unknown,
            end: self.end,
            gap: self.gap,
            width: whole(width + self.gap).min(column),
            least: self.least(column),
            shape: self.shape.clone(),
            cell,
        })
    }
}

impl Wrap {
    /// The room that a hole in the leaf takes, whatever is left beside it.
    pub fn hole(end: bool, width: f64, gap: f64) -> Self {
        Self { end, gap, width, least: 0., shape: None, cell: None, unknown: false }
    }

    /// The outline of the picture in `item`, whose top stands at `y`, as
    /// bands with the margin around them.
    pub(super) fn bands(&self, item: &Item, y: f64, column: f64, mirrored: bool) -> Option<Arc<[Rect]>> {
        let (shape, margin) = self.outline(item, y, column, mirrored)?;
        Some(shape.spans.iter().map(|s| s.expand(margin)).collect())
    }

    pub(super) fn exclusion(&self, item: &Item, fragment: usize, column: f64, mirrored: bool) -> crate::TextExclusion {
        let contour = self.outline(item, 0., column, mirrored).map(|(shape, margin)| {
            Box::new(crate::TextContour { spans: shape.spans.into(), margin, quantum: self.cell })
        });
        crate::TextExclusion { fragment, end: self.end, width: self.width, gap: self.gap, contour }
    }

    fn outline(&self, item: &Item, y: f64, column: f64, mirrored: bool) -> Option<(contour::Shape, f64)> {
        let (rows, margin) = self.shape.as_ref()?;
        let super::Content::Display(d) = &item.content else { return None };
        let Some(Object::Image(image)) = d.object.as_deref() else { return None };
        let (x, width) = match d.frame {
            Some(super::objects::Frame::Narrow { offset, width, .. }) => (offset, width),
            _ => (0., column),
        };
        let bounds = Rect::new(x, y, width, d.depth);
        let mut shape = contour::Shape::default();
        let crop = image.crop.unwrap_or(Rect::new(0., 0., 1., 1.));
        shape.image(rows, image.bounds.translate(bounds.origin()), bounds, crop, mirrored);
        Some((shape, *margin))
    }

    /// Width that the lines from `top` to `bottom` lose beside those bands.
    pub fn inset(&self, bands: &[Rect], (top, bottom): (f64, f64), column: f64) -> f64 {
        let met = bands.iter().filter(|b| b.bottom() > top + 0.01 && b.y < bottom - 0.01);
        let inset = met.map(|b| if self.end { column - b.x } else { b.right() }).fold(0., f64::max);
        let inset = inset.clamp(0., column);
        match self.cell {
            Some(em) if inset > 0. => (((inset - 0.01) / em).ceil() * em).min(column),
            _ if inset <= 0.01 => 0.,
            _ => inset,
        }
    }
}
