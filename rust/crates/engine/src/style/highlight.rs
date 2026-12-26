//! Highlighter styles and the look of the marks set beside characters.
use super::{Color, TextLength, array};
use serde_json::Value;
use std::sync::Arc;

/// Shape of an emphasis mark over or under a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DotShape {
    Dot,
    Circle,
    Sesame,
}

impl DotShape {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dot => "dot",
            Self::Circle => "circle",
            Self::Sesame => "sesame",
        }
    }
}

/// Drawing of a line that goes with the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineShape {
    Solid,
    Double,
    Dotted,
    Dashed,
    Wavy,
}

impl LineShape {
    pub fn named(name: Option<&str>) -> Option<Self> {
        Some(match name? {
            "solid" => Self::Solid,
            "double" => Self::Double,
            "dotted" => Self::Dotted,
            "dashed" => Self::Dashed,
            "wavy" => Self::Wavy,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Double => "double",
            Self::Dotted => "dotted",
            Self::Dashed => "dashed",
            Self::Wavy => "wavy",
        }
    }
}

/// Whether a mark stands over the line. In vertical text this is its right.
pub(crate) fn over(name: Option<&str>) -> Option<bool> {
    match name? {
        "over" => Some(true),
        "under" => Some(false),
        _ => None,
    }
}

/// An emphasis mark. What is unset follows the settings, then the shape and
/// the writing direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Dots {
    pub shape: Option<DotShape>,
    pub open: Option<bool>,
    pub over: Option<bool>,
}

impl Dots {
    pub fn named(shape: Option<&str>, fill: Option<&str>, side: Option<&str>) -> Self {
        Self {
            shape: match shape {
                Some("dot") => Some(DotShape::Dot),
                Some("circle") => Some(DotShape::Circle),
                Some("sesame") => Some(DotShape::Sesame),
                _ => None,
            },
            open: match fill {
                Some("open") => Some(true),
                Some("filled") => Some(false),
                _ => None,
            },
            over: over(side),
        }
    }
    pub fn or(self, other: Self) -> Self {
        Self { shape: self.shape.or(other.shape), open: self.open.or(other.open), over: self.over.or(other.over) }
    }
}

/// The line of a highlighter style, with or without its band.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MarkLine {
    pub through: bool,
    pub shape: LineShape,
    pub color: Option<Color>,
    pub thickness: Option<TextLength>,
}

/// A highlighter style.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MarkStyle {
    pub id: Box<str>,
    /// Ink of the band, with its opacity. None when it has no band.
    pub background: Option<Color>,
    /// Ink of the marked text.
    pub color: Option<Color>,
    pub radius: TextLength,
    /// Room past the letters at the ends of the passage.
    pub beside: TextLength,
    pub above: TextLength,
    pub below: TextLength,
    /// Whether each line has the ends of a whole band.
    pub whole: bool,
    /// How much the edges move, from 0 to 1.
    pub rough: f64,
    pub line: Option<MarkLine>,
}

fn color(v: &Value) -> Option<Color> {
    v["hex"].as_str().and_then(Color::from_hex)
}

fn percent(v: &Value, otherwise: f64) -> f64 {
    v.as_f64().filter(|n| n.is_finite()).map_or(otherwise, |n| n.clamp(0., 100.) / 100.)
}

impl MarkStyle {
    fn read(v: &Value, dpi: f64) -> Option<Self> {
        // A band can be lower than the text, so these may be negative.
        let signed = |v: &Value| {
            let n = v.is_object().then(|| super::pixels(v, dpi, 1.).ok())??;
            Some(match v["unit"].as_str() {
                Some("em" | "rem") => TextLength::Em(n),
                _ => TextLength::Pixels(n),
            })
        };
        let length = |v: &Value, otherwise: f64| match signed(v) {
            Some(TextLength::Em(n)) => TextLength::Em(n.max(0.)),
            Some(TextLength::Pixels(n)) => TextLength::Pixels(n.max(0.)),
            None => TextLength::Em(otherwise),
        };
        let vertical = length(&v["paddingY"], 0.05);
        let band = color(&v["background"]).unwrap_or(Color { r: 0xff, g: 0xf0, b: 0xa0, a: 0xff });
        let opacity = percent(&v["opacity"], 1.);
        Some(Self {
            id: v["id"].as_str()?.into(),
            background: (v["backgroundEnabled"] != false)
                .then(|| Color { a: (f64::from(band.a) * opacity).round() as u8, ..band }),
            color: color(&v["color"]),
            radius: length(&v["borderRadius"], 0.),
            beside: length(&v["paddingX"], 0.15),
            above: signed(&v["paddingTop"]).unwrap_or(vertical),
            below: signed(&v["paddingBottom"]).unwrap_or(vertical),
            whole: v["decorationBreak"] == "clone",
            rough: percent(&v["rough"], 0.),
            line: v["line"].is_object().then(|| {
                let line = &v["line"];
                let thickness = signed(&line["thickness"]).filter(|t| t.pixels(1.) > 0.);
                MarkLine {
                    through: line["position"] == "through",
                    shape: LineShape::named(line["style"].as_str()).unwrap_or(LineShape::Solid),
                    color: color(&line["color"]),
                    thickness,
                }
            }),
        })
    }
}

/// The highlighter styles of a document and its marks beside characters.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Marks {
    styles: Vec<Arc<MarkStyle>>,
    /// Emphasis marks that do not say otherwise.
    pub dots: Dots,
    /// Ink of the marks beside characters, when it is not the text's.
    pub ink: Option<Color>,
    /// The links can have a line of their own.
    pub links: bool,
}

impl Marks {
    pub(super) fn read(cjk: &Value, styles: &Value, links: bool, dpi: f64) -> Self {
        let own = &cjk["emphasisMark"];
        let shape = Dots::named(own["style"].as_str(), own["fill"].as_str(), own["position"].as_str());
        let region = if cjk["region"] == "japan" {
            Dots { shape: Some(DotShape::Sesame), open: None, over: Some(true) }
        } else {
            Dots::default()
        };
        let bare = [serde_json::json!({"id":"mark"})];
        let styles = if styles.is_array() { array(styles) } else { &bare };
        Self {
            styles: styles.iter().filter_map(|v| MarkStyle::read(v, dpi)).map(Arc::new).collect(),
            dots: shape.or(region),
            ink: color(&cjk["annotationColor"]),
            links,
        }
    }
    #[cfg(feature = "publication")]
    pub fn all(&self) -> impl Iterator<Item = &MarkStyle> {
        self.styles.iter().map(|s| &**s)
    }
    /// The style with this very name.
    pub fn named(&self, id: &str) -> Option<&Arc<MarkStyle>> {
        self.styles.iter().find(|s| *s.id == *id)
    }
    /// The named style, or the first one.
    pub fn style(&self, id: &str) -> Option<&Arc<MarkStyle>> {
        self.styles.iter().find(|s| *s.id == *id && !id.is_empty()).or(self.styles.first())
    }
}
