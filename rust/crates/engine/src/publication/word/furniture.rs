//! Flowing page furniture uses native fields for values known only after
//! the receiving office application paginates the edited text.
use super::{Result, Writer, inline::text_run, styles, twips};
use crate::{
    Color, DesignRole,
    article::Front,
    layout::{
        furniture::{PageTotals, RunningChapter},
        running_text,
    },
    style::pixels,
};
use serde_json::Value;
use std::fmt::Write;

fn field(xml: &mut String, instruction: &str, r: &str) -> Result<()> {
    for value in [
        r#"<w:fldChar w:fldCharType="begin"/>"#.to_string(),
        format!(r#"<w:instrText xml:space="preserve"> {instruction} </w:instrText>"#),
        r#"<w:fldChar w:fldCharType="separate"/>"#.into(),
        r#"<w:t xml:space="preserve">1</w:t>"#.into(),
        r#"<w:fldChar w:fldCharType="end"/>"#.into(),
    ] {
        write!(xml, "<w:r><w:rPr>{r}</w:rPr>{value}</w:r>")?;
    }
    Ok(())
}
fn intern(parts: &mut Vec<String>, xml: String) -> usize {
    if let Some(i) = parts.iter().position(|v| v == &xml) {
        return i + 1;
    }
    parts.push(xml);
    parts.len()
}
pub(super) fn hex(value: &Value) -> String {
    let c = Color::read(value, Color::BLACK);
    format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}
/// Variant selection is a document setting. A named heading can
/// introduce different running matter after the first chapter.
#[derive(Default)]
pub(super) struct Slots {
    pub present: bool,
    pub parity: bool,
    pub hide_first: bool,
}

impl Slots {
    pub(super) fn read(settings: &Value) -> Self {
        let mut slots = Self::default();
        for (i, owner) in
            std::iter::once(settings).chain(settings["headingStyles"].as_array().into_iter().flatten()).enumerate()
        {
            for name in ["header", "footer"] {
                let slot = &owner[name];
                if slot["enabled"] == false {
                    continue;
                }
                for el in slot["elements"].as_array().into_iter().flatten() {
                    if el["enabled"] == false
                        || !el["when"].is_null()
                        || !matches!(el["kind"].as_str(), Some("text" | "rule"))
                    {
                        continue;
                    }
                    slots.present = true;
                    slots.parity |= matches!(el["parity"].as_str(), Some("even" | "odd"));
                    if i == 0 {
                        slots.hide_first |= el["hideOnFirstPage"] == true;
                    }
                }
            }
        }
        slots
    }
}

impl Writer<'_> {
    pub(super) fn border_width(&self, value: &Value) -> i64 {
        let dpi = self.styles.page.dpi;
        (pixels(value, dpi, self.styles.body.text.size).unwrap_or(dpi / 144.) * 576. / dpi).round().clamp(2., 96.)
            as i64
    }

    fn furniture(
        &self,
        header: bool,
        odd: bool,
        first: bool,
        role: DesignRole<'_>,
        heading: &RunningChapter,
        meta: &Value,
    ) -> Result<String> {
        let kind = if header { "Header" } else { "Footer" };
        let section = &self.styles.settings[if header { "header" } else { "footer" }];
        if section["enabled"] == false {
            return Ok("<w:p/>".into());
        }
        let front = Front::merged(meta, &self.styles.locale);
        let mut border = String::new();
        let mut runs = String::new();
        let mut justify = String::new();
        for element in section["elements"].as_array().into_iter().flatten() {
            if !crate::layout::furniture::visible(element, role, odd, first) {
                continue;
            }
            if element["kind"] == "rule" {
                let edge = if header { "bottom" } else { "top" };
                let width = self.border_width(&element["thickness"]);
                let color = hex(&element["color"]);
                border = format!(
                    r#"<w:pBdr><w:{edge} w:val="single" w:sz="{width}" w:space="4" w:color="{color}"/></w:pBdr>"#
                );
                continue;
            }
            if element["kind"] != "text" {
                continue;
            }
            let total = PageTotals::marked("\u{2}");
            let value =
                running_text(element["content"].as_str().unwrap_or_default(), "\u{1}", &total, &front, heading, None);
            if value.is_empty() {
                continue;
            }
            if !runs.is_empty() {
                text_run(&mut runs, "\u{2003}", "")?;
            }
            let alignment = match element["align"].as_str() {
                Some("right") => styles::side("right", self.styles.body.rtl),
                Some("end") => "right",
                Some("center") => "center",
                Some("start") | None => "left",
                _ => styles::side("left", self.styles.body.rtl),
            };
            justify = format!(r#"<w:jc w:val="{alignment}"/>"#);
            let mut style = self.styles.body.overlay(element, &self.styles.page)?;
            if let Some(n) = element["fontWeight"].as_u64() {
                style.text.weight = n.min(1000) as u16;
            }
            let r = self.formatted_face(&style.text, element["textTransform"] == "uppercase", false)?;
            for part in value.split_inclusive(['\u{1}', '\u{2}']) {
                text_run(&mut runs, part.trim_end_matches(['\u{1}', '\u{2}']), &r)?;
                if part.ends_with('\u{1}') {
                    field(&mut runs, "PAGE", &r)?;
                }
                if part.ends_with('\u{2}') {
                    field(&mut runs, "NUMPAGES", &r)?;
                }
            }
        }
        Ok(format!(
            r#"<w:p><w:pPr><w:pStyle w:val="{kind}"/>{border}<w:spacing w:before="0" w:after="0"/><w:ind w:left="0" w:right="0" w:firstLine="0"/>{justify}</w:pPr>{runs}</w:p>"#
        ))
    }
    pub(super) fn furniture_refs(
        &mut self,
        heading: &RunningChapter,
        meta: &Value,
        opener: Option<DesignRole<'_>>,
        start: bool,
        bare: [bool; 2],
        foot: Option<&str>,
    ) -> Result<()> {
        for header in [true, false] {
            let (kind, prefix) = if header { ("header", "Hdr") } else { ("footer", "Ftr") };
            for (parity, odd, first) in [("default", true, false), ("even", false, false), ("first", true, true)] {
                if !odd && !self.slots.parity {
                    continue;
                }
                let role = if first {
                    if opener.is_none() && foot.is_none() {
                        continue;
                    }
                    opener.unwrap_or(DesignRole::Body)
                } else {
                    DesignRole::Body
                };
                let xml = if let Some(foot) = foot.filter(|_| first && !header) {
                    foot.to_owned()
                } else if bare[usize::from(!header)] {
                    "<w:p/>".to_owned()
                } else {
                    self.furniture(header, odd, first && start, role, heading, meta)?
                };
                let n = intern(if header { &mut self.headers } else { &mut self.footers }, xml);
                write!(self.body, r#"<w:{kind}Reference w:type="{parity}" r:id="rId{prefix}{n}"/>"#)?;
            }
        }
        Ok(())
    }
    pub(super) fn separators(&self) -> String {
        let sep = &self.styles.settings["footnotes"]["separator"];
        let page = &self.styles.page;
        let width =
            if self.plain { 9072 } else { twips(page.width - page.margins.left - page.margins.right, page.dpi) };
        let frac = sep["width"].as_f64().unwrap_or(0.3).clamp(0., 1.);
        let indent = (width as f64 * (1. - frac)).round() as i64;
        let sz = self.border_width(&sep["lineWidth"]);
        let ink = hex(&sep["color"]);
        let height = if self.plain { 80 } else { twips(self.styles.body.text.size * 0.4, page.dpi).max(1) };
        let edge = if sep["enabled"] == false {
            String::new()
        } else {
            format!(r#"<w:pBdr><w:top w:val="single" w:sz="{sz}" w:space="0" w:color="{ink}"/></w:pBdr>"#)
        };
        format!(
            r#"<w:footnote w:type="separator" w:id="-1"><w:p><w:pPr>{edge}<w:spacing w:before="0" w:after="0" w:line="{height}" w:lineRule="exact"/><w:ind w:left="0" w:right="{indent}" w:firstLine="0"/></w:pPr></w:p></w:footnote><w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"#
        )
    }
}
