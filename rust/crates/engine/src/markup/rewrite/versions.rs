//! The text of every version of a book without marks, for a writer that
//! says itself where each condition holds. A condition on an axis of the
//! book always selects its text; one on `output` or `locale` alone, which no
//! version changes, is read as usual.
use super::{Projection, project};
use crate::markup::conditions::{Outline, Scope};
use serde_json::Value;
use std::ops::Range;

/// Text with the conditions it stands under, in UTF-16 units of a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub range: Range<usize>,
    /// It shows where all of them hold: those of its containers, outermost
    /// first, then its own.
    pub when: Vec<String>,
}

/// What a body says about its versions.
#[derive(Debug, Default)]
pub(crate) struct Versions {
    /// In the order in which they start, with an outer part before those
    /// within it.
    pub parts: Vec<Part>,
    /// The variables with a value, where they are printed.
    pub variables: Vec<(Range<usize>, String)>,
}

/// Whether a book keeps the text of every version without marks.
pub(crate) fn plain(config: &Value) -> bool {
    config["conditions"]["review"] == "plain"
}

/// Read where the text of a body holds. Without a condition or a variable
/// there is nothing to tell.
pub(crate) fn read(body: &str, config: &Value) -> Versions {
    if !super::faults::marked(body) {
        return Versions::default();
    }
    let mut scope = Scope::new(config);
    scope.record = true;
    let Projection { versions, .. } = project(body, config, &scope);
    let mut out = versions.map(|v| *v).unwrap_or_default();
    out.parts.sort_by(|a, b| a.range.start.cmp(&b.range.start).then(b.range.end.cmp(&a.range.end)));
    out
}

impl Scope<'_> {
    /// The condition, if every version keeps its text.
    pub(super) fn open(&self, source: &str) -> Option<String> {
        let own = self.plain && Outline::read(source).axes(self).iter().any(|axis| !self.axes[*axis].is_null());
        own.then(|| source.trim().to_owned())
    }
}

/// The conditions around the line that is read.
#[derive(Default)]
pub(super) struct Terms {
    /// Those of each open container, and for a branch also the ones that a
    /// following `otherwise` excludes.
    frames: Vec<(Vec<String>, Vec<String>)>,
    /// The sections of headings with a condition: level and depth.
    sections: Vec<(usize, usize, String)>,
    /// The branches before the one that may follow.
    last: Vec<String>,
}

impl Terms {
    /// A heading ends the sections of its level and below.
    pub fn heading(&mut self, level: usize) {
        let depth = self.frames.len();
        while self.sections.pop_if(|s| s.1 == depth && level <= s.0).is_some() {}
    }
    pub fn section(&mut self, level: usize, term: Option<String>) {
        self.sections.extend(term.map(|term| (level, self.frames.len(), term)));
    }
    pub fn open(&mut self, term: Option<String>) {
        self.frames.push((term.into_iter().collect(), vec![]));
        self.last.clear();
    }
    /// Open a branch. Returns whether its own condition decides nothing, for
    /// its text stays in every version.
    pub fn branch(&mut self, otherwise: bool, term: Option<String>) -> bool {
        let mut prior = std::mem::take(&mut self.last);
        if !otherwise {
            prior.clear();
        }
        let mut terms: Vec<_> = prior.iter().map(|term| format!("not ({term})")).collect();
        terms.extend(term.clone());
        prior.extend(term);
        let open = !terms.is_empty();
        self.frames.push((terms, prior));
        open
    }
    pub fn close(&mut self, at: usize) {
        self.last = self.frames.drain(at..).next().map(|f| f.1).unwrap_or_default();
        self.sections.retain(|s| s.1 <= at);
    }
    /// A line of text ends a chain of branches.
    pub fn end_chain(&mut self) {
        self.last.clear();
    }
    pub fn here(&self, own: Option<String>) -> Vec<String> {
        let frames = self.frames.iter().flat_map(|f| f.0.iter());
        frames.chain(self.sections.iter().map(|s| &s.2)).cloned().chain(own).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Texts and ranges written by 1.x, see `migration/review/cases.ts`.
    #[test]
    fn tells_where_each_condition_holds_as_1_x_does() {
        let stored: Value = serde_json::from_str(include_str!("../../../../../migration/review/cases.json")).unwrap();
        let mut wrong = 0;
        for case in stored["cases"].as_array().unwrap() {
            let config = serde_json::json!({"variables":stored["variables"],
                "conditions":{"axes":stored["axes"], "active":case["active"], "review":"plain"}});
            let text = case["text"].as_str().unwrap();
            let made = super::super::conditions(text, &config);
            let found = read(text, &config);
            let parts: Vec<_> =
                found.parts.iter().map(|p| serde_json::json!([p.range.start, p.range.end, p.when])).collect();
            let variables: Vec<_> =
                found.variables.iter().map(|(r, name)| serde_json::json!([r.start, r.end, name])).collect();
            let plain = &case["plain"];
            if made.text != plain["text"].as_str().unwrap()
                || plain["parts"] != Value::from(parts.clone())
                || plain["variables"] != Value::from(variables.clone())
            {
                wrong += 1;
                if wrong == 1 {
                    println!(
                        "{text}\n=== 1.x\n{}\n{}\n{}",
                        plain["text"].as_str().unwrap(),
                        plain["parts"],
                        plain["variables"]
                    );
                    println!("=== here\n{}\n{}\n{}", made.text, Value::from(parts), Value::from(variables));
                }
            }
        }
        assert_eq!(wrong, 0);
    }
}
