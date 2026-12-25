//! Keep one set of definitions per selected style. Two different names
//! can produce the same Word id after punctuation is stripped.
use super::{Open, Result, Writer, twips};
use crate::{
    Alignment, ParagraphStyle,
    publication::word::styles,
    style::{CalloutLabel, dim},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    sync::Arc,
};

const TITLE: &str = "PostextBoxTitle";
const BOLD: &str = "<w:b/><w:bCs/>";
const FLUSH: &str = r#"<w:ind w:firstLine="0"/>"#;

#[derive(Default)]
pub(crate) struct Catalog {
    // By the style and the colours of the page.
    cache: BTreeMap<(Option<usize>, Arc<str>), Arc<Design>>,
    names: BTreeSet<String>,
    series: BTreeMap<(String, bool), usize>,
    pub variants: Vec<(bool, Arc<Design>)>,
    pub definitions: String,
}

pub(crate) struct Design {
    key: Option<usize>,
    pub cfg: Value,
    pub lists: Value,
    pub paragraph: Arc<ParagraphStyle>,
    pub body: String,
    pub title: String,
    pub label: Option<(String, CalloutLabel)>,
    pub list: String,
    pub align: &'static str,
}

impl Design {
    pub fn known(&self) -> bool {
        self.key.is_some()
    }
}

impl Catalog {
    fn unique(&mut self, prefix: &str, name: &str) -> String {
        let slug: String = name.chars().filter(char::is_ascii_alphanumeric).take(100).collect();
        let base = format!("{prefix}{}", if slug.is_empty() { "X" } else { &slug });
        let mut id = base.clone();
        let mut n = 1;
        while !self.names.insert(id.clone()) {
            n += 1;
            id = format!("{base}{n}");
        }
        id
    }

    pub(in crate::publication::word::flow) fn series(
        &mut self,
        region: Option<&Open>,
        ordered: bool,
        plain: bool,
    ) -> usize {
        let Some(region) = region.filter(|_| !plain).filter(|o| o.design.known()) else {
            return usize::from(ordered);
        };
        let key = (region.design.body.clone(), ordered);
        *self.series.entry(key).or_insert_with(|| {
            self.variants.push((ordered, region.design.clone()));
            // The first two abstract lists belong to the book.
            self.variants.len() + 1
        })
    }

    fn register(&mut self, key: Option<usize>, writer: &Writer<'_>) -> Result<Design> {
        if self.names.insert(TITLE.to_owned()) {
            styles::style(
                &mut self.definitions,
                TITLE,
                "Postext Box Title",
                false,
                &format!("<w:keepNext/>{FLUSH}"),
                BOLD,
            )?;
        }
        let base = writer.tone().clone();
        let base = &base;
        let Some(index) = key else {
            return Ok(Design {
                key,
                cfg: Value::Null,
                lists: Value::Null,
                paragraph: base.body.clone(),
                body: "Normal".into(),
                title: TITLE.into(),
                label: None,
                list: "ListParagraph".into(),
                align: if base.body.align == Alignment::Justify { "both" } else { "left" },
            });
        };
        let source = &base.settings["calloutStyles"][index];
        let (cfg, lists) = base.callout_configuration(Some(source));
        let id = source["id"].as_str().unwrap_or_default();
        let name = source["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(id);
        let body = self.unique("PostextBox", id);
        let title = self.unique("PostextBoxTitle", id);
        let list = self.unique("PostextList", body.trim_start_matches("Postext"));
        let paragraph = Arc::new(base.callout_body(&cfg["body"])?);
        let align = if !writer.plain && paragraph.align == Alignment::Justify { "both" } else { "left" };
        let (p, r) = writer.box_paragraph(&paragraph, align)?;
        styles::style(&mut self.definitions, &body, &format!("Box: {name}"), false, &p, &r)?;
        styles::based_style(
            &mut self.definitions,
            &list,
            &format!("List: Box: {name}"),
            false,
            &format!("{FLUSH}<w:contextualSpacing/>"),
            "",
            &body,
        )?;
        let (p, r) = writer.box_title(&paragraph, &cfg["titleStyle"])?;
        styles::based_style(&mut self.definitions, &title, &format!("Box title: {name}"), false, &p, &r, TITLE)?;
        let label = if let Some(label) = base.callout_label(&cfg["label"])? {
            let style = self.unique("PostextBoxlabel", id);
            let (p, r) = writer.box_label(&label)?;
            styles::style(&mut self.definitions, &style, &format!("Postext Box label {id}"), false, &p, &r)?;
            Some((style, label))
        } else {
            None
        };
        Ok(Design { key, cfg, lists, paragraph, body, title, list, label, align })
    }
}

impl Writer<'_> {
    pub(in crate::publication::word::flow) fn box_style(&mut self, selector: &str) -> Result<Arc<Design>> {
        let tone = self.tone().clone();
        let styles = tone.settings["calloutStyles"].as_array().map_or(&[][..], Vec::as_slice);
        let key = styles
            .iter()
            .position(|v| v["id"] == selector)
            .or_else(|| styles.iter().position(|v| v["name"] == selector))
            .or_else(|| (selector.is_empty() && !styles.is_empty()).then_some(0));
        let colours = self.tone.as_ref().map(|t| t.key.clone()).unwrap_or_default();
        let index = key;
        let key = (key, colours);
        if let Some(found) = self.callouts.cache.get(&key) {
            return Ok(found.clone());
        }
        let mut catalog = std::mem::take(&mut self.callouts);
        let design = Arc::new(catalog.register(index, self)?);
        catalog.cache.insert(key, design.clone());
        self.callouts = catalog;
        Ok(design)
    }

