//! The style id and declaration values are separate trust boundaries.
use super::colour;
use crate::{Color, ParagraphStyle, Result, paragraph::chip::LabelStyle};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

#[derive(Default)]
pub(in super::super) struct Names(BTreeMap<String, String>);

impl Names {
    pub fn get(&self, id: &str) -> Option<&str> {
        self.0.get(id).map(String::as_str)
    }

    pub fn write(&mut self, css: &mut String, body: &ParagraphStyle) -> Result<()> {
        css.push_str(include_str!("objects.css"));
        let Some(styles) = body.chip_styles.as_array() else { return Ok(()) };
        let mut used = BTreeSet::from(["empty".to_owned()]);
        for (index, v) in styles.iter().enumerate() {
            let Some(id) = v["id"].as_str().filter(|s| !s.is_empty()) else { continue };
            if self.0.contains_key(id) {
                continue;
            }
            let mut name = String::new();
            for c in id.chars() {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                    name.push(c)
                } else {
                    write!(name, "_{:x}", c as u32)?
                }
            }
            // A literal "_2f" can coincide with an encoded slash. Retain
            // 1.x names where unambiguous and disambiguate by source order.
            while !used.insert(name.clone()) {
                write!(name, "_{index}")?
            }
            write!(css, ".pt-chip-{name}{{")?;
            declarations(css, v, body)?;
            css.push_str("}\n");
            self.0.insert(id.into(), name);
        }
        Ok(())
    }
}

fn declarations(css: &mut String, v: &Value, body: &ParagraphStyle) -> Result<()> {
    let c = LabelStyle::new(v, body);
    let em = |px: f64| super::round(px / c.size);
    if v["backgroundEnabled"] != false {
        write!(css, "background-color:{};", colour(c.background))?;
    }
    if c.border > 0. {
        let (property, kind) = match v["underline"].as_str() {
            Some(kind @ ("solid" | "dashed" | "dotted" | "double")) => ("border-bottom", kind),
            _ => ("border", "solid"),
        };
        write!(css, "{property}:{}px {kind} {};", super::round(c.border * 96. / body.dpi), colour(c.stroke))?;
    }
    if c.radius > 0. {
        write!(css, "border-radius:{}em;", em(c.radius))?;
    } else {
        css.push_str("border-radius:0;");
    }
    let top = em(c.top);
    let bottom = em(c.bottom);
    write!(css, "padding:{top}em {}em", em(c.pad))?;
    if top.0 != bottom.0 {
        write!(css, " {bottom}em")?
    }
    css.push(';');
    if c.min_width > 0. {
        let min = em(c.min_width);
        write!(css, "min-width:{min}em;min-width:min({min}em,100%);box-sizing:border-box;text-align:center;")?;
    }
    if let Some(name) = v["fontFamily"].as_str().filter(|s| !s.is_empty()) {
        write!(css, "font-family:\"{}\",sans-serif;", super::super::assets::family(name))?;
    }
    if !v["fontSize"].is_null() {
        write!(css, "font-size:{}em;", super::round(c.size / body.text.size))?;
    }
    if !v["color"].is_null() {
        write!(css, "color:{};", colour(Color::read(&v["color"], body.text.color)))?;
    }
    if v["bold"] == true {
        css.push_str("font-weight:bold;")
    }
    if v["italic"] == true {
        css.push_str("font-style:italic;")
    }
    Ok(())
}
