//! Named character styles, highlighter styles and the marks of East Asian
//! text as properties of a run. Word shades the whole height of a line and
//! draws no rough edge, so a band of the highlighter is a plain ground.
use super::{Result, Writer, Xml, styles};
use crate::{
    CharacterStyle, Color, ParagraphStyle, TextLength,
    markup::Span,
    paragraph::{
        decor::{emphasis_mark, marked_by_style},
        ruby_style,
    },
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

/// The size of the text of a plain file, in half points.
const PLAIN_SIZE: f64 = 22.;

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

/// The ground of a highlight without colours.
const GREY: &str = "D9D9D9";

fn ink(c: Color) -> String {
    format!(r#"<w:color w:val="{}"/>"#, rgb(c))
}

fn ground(fill: &str) -> String {
    format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>"#)
}

/// The ground of a highlight. One that lets everything through is none, since
/// Word would paint it white on the ground of a box.
fn band(mark: &MarkStyle) -> Option<String> {
    mark.background.filter(|c| c.a > 0).map(|c| ground(&rgb(on_paper(c))))
}

/// The style of every highlight: the band of the first highlighter of the
/// book. Its ink and its line go with each run, since a highlight in another
/// style could not take them off.
pub(super) fn highlighted(first: Option<&MarkStyle>, plain: bool) -> String {
    if plain { ground(GREY) } else { first.and_then(band).unwrap_or_default() }
}

/// The ink of the words and the line under them or through them.
fn drawn(mark: &MarkStyle, plain: bool) -> String {
    let mut r = mark.color.filter(|_| !plain).map(ink).unwrap_or_default();
    if let Some(line) = &mark.line {
        let color = line.color.filter(|_| !plain);
        r.push_str(&if line.through { "<w:strike/>".to_owned() } else { underline(line.shape, color) });
    }
    r
}

impl Writer<'_> {
    /// The character style of a run in the text of `own`, or an empty name,
    /// and what the marks of its passages add to its properties. A `taken`
    /// run has the style of a link or of code. A plain file keeps the marks
    /// without their colours.
    pub(super) fn passage_look(&mut self, span: &Span, own: &ParagraphStyle, taken: bool) -> Result<(String, String)> {
        let plain = self.plain;
        let (mut style, mut props) = (String::new(), String::new());
        let mut named = taken;
        if let Some(id) = &span.marks.character
            && let Some(look) = own.characters.iter().find(|c| c.id == *id)
        {
            style = self.character_style(look, own)?;
            named = true;
            // Its ink holds for the emphasized words too.
            if let Some(c) = look.color.filter(|_| !plain && (span.marks.bold || span.marks.italic)) {
                props = ink(c);
            }
        }
        if let Some(mark) = marked_by_style(own, span) {
            props.push_str(&drawn(mark, plain));
            props.push_str(&band(mark).filter(|_| !plain).unwrap_or_default());
        }
        let get = |key: &str| span.attrs.get(key).map(String::as_str);
        let Some(rules) = own.annotations.as_deref().filter(|_| !span.attrs.is_empty()) else {
            return Ok((style, props));
        };
        if plain && style.is_empty() && get(MARK).is_some() {
            style = MARKED.into();
        }
        if get(MARK).is_some()
            && let Some(mark) = rules.marks.style(get(MARK_STYLE).map_or("", str::trim))
        {
            // One style marks every highlight, so that a reader knows it by
            // its name.
            let first = rules.marks.all().next().filter(|_| !named);
            if style.is_empty() {
                style = MARKED.into();
            }
            props.push_str(&drawn(mark, plain));
            let bare = band(mark).is_none();
            if plain {
                // One that is only a colour keeps the ground that tells it.
                if first.is_none() && !bare {
                    props.push_str(&ground(GREY));
                } else if first.is_some() && bare && mark.line.is_some() {
                    props.push_str(&ground("auto"));
                }
            } else if first.is_none_or(|f| band(f) != band(mark)) {
                let clear = || first.map(|_| ground("auto"));
                props.push_str(&band(mark).or_else(clear).unwrap_or_default());
            }
        }
        // A folded note is set in rows of its own, where nothing else fits.
        if get(FOLD).is_some() {
            return Ok((style, props));
        }
        let color = rules.marks.ink.filter(|_| !plain);
        if get(BOOK).is_some() && rules.lined {
            props.push_str(&underline(LineShape::Wavy, color));
        } else if get(NAME).is_some() {
            props.push_str(&underline(LineShape::Solid, color));
        } else if let Some(side) = get(SIDE) {
            props.push_str(&underline(LineShape::named(side.split('/').nth(1)).unwrap_or(LineShape::Solid), color));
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

    /// The properties of the reading of a word, and what tells Word how to set
    /// it over a base of `size` half points. The size of the settings is a
    /// part of that of the base, or the same over every text. A reading wider than its base is
    /// centered, since Word would part its characters.
    pub(super) fn reading_look(
        &self,
        own: &ParagraphStyle,
        size: f64,
        (reading, base, group): (&str, &str, bool),
    ) -> Result<(String, String)> {
        let text = ruby_style(own, "ruby")?.text;
        let unit = own.cjk["ruby"]["fontSize"]["unit"].as_str();
        let fixed = !self.plain && !matches!(unit, None | Some("em" | "rem"));
        let scale = if fixed { 144. / self.styles.page.dpi } else { size / own.text.size };
        let small = (text.size * scale).round().max(2.);
        let mut props = String::new();
        if !self.plain {
            if text.family != own.text.family {
                props.push_str(&styles::fonts(self.fonts.select(&text.family, text.weight, text.italic).name));
            }
            if text.color != own.text.color {
                props.push_str(&ink(text.color));
            }
        }
        props.push_str(&styles::size(small as i64));
        let wide = reading.chars().count() as f64 * small > base.chars().count() as f64 * size;
        let align = if group && !wide { "distributeSpace" } else { "center" };
        let language = if self.meta.language.is_empty() { "ja-JP" } else { &self.meta.language };
        let set = format!(
            r#"<w:rubyPr><w:rubyAlign w:val="{align}"/><w:hps w:val="{small}"/><w:hpsRaise w:val="{size}"/><w:hpsBaseText w:val="{size}"/><w:lid w:val="{}"/></w:rubyPr>"#,
            Xml(language)
        );
        Ok((props, set))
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
        let em = if self.plain { PLAIN_SIZE * dpi / 144. } else { own.text.size };
        let size = look.size.map(|s| s.pixels(em));
        // A plain file has one face, without colours, tracking or capitals.
        let plain = self.plain;
        let mut r = String::new();
        if let Some(family) = look.family.as_ref().filter(|_| !plain) {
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
        if look.uppercase && !plain {
            r.push_str("<w:caps/>");
        }
        if look.small_caps && !plain {
            r.push_str("<w:smallCaps/>");
        }
        if let Some(c) = look.color.filter(|_| !plain) {
            r.push_str(&ink(c));
        }
        if let Some(track) = look.tracking.filter(|_| !plain) {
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
