//! Physical measurements for page gutters, panel insets and inline strips.
use super::{Axis, Direction, Properties, Script, SplitList, parse::space};
use crate::{
    Alignment, Rect, Result,
    style::{Insets, length_px},
};

/// An absolute length as written on a comic directive. An omitted unit
/// means millimetres. Conversion uses the same routine as page styles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dimension {
    /// Nonnegative authored value.
    pub value: f64,
    /// One of mm, cm, in, pt or px.
    pub unit: &'static str,
}

fn positive_decimal(text: &str) -> Option<f64> {
    if text.is_empty() || text.ends_with('.') || !text.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return None;
    }
    text.parse::<f64>().ok().filter(|n| n.is_finite())
}

impl Dimension {
    /// Parse a decimal length without accepting exponent or percent syntax.
    pub fn parse(text: &str) -> Option<Self> {
        let s = text.trim_matches(space);
        let unit = ["mm", "cm", "in", "pt", "px"].into_iter().find(|u| s.ends_with(u)).unwrap_or("mm");
        let value = positive_decimal(s.strip_suffix(unit).unwrap_or(s).trim_end_matches(space))?;
        Some(Self { value, unit })
    }
    /// Physical length at the given pixel density.
    pub fn pixels(self, dpi: f64) -> Result<f64> {
        length_px(self.value, self.unit, dpi, 1.)
    }
}

/// Horizontal and vertical proportions in a strip's split tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    /// Number of nominal columns.
    pub across: usize,
    /// Number of nominal rows.
    pub down: usize,
}
impl SplitList {
    /// Sum sibling counts along the split axis and use the largest
    /// count on the other axis. Explicit percentages do not affect this count.
    pub fn shape(&self) -> Shape {
        let single = Shape { across: 1, down: 1 };
        self.items
            .iter()
            .map(|i| i.children.as_ref().map_or(single, |c| c.shape()))
            .reduce(|a, b| match self.axis {
                Some(Axis::Rows) => Shape { across: a.across.max(b.across), down: a.down + b.down },
                Some(Axis::Columns) => Shape { across: a.across + b.across, down: a.down.max(b.down) },
                None => a,
            })
            .unwrap_or(single)
    }
}

/// Parse the strip width-to-height ratio as a decimal, `w:h` or `w/h`.
pub fn parse_aspect(v: &str) -> Option<f64> {
    let s = v.trim_matches(space);
    let value = if let Some((a, b)) = s.split_once(['/', ':']) {
        positive_decimal(a.trim_end_matches(space))? / positive_decimal(b.trim_start_matches(space))?
    } else {
        positive_decimal(s)?
    };
    (value.is_finite() && value > 0.).then_some(value)
}

/// Requested strip width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StripWidth {
    /// Fraction of the current measure, capped at one.
    Fraction(f64),
    /// Fixed length in a physical unit.
    Length(Dimension),
}

impl StripWidth {
    /// Read a strip width. Nonpositive values have no effect.
    pub fn parse(v: &str) -> Option<Self> {
        if let Some(p) = v.trim_matches(space).strip_suffix('%') {
            let f = positive_decimal(p.trim_end_matches(space))? / 100.;
            return (f > 0.).then_some(Self::Fraction(f.min(1.)));
        }
        Dimension::parse(v).filter(|d| d.value > 0.).map(Self::Length)
    }
}

/// Placement policy of a strip in text flow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripPosition {
    /// Place at the current block.
    Here,
    /// Allow the composition engine to choose a float slot.
    Auto,
    /// Reserve a slot at the top.
    Top,
    /// Reserve a slot at the bottom.
    Bottom,
}