    fn box_paragraph(&self, style: &ParagraphStyle, align: &str) -> Result<(String, String)> {
        let mut p = String::new();
        if self.plain || !style.hyphenate {
            p.push_str("<w:suppressAutoHyphens/>");
        }
        let dpi = self.styles.page.dpi;
        let (after, first) =
            if self.plain { (120, 0) } else { (twips(style.after, dpi).max(0), twips(style.first_indent, dpi)) };
        write!(p, r#"<w:spacing w:after="{after}""#)?;
        if !self.plain {
            write!(p, r#" w:line="{}" w:lineRule="atLeast""#, twips(style.text.leading, dpi).max(20))?;
        }
        if first < 0 {
            write!(p, r#"/><w:ind w:left="{0}" w:hanging="{0}"/>"#, first.unsigned_abs())?;
        } else {
            write!(p, r#"/><w:ind w:firstLine="{first}"/>"#)?;
        }
        write!(p, r#"<w:jc w:val="{align}"/>"#)?;
        let r = if self.plain { styles::size(22) } else { self.formatted_face(&style.text, false, style.small_caps)? };
        Ok((p, r))
    }

    fn box_title(&self, body: &ParagraphStyle, value: &Value) -> Result<(String, String)> {
        let mut p = String::from("<w:suppressAutoHyphens/>");
        if self.plain {
            p.push_str(r#"<w:spacing w:after="60"/><w:ind w:left="0" w:firstLine="0"/>"#);
            return Ok((p, format!("{BOLD}{}", styles::size(22))));
        }
        let t = body.overlay(value, &self.styles.page)?;
        let dpi = self.styles.page.dpi;
        let length = |field: &str| twips(dim(&value[field], dpi, t.text.size, 0.), dpi);
        write!(
            p,
            r#"<w:spacing w:after="{}" w:line="{}" w:lineRule="atLeast"/><w:ind w:left="{}" w:firstLine="0"/>"#,
            length("gap").max(0),
            twips(t.text.leading, dpi).max(20),
            length("indent")
        )?;
        Ok((p, self.formatted_face(&t.text, value["textTransform"] == "uppercase", false)?))
    }

    fn box_label(&self, label: &CalloutLabel) -> Result<(String, String)> {
        let plate = !self.plain && label.top;
        let (after, jc) = if plate {
            (0, "center")
        } else if !self.plain && label.at_end {
            (60, "end")
        } else {
            (60, "start")
        };
        let p = format!(r#"<w:keepNext/><w:spacing w:before="0" w:after="{after}"/>{FLUSH}<w:jc w:val="{jc}"/>"#);
        let mut r = if self.plain {
            format!("{BOLD}{}", styles::size(18))
        } else {
            self.formatted_face(&label.paragraph.text, false, false)?
        };
        if !self.plain && !plate {
            let c = label.background;
            write!(r, r#"<w:shd w:val="clear" w:color="auto" w:fill="{:02X}{:02X}{:02X}"/>"#, c.r, c.g, c.b)?;
        }
        Ok((p, r))
    }
}
