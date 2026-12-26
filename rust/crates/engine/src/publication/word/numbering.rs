//! List marker geometry in twips. Word only needs the measured space
//! for the marker, the hanging indent and the alignment of the number.
use super::{
    Result, Writer, Xml,
    furniture::hex,
    styles::{fonts, size},
    twips,
};
use crate::{Color, style::pixels};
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
/// A list of the document.
#[derive(Clone, Copy)]
pub(super) struct List {
    /// The unordered lists of the text, the ordered ones, and then those of
    /// each design of box.
    pub(super) series: usize,
    /// The chapter style it is written in, from one.
    pub(super) dress: usize,
    pub(super) start: usize,
    /// The colour of its numbers on the ground of a page.
    pub(super) ink: Option<Color>,
}

/// A series of lists and the colour of its numbers.
type Kind = (usize, Option<Color>);

impl Writer<'_> {
    /// Sets the numbers of the lists of the text in the ink of their page.
    pub(super) fn ink_lists(&mut self, from: usize, ink: Color) {
        for list in self.list_starts[from..].iter_mut().filter(|l| l.series < 2) {
            list.ink = Some(ink);
        }
    }

    /// The lists of the file: the kinds of each settings, then the lists.
    pub(super) fn numbering(&mut self) -> Result<String> {
        let mut s = String::new();
        let mut known: Vec<(usize, Kind)> = vec![];
        let mut ordered = vec![];
        for dress in 0..=self.dresses.len() {
            let own: Vec<_> = self.list_starts.iter().filter(|l| l.dress == dress).copied().collect();
            if dress > 0 && own.is_empty() {
                continue;
            }
            self.wear(dress);
            let mut kinds: Vec<Kind> = (0..2 + self.callouts.variants.len()).map(|id| (id, None)).collect();
            for list in own {
                if !kinds.contains(&(list.series, list.ink)) {
                    kinds.push((list.series, list.ink));
                }
            }
            self.kinds(&mut s, &kinds, known.len())?;
            ordered.extend(kinds.iter().map(|&(id, _)| match id.checked_sub(2) {
                Some(k) => self.callouts.variants[k].0,
                None => id == 1,
            }));
            known.extend(kinds.into_iter().map(|kind| (dress, kind)));
        }
        self.wear(0);
        for (i, &List { series, dress, start, ink }) in self.list_starts.iter().enumerate() {
            let kind = known.iter().position(|&kind| kind == (dress, (series, ink))).unwrap_or(series);
            write!(s, r#"<w:num w:numId="{}"><w:abstractNumId w:val="{}"/>"#, i + 1, kind)?;
            if ordered[kind] {
                for level in 0..9 {
                    let n = if level == 0 { start } else { 1 };
                    write!(s, r#"<w:lvlOverride w:ilvl="{level}"><w:startOverride w:val="{n}"/></w:lvlOverride>"#)?;
                }
            }
            s.push_str("</w:num>");
        }
        Ok(s)
    }

    /// Writes the definitions of some kinds of list, numbered from one.
    fn kinds(&self, s: &mut String, kinds: &[Kind], from: usize) -> Result<()> {
        let dpi = self.styles.page.dpi;
        let plain = self.plain;
        let tw = |px| twips(px, dpi);
        for (at, &(id, ink)) in kinds.iter().enumerate() {
            let abstract_id = from + at;
            let variant = id.checked_sub(2).map(|k| &self.callouts.variants[k]);
            let ordered = variant.map_or(id == 1, |(ordered, _)| *ordered);
            let local = variant.map(|(_, design)| design.as_ref());
            let em = if plain {
                11. * dpi / 72.
            } else {
                local.map_or(self.styles.body.text.size, |d| d.paragraph.text.size)
            };
            let settings = crate::style::ListSettings::new(&self.styles, ordered, local.map(|d| &d.lists));
            write!(
                s,
                r#"<w:abstractNum w:abstractNumId="{abstract_id}"><w:multiLevelType w:val="hybridMultilevel"/>"#
            )?;
            let config = settings.base;
            let mut left =
                if plain { tw(em) } else { tw(pixels(settings.dimension("indent"), dpi, em).unwrap_or_default()) };
            let gap =
                if plain { tw(em * 0.5) } else { tw(pixels(settings.dimension("gap"), dpi, em).unwrap_or(em * 0.5)) };
            let right = ordered && !plain && config["numberAlign"] != "start";
            let jc = if right { "right" } else { "left" };
            for level in 0..9 {
                let chosen = if local.is_some() {
                    settings.level(level)
                } else {
                    config["levels"]
                        .as_array()
                        .and_then(|a| a.iter().find(|l| l["level"] == level + 1))
                        .unwrap_or(&Value::Null)
                };
                let marker_style = local.map(|d| settings.face(chosen, &d.paragraph, &self.styles)).transpose()?;
                let text = marker_style.as_ref().map(|p| &p.text);
                let pick = |key: &str| chosen.get(key).unwrap_or(&config[key]);
                let font = chosen
                    .get("fontSize")
                    .unwrap_or(&config[if ordered { "numberFontSize" } else { "bulletFontSize" }]);
                let px = if plain { em } else { text.map_or_else(|| pixels(font, dpi, em).unwrap_or(em), |t| t.size) };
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
                        if local.is_some() {
                            settings.bullet(chosen)
                        } else {
                            pick("bulletChar").as_str().unwrap_or("•")
                        }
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
                let face = if let Some(t) = text {
                    self.fonts.select(&t.family, t.weight, t.italic)
                } else {
                    self.fonts.select(
                        pick("fontFamily").as_str().unwrap_or(&self.styles.body.text.family),
                        pick("fontWeight").as_u64().unwrap_or(400).min(1000) as u16,
                        pick("italic") == true,
                    )
                };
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
                    if let Some(c) = ink.or(text.map(|t| t.color)) {
                        write!(run, r#"<w:color w:val="{:02X}{:02X}{:02X}"/>"#, c.r, c.g, c.b)?;
                    } else {
                        write!(run, r#"<w:color w:val="{}"/>"#, hex(pick("color")))?;
                    }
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
        Ok(())
    }
}
