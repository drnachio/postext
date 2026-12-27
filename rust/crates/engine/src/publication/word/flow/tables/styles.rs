//! Paragraph and rule styles for editable Word tables. Width calculations
//! use unrounded design pixels. Only the serialized edges use twips.
use super::super::super::styles::{fonts, size};
use super::{Result, Value, Write, Writer, Xml, dim, hex, twips};
use crate::TextStyle;

pub(super) struct Style {
    pub spec: Value,
    pub ids: [String; 2],
    pub px: [f64; 2],
    pub pitch: [i64; 2],
    pub padding: f64,
    pub dpi: f64,
    pub plain: bool,
}

impl Writer<'_> {
    pub(super) fn table_style(&mut self, key: Option<&str>) -> Result<Style> {
        let settings = &self.styles.settings;
        let named = key.and_then(|id| settings["tableStyles"].as_array()?.iter().find(|s| s["id"] == id));
        let base = &settings["tableStyle"];
        let spec = named.map_or_else(|| base.clone(), |n| crate::merge_config(base, n));
        let id = named.and(key).unwrap_or("");
        let suffix = if id.is_empty() {
            "Default".to_owned()
        } else {
            let tag: String = id.chars().filter(char::is_ascii_alphanumeric).take(32).collect();
            // Arbitrary Unicode names and punctuation must not alias each other.
            if tag == id && tag != "Default" { tag } else { format!("{tag}{}", super::super::super::map::hash(id)) }
        };
        let ids = [format!("PostextTableBody{suffix}"), format!("PostextTableHeader{suffix}")];
        let dpi = self.styles.page.dpi;
        let body = &self.styles.body.text;
        let ratio = if self.plain { 1.15 } else { body.leading / body.size };
        let px = ["bodyFontSize", "headerFontSize"]
            .map(|key| if self.plain { 10. * dpi / 72. } else { dim(&spec[key], dpi, body.size, body.size).max(0.1) });
        let pitch = px.map(|v| twips(v * ratio, dpi).max(1));
        let padding = if self.plain { 4. * dpi / 72. } else { dim(&spec["cellPadding"], dpi, px[0], 0.).max(0.) };
        let style = Style { spec, ids, px, pitch, padding, dpi, plain: self.plain };
        if !self.table_styles.contains_key(&style.ids[0]) {
            self.table_styles.insert(style.ids[0].clone(), style.definitions(id, body, &self.fonts)?);
        }
        Ok(style)
    }
}
impl Style {
    fn definitions(&self, id: &str, body: &TextStyle, plan: &super::super::super::fonts::Plan) -> Result<String> {
        let mut out = String::new();
        let label = if id.is_empty() { String::new() } else { format!(": {}", Xml(id)) };
        for i in 0..=1 {
            let header = i == 1;
            let name = if header { " Header" } else { "" };
            let parent = if header { &self.ids[0] } else { "Normal" };
            let mut props = String::new();
            if !header {
                if self.plain || self.spec["hyphenation"] != true {
                    props.push_str("<w:suppressAutoHyphens/>");
                }
                props.push_str(r#"<w:spacing w:before="0" w:after="0""#);
            } else if !self.plain {
                props.push_str("<w:spacing");
            }
            let key = if header { "headerFontFamily" } else { "bodyFontFamily" };
            let strong = header && self.spec["headerBold"] == true;
            let weight = if strong { body.bold_weight } else { body.weight };
            let selected = plan.select(
                self.spec[key].as_str().unwrap_or(&body.family),
                weight,
                header && self.spec["headerItalic"] == true,
            );
            let half = (self.px[i] * 144. / self.dpi).round() as i64;
            if !self.plain {
                let (line, rule) = plan
                    .multiple(selected.name, half, self.pitch[i])
                    .map_or((self.pitch[i], "exact"), |value| (value, "auto"));
                write!(props, r#" w:line="{line}" w:lineRule="{rule}""#)?;
            }
            if !props.is_empty() {
                props.push_str("/>");
            }
            if !header {
                props.push_str(r#"<w:ind w:firstLine="0"/>"#);
            }
            let mut run = String::new();
            if !self.plain {
                run.push_str(&fonts(selected.name));
            }
            if header {
                if self.plain || self.spec["headerBold"] == true {
                    run.push_str("<w:b/><w:bCs/>");
                } else {
                    run.push_str(r#"<w:b w:val="0"/><w:bCs w:val="0"/>"#);
                }
                if !self.plain && self.spec["headerItalic"] == true {
                    run.push_str("<w:i/><w:iCs/>");
                } else {
                    run.push_str(r#"<w:i w:val="0"/><w:iCs w:val="0"/>"#);
                }
                if !self.plain && self.spec["headerTextTransform"] == "uppercase" {
                    run.push_str("<w:caps/>");
                }
            }
            if !self.plain {
                write!(
                    run,
                    r#"<w:color w:val="{}"/>"#,
                    hex(&self.spec[if header { "headerColor" } else { "bodyColor" }])
                )?;
            }
            let spacing = dim(&self.spec["headerLetterSpacing"], self.dpi, self.px[1], 0.);
            if header && !self.plain && spacing != 0. {
                write!(run, r#"<w:spacing w:val="{}"/>"#, twips(spacing, self.dpi))?;
            }
            run.push_str(&size(half));
            write!(
                out,
                r#"<w:style w:type="paragraph" w:styleId="{}" w:customStyle="1"><w:name w:val="Postext Table{name}{label}"/><w:basedOn w:val="{parent}"/><w:qFormat/>"#,
                self.ids[i]
            )?;
            if !props.is_empty() {
                write!(out, "<w:pPr>{props}</w:pPr>")?;
            }
            write!(out, "<w:rPr>{run}</w:rPr></w:style>")?;
        }
        Ok(out)
    }
    fn rule(&self, side: &str, width: &str) -> String {
        let px = dim(&self.spec[width], self.dpi, self.px[0], 0.);
        if width.is_empty() || (!self.plain && px <= 0. && width != "borderWidth") {
            return format!(r#"<w:{side} w:val="nil"/>"#);
        }
        let ink = if self.plain { "000000".into() } else { hex(&self.spec["borderColor"]) };
        let size = if self.plain { 4 } else { (px.max(0.25) * 576. / self.dpi).round().clamp(2., 96.) as usize };
        format!(r#"<w:{side} w:val="single" w:sz="{size}" w:space="0" w:color="{ink}"/>"#)
    }
    pub fn rules(&self) -> String {
        let mut out = String::new();
        for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
            let w = match self.spec["rules"].as_str() {
                _ if self.plain => "borderWidth",
                _ if self.spec["borders"] == false => "",
                Some("none") => "",
                Some("horizontal") if !matches!(side, "top" | "bottom" | "insideH") => "",
                Some("outer") if side.starts_with("inside") => "",
                Some("booktabs") if matches!(side, "top" | "bottom") => "heavyRuleWidth",
                Some("booktabs") => "",
                _ => "borderWidth",
            };
            out.push_str(&self.rule(side, w));
        }
        out
    }
    pub fn cell_rules(&self, group: bool, header: bool, span: bool) -> String {
        if self.plain || self.spec["rules"] != "booktabs" || self.spec["borders"] == false {
            return String::new();
        }
        let mut lines = String::new();
        let mut add = |side, key| {
            if dim(&self.spec[key], self.dpi, self.px[0], 0.) > 0. {
                lines.push_str(&self.rule(side, key));
            }
        };
        if group && self.spec["groupRules"] == true {
            add("top", "lightRuleWidth");
        }
        if header {
            add("bottom", "lightRuleWidth");
        } else if span && self.spec["spanRules"] != "none" {
            add("bottom", "spanRuleWidth");
        }
        if lines.is_empty() { lines } else { format!("<w:tcBorders>{lines}</w:tcBorders>") }
    }
    pub fn fill(&self, cell: &Value, row: usize, headers: usize, is_header: bool) -> Option<String> {
        if self.plain {
            return None;
        }
        if let Some(color) = cell.get("background").filter(|c| c.is_object() || c.is_string()) {
            return Some(hex(color));
        }
        let style = &self.spec;
        let key = if is_header {
            "header"
        } else if row >= headers && (row - headers) % 2 == 1 && style["bodyAlternateBackgroundEnabled"] == true {
            "bodyAlternate"
        } else {
            "body"
        };
        (style[format!("{key}BackgroundEnabled")] == true).then(|| hex(&style[format!("{key}Background")]))
    }
}
