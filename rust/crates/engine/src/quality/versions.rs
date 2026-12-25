//! Conditions, variables and references that do not work in the version
//! that the settings choose.
use crate::markup::faults;
use crate::{CancellationToken, Document, Result, Snapshot, SourceRange};
pub use faults::ConditionProblem;
use serde_json::{Map, Value};
use std::sync::Arc;

impl ConditionProblem {
    /// The name of the problem in the 1.x report.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownAxis(_) => "unknownAxis",
            Self::UnknownValue { .. } => "unknownValue",
            Self::NeverShown => "neverShown",
            Self::StrayOtherwise => "strayOtherwise",
            Self::VariableUndefined(_) => "variableUndefined",
            Self::VariableWithoutValue(_) => "variableNoValue",
            Self::ReferenceLeftOut(_) => "refToExcluded",
        }
    }
}

/// A problem of the versions of a book in its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionNotice {
    /// What does not work.
    pub problem: ConditionProblem,
    /// The condition as it is written.
    pub condition: Option<Arc<str>>,
    /// The line, the phrase or the reference.
    pub source: SourceRange,
}

impl ConditionNotice {
    pub(crate) fn fields(&self) -> Map<String, Value> {
        let mut out = Map::new();
        let mut set = |key: &str, value: &str| _ = out.insert(key.into(), value.into());
        set("problem", self.problem.code());
        match &self.problem {
            ConditionProblem::UnknownAxis(axis) => set("axis", axis),
            ConditionProblem::UnknownValue { axis, value } => {
                axis.iter().for_each(|axis| set("axis", axis));
                set("value", value);
            }
            ConditionProblem::VariableUndefined(name)
            | ConditionProblem::VariableWithoutValue(name)
            | ConditionProblem::ReferenceLeftOut(name) => set("name", name),
            ConditionProblem::NeverShown | ConditionProblem::StrayOtherwise => (),
        }
        self.condition.iter().for_each(|text| set("text", text));
        out
    }
}

impl std::fmt::Display for ConditionNotice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut finding = self.fields();
        finding.insert("kind".into(), "condition".into());
        f.write_str(&super::describe(&finding.into()))
    }
}

impl Document {
    /// The same document in another of its versions.
    pub fn with_variant(&self, name: &str) -> Result<Self> {
        let mut config = self.config().clone();
        if !config["conditions"]["variants"][name].is_object() {
            return Err(crate::Error::Configuration(format!("the book declares no variant {name:?}")));
        }
        config["conditions"]["active"] = name.into();
        self.with_config(config)
    }

    /// How readers call a version: the labels of the values that it gives
    /// (`conditions.axes.*.labels`), in the order of the axes. A version
    /// that gives none keeps its name.
    pub fn variant_label(&self, name: &str) -> String {
        let c = &self.config()["conditions"];
        let Some(values) = c["variants"][name].as_object() else { return name.to_owned() };
        let order = |key: &str| c["axes"].as_object().and_then(|a| a.keys().position(|k| k == key));
        let mut parts: Vec<_> = values.iter().collect();
        parts.sort_by_key(|(axis, _)| order(axis).unwrap_or(usize::MAX));
        let label = |(axis, value): (&String, &'_ serde_json::Value)| {
            let value = value.as_str()?;
            Some(c["axes"][axis]["labels"][value].as_str().unwrap_or(value).to_owned()).filter(|s| !s.is_empty())
        };
        let parts: Vec<_> = parts.into_iter().filter_map(label).collect();
        if parts.is_empty() { name.to_owned() } else { parts.join(" · ") }
    }

    /// Problems with the conditions and variables of the text, for the
    /// version that is active, without composing the book.
    ///
    /// ```
    /// use postext_engine::{Document, quality::ConditionProblem};
    ///
    /// let book = Document::markdown("Printed by :var{publisher}.");
    /// let found = book.condition_notices()?;
    /// assert_eq!(found[0].problem, ConditionProblem::VariableUndefined("publisher".into()));
    /// # Ok::<(), postext_engine::Error>(())
    /// ```
    pub fn condition_notices(&self) -> Result<Vec<ConditionNotice>> {
        self.condition_notices_with(&CancellationToken::new())
    }

    /// Cancellable form of [Document::condition_notices].
    pub fn condition_notices_with(&self, cancel: &CancellationToken) -> Result<Vec<ConditionNotice>> {
        let mut out = Vec::new();
        for (chapter, c) in self.chapters().enumerate() {
            cancel.check()?;
            let text = c.source.text();
            if !faults::marked(&text) {
                continue;
            }
            let front = crate::markup::body_start(chapter, &text);
            let mut found = faults::read(&text[front.utf8..], self.config());
            found.sort_by_key(|fault| fault.range.start);
            for fault in found {
                let at = |unit| c.source.at_utf16(front.utf16 + unit);
                let source = SourceRange { chapter, start: at(fault.range.start)?, end: at(fault.range.end)? };
                out.push(ConditionNotice { problem: fault.problem, condition: fault.condition, source });
            }
        }
        Ok(out)
    }
}

impl Snapshot {
    /// The problems of [Document::condition_notices], each with its
    /// zero-based physical page.
    pub fn condition_notices(&self) -> Vec<(ConditionNotice, Option<usize>)> {
        let found = self.document().condition_notices().unwrap_or_default();
        let page = |n: &ConditionNotice| self.page_of(n.source.chapter, n.source.start);
        found.into_iter().map(|n| (page(&n), n)).map(|(page, n)| (n, page)).collect()
    }
}
