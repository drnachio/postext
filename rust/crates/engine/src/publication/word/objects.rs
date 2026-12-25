//! Labels, colour samples, symbols and callout numbers as Word can show
//! them. Word has no rounded run and no circled one. So a round label of
//! one letter or number is the circled character, a filled label without
//! words is a black square, and every other one is a bordered run.
use super::{Result, Writer, furniture::hex, styles};
use crate::{
    Color, ParagraphStyle,
    markup::Span,
    paragraph::{chip, swatch},
    style::Explain,
};
use serde_json::Value;
use std::fmt::Write;

pub(super) struct Object {
    pub text: String,
    /// Character style, or empty.
    pub style: String,
    /// Properties of the run besides its style.
    pub props: String,
}
fn ink(color: Color) -> String {
    format!(r#"<w:color w:val="{:02X}{:02X}{:02X}"/>"#, color.r, color.g, color.b)
}

/// The properties of a run and of the object in it, one of each kind and in
/// the order of the schema. The object wins.
pub(super) fn arranged(run: &str, object: &str) -> String {
    const ORDER: [&str; 14] = [
        "rStyle",
        "rFonts",
        "b",
        "bCs",
        "i",
        "iCs",
        "smallCaps",
        "strike",
        "color",
        "sz",
        "szCs",
        "u",
        "vertAlign",
        "rtl",
    ];
    let mut found = [""; ORDER.len()];
    for item in run.split_inclusive("/>").chain(object.split_inclusive("/>")) {
        let name = item.trim_start_matches("<w:").split([' ', '/']).next().unwrap_or_default();
        if let Some(i) = ORDER.iter().position(|n| *n == name) {
            found[i] = item;
        }
    }
    found.concat()
}

/// The circled form of one letter, or of a number to twenty.
fn circled(text: &str, filled: bool) -> Option<char> {
    let mut chars = text.chars();
    let first = chars.next()?;
    let at = |base: u32, k: u32| char::from_u32(base + k);
    if chars.next().is_none() {
        // Most faces lack the filled letters. A ring in the ink of the
        // fill reads as a bubble where a shaded run reads as a square.
        if first.is_ascii_uppercase() {
            return at(0x24b6, first as u32 - 65);
        } else if first.is_ascii_lowercase() {
            return at(0x24d0, first as u32 - 97);
        }
    }
    if text.len() > 2 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match text.parse::<u32>().ok()? {
        0 => Some(if filled { '⓿' } else { '⓪' }),
        n @ 1..=10 => at(if filled { 0x2776 } else { 0x2460 }, n - 1),
        n @ 11..=20 if filled => at(0x24eb, n - 11),
        n @ 11..=20 => at(0x2460, n - 1),
        _ => None,
    }
}

impl Writer<'_> {
    pub(super) fn object(&mut self, kind: &str, value: &str, span: &Span, own: &ParagraphStyle) -> Result<Object> {
        let plain = self.plain;
        let bare = |text: String| Object { text, style: String::new(), props: String::new() };
        Ok(match kind {
            "swatch" => {
                let fill = swatch::resolve(span, own).fill.filter(|_| !plain);
                Object {
                    text: "■".into(), style: "PostextReference".into(), props: fill.map(ink).unwrap_or_default()
                }
            }
            "icon" => {
                let glyph = || span.attrs.get("glyph").map(String::as_str).filter(|g| !g.is_empty());
                let text = Some(value).filter(|v| !v.is_empty()).or_else(glyph).unwrap_or("■");
                Object { text: text.into(), style: "PostextReference".into(), props: String::new() }
            }
            "conum" => {
                let look = &own.callout_numbers;
                let glyph = if look.explain == Explain::Markers { look.list } else { crate::style::Glyph::Plain };
                bare(glyph.text(value))
            }
            "chip" => {
                let words = chip::label_text(value).value.trim().replace('\u{2028}', " ");
                let v = chip::pick(span, own);
                self.label(&words, v, &chip::LabelStyle::new(v, &self.styles.body))?
            }
            _ => bare(if value.is_empty() { format!("[{kind}]") } else { value.to_owned() }),
        })
    }

    fn label(&mut self, words: &str, v: &Value, look: &chip::LabelStyle) -> Result<Object> {
        let dpi = self.styles.page.dpi;
        let size = look.size;
        let rgb = |c: Color| format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b);
        // A white ground is the paper.
        let fill = Some(look.background).filter(|c| c.a > 0).map(rgb).filter(|f| f != "FFFFFF");
        let half = |px: f64| (px * 144. / dpi).round() as i64;
        let color = |hex: &str| format!(r#"<w:color w:val="{hex}"/>"#);
        if words.is_empty()
            && let Some(fill) = &fill
        {
            let mut props = String::new();
            if !self.plain {
                props = color(fill);
                if !v["fontSize"].is_null() {
                    props.push_str(&styles::size(half(size)));
                }
            }
            return Ok(Object { text: "■".into(), style: String::new(), props });
        }
        let round = look.radius >= 0.45 * size;
        if round && let Some(glyph) = circled(words, fill.is_some()) {
            let mut props = String::new();
            if !self.plain {
                if let Some(family) = v["fontFamily"].as_str().filter(|s| !s.is_empty()) {
                    let weight = if v["bold"] == true { 700 } else { 400 };
                    props.push_str(&styles::fonts(self.fonts.select(family, weight, v["italic"] == true).name));
                }
                if v["bold"] == true {
                    props.push_str("<w:b/><w:bCs/>");
                }
                props.push_str(&color(&fill.unwrap_or_else(|| rgb(look.stroke))));
            }
            return Ok(Object { text: glyph.into(), style: String::new(), props });
        }
        // Its words never part, and the shading reaches past them.
        let text = if words.is_empty() {
            "\u{a0}\u{a0}\u{a0}".into()
        } else {
            format!("\u{a0}{}\u{a0}", words.replace(' ', "\u{a0}"))
        };
        Ok(Object { text, style: self.chip_style(v, fill.as_deref(), look)?, props: String::new() })
    }

    fn chip_style(&mut self, v: &Value, fill: Option<&str>, look: &chip::LabelStyle) -> Result<String> {
        let key = v["id"].as_str().or(v["name"].as_str()).unwrap_or("chip");
        if let Some((id, _)) = self.chips.get(key) {
            return Ok(id.clone());
        }
        let slug: String = key.chars().filter(char::is_ascii_alphanumeric).take(100).collect();
        let mut id = format!("PostextChip{}", if slug.is_empty() { "X" } else { &slug });
        // The reader takes these words in the name of a style for marks.
        let lower = id.to_ascii_lowercase();
        let marks =
            ["strong", "bold", "emphasis", "italic", "smallcaps", "superscript", "subscript", "code", "verbatim"];
        if marks.iter().any(|m| lower.contains(m)) || self.chips.values().any(|c| c.0 == id) {
            id = format!("PostextChip{}", self.chips.len() + 1);
        }
        let rgb = |c: Color| format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b);
        let mut r = String::new();
        if !self.plain {
            let dpi = self.styles.page.dpi;
            if let Some(family) = v["fontFamily"].as_str().filter(|s| !s.is_empty()) {
                let weight = if v["bold"] == true { 700 } else { 400 };
                r.push_str(&styles::fonts(self.fonts.select(family, weight, v["italic"] == true).name));
            }
            if v["bold"] == true {
                r.push_str("<w:b/><w:bCs/>");
            }
            if v["italic"] == true {
                r.push_str("<w:i/><w:iCs/>");
            }
            if !v["color"].is_null() {
                write!(r, r#"<w:color w:val="{}"/>"#, hex(&v["color"]))?;
            }
            if !v["fontSize"].is_null() {
                r.push_str(&styles::size((look.size * 144. / dpi).round() as i64));
            }
            if look.border > 0. {
                match v["underline"].as_str() {
                    Some(line) => {
                        let line = match line {
                            "dashed" => "dash",
                            "dotted" => "dotted",
                            _ => "single",
                        };
                        write!(r, r#"<w:u w:val="{line}"/>"#)?;
                    }
                    None => write!(
                        r,
                        r#"<w:bdr w:val="single" w:sz="{}" w:space="0" w:color="{}"/>"#,
                        ((look.border * 576. / dpi).round() as i64).clamp(2, 96),
                        rgb(look.stroke)
                    )?,
                }
            }
            write!(r, r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#, fill.unwrap_or("auto"))?;
        }
        let name = v["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(key);
        let mut xml = String::new();
        styles::style(&mut xml, &id, &format!("Postext Chip: {name}"), true, "", &r)?;
        self.chips.insert(key.to_owned(), (id.clone(), xml));
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::{arranged, circled};
    #[test]
    fn the_ink_of_an_object_takes_the_place_of_the_run() {
        let run = r#"<w:rStyle w:val="A"/><w:b/><w:color w:val="000000"/><w:u w:val="single"/>"#;
        let own = r#"<w:rFonts w:ascii="B"/><w:color w:val="FF0000"/>"#;
        assert_eq!(
            arranged(run, own),
            r#"<w:rStyle w:val="A"/><w:rFonts w:ascii="B"/><w:b/><w:color w:val="FF0000"/><w:u w:val="single"/>"#
        );
    }
    #[test]
    fn letters_and_numbers_have_a_circled_form() {
        for (text, filled, glyph) in [
            ("A", false, Some('Ⓐ')),
            ("z", true, Some('ⓩ')),
            ("0", false, Some('⓪')),
            ("1", true, Some('❶')),
            ("20", false, Some('⑳')),
            ("20", true, Some('⓴')),
            ("21", true, None),
            ("AB", false, None),
        ] {
            assert_eq!(circled(text, filled), glyph, "{text}");
        }
    }
}
