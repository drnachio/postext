//! Named character styles, highlighter styles and the marks of East Asian
//! text as properties of a run. Word shades the whole height of a line and
//! draws no rough edge, so a band of the highlighter is a plain ground.
use super::{Result, Writer, styles};
use crate::{
    CharacterStyle, Color, ParagraphStyle, TextLength,
    markup::Span,
    paragraph::decor::{emphasis_mark, marked_by_style},
    style::{
        annotations::{BOOK, DOTS, FOLD, MARK, MARK_STYLE, NAME, SIDE},
        highlight::{DotShape, LineShape, MarkStyle},
    },
};
use std::fmt::Write;

/// The character style of every highlight.
const MARKED: &str = "PostextMark";

fn rgb(c: Color) -> String {
    format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

/// The colour that an ink with some opacity has on white paper.
fn on_paper(c: Color) -> Color {
    let over = |v: u8| ((u32::from(v) * u32::from(c.a) + 255 * (255 - u32::from(c.a)) + 127) / 255) as u8;
    Color::rgb(over(c.r), over(c.g), over(c.b))
}

fn underline(shape: LineShape, color: Option<Color>) -> String {
    let line = match shape {
        LineShape::Solid => "single",
        LineShape::Double => "double",
        LineShape::Dotted => "dotted",
        LineShape::Dashed => "dash",
        LineShape::Wavy => "wave",
    };
    let color = color.map(|c| format!(r#" w:color="{}""#, rgb(c))).unwrap_or_default();
    format!(r#"<w:u w:val="{line}"{color}/>"#)
}

pub(super) fn highlighter(mark: &MarkStyle) -> String {
    let mut r = String::new();
    if let Some(c) = mark.color {
        r.push_str(&format!(r#"<w:color w:val="{}"/>"#, rgb(c)));
    }
    if let Some(line) = &mark.line {
        r.push_str(&if line.through { "<w:strike/>".to_owned() } else { underline(line.shape, line.color) });
    }
    let ground = mark.background.map_or("auto".to_owned(), |c| rgb(on_paper(c)));
    r.push_str(&format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{ground}"/>"#));
    r
}

impl Writer<'_> {
    /// The character style of a run in the text of `own`, or an empty name,
    /// and what the marks of its passages add to its properties.
    pub(super) fn passage_look(&mut self, span: &Span, own: &ParagraphStyle) -> Result<(String, String)> {
        let (mut style, mut props) = (String::new(), String::new());
        if self.plain {
            // The host's own look tells a highlight, and it can come back.
            if span.attrs.contains_key(MARK) {
                style = MARKED.into();
            }
            return Ok((style, props));
        }
        if let Some(id) = &span.marks.character
            && let Some(look) = own.characters.iter().find(|c| c.id == *id)
        {
            style = self.character_style(look, own)?;
            // Its ink holds for the emphasized words too.
            if let Some(c) = look.color.filter(|_| span.marks.bold || span.marks.italic) {
                props = format!(r#"<w:color w:val="{}"/>"#, rgb(c));
            }
        }
        if !style.is_empty()
            && let Some(mark) = marked_by_style(own, span)
        {
            props.push_str(&highlighter(mark));
        }
        let get = |key: &str| span.attrs.get(key).map(String::as_str);
        let Some(rules) = own.annotations.as_deref().filter(|_| !span.attrs.is_empty()) else {
            return Ok((style, props));
        };
        if get(MARK).is_some()
            && let Some(mark) = rules.marks.style(get(MARK_STYLE).map_or("", str::trim))
        {
            // One style marks every highlight, with the look of the first of
            // the book, so that a reader knows it by its name.
            let first = rules.marks.all().next().filter(|_| style.is_empty());
            if style.is_empty() {
                style = MARKED.into();
            }
            if first.is_none_or(|f| f != &**mark) {
                if mark.color.is_none() && first.is_some_and(|f| f.color.is_some()) {
                    props.push_str(r#"<w:color w:val="auto"/>"#);
                }
                props.push_str(&highlighter(mark));
            }
        }
        // A folded note is set in rows of its own, where nothing else fits.
        if get(FOLD).is_some() {
            return Ok((style, props));
        }
        let ink = rules.marks.ink;
        if get(BOOK).is_some() && rules.lined {
            props.push_str(&underline(LineShape::Wavy, ink));
        } else if get(NAME).is_some() {
            props.push_str(&underline(LineShape::Solid, ink));
        } else if let Some(side) = get(SIDE) {
            props.push_str(&underline(LineShape::named(side.split('/').nth(1)).unwrap_or(LineShape::Solid), ink));
        }
        if let Some(dots) = get(DOTS) {
            let (shape, _, over) = emphasis_mark(rules, own.writing.vertical(), dots);
            let mark = match shape {
                DotShape::Circle => "circle",
                DotShape::Sesame => "comma",
                DotShape::Dot if over => "dot",
                DotShape::Dot => "underDot",
            };
            write!(props, r#"<w:em w:val="{mark}"/>"#)?;
        }
        Ok((style, props))
    }

    /// Write a style of the book once. `key` never meets the id of a label.
    fn run_style(&mut self, key: String, base: &str, name: &str, r: &str) -> Result<String> {
        let taken = |chips: &std::collections::BTreeMap<String, (String, String)>, id: &str| {
            chips.values().any(|(known, _)| known == id)
        };
        let (mut id, mut n) = (base.to_owned(), 1);
        while taken(&self.chips, &id) {
            n += 1;
            id = format!("{base}{n}");
        }
        let mut xml = String::new();
        styles::style(&mut xml, &id, name, true, "", r)?;
        self.chips.insert(key, (id.clone(), xml));
        Ok(id)
    }

    fn character_style(&mut self, look: &CharacterStyle, own: &ParagraphStyle) -> Result<String> {
        let key = format!("\u{0}character:{}", look.id);
        if let Some((id, _)) = self.chips.get(&key) {
            return Ok(id.clone());
        }
        let dpi = self.styles.page.dpi;
        let em = own.text.size;
        let size = look.size.map(|s| s.pixels(em));
        let mut r = String::new();
        if let Some(family) = &look.family {
            let face = self.fonts.select(family, look.weight.unwrap_or(400), look.italic);
            r.push_str(&styles::fonts(face.name));
            if face.bold {
                r.push_str("<w:b/><w:bCs/>");
            }
        } else if let Some(weight) = look.weight {
            r.push_str(if weight >= 600 { "<w:b/><w:bCs/>" } else { r#"<w:b w:val="0"/><w:bCs w:val="0"/>"# });
        }
        if look.italic {
            r.push_str("<w:i/><w:iCs/>");
        }
        if look.uppercase {
            r.push_str("<w:caps/>");
        }
        if look.small_caps {
            r.push_str("<w:smallCaps/>");
        }
        if let Some(c) = look.color {
            write!(r, r#"<w:color w:val="{}"/>"#, rgb(c))?;
        }
        if let Some(track) = look.tracking {
            let by = match track {
                TextLength::Em(_) => track.pixels(size.unwrap_or(em)),
                TextLength::Pixels(px) => px,
            };
            write!(r, r#"<w:spacing w:val="{}"/>"#, super::twips(by, dpi))?;
        }
        if let Some(size) = size {
            r.push_str(&styles::size((size * 144. / dpi).round() as i64));
        }
        let slug: String = look.id.chars().filter(char::is_ascii_alphanumeric).take(100).collect();
        let base = format!("PostextCharStyle{}", if slug.is_empty() { "X" } else { &slug });
        let list = self.styles.settings["characterStyles"].as_array();
        let entry = list.and_then(|l| l.iter().find(|v| v["id"] == *look.id));
        let name = entry.and_then(|v| v["name"].as_str()).filter(|s| !s.is_empty()).unwrap_or(&look.id);
        let name = format!("Postext Style: {name}");
        self.run_style(key, &base, &name, &r)
    }
}
