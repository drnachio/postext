//! Source-order text with nested notes, conditions, tables and inline graphics.
mod model;
mod range;
mod table;
mod walk;
use super::{
    CancellationToken, Package, Result, Warning, checkpoint,
    design::{DesignMap, Destination},
    resources::Properties,
    spreads::{Item, ItemKind},
    xml::{Budget, Element},
};
use indexmap::IndexMap;
pub use model::*;
pub(super) use range::plain_len_utf16;
pub use range::plain_text;
use std::{collections::HashMap, sync::Arc};

impl Story {
    fn read(
        root: Element,
        source: &str,
        warnings: &mut Vec<Warning>,
        destinations: &mut Vec<Destination>,
        cancel: &CancellationToken,
    ) -> Result<Option<Self>> {
        let is_story = |e: &Element| matches!(e.local(), "Story" | "XmlStory") && e.attr("Self").is_some();
        let el = if is_story(&root) {
            root
        } else if let Some(el) = root.into_elements().find(is_story) {
            el
        } else {
            return Ok(None);
        };
        let pref = el.elements().rev().find(|c| c.local() == "StoryPreference");
        let attr = |k| pref.and_then(|p| p.attr(k));
        let id = el.string("Self");
        let title = el.plain("StoryTitle");
        let mut story = Self {
            id,
            title: (!title.is_empty()).then_some(title),
            direction: if attr("StoryDirection") == Some("RightToLeftDirection") {
                Direction::Rtl
            } else {
                Direction::Ltr
            },
            orientation: if attr("StoryOrientation") == Some("Vertical") {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            },
            paragraphs: Vec::new(),
            endnotes: el.boolean("IsEndnoteStory") == Some(true),
            track_changes: el.boolean("TrackChanges") == Some(true),
            optical_margin: attr("OpticalMarginAlignment") == Some("true"),
            part: Some(source.into()),
        };
        story.paragraphs = walk::paragraphs(
            el,
            &mut walk::Context {
                cancel,
                part: source,
                story: &story.id,
                warnings,
                destinations,
                unknown: Default::default(),
            },
        )?;
        Ok(Some(story))
    }
    /// Plain paragraph text without generated variables, notes or table cells.
    pub fn plain_text(&self) -> String {
        plain_text(&self.paragraphs)
    }
}

fn join_notes(stories: &mut IndexMap<String, Story>, cancel: &CancellationToken) -> Result<()> {
    let mut groups = HashMap::<String, Vec<Paragraph>>::new();
    for story in stories.values().filter(|s| s.endnotes) {
        for p in &story.paragraphs {
            if let Some(range) = &p.endnote_range {
                groups.entry(range.clone()).or_default().push(p.clone())
            }
        }
    }
    if groups.is_empty() {
        return Ok(());
    }
    let ranges: HashMap<String, Arc<[Paragraph]>> = groups.into_iter().map(|(key, v)| (key, Arc::from(v))).collect();
    for story in stories.values_mut().filter(|s| !s.endnotes) {
        checkpoint(cancel)?;
        for p in &mut story.paragraphs {
            for run in &mut p.runs {
                for i in &mut run.content {
                    if let Inline::Endnote { paragraphs, id: Some(id) } = i
                        && paragraphs.is_empty()
                        && let Some(range) = ranges.get(id)
                    {
                        *paragraphs = range.clone();
                    }
                }
            }
        }
    }
    Ok(())
}
pub(super) fn read(
    pkg: &Package<'_>,
    map: &mut DesignMap,
    warnings: &mut Vec<Warning>,
    budget: &mut Budget<'_>,
) -> Result<IndexMap<String, Story>> {
    let mut stories = IndexMap::new();
    let mut destinations = Vec::new();
    for src in &map.parts.stories {
        let Some(part) = budget.part(pkg, src)? else {
            warnings.push(Warning::missing(src));
            continue;
        };
        let Some(story) = Story::read(part.root, src, warnings, &mut destinations, budget.cancel)? else {
            warnings.push(Warning::empty(src, "story"));
            continue;
        };
        if stories.contains_key(&story.id) {
            warnings.push(Warning::duplicate("Story", &story.id, &src.chars().take(120).collect::<String>()));
        } else {
            stories.insert(story.id.clone(), story);
        }
    }
    for dest in destinations {
        if !dest.id.is_empty() {
            map.destinations.entry(dest.id.clone()).or_insert(dest);
        }
    }
    join_notes(&mut stories, budget.cancel)?;
    Ok(stories)
}
