//! Content in configuration rather than in the Markdown source (#849).
mod rule;
pub use rule::{ContentRule, DesignTextVerdict, design_text_literal};
use serde_json::Value;
use std::fmt;
use std::sync::{Arc, OnceLock};

const FIELDS: [&str; 4] = ["title", "subtitle", "author", "publisher"];

/// All flagged design elements belonging to one authored setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentInConfig {
    /// Path of the heading level, style, template or independent design slot.
    pub path: String,
    /// Explicit style or template identifier, if present.
    pub owner_id: Option<String>,
    /// First 20 flagged element paths in configuration review order.
    pub elements: Vec<String>,
    /// All flagged texts, including those omitted from the path sample.
    pub count: usize,
    /// Total letters and numbers after allowed phrases have been removed.
    pub chars: usize,
    /// Up to 40 Unicode scalar values of the first flagged literal.
    pub value: String,
}

impl ContentInConfig {
    /// Build a single 1.x exchange record. Native callers can borrow
    /// the structured finding directly without allocating JSON.
    pub fn exchange(&self) -> Value {
        let mut record = serde_json::json!({
            "kind":"contentInConfig", "path":self.path, "value":self.value,
            "used":"", "count":self.count, "chars":self.chars, "elements":self.elements,
        });
        if let Some(id) = &self.owner_id {
            record["ownerId"] = serde_json::json!(id);
        }
        record
    }
}

impl fmt::Display for ContentInConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.path)?;
        if let Some(id) = self.owner_id.as_deref().filter(|s| !s.is_empty()) {
            write!(f, " ({id})")?;
        }
        let what = if self.count == 1 { "design text holds" } else { "design texts hold" };
        write!(
            f,
            ": {} {what} {} characters of content (\"{}\") — move the text into the Markdown and keep only placeholders in the design",
            self.count, self.chars, self.value
        )
    }
}

fn sample(mut text: String) -> String {
    if text.chars().nth(40).is_some() {
        let end = text.char_indices().nth(39).unwrap().0;
        text.truncate(text[..end].trim_end().len());
        text.push('…');
    }
    text
}

struct Collector<'a> {
    settings: &'a Value,
    metadata: [&'a Value; 4],
    rule: OnceLock<ContentRule>,
    warnings: Vec<ContentInConfig>,
}

fn at<'a>(item: &'a Value, path: &str) -> &'a Value {
    if path.is_empty() { item } else { path.split('.').fold(item, |v, key| &v[key]) }
}

impl Collector<'_> {
    fn group(&mut self, root: &Value, path: &str, id: Option<&str>, slots: &[&str]) {
        let mut group = None;
        for &slot in slots {
            let Some(elements) = at(root, slot)["elements"].as_array() else { continue };
            for (index, el) in elements.iter().enumerate() {
                let Some(content) = el["content"].as_str().filter(|_| el["kind"] == "text") else { continue };
                let rule = self.rule.get_or_init(|| ContentRule::from_fields(self.settings, self.metadata));
                let verdict = rule.evaluate(content);
                if !verdict.content {
                    continue;
                }
                let warning = group.get_or_insert_with(|| ContentInConfig {
                    path: path.into(),
                    owner_id: id.map(str::to_owned),
                    elements: Vec::new(),
                    count: 0,
                    chars: 0,
                    value: sample(verdict.literal),
                });
                warning.chars += verdict.chars;
                warning.count += 1;
                if warning.elements.len() < 20 {
                    let sep = if slot.is_empty() { "" } else { "." };
                    warning.elements.push(format!("{path}{sep}{slot}.elements[{index}]"));
                }
            }
        }
        self.warnings.extend(group);
    }

    fn design(&mut self, settings: &Value, prefix: &str) {
        if !settings.is_object() {
            return;
        }
        let independent = |out: &mut Self, name| {
            let slot = at(settings, name);
            if slot["elements"].is_array() {
                out.group(slot, &format!("{prefix}{name}"), None, &[""]);
            }
        };
        let indexed = |out: &mut Self, name, slots: &[&str]| {
            for (i, owner) in at(settings, name).as_array().into_iter().flatten().enumerate() {
                let id = (name != "headings.levels").then(|| owner["id"].as_str()).flatten();
                out.group(owner, &format!("{prefix}{name}[{i}]"), id, slots);
            }
        };
        independent(self, "header");
        independent(self, "footer");
        indexed(self, "headings.levels", &["advancedDesign.slot"]);
        indexed(self, "headingStyles", &["advancedDesign.slot", "header", "footer"]);
        indexed(
            self,
            "pageTemplates",
            &[
                "decoration",
                "header",
                "footer",
                "variants.recto.decoration",
                "variants.recto.header",
                "variants.recto.footer",
                "variants.verso.decoration",
                "variants.verso.header",
                "variants.verso.footer",
            ],
        );
        independent(self, "parts.design");
        independent(self, "parts.versoDesign");
        independent(self, "toc.parts.design");
        indexed(self, "calloutStyles", &["design.slot"]);
    }
}

/// Check the authored designs in a configuration, including viewer overrides.
/// Supply the effective metadata as an object, or `Value::Null` when absent.
/// Does not require fonts, a layout session or a rendered page.
pub fn content_in_config(settings: &Value, metadata: &Value) -> Vec<ContentInConfig> {
    collect(settings, FIELDS.map(|key| &metadata[key])).0
}

fn collect(settings: &Value, metadata: [&Value; 4]) -> (Vec<ContentInConfig>, bool) {
    if settings["checks"]["contentInConfig"]["enabled"] == false {
        return (Vec::new(), false);
    }
    let mut out = Collector { settings, metadata, rule: OnceLock::new(), warnings: Vec::new() };
    out.design(settings, "");
    out.design(&settings["htmlViewer"]["overrides"], "htmlViewer.overrides.");
    (out.warnings, out.rule.get().is_some())
}

#[derive(Debug)]
pub(crate) struct ContentReview {
    fields: Option<Box<[Value; 4]>>,
    pub findings: Vec<ContentInConfig>,
}

impl ContentReview {
    pub fn resolve(
        settings: &Value,
        metadata: &Value,
        front: &Value,
        base: &OnceLock<Arc<Self>>,
        previous: Option<&Arc<Self>>,
    ) -> Arc<Self> {
        // The front matter can come with a chapter that does not write it.
        let own = |key| front.get(key).or_else(|| metadata["front"].get(key));
        let fields = FIELDS.map(|key| own(key).unwrap_or(&metadata[key]));
        let make = || {
            let (findings, reads_metadata) = collect(settings, fields);
            let fields = reads_metadata.then(|| Box::new(fields.map(Clone::clone)));
            Arc::new(Self { fields, findings })
        };
        // Most body edits reuse the previous review. A new composition or an
        // undo may instead refer to the first review cached for this preset.
        for review in previous.into_iter().chain(std::iter::once_with(|| base.get_or_init(make))) {
            if review.fields.as_ref().is_none_or(|old| old.each_ref() == fields) {
                return review.clone();
            }
        }
        make()
    }
}
