//! Pre-conversion structure, editorial warnings and recoverable tracking.
//! Reports are for the author. Samples may include text marked hidden
//! in the input. Hidden text is excluded from the visible import.
mod paragraphs;
mod tracking;
pub use tracking::{StyleTarget, StyleTracking, Tracking};

use super::{
    Block, CancellationToken, Error, ImportOptions, Item, Paragraph, Result, Value, WordDocument,
    contents::extension,
    targets::{Role, Targets},
};
use crate::Severity;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Structural state of a Word manuscript before conversion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QualityVerdict {
    /// The text is consistently styled.
    Clean,
    /// Formatting or numbering calls for editorial review.
    Mixed,
    /// No text paragraph uses a distinguishing style.
    Plain,
}
impl QualityVerdict {
    /// Stable spelling in the CLI report.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Mixed => "mixed",
            Self::Plain => "plain",
        }
    }
}

/// One style's use in the Word story.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StyleUse {
    /// Name in the style sheet, or its ID when unnamed.
    pub name: String,
    /// Number of occurrences.
    pub count: usize,
    /// First non-empty text sample.
    pub sample: String,
}

/// One category of findings, in editorial review order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Finding {
    /// Public Word analysis identifier, for example `typedNumbering`.
    pub id: &'static str,
    /// Significance to the import.
    pub severity: Severity,
    /// Occurrences, including those without a text sample.
    pub count: usize,
    /// Up to three distinct samples.
    pub examples: Vec<String>,
}

/// Inspection results independent of the requested chapter split.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QualityReport {
    /// Summary of formatting consistency.
    pub verdict: QualityVerdict,
    /// Non-empty text paragraphs outside tables and notes.
    pub paragraphs: usize,
    /// Paragraphs whose style is distinct from ordinary body text.
    pub styled: usize,
    /// Body paragraph styles, including paragraphs containing only pictures.
    pub paragraph_styles: Vec<StyleUse>,
    /// Character styles in the story, including table cells.
    pub character_styles: Vec<StyleUse>,
    /// Number of picture placements.
    pub pictures: usize,
    /// Number of tables in the body and text boxes.
    pub tables: usize,
    /// Number of note references.
    pub footnotes: usize,
    /// Ordered, aggregated findings.
    pub findings: Vec<Finding>,
}

impl QualityReport {
    /// Serialize only this report using the `analyzeDocx` field names.
    pub fn to_value(&self) -> Value {
        let styles = |list: &[StyleUse]| {
            list.iter().map(|s| json!({"name":s.name,"count":s.count,"sample":s.sample})).collect::<Vec<_>>()
        };
        let findings = self
            .findings
            .iter()
            .map(|f| {
                json!({"id":f.id,"severity":if f.severity==Severity::Warning{"warn"}else{"info"},
            "count":f.count,"examples":f.examples})
            })
            .collect::<Vec<_>>();
        json!({"verdict":self.verdict.as_str(),"paragraphs":self.paragraphs,"styled":self.styled,
            "paragraphStyles":styles(&self.paragraph_styles),"characterStyles":styles(&self.character_styles),
            "pictures":self.pictures,"tables":self.tables,"footnotes":self.footnotes,"findings":findings})
    }
}

/// Results of one walk through a parsed manuscript.
#[derive(Clone, Debug, PartialEq)]
pub struct Inspection {
    /// Quality of the original manuscript.
    pub report: QualityReport,
    /// Character spacing resolved against the target design.
    pub tracking: Tracking,
}

#[derive(Default)]
struct Styles<'a>(BTreeMap<&'a str, (usize, String)>);
impl<'a> Styles<'a> {
    fn record(&mut self, name: &'a str, text: &str) {
        let x = self.0.entry(name).or_default();
        x.0 += 1;
        if x.1.is_empty() {
            x.1 = paragraphs::sample(text);
        }
    }

    fn sorted(self) -> Vec<StyleUse> {
        let mut styles = self
            .0
            .into_iter()
            .map(|(name, (count, sample))| StyleUse { name: name.into(), count, sample })
            .collect::<Vec<_>>();
        // Never consult the machine's current locale.
        styles.sort_by_cached_key(|s| {
            (
                std::cmp::Reverse(s.count),
                s.name.nfd().filter(|&c| !is_combining_mark(c)).flat_map(char::to_lowercase).collect::<String>(),
            )
        });
        styles
    }
}

