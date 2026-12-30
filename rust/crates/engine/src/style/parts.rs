//! Style resolution for the content between a part's fences.
use super::{Insets, Styles, array, pixels};
use crate::Result;
use serde_json::Value;
use std::sync::Arc;

// General settings and level settings use different names in the
// published schema. Separators inherit until a level overrides them.
fn level_key(key: &str) -> Option<&str> {
    Some(match key {
        "bulletFontSize" | "numberFontSize" => "fontSize",
        "bulletVerticalOffset" | "numberVerticalOffset" => "verticalOffset",
        "fontFamily"
        | "fontWeight"
        | "color"
        | "italic"
        | "bulletChar"
        | "indent"
        | "numberFormat"
        | "prefix"
        | "separator"
        | "separatorFontFamily"
        | "separatorFontWeight"
        | "separatorItalic"
        | "separatorColor"
        | "separatorGap" => key,
        _ => return None,
    })
}

const DEPENDENTS: [(&str, &str); 4] = [
    ("fontFamily", "separatorFontFamily"),
    ("fontWeight", "separatorFontWeight"),
    ("italic", "separatorItalic"),
    ("color", "separatorColor"),
];

fn same(a: &Value, b: &Value) -> bool {
    if !a["hex"].is_null() { a["hex"] == b["hex"] } else { a == b }
}

fn set(target: &mut Value, key: &str, v: &Value, ordered: bool) {
    if ordered
        && let Some((_, dep)) = DEPENDENTS.iter().find(|(k, _)| *k == key)
        && same(&target[*dep], &target[key])
    {
        target[*dep] = v.clone();
    }
    target[key] = v.clone();
}

fn apply(list: &mut Value, settings: &Value, ordered: bool) {
    let Some(fields) = settings.as_object() else { return };
    // Parent properties precede dependent properties irrespective of
    // JSON key order. Explicit level values always win.
    for dependent in [false, true] {
        for (key, value) in fields {
            if key == "levels" || key.starts_with("separator") != dependent {
                continue;
            }
            if let Some(level) = level_key(key) {
                let old = list[key].clone();
                let parent = DEPENDENTS.iter().find(|(_, d)| *d == key).map(|p| p.0);
                if let Some(levels) = list["levels"].as_array_mut() {
                    for l in levels {
                        if same(&l[level], &old) || parent.is_some_and(|k| same(&l[level], &l[k])) {
                            set(l, level, value, ordered);
                        }
                    }
                }
            }
            set(list, key, value, ordered);
        }
    }
    for local in array(&settings["levels"]) {
        let Some(level) =
            list["levels"].as_array_mut().and_then(|levels| levels.iter_mut().find(|l| l["level"] == local["level"]))
        else {
            continue;
        };
        if let Some(values) = local.as_object() {
            for dependent in [false, true] {
                for (key, value) in values {
                    if key.starts_with("separator") == dependent
                        && (level_key(key).is_some_and(|k| k == key)
                            || matches!(key.as_str(), "fontSize" | "verticalOffset"))
                    {
                        set(level, key, value, ordered);
                    }
                }
            }
        }
    }
}

impl Styles {
    /// Whether the lists of both have the same settings.
    pub(crate) fn same_lists(&self, other: &(Arc<Value>, Option<Arc<[Value; 2]>>)) -> bool {
        Arc::ptr_eq(&self.settings, &other.0)
            && match (&self.part_lists, &other.1) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }

    /// What [Self::same_lists] compares.
    pub(crate) fn list_source(&self) -> (Arc<Value>, Option<Arc<[Value; 2]>>) {
        (self.settings.clone(), self.part_lists.clone())
    }

    pub(crate) fn list(&self, ordered: bool) -> &Value {
        match &self.part_lists {
            Some(pair) => &pair[usize::from(ordered)],
            None => &self.settings[if ordered { "orderedLists" } else { "unorderedLists" }],
        }
    }

    pub(crate) fn part_body(&self) -> Result<Self> {
        let mut local = self.clone();
        let part = &self.settings["parts"];
        let m = &part["margins"];
        let dpi = self.page.dpi;
        let rejected = self.page.rejected_margins(m);
        let px = |name: &str| {
            let from = if rejected(name) { &self.settings["page"]["margins"] } else { m };
            pixels(&from[name], dpi, dpi * 8. / 72.)
        };
        let page = &mut local.page;
        page.margins = Insets { top: px("top")?, right: px("right")?, bottom: px("bottom")?, left: px("left")? };
        page.mirror = m["mirror"] == true;
        page.columns = 1;
        page.side = None;
        page.balance = false;
        page.flow = true;
        page.validate()?;
        local.restyle(&part["bodyStyle"])?;
        Ok(local)
    }

    /// Set the text of a part or a section. Everything `v` names stands
    /// over the body, its quotations and its lists. Headings, captions,
    /// notes and listings keep the type of the document.
    fn restyle(&mut self, v: &Value) -> Result<()> {
        let mut body = self.body.overlay(v, &self.page)?;
        let base = &self.settings["bodyText"];
        let indent = super::dim(&base["firstLineIndent"], self.page.dpi, body.text.size, body.first_indent);
        if base["hangingIndent"] == true {
            body.indent = indent;
        } else {
            body.first_indent = indent;
        }
        if v["textAlign"].is_string() {
            body.local_breaks(base, &Value::Null, &self.locale);
        }
        self.quote = Arc::new(super::quotation(&body, base, self.page.dpi));
        let mut bullets = self.list(false).clone();
        let mut numbers = self.list(true).clone();
        apply(&mut bullets, &serde_json::json!({"color":v["bulletColor"]}), false);
        apply(
            &mut numbers,
            &serde_json::json!({"color":v["numberColor"],"fontWeight":self.body.text.bold_weight}),
            true,
        );
        apply(&mut bullets, &v["unorderedLists"], false);
        apply(&mut numbers, &v["orderedLists"], true);
        self.body = Arc::new(body);
        self.part_lists = Some(Arc::new([bullets, numbers]));
        Ok(())
    }