/// Resolved strip attributes borrowing the original labels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip<'a> {
    /// Span the full page measure across columns.
    pub page: bool,
    /// Inline placement or float policy.
    pub position: StripPosition,
    /// Explicit physical height.
    pub height: Option<Dimension>,
    /// Authored aspect ratio, before falling back to the grid.
    pub aspect: Option<f64>,
    /// Optional width restriction.
    pub width: Option<StripWidth>,
    /// Start, centre or end inside the measure.
    pub align: Alignment,
    /// Optional caption.
    pub caption: Option<&'a str>,
    /// Numbering family.
    pub kind: Option<&'a str>,
    /// Cross-reference target.
    pub id: Option<&'a str>,
}
impl<'a> Strip<'a> {
    /// Read positioning and caption metadata from the strip opening.
    pub fn read(p: &'a Properties) -> Self {
        let is = |key: &str, s: &str| p.get(key).is_some_and(|v| v.eq_ignore_ascii_case(s));
        let position = if is("placement", "top") {
            StripPosition::Top
        } else if is("placement", "bottom") {
            StripPosition::Bottom
        } else if is("placement", "auto") {
            StripPosition::Auto
        } else {
            StripPosition::Here
        };
        let align = if is("align", "start") {
            Alignment::Start
        } else if is("align", "end") {
            Alignment::End
        } else {
            Alignment::Center
        };
        let field = |key: &str| p.get(key).filter(|s| !s.is_empty());
        Self {
            page: is("span", "page"),
            position,
            align,
            width: p.get("width").and_then(StripWidth::parse),
            height: p.get("height").and_then(Dimension::parse).filter(|d| d.value > 0.),
            aspect: p.get("aspect").and_then(parse_aspect),
            caption: field("caption"),
            kind: field("type"),
            id: field("id"),
        }
    }

    /// Natural aspect given the grid and the optional authored ratio.
    pub fn ratio(&self, tree: &SplitList) -> f64 {
        self.aspect.unwrap_or_else(|| {
            let s = tree.shape();
            s.across as f64 / s.down as f64
        })
    }

    /// Inline size clamped to the available measure in layout pixels.
    pub fn width(&self, measure: f64, dpi: f64) -> Result<f64> {
        let w = match self.width {
            Some(StripWidth::Fraction(f)) => measure * f,
            Some(StripWidth::Length(d)) => d.pixels(dpi)?,
            None => measure,
        };
        Ok(w.min(measure).max(1.))
    }

    /// Leading displacement in the current flow.
    pub fn offset(&self, measure: f64, width: f64) -> f64 {
        self.align.offset(false, (measure - width).max(0.))
    }

    /// Extent along the block axis. Use the actual placed inline size as
    /// `measure`. A vertical strip exchanges the axes of its aspect ratio.
    pub fn extent(&self, tree: &SplitList, measure: f64, dpi: f64, vertical: bool, max: f64) -> Result<f64> {
        let size = if let Some(h) = self.height {
            h.pixels(dpi)?
        } else if vertical {
            measure * self.ratio(tree)
        } else {
            measure / self.ratio(tree)
        };
        Ok(size.min(max.max(1.)).max(1.))
    }
}
impl Script {
    /// Resolve embedded strip settings, when this fence is a strip.
    pub fn strip(&self) -> Option<Strip<'_>> {
        (self.kind == super::Kind::Strip).then(|| Strip::read(&self.properties))
    }
}

fn inset(v: &str, extent: f64, dpi: f64) -> Option<f64> {
    if let Some(s) = v.strip_suffix('%') {
        let magnitude = positive_decimal(s.strip_prefix('-').unwrap_or(s))?;
        return Some(if s.starts_with('-') { 0. } else { magnitude / 100. * extent });
    }
    if v.strip_suffix('.').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b == b'0')) {
        return Some(0.);
    }
    Dimension::parse(v)?.pixels(dpi).ok()
}

/// Resolve one to four panel insets in top, logical end, bottom, logical
/// start order. Percentages use the cell's physical width or height.
pub fn panel_padding(raw: &str, cell: Rect, direction: Direction, dpi: f64) -> Option<Insets> {
    let mut it = raw.split(|c| space(c) || c == ',').filter(|s| !s.is_empty());
    let t = it.next()?;
    let e = it.next().unwrap_or(t);
    let b = it.next().unwrap_or(t);
    let s = it.next().unwrap_or(e);
    if it.next().is_some() {
        return None;
    }
    let (left, right) = if direction == Direction::Ltr { (s, e) } else { (e, s) };
    Some(Insets {
        top: inset(t, cell.height, dpi)?,
        right: inset(right, cell.width, dpi)?,
        bottom: inset(b, cell.height, dpi)?,
        left: inset(left, cell.width, dpi)?,
    })
}
