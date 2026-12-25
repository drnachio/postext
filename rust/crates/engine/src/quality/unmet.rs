//! Elements of a design that wait for an attribute the manuscript never
//! writes.
use crate::{BlockKind, Snapshot, config::fence_attributes};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fmt;

/// An attribute that the settings read and no line of the book sets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnmetCondition {
    /// Where the settings name it: `footer.elements[0].when`.
    pub path: String,
    /// `when`, `unless`, or `attr` for words that print the attribute.
    pub condition: &'static str,
    /// Its name.
    pub attribute: String,
}

impl UnmetCondition {
    /// The fields of the note in the 1.x report.
    pub fn exchange(&self) -> Value {
        json!({"path": self.path, "condition": self.condition, "attribute": self.attribute})
    }
}

impl fmt::Display for UnmetCondition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { path, condition, attribute } = self;
        if *condition == "attr" {
            return write!(
                f,
                "{path}: no heading or fence sets “{attribute}”, so {{attr.{attribute}}} is always empty"
            );
        }
        let how = if *condition == "when" { "never" } else { "always" };
        write!(f, "{path}: no page fence sets “{attribute}”, so the element is {how} drawn")
    }
}

impl Snapshot {
    /// The conditions and placeholders of the designs that nothing in the
    /// composed chapters meets. Read it on the whole book: a chapter left
    /// out may be the one that sets the attribute.
    pub fn unmet_conditions(&self) -> Vec<UnmetCondition> {
        let asked = fence_attributes(self.document().config());
        if asked.is_empty() {
            return Vec::new();
        }
        let (mut pages, mut any) = (BTreeSet::new(), BTreeSet::new());
        for block in self.chapters.iter().flat_map(|c| c.parsed.blocks()) {
            any.extend(block.attrs.keys().map(String::as_str));
            if matches!(&block.kind, BlockKind::Begin(name) if &**name == "composedPage") {
                let set = block.attrs.iter().filter(|(_, v)| !v.trim().eq_ignore_ascii_case("false"));
                pages.extend(set.map(|(k, _)| k.as_str()));
            }
        }
        asked
            .into_iter()
            .filter(|(_, condition, name)| !if *condition == "attr" { &any } else { &pages }.contains(name))
            .map(|(path, condition, name)| UnmetCondition { path, condition, attribute: name.to_owned() })
            .collect()
    }
}