    fn turn(&mut self, writing: crate::style::WritingMode) {
        if writing == self.page.writing {
            return;
        }
        let turn = |p: &mut Arc<crate::ParagraphStyle>| Arc::make_mut(p).writing = writing;
        [&mut self.body, &mut self.quote, &mut self.note, &mut self.code].into_iter().for_each(turn);
        self.headings.iter_mut().for_each(turn);
        self.named.values_mut().for_each(turn);
        self.named_headings.values_mut().flatten().for_each(turn);
    }

    /// The same styles for text that runs in another direction, in a frame of
    /// its own writing mode.
    pub(crate) fn turned(&self, writing: crate::style::WritingMode) -> Self {
        let mut local = self.clone();
        local.turn(writing);
        local.page.writing = writing;
        local
    }

    /// The same text on the sheets of `other`.
    pub(crate) fn on(&self, other: &Self) -> Self {
        let mut local = self.clone();
        local.turn(other.page.writing);
        local.page = other.page.clone();
        local
    }

    pub(crate) fn section_margin_notices(&self, config: &Value) -> Vec<crate::config::SettingNotice> {
        let mut notices = vec![];
        let label = |v: &Value| match v["value"].as_f64().or_else(|| v.as_f64()) {
            Some(n) => format!("{n}{}", v["unit"].as_str().unwrap_or("px")),
            None => v.to_string(),
        };
        let mut check = |section: &Value, index: Option<usize>| {
            let Some(margins) = section["margins"].as_object() else { return };
            let rejected = self.page.rejected_margins(&section["margins"]);
            for (key, value) in margins.iter().filter(|(k, v)| !v.is_null() && rejected(k)) {
                notices.push(crate::config::SettingNotice::new(
                    "unknownConfigValue",
                    match index {
                        Some(i) => format!("headingStyles[{i}].margins.{key}"),
                        None => format!("parts.margins.{key}"),
                    },
                    label(value),
                    label(&self.settings["page"]["margins"][key]),
                ));
            }
        };
        if config["parts"]["margins"].is_object() {
            check(&self.settings["parts"], None);
        }
        for (i, section) in array(&self.settings["headingStyles"]).iter().enumerate() {
            check(section, Some(i));
        }
        notices
    }

    /// The sheets and the text of a section, from the heading style that
    /// opens it. Either is `None` when the style leaves it alone.
    pub(crate) fn section(&self, index: usize) -> Result<Section> {
        let style = &self.settings["headingStyles"][index];
        let mut section = Section::default();
        if style["margins"].is_object() || style["layout"].is_object() {
            let mut full = serde_json::json!({
                "page": self.settings["page"], "headings": self.settings["headings"],
                "direction": self.settings["direction"], "layout": self.settings["layout"],
            });
            if let Some(margins) = style["margins"].as_object() {
                let rejected = self.page.rejected_margins(&style["margins"]);
                for (side, value) in margins.iter().filter(|(key, v)| !v.is_null() && !rejected(key)) {
                    full["page"]["margins"][side] = value.clone();
                }
            }
            if let Some(own) = style["layout"].as_object() {
                // A section starts from the factory columns. It takes the
                // count, the writing mode and the rule of the document.
                let mut layout = super::defaults()["layout"].clone();
                let old = &self.settings["layout"];
                for key in ["columnCount", "writingMode", "columnRule", "flowColumns"] {
                    layout[key] = old[key].clone();
                }
                for (key, value) in own.iter().filter(|(_, v)| !v.is_null()) {
                    if key == "columnRule" {
                        for (field, value) in value.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null()) {
                            layout[key][field] = value.clone();
                        }
                    } else {
                        layout[key] = value.clone();
                    }
                }
                full["layout"] = layout;
            }
            let mut local = self.clone();
            let page = crate::PageStyle::read(&full)?;
            local.turn(page.writing);
            local.page = crate::PageStyle { numbering: self.page.numbering.clone(), before: self.page.before, ..page };
            section.sheet = Some(local);
        }
        if style["bodyStyle"].is_object() {
            let mut v = style["bodyStyle"].clone();
            for (key, group, source) in [
                ("fontFamily", "bodyText", "fontFamily"),
                ("fontSize", "bodyText", "fontSize"),
                ("lineHeight", "bodyText", "lineHeight"),
                ("color", "bodyText", "color"),
                ("textAlign", "bodyText", "textAlign"),
                ("bulletColor", "unorderedLists", "color"),
                ("numberColor", "orderedLists", "color"),
            ] {
                if v[key].is_null() {
                    v[key] = self.settings[group][source].clone();
                }
            }
            match v["textAlign"].as_str() {
                Some("start") => v["textAlign"] = "left".into(),
                Some("end") => v["textAlign"] = "right".into(),
                _ => (),
            }
            let mut local = section.sheet.as_ref().unwrap_or(self).clone();
            local.restyle(&v)?;
            section.text = Some(local);
        }
        Ok(section)
    }
}

/// The settings a heading style gives the pages and the text under it.
#[derive(Default)]
pub(crate) struct Section {
    pub sheet: Option<Styles>,
    pub text: Option<Styles>,
}
