//! The edition resolves absolute lengths once. Relative padding and
//! radius depend on the final code size of each paragraph.
use super::{Color, Result, TextLength, pixels, string};
use crate::Error;
use serde_json::Value;
use std::sync::Arc;

/// Optional decoration for backtick spans. The display model retains
/// the original text, including when a label breaks between words.
#[derive(Clone, Debug, PartialEq)]
pub struct InlineCodeStyle {
    /// Inline family, falling back to the listing family.
    pub family: Arc<str>,
    /// Size relative to the surrounding paragraph or an absolute size.
    pub size: TextLength,
    /// Use the strong weight in addition to the surrounding emphasis.
    pub bold: bool,
    /// Use the italic face in addition to the surrounding emphasis.
    pub italic: bool,
    /// Override the surrounding text color.
    pub color: Option<Color>,
    /// Fill behind each contiguous portion on a line.
    pub background: Color,
    /// Outline color.
    pub stroke: Color,
    /// Outline thickness relative to the code size.
    pub border: TextLength,
    /// Corner radius before clipping to the local dimensions.
    pub radius: TextLength,
    /// Space between the border and the first and last letters.
    pub padding_x: TextLength,
    /// Space above and below the letters.
    pub padding_y: TextLength,
    /// Keep CJK, Hebrew, Arabic, Syriac and Thaana in the surrounding face.
    pub text_face: bool,
}
impl InlineCodeStyle {
    pub(super) fn read(listing: &Value, dpi: f64) -> Result<Option<Arc<Self>>> {
        let v = &listing["inline"];
        if !v.is_object() {
            return Ok(None);
        }
        let length = |key: &str, default: TextLength| -> Result<TextLength> {
            let value = &v[key];
            if value.is_null() {
                return Ok(default);
            }
            let size = pixels(value, dpi, 1.)?.max(0.);
            Ok(if matches!(value["unit"].as_str(), Some("em" | "rem")) {
                TextLength::Em(size)
            } else {
                TextLength::Pixels(size)
            })
        };
        let size = length("fontSize", TextLength::Em(0.9))?;
        if size.pixels(1.) == 0. {
            return Err(Error::Configuration("inline code font size must be positive".into()));
        }
        let stroke = !v["borderColor"].is_null();
        let framed = stroke || !v["background"].is_null();
        let family = string(&listing["fontFamily"], "Source Code Pro");
        let zero = TextLength::Pixels(0.);
        let border = if stroke { length("borderWidth", TextLength::Pixels(dpi / 144.))? } else { zero };
        Ok(Some(Arc::new(Self {
            family: string(&v["fontFamily"], family).trim().into(),
            size,
            bold: v["bold"] == true,
            italic: v["italic"] == true,
            color: v["color"].as_str().or_else(|| v["color"]["hex"].as_str()).and_then(Color::from_hex),
            background: Color::read(&v["background"], Color::CLEAR),
            stroke: if border.pixels(1.) > 0. { Color::read(&v["borderColor"], Color::CLEAR) } else { Color::CLEAR },
            border,
            radius: length("borderRadius", TextLength::Em(0.2))?,
            padding_x: length("paddingX", if framed { TextLength::Em(0.2) } else { zero })?,
            padding_y: length("paddingY", TextLength::Em(0.1))?,
            text_face: v["otherScripts"] != "code",
        })))
    }
}
