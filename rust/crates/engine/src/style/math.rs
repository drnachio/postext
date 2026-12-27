use super::{Alignment, Color, ParagraphStyle, dim};
use crate::{Error, Result, Setting, math::Macros};
use std::sync::Arc;

/// Equation settings shared by the paragraph styles of an edition.
/// Inline equations use the surrounding text size and line height.
#[derive(Clone, Debug, PartialEq)]
pub struct MathStyle {
    /// Compose TeX as math. When disabled, preserve the dollar-delimited source.
    pub enabled: bool,
    /// Multiplier applied to the text size, before fitting inline height.
    pub font_size_scale: f64,
    /// Optional formula foreground. Absence inherits the surrounding text color.
    pub color: Option<Color>,
    /// Compiled edition-specific substitutions.
    pub macros: Macros,
    /// Whether this style is for a standalone display equation.
    pub display: bool,
}
impl Default for MathStyle {
    fn default() -> Self {
        Self { enabled: true, font_size_scale: 1., color: None, macros: Macros::default(), display: false }
    }
}
impl MathStyle {
    pub(super) fn read(v: &Setting) -> Result<Self> {
        let scale = v["fontSizeScale"].as_f64().unwrap_or(1.);
        if !scale.is_finite() || scale < 0. {
            return Err(Error::Layout("invalid math.fontSizeScale".into()));
        }
        Ok(Self {
            enabled: v["enabled"] != false,
            font_size_scale: scale.max(super::UNSEEN), // A zero hides the formulas.
            color: (!v["color"].is_null()).then(|| Color::read(&v["color"], Color::rgb(0, 0, 0))),
            macros: Macros::from_settings(&v["macros"]),
            display: false,
        })
    }
}
impl ParagraphStyle {
    pub(crate) fn equation(&self, v: &Setting) -> Self {
        let mut p = self.clone();
        Arc::make_mut(&mut p.math).display = true;
        let size = p.text.size * p.math.font_size_scale;
        if let Some(color) = p.math.color {
            p.text.color = color
        }
        p.align = Alignment::Center;
        p.hyphenate = false;
        p.inset = 0.;
        p.end_inset = None;
        p.first_indent = 0.;
        p.indent = 0.;
        p.before = dim(&v["marginTop"], p.dpi, size, size * 0.8);
        p.after = dim(&v["marginBottom"], p.dpi, size, size * 0.8);
        p.snap = v["snapToGrid"] != false;
        p
    }
}
