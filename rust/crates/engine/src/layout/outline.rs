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
pub(super) struct ResourceLabel {
    pub caption: String,
    full: String,
    short: String,
    number: String,
    gap: String,
}
impl ResourceLabel {
    fn reference(&self, attrs: &crate::markup::Attributes) -> String {
        if let Some(text) = attrs.get("text").filter(|s| !s.is_empty()) {
            return text.clone();
        }
        let label = match attrs.get("style").map(String::as_str) {
            Some("number") => return self.number.clone(),
            Some("full") => &self.full,
            _ => &self.short,
        };
        let label = match attrs.get("case").map(String::as_str) {
            Some("upper") => label.to_uppercase(),
            Some("lower") => label.to_lowercase(),
            _ => label.clone(),
        };
        if label.is_empty() {
            return self.number.clone();
        }
        format!("{}{}{}", label, self.gap, self.number)
    }
}
fn note_label(n: usize, cfg: &Value) -> String {
    let format = cfg["numberFormat"].as_str().unwrap_or("decimal");
    let label = if matches!(format, "symbols" | "*") {
        let mut seq: Vec<_> = cfg["symbols"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty())
            .collect();
        if seq.is_empty() {
            seq.extend(["*", "†", "‡", "§", "‖", "¶"]);
        }
        let count = (n - 1) / seq.len() + 1;
        let s = seq[(n - 1) % seq.len()];
        if count.saturating_mul(s.len()) <= 1024 { s.repeat(count) } else { n.to_string() }
    } else {
        number(n as i64, format)
    };
    match cfg["markerTemplate"].as_str().filter(|v| !v.is_empty() && v.len() <= 1024) {
        Some(t) => t.replace("{n}", &label),
        None => label,
    }
}

pub(super) type Labels = BTreeMap<BlockId, Arc<str>>;

#[derive(Default)]
pub(super) struct Outline {
    pub anchors: BTreeMap<Arc<str>, BlockId>,
    pub prefixes: BTreeMap<BlockId, String>,
    pub headings: Vec<(BlockId, u8, Arc<str>)>,
    pub notes: BTreeMap<(usize, Arc<str>), BlockId>,
    pub note_numbers: BTreeMap<(usize, Arc<str>), String>,
    pub resources: BTreeMap<Arc<str>, ResourceLabel>,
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
            let notes = &styles.settings["footnotes"];
            let continuous = matches!(notes["numbering"].as_str(), Some("document" | "book"));
            if !continuous {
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
                            if !continuous {
                                next_note = 0;
                            }
                            resources.retain(|group, _| {
                                let kind = doc.config()["resourceTypes"]
                                    .as_array()
                                    .and_then(|a| a.iter().find(|t| t["id"] == *group));
                                kind.is_some_and(|t| t["resetOn"].as_str().is_some_and(|v| v != "h1"))
                            })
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
                                note_label(next_note, notes)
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
        let full = kind["name"].as_str().unwrap_or(group);
        let short = kind["shortLabel"].as_str().unwrap_or(full);
        let name = kind["captionPrefix"].as_str().unwrap_or(full);
        let gap = kind["captionStyle"]["labelNumberGap"]
            .as_str()
            .or_else(|| doc.config()["captionStyle"]["labelNumberGap"].as_str())
            .unwrap_or("\u{a0}");
        let caption = if group == "unnumbered" {
            String::new()
        } else if name.is_empty() {
            label.clone()
        } else {
            format!("{name}{gap}{label}")
        };
        self.resources.insert(
            key.clone(),
            ResourceLabel { caption, full: full.into(), short: short.into(), number: label, gap: gap.into() },
        );
    }

    pub fn renumber(&mut self, pages: &[Arc<crate::Page>], styles: &Styles) -> bool {
        if self.note_numbers.is_empty() {
            return false;
        }
        let settings = &styles.settings["footnotes"];
        let Some(mode @ ("page" | "column" | "spread")) = settings["numbering"].as_str() else { return false };
        let mut counts = BTreeMap::<(usize, usize), usize>::new();
        let mut changed = false;
        for page in pages {
            for note in page.notes().filter(|f| f.first_line == 0) {
                let crate::vdt::Role::Note(id) = &note.role else { continue };
                let key = match mode {
                    "spread" => (page.index.div_ceil(2), 0),
                    "page" => (page.index, 0),
                    _ => (page.index, note.column),
                };
                let n = counts.entry(key).or_default();
                *n += 1;
                if let Some(previous) = self.note_numbers.get_mut(&(note.block.chapter, id.clone())) {
                    let value = note_label(*n, settings);
                    if *previous != value {
                        *previous = value;
                        changed = true;
                    }
                }
            }
        }
        changed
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
                        Some(s.reference(&span.attrs))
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
                    let label = self.note_numbers.get(&k).cloned().unwrap_or_else(|| "?".to_string());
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
