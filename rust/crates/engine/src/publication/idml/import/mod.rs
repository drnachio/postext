//! Conversion of an immutable Adobe authoring model into an editable
//! publication. Inspect [Plan] before deciding whether to preserve the
//! page designs or to reflow the stories.
mod editions;
mod escape;
use crate::utf16::Utf16 as _;
pub use escape::{escape_story, guard_block_start};
mod context;
mod convert;
mod delivery;
pub use delivery::{Companions, PackageImport};
mod design;
mod finishes;
mod flow;
mod fonts;
mod frames;
mod inline;
mod looks;
mod marks;
mod model;
mod pages;
mod references;
use context::Context;
pub use model::*;
mod blocks;
mod objects;
mod palette;
mod pictures;
mod plan;
mod project;
mod report;
mod setup;
mod style;
mod tables;
mod threads;
use super::{
    CancellationToken, Document, Result, checkpoint,
    order::{Anchor, FramePlace, OrderedStory, ReadingOrder, StoryFlags},
    story::{Inline, Paragraph, Run, Special, Story},
};
pub use plan::{Plan, Thread};
use report::Reporter;
pub use report::{Finding, Severity};
use serde::Serialize;
use serde_json::{Map, Value, json};
pub use setup::Setup;
pub use style::{StyleMapping, StylePreview};

/// Requested or selected strategy for the converted book.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// Keep authored sheets and text frames.
    Pages,
    /// Reflow text as book chapters with inline editorial structures.
    Flow,
}

/// Treatment of IDML conditional text.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Conditions {
    /// Retain the conditions and their sets as editable edition controls.
    #[default]
    When,
    /// Take only currently visible text, without conditional markup.
    Visible,
    /// Include hidden text, without conditional markup.
    All,
}

/// Policy shared by planning and conversion. Documents are read-only.
/// Explicit requests override inference of layout, title and language.
#[derive(Clone, Debug)]
pub struct Options {
    /// Choose a layout explicitly. None selects by story and frame coverage.
    pub layout: Option<Layout>,
    /// Project title override.
    pub name: Option<String>,
    /// Language tag override.
    pub locale: Option<String>,
    /// Include stories and art on hidden layers.
    pub hidden_layers: bool,
    /// Include hidden objects.
    pub hidden_objects: bool,
    /// Include objects outside the pages.
    pub pasteboard: bool,
    /// Include nonprinting objects.
    pub non_printing: bool,
    /// How to interpret switched-off text and document conditions.
    pub conditions: Conditions,
    /// Reject changes. By default inserted text is retained and deleted text omitted.
    pub reject_changes: bool,
    /// Retain master artwork and running text, enabled by default.
    pub master_items: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            layout: None,
            name: None,
            locale: None,
            hidden_layers: false,
            hidden_objects: false,
            pasteboard: false,
            non_printing: false,
            conditions: Conditions::When,
            reject_changes: false,
            master_items: true,
        }
    }
}
/// Shorten at a Unicode scalar boundary within the host's UTF-16 budget.
fn prefix(s: &str, n: usize) -> &str {
    let mut left = n;
    for (i, c) in s.char_indices() {
        if c.len_utf16() > left {
            return &s[..i];
        }
        left -= c.len_utf16();
    }
    s
}
fn flat(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn sample(p: &Paragraph) -> String {
    let mut out = String::new();
    for i in p.runs.iter().flat_map(|r| &r.content) {
        if let Inline::Text { text } = i {
            if out.utf16_len() >= 60 {
                break;
            }
            out.push_str(text);
        }
    }
    prefix(out.trim(), 60).to_owned()
}
