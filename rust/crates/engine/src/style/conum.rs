//! Numbers of the callouts of a listing. One look serves the badges beside
//! the code, the markers of the list that explains them and `:conum[n]`.
use super::Color;
use serde_json::Value;
use std::sync::{Arc, OnceLock};

/// What stands before the items that explain a listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Explain {
    Markers,
    Lines,
    Numbers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Glyph {
    Circle(bool),
    Square(bool),
    Round,
    Brackets,
    Plain,
}
impl Glyph {
    fn read(v: &Value) -> Option<Self> {
        Some(match v.as_str()? {
            "circled" => Self::Circle(false),
            "circledFilled" => Self::Circle(true),
            "square" => Self::Square(false),
            "squareFilled" => Self::Square(true),
            "parenthesised" => Self::Round,
            "bracketed" => Self::Brackets,
            "plain" => Self::Plain,
            _ => return None,
        })
    }
    /// Whether the number stands in a drawn shape, and whether it is solid.
    pub fn shape(self) -> Option<bool> {
        match self {
            Self::Circle(solid) | Self::Square(solid) => Some(solid),
            _ => None,
        }
    }
    pub fn text(self, n: &str) -> String {
        match self {
            Self::Round => format!("({n})"),
            Self::Brackets => format!("[{n}]"),
            _ => n.to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CalloutNumbers {
    pub explain: Explain,
    /// Beside the code.
    pub glyph: Glyph,
    /// Before an item and in the text.
    pub list: Glyph,
    pub color: Option<Color>,
    pub fill: Color,
    pub family: Arc<str>,
    /// Null for three quarters of the text.
    pub size: Value,
    pub weight: u16,
    /// Straight after the code instead of in a column at the edge.
    pub after: bool,
    pub gap: Value,
}
impl CalloutNumbers {
    pub fn standard() -> Arc<Self> {
        static BASE: OnceLock<Arc<CalloutNumbers>> = OnceLock::new();
        BASE.get_or_init(|| Arc::new(Self::read(&Value::Null))).clone()
    }
    pub fn read(listing: &Value) -> Self {
        let v = &listing["callouts"];
        let family = |v: &Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(Arc::from);
        let glyph = Glyph::read(&v["glyph"]).unwrap_or(Glyph::Circle(true));
        Self {
            explain: match v["show"].as_str() {
                Some("lines") => Explain::Lines,
                Some("none") => Explain::Numbers,
                _ => Explain::Markers,
            },
            glyph,
            list: Glyph::read(&v["list"]["glyph"]).unwrap_or(glyph),
            color: v["color"]["hex"].as_str().and_then(Color::from_hex),
            fill: Color::read(&v["background"], Color::rgb(58, 63, 71)),
            family: family(&v["fontFamily"])
                .or_else(|| family(&listing["fontFamily"]))
                .unwrap_or_else(|| "Source Code Pro".into()),
            size: v["fontSize"].clone(),
            weight: v["fontWeight"].as_f64().filter(|w| *w >= 1.).map_or(700, |w| w.min(1000.) as u16),
            after: v["align"] == "afterCode",
            gap: v["gap"].clone(),
        }
    }
}