#[derive(Default)]
struct Walk<'a> {
    paragraphs: usize,
    styled: usize,
    pictures: usize,
    tables: usize,
    footnotes: usize,
    paras: Styles<'a>,
    chars: Styles<'a>,
    used: tracking::Uses<'a>,
    unsupported: BTreeSet<&'a str>,
    found: BTreeMap<&'static str, Finding>,
}
impl<'a> Walk<'a> {
    fn note(&mut self, id: &'static str, n: usize, ex: &str) {
        if n == 0 {
            return;
        }
        let f = self.found.entry(id).or_insert_with(|| Finding {
            id,
            severity: match id {
                "allNormal"
                | "manualHeadings"
                | "directFormatting"
                | "typedNumbering"
                | "trackedChanges"
                | "unsupportedPictures"
                | "emptyParagraphs" => Severity::Warning,
                _ => Severity::Info,
            },
            count: 0,
            examples: vec![],
        });
        f.count += n;
        if !ex.is_empty() && f.examples.len() < 3 && !f.examples.iter().any(|e| e == ex) {
            f.examples.push(ex.to_owned());
        }
    }

    fn visit(
        &mut self,
        doc: &'a WordDocument,
        rules: &Targets<'_>,
        blocks: &'a [Block],
        body: bool,
        cancel: &CancellationToken,
    ) -> Result<()> {
        for block in blocks {
            cancel.check()?;
            let p = match block {
                Block::Table(t) => {
                    self.tables += usize::from(body);
                    for c in t.rows.iter().flatten() {
                        self.visit(doc, rules, &c.paragraphs, false, cancel)?;
                    }
                    continue;
                }
                Block::Text(p) => p,
            };
            let id = if p.style.is_empty() { &doc.default_style } else { &p.style };
            self.used.record(id);
            if body {
                self.body(doc, rules, p, id);
            }
            for item in &p.items {
                match item {
                    Item::Text(t, f) | Item::Hidden(t, f) if !f.style.is_empty() && !t.trim().is_empty() => {
                        let name = doc.styles.get(&f.style).map_or(&f.style, |s| &s.name);
                        self.chars.record(name, t);
                    }
                    Item::Picture(i) => {
                        self.pictures += 1;
                        let path = &doc.pictures[*i].path;
                        if extension(path) == "bin" {
                            let name = path.rsplit('/').next().unwrap_or(path);
                            if self.unsupported.insert(name) {
                                self.note("unsupportedPictures", 1, name);
                            }
                        }
                    }
                    Item::Equation(tex, _) => self.note("equations", 1, &paragraphs::sample(tex)),
                    Item::Note(_) => self.footnotes += 1,
                    _ => {}
                }
            }
            for item in &p.items {
                if let Item::Box(inner) = item {
                    self.visit(doc, rules, inner, body, cancel)?;
                }
            }
        }
        Ok(())
    }

    fn finish(mut self, doc: &WordDocument) -> QualityReport {
        self.note("trackedChanges", doc.revisions, "");
        self.note("comments", doc.comment_count, "");
        let verdict = if self.paragraphs > 0 && self.styled == 0 {
            self.note("allNormal", self.paragraphs, "");
            QualityVerdict::Plain
        } else if self.found.contains_key("manualHeadings")
            || self.found.contains_key("typedNumbering")
            || self.found.get("directFormatting").is_some_and(|f| f.count > (self.paragraphs / 10).max(1))
        {
            QualityVerdict::Mixed
        } else {
            QualityVerdict::Clean
        };
        let order = [
            "allNormal",
            "manualHeadings",
            "directFormatting",
            "typedNumbering",
            "trackedChanges",
            "unsupportedPictures",
            "emptyParagraphs",
            "lineBreaks",
            "pageBreaks",
            "spacing",
            "textBoxes",
            "equations",
            "hiddenText",
            "comments",
        ];
        QualityReport {
            verdict,
            paragraphs: self.paragraphs,
            styled: self.styled,
            paragraph_styles: self.paras.sorted(),
            character_styles: self.chars.sorted(),
            pictures: self.pictures,
            tables: self.tables,
            footnotes: self.footnotes,
            findings: order.into_iter().filter_map(|id| self.found.remove(id)).collect(),
        }
    }
}
impl WordDocument {
    /// Inspect the source and resolve style tracking without composing a page.
    pub fn inspect(&self, options: &ImportOptions) -> Result<Inspection> {
        self.inspect_with(options, &CancellationToken::new())
    }

    /// Inspect under the same template, target rules and cancellation policy as import.
    pub fn inspect_with(&self, options: &ImportOptions, cancel: &CancellationToken) -> Result<Inspection> {
        cancel.check()?;
        let rules = self.targets(options)?;
        let mut walk = Walk::default();
        walk.visit(self, &rules, &self.blocks, true, cancel)?;
        let tracking = std::mem::take(&mut walk.used).resolve(self, &rules, &options.config, cancel)?;
        let report = walk.finish(self);
        cancel.check()?;
        Ok(Inspection { report, tracking })
    }
}
