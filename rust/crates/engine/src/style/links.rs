//! The look of the links in the outputs that a document names for it.
use super::Color;
use serde_json::Value;

/// Where a page is painted. A document can give its links a colour and a
/// line in some outputs and leave them as plain text in the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Medium {
    /// An application that shows the pages, and the pictures of a page.
    Screen,
    /// A book whose leaves turn.
    Folio,
    /// PDF.
    Pdf,
    /// HTML reader.
    Html,
    /// EPUB.
    Epub,
    /// Course package.
    Scorm,
}

impl Medium {
    fn name(self) -> &'static str {
        match self {
            Self::Screen => "canvas",
            Self::Folio => "folio",
            Self::Pdf => "pdf",
            Self::Html => "html",
            Self::Epub => "epub",
            Self::Scorm => "scorm",
        }
    }
}

/// Drawing of the line under a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinkLine {
    Solid,
    Dotted,
    Dashed,
}

impl LinkLine {
    fn read(style: &Value) -> Option<Self> {
        Some(match style["underline"].as_str()? {
            "solid" => Self::Solid,
            "dotted" => Self::Dotted,
            "dashed" => Self::Dashed,
            _ => return None,
        })
    }
    #[cfg(feature = "publication")]
    pub fn css(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Dotted => "dotted",
            Self::Dashed => "dashed",
        }
    }
}

/// How the links of one output differ from the text around them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LinkLook {
    /// Ink of the words.
    pub color: Option<Color>,
    pub line: Option<LinkLine>,
    line_color: Option<Color>,
}

impl LinkLook {
    /// Distance of the line under the baseline and its thickness, in ems.
    pub const UNDER: f64 = 0.13;
    pub const STROKE: f64 = 0.06;

    /// None when the document leaves its links alone in this output.
    pub fn read(settings: &Value, medium: Medium) -> Option<Self> {
        let style = &settings["links"]["style"];
        if !style.is_object() {
            return None;
        }
        let listed = match style["outputs"].as_array() {
            Some(list) => list.iter().any(|v| v == medium.name()),
            None => matches!(medium, Medium::Html | Medium::Epub | Medium::Scorm),
        };
        let ink = |key: &str| style[key]["hex"].as_str().and_then(Color::from_hex);
        let look = Self { color: ink("color"), line: LinkLine::read(style), line_color: ink("underlineColor") };
        (listed && (look.color.is_some() || look.line.is_some())).then_some(look)
    }
    /// Whether some output can draw a line of its own under the links.
    pub fn ruled(settings: &Value) -> bool {
        LinkLine::read(&settings["links"]["style"]).is_some()
    }
    /// Ink of the line under words of this colour.
    pub fn line_ink(&self, text: Color) -> Color {
        self.line_color.or(self.color).unwrap_or(text)
    }
    /// Its own colour. None when it follows the link.
    #[cfg(feature = "publication")]
    pub fn line_color(&self) -> Option<Color> {
        self.line_color
    }
}

/// Whether the settings reach this destination. The entries of the
/// bibliography and the glossary are linked by the layout, as references,
/// and so are the pages of the index.
pub(crate) fn authored(url: &str) -> bool {
    !["#ref-", "#gls-", "#index-mark-"].iter().any(|own| url.starts_with(own))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn look(style: Value, medium: Medium) -> Option<LinkLook> {
        LinkLook::read(&json!({"links":{"style":style}}), medium)
    }

    #[test]
    fn a_style_reaches_only_the_outputs_it_lists() {
        let blue = json!({"hex":"#1a5fb4","model":"hex"});
        let plain = json!({"color":blue});
        for (medium, painted) in [
            (Medium::Html, true),
            (Medium::Epub, true),
            (Medium::Scorm, true),
            (Medium::Pdf, false),
            (Medium::Screen, false),
            (Medium::Folio, false),
        ] {
            assert_eq!(look(plain.clone(), medium).is_some(), painted, "{medium:?}");
        }
        let pdf = json!({"underline":"dotted","outputs":["pdf","web"]});
        assert_eq!(look(pdf.clone(), Medium::Pdf).unwrap().line, Some(LinkLine::Dotted));
        assert!(look(pdf, Medium::Html).is_none());
    }

    #[test]
    fn a_style_that_changes_nothing_is_no_style() {
        assert!(look(json!({"outputs":["pdf"]}), Medium::Pdf).is_none());
        assert!(look(json!({"underline":"wavy"}), Medium::Html).is_none());
        assert!(LinkLook::read(&json!({}), Medium::Html).is_none());
    }

    #[test]
    fn the_line_takes_its_colour_then_the_links_then_the_texts() {
        let ink = |hex| Color::from_hex(hex).unwrap();
        let text = ink("#111111");
        let of = |style| look(style, Medium::Html).unwrap().line_ink(text);
        let (red, blue) = (json!({"hex":"#ff0000"}), json!({"hex":"#0000ff"}));
        assert_eq!(of(json!({"underline":"solid"})), text);
        assert_eq!(of(json!({"underline":"solid","color":blue})), ink("#0000ff"));
        assert_eq!(of(json!({"underline":"solid","color":blue,"underlineColor":red})), ink("#ff0000"));
    }
}
