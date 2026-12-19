//! Counters and destinations are resolved in logical order before line
//! measurement. Page labels are supplied by the previous pass.
use crate::{Block, BlockId, BlockKind, Diagnostic, Document, Inline, ParsedChapter, Styles, markup::Text};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(super) fn number(n: i64, format: &str) -> String {
    match format {
        "roman" | "lower-roman" | "roman-lower" | "roman-upper" | "upper-roman" | "Roman"
            if (1..=3999).contains(&n) =>
        {
            let mut s = String::new();
            let mut rest = n;
            for (unit, letter) in [
                (1000, "M"),
                (900, "CM"),
                (500, "D"),
                (400, "CD"),
                (100, "C"),
                (90, "XC"),
                (50, "L"),
                (40, "XL"),
                (10, "X"),
                (9, "IX"),
                (5, "V"),
                (4, "IV"),
                (1, "I"),
            ] {
                while rest >= unit {
                    rest -= unit;
                    s.push_str(letter)
                }
            }
            if matches!(format, "roman-upper" | "upper-roman" | "Roman") { s } else { s.to_ascii_lowercase() }
        }
        "alpha" | "lower-alpha" | "upper-alpha" | "alpha-upper" | "alpha-lower" if n > 0 => {
            let mut s = Vec::new();
            let mut rest = n;
            while rest > 0 {
                rest -= 1;
                s.push((b'a' + (rest % 26) as u8) as char);
                rest /= 26;
            }
            let word: String = s.into_iter().rev().collect();
            if format.contains("upper") { word.to_ascii_uppercase() } else { word }
        }
        "arabic-indic" | "arab" => {
            n.to_string().chars().map(|c| c.to_digit(10).and_then(|d| char::from_u32(0x660 + d)).unwrap_or(c)).collect()
        }
        _ => n.to_string(),
    }
}
fn fill(template: &str, counters: &[u32; 6], n: u32) -> String {
    let mut result = template.replace("{n}", &n.to_string());
    for (i, c) in counters.iter().enumerate() {
        let x = (i + 1).to_string();
        let value = c.to_string();
        result = result.replace(&format!("{{{x}}}"), &value).replace(&format!("{{h{x}}}"), &value)
    }
    result
}
fn heading_anchor(title: &str) -> String {
    title
        .to_lowercase()
        .split_whitespace()
        .map(|word| word.chars().filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_')).collect::<String>())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
pub(super) type Labels = BTreeMap<BlockId, Arc<str>>;

#[derive(Default)]
pub(super) struct Outline {
    pub anchors: BTreeMap<Arc<str>, BlockId>,
    pub prefixes: BTreeMap<BlockId, String>,
    pub headings: Vec<(BlockId, u8, Arc<str>)>,
    pub notes: BTreeMap<(usize, Arc<str>), BlockId>,
    pub note_numbers: BTreeMap<(usize, Arc<str>), usize>,
    pub resources: BTreeMap<Arc<str>, String>,
    pub explicit: BTreeSet<Arc<str>>,
    pub index: BTreeMap<Arc<str>, Vec<BlockId>>,
    pub dependent: bool,
    pub diagnostics: Vec<Diagnostic>,
}
impl Outline {
    pub fn build(doc: &Document, chapters: &[Arc<ParsedChapter>], styles: &Styles) -> Self {
        let mut out = Self::default();
        let mut counters = [0u32; 6];
        let mut resources: BTreeMap<String, u32> = BTreeMap::new();
        let mut next_note = 0;
        for (c, chapter) in chapters.iter().enumerate() {
            if styles.settings["footnotes"]["numbering"] != "book" {
                next_note = 0
            }
            for (index, b) in chapter.blocks().enumerate() {
                let id = BlockId { chapter: c, index };
                if let Some(key) = b.attrs.get("id").filter(|s| !s.is_empty())
                    && out.anchors.insert(key.as_str().into(), id).is_some()
                {
                    out.diagnostics.push(
                        Diagnostic::warning("duplicate-anchor", format!("duplicate anchor {key}"))
                            .at(chapter.range(index).unwrap()),
                    );
                }
                if let Some(key) = &b.footnote {
                    out.notes.insert((c, key.clone()), id);
                }
                for a in b.annotations.iter() {
                    match a.name.as_ref() {
                        "anchor" => {
                            let key = a.attrs.get("id").map_or(a.label.as_ref(), String::as_str);
                            out.anchors.insert(key.into(), id);
                        }
                        "index" => out.index.entry(a.label.clone()).or_default().push(id),
                        _ => (),
                    }
                }
                match &b.kind {
                    BlockKind::Heading(level) => {
                        let k = usize::from(level.saturating_sub(1)).min(5);
                        counters[k] += 1;
                        counters[k + 1..].fill(0);
                        if k == 0 {
                            resources.clear()
                        }
                        let levels = &styles.settings["headings"]["levels"];
                        if let Some(v) = levels.as_array().and_then(|a| a.iter().find(|v| v["level"] == *level))
                            && let Some(s) = v["numberingTemplate"].as_str().filter(|s| !s.is_empty())
                        {
                            out.prefixes.insert(
                                id,
                                fill(s, &counters, counters[k]) + v["numberSeparator"].as_str().unwrap_or(" "),
                            );
                        }
                        let title = b.text.value.clone();
                        let key = heading_anchor(&title);
                        if !key.is_empty() {
                            out.anchors.entry(key.into()).or_insert(id);
                        }
                        out.headings.push((id, *level, title));
                    }
                    BlockKind::Resource(key) => {
                        out.explicit.insert(key.clone());
                        out.anchors.insert(key.clone(), id);
                        out.register_resource(key, doc, b.model.as_deref(), &mut resources, &counters);
                    }
                    BlockKind::Directive(name)
                        if matches!(name.as_ref(), "toc" | "index" | "references" | "terms" | "glossary") =>
                    {
                        out.dependent = true
                    }
                    _ => (),
                }
                for span in b.text.spans.iter() {
                    match &span.role {
                        Inline::Reference(key) => {
                            if doc.resource(key).is_some() {
                                out.anchors.entry(key.clone()).or_insert(id);
                                out.register_resource(key, doc, None, &mut resources, &counters);
                            }
                            if is_page(&span.attrs) {
                                out.dependent = true
                            }
                        }
                        Inline::Footnote(key) => {
                            out.note_numbers.entry((c, key.clone())).or_insert_with(|| {
                                next_note += 1;
                                next_note
                            });
                        }
                        _ => (),
                    }
                }
            }
        }
        out
    }

    fn register_resource(
        &mut self,
        key: &Arc<str>,
        doc: &Document,
        model: Option<&Value>,
        counts: &mut BTreeMap<String, u32>,
        headings: &[u32; 6],
    ) {
        if self.resources.contains_key(key) {
            return;
        }
        let Some(resource) = model.or_else(|| doc.resource(key).map(|r| r.metadata())) else { return };
        let group = resource["typeId"].as_str().unwrap_or("figure");
        let kind = doc.config()["resourceTypes"]
            .as_array()
            .and_then(|a| a.iter().find(|v| v["id"] == group))
            .unwrap_or(&Value::Null);
        let count = counts.entry(group.to_owned()).or_default();
        *count += 1;
        let template = kind["numberingTemplate"].as_str().unwrap_or("{n}");
        let mut label = fill(template, headings, *count);
        if headings[0] == 0
            && let Some(n) = label.strip_prefix("0.")
        {
            label = n.to_string()
        }
        let name = kind["captionPrefix"].as_str().or_else(|| kind["name"].as_str()).unwrap_or(group);
        let display = if group == "unnumbered" { String::new() } else { format!("{name}\u{a0}{label}") };
        self.resources.insert(key.clone(), display);
    }

    pub fn text(&self, id: BlockId, b: &Block, labels: &Labels, diagnostics: &mut Vec<Diagnostic>) -> Text {
        let prefix = self.prefixes.get(&id).map_or("", String::as_str);
        let mut changes = BTreeMap::new();
        for (i, span) in b.text.spans.iter().enumerate() {
            match &span.role {
                Inline::Reference(key) => {
                    let target = self.anchors.get(key.as_ref().trim_start_matches('#'));
                    let label = if is_page(&span.attrs) {
                        target.map(|k| labels.get(k).map_or_else(|| "?".to_string(), ToString::to_string))
                    } else if let Some(s) = self.resources.get(key) {
                        Some(s.clone())
                    } else if let Some(k) = target {
                        self.prefixes
                            .get(k)
                            .map(|s| s.trim().to_owned())
                            .or_else(|| self.headings.iter().find(|(t, _, _)| t == k).map(|h| h.2.to_string()))
                            .or_else(|| Some(key.to_string()))
                    } else {
                        None
                    };
                    let value = label.unwrap_or_else(|| {
                        diagnostics
                            .push(Diagnostic::warning("unresolved-reference", format!("unresolved reference {key}")));
                        format!("[{key}]")
                    });
                    changes.insert(i, value);
                }
                Inline::Footnote(key) => {
                    let k = (id.chapter, key.clone());
                    let label = self.note_numbers.get(&k).map_or_else(|| "?".to_string(), ToString::to_string);
                    if !self.notes.contains_key(&k) {
                        diagnostics.push(Diagnostic::warning("unresolved-note", format!("undefined note {key}")))
                    }
                    changes.insert(i, label);
                }
                Inline::Math(tex) => {
                    changes.insert(i, tex.to_string());
                }
                Inline::Citation(c) => {
                    changes.insert(i, c.to_string());
                }
                _ => (),
            }
        }
        b.text.expanded(prefix, &changes)
    }
    pub fn generated(&self, which: &str, labels: &Labels) -> String {
        let label = |id: &BlockId| labels.get(id).map_or("?", AsRef::as_ref);
        match which {
            "toc" => self
                .headings
                .iter()
                .map(|(id, level, title)| {
                    format!(
                        "{}{}{}   {}",
                        "\u{2003}".repeat(level.saturating_sub(1) as usize),
                        self.prefixes.get(id).map_or("", String::as_str),
                        title,
                        label(id)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
            "index" => self
                .index
                .iter()
                .map(|(name, ids)| {
                    let mut pages: Vec<_> = ids.iter().map(label).collect();
                    pages.dedup();
                    format!("{name}   {}", pages.join(", "))
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        }
    }
}

fn is_page(attrs: &crate::markup::Attributes) -> bool {
    ["kind", "type", "show", "format", "style", "mode"].iter().any(|key| attrs.get(*key).is_some_and(|s| s == "page"))
}
