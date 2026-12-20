use super::{Serialize, flat, prefix};
use indexmap::IndexMap;

/// How a conversion affects the author's material, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// An authored feature cannot be represented.
    Loss,
    /// The feature is approximated or needs review.
    Warning,
    /// A choice made by the converter.
    Info,
}

/// An aggregated conversion finding with representative text.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// Stable untranslated reason.
    pub id: String,
    /// Most severe occurrence.
    pub severity: Severity,
    /// Operator-facing description.
    pub message: String,
    /// Number of affected occurrences.
    pub count: usize,
    /// First five distinct examples.
    pub examples: Vec<String>,
}

#[derive(Default, Debug, Clone)]
pub(super) struct Reporter {
    pub by_id: IndexMap<String, Finding>,
}
impl Reporter {
    pub fn add(&mut self, id: &str, severity: Severity, message: &str, example: Option<&str>) {
        self.count(id, severity, message, example, 1);
    }
    pub fn count(&mut self, id: &str, severity: Severity, message: &str, example: Option<&str>, n: usize) {
        let f = if let Some(row) = self.by_id.get_mut(id) {
            row
        } else {
            self.by_id.entry(id.to_owned()).or_insert_with(|| Finding {
                id: id.into(),
                severity,
                message: message.to_owned(),
                count: 0,
                examples: Vec::new(),
            })
        };
        f.severity = f.severity.min(severity);
        f.count = f.count.saturating_add(n);
        if f.examples.len() < 5
            && let Some(s) = example
        {
            let s = flat(s);
            let short = prefix(&s, 80);
            if !short.is_empty() && !f.examples.iter().any(|e| e == short) {
                f.examples.push(short.to_owned());
            }
        }
    }
    pub fn finish(self, styles: Vec<super::StyleMapping>, mut counts: super::Counts) -> super::Report {
        let mut findings: Vec<_> = self.by_id.into_values().collect();
        findings.sort_by_cached_key(|f| (f.severity, f.id.to_ascii_lowercase()));
        for f in &findings {
            match f.severity {
                Severity::Info => counts.info += 1,
                Severity::Warning => counts.warnings += 1,
                Severity::Loss => counts.losses += 1,
            }
        }
        let verdict = if counts.losses > 0 {
            super::Verdict::Lossy
        } else if counts.warnings > 0 {
            super::Verdict::Approximate
        } else {
            super::Verdict::Faithful
        };
        super::Report { findings, styles, counts, verdict }
    }
    pub fn sorted(&self) -> Vec<&Finding> {
        let mut rows: Vec<_> = self.by_id.values().collect();
        rows.sort_by_cached_key(|f| (f.severity, f.id.to_ascii_lowercase()));
        rows
    }
}
