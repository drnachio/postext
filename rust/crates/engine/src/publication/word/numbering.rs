//! List marker geometry in twips. Word only needs the measured space
//! for the marker, the hanging indent and the alignment of the number.
use super::{
    Result, Writer, Xml,
    furniture::hex,
    styles::{fonts, size},
    twips,
};
use crate::style::pixels;
use serde_json::Value;
use std::fmt::Write;

pub(super) fn number_format(f: &str) -> (&'static str, f64) {
    match f {
        "lower-roman" => ("lowerRoman", 1.3),
        "upper-roman" => ("upperRoman", 1.6),
        "lower-alpha" => ("lowerLetter", 0.6),
        "upper-alpha" => ("upperLetter", 0.7),
        _ => ("decimal", 1.1),
    }
}
impl Writer<'_> {
    pub(super) fn numbering(&self) -> Result<String> {
        let mut s = String::new();
        let dpi = self.styles.page.dpi;
        let plain = self.plain;
        let em = if plain { 11. * dpi / 72. } else { self.styles.body.text.size };
        let tw = |px| twips(px, dpi);
        for ordered in [false, true] {
            let id = usize::from(ordered);
            write!(s, r#"<w:abstractNum w:abstractNumId="{id}"><w:multiLevelType w:val="hybridMultilevel"/>"#)?;
            let config = &self.styles.settings[if ordered { "orderedLists" } else { "unorderedLists" }];
            let mut left = if plain { tw(em) } else { tw(pixels(&config["indent"], dpi, em).unwrap_or_default()) };
            let gap = if plain { tw(em * 0.5) } else { tw(pixels(&config["gap"], dpi, em).unwrap_or(em * 0.5)) };
            let right = ordered && !plain && config["numberAlign"] != "start";
            let jc = if right { "right" } else { "left" };
            for level in 0..9 {
                let chosen = config["levels"]
                    .as_array()
                    .and_then(|a| a.iter().find(|l| l["level"] == level + 1))
                    .unwrap_or(&Value::Null);
                let pick = |key: &str| chosen.get(key).unwrap_or(&config[key]);
                let font = chosen
                    .get("fontSize")
                    .unwrap_or(&config[if ordered { "numberFontSize" } else { "bulletFontSize" }]);
                let px = if plain { em } else { pixels(font, dpi, em).unwrap_or(em) };
                let (fmt, label, marker) = if ordered {
                    let (fmt, width) =
                        number_format(if plain { "arabic" } else { pick("numberFormat").as_str().unwrap_or_default() });
                    let prefix = if plain { "" } else { pick("prefix").as_str().unwrap_or_default() };
                    let sep = if plain { "." } else { pick("separator").as_str().unwrap_or(".") };
                    let text = format!("{}%{}{}", prefix.replace('%', ""), level + 1, sep.replace('%', ""));
                    (fmt, text, tw(px * (width + 0.3)))
                } else {
                    let label = if plain {
                        if !chosen.is_null() && level % 2 == 1 { "–" } else { "•" }
                    } else {
                        pick("bulletChar").as_str().unwrap_or("•")
                    };
                    (
                        if label.is_empty() { "none" } else { "bullet" },
                        label.to_owned(),
                        tw(px * 0.6 * label.chars().count() as f64),
                    )
                };
                if !plain && let Ok(v) = pixels(&chosen["indent"], dpi, em) {
                    left = tw(v);
                }
                left += marker + gap;
                let hanging = if right { gap } else { marker + gap };
                let mut run = String::new();
                let face = self.fonts.select(
                    pick("fontFamily").as_str().unwrap_or(&self.styles.body.text.family),
                    pick("fontWeight").as_u64().unwrap_or(400).min(1000) as u16,
                    pick("italic") == true,
                );
                if !plain {
                    run.push_str(&fonts(face.name));
                }
                if !plain && face.bold {
                    run.push_str("<w:b/><w:bCs/>");
                } else {
                    run.push_str(r#"<w:b w:val="0"/><w:bCs w:val="0"/>"#);
                }
                if !plain && face.italic {
                    run.push_str("<w:i/><w:iCs/>");
                } else {
                    run.push_str(r#"<w:i w:val="0"/><w:iCs w:val="0"/>"#);
                }
                if !plain {
                    write!(run, r#"<w:color w:val="{}"/>"#, hex(pick("color")))?;
                }
                run.push_str(&size((px * 144. / dpi).round() as i64));
                let suff = if gap == 0 || fmt == "none" { r#"<w:suff w:val="nothing"/>"# } else { "" };
                write!(
                    s,
                    r#"<w:lvl w:ilvl="{level}"><w:start w:val="1"/><w:numFmt w:val="{fmt}"/>{suff}<w:lvlText w:val="{}"/><w:lvlJc w:val="{jc}"/><w:pPr><w:ind w:left="{left}" w:hanging="{hanging}"/></w:pPr><w:rPr>{run}</w:rPr></w:lvl>"#,
                    Xml(&label)
                )?;
            }
            s.push_str("</w:abstractNum>");
        }
        for (i, (ordered, start)) in self.list_starts.iter().copied().enumerate() {
            write!(s, r#"<w:num w:numId="{}"><w:abstractNumId w:val="{}"/>"#, i + 1, usize::from(ordered))?;
            if ordered {
                for level in 0..9 {
                    let n = if level == 0 { start } else { 1 };
                    write!(s, r#"<w:lvlOverride w:ilvl="{level}"><w:startOverride w:val="{n}"/></w:lvlOverride>"#)?;
                }
            }
            s.push_str("</w:num>");
        }
        Ok(s)
    }
}
