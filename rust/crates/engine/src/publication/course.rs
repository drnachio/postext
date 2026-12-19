//! SCORM course options and section selection. Source ranges are half-open
//! UTF-16 offsets in the original chapter, including any front matter.
use crate::{BlockKind, Snapshot};
use std::collections::BTreeSet;
use std::ops::Range;

/// LMS specification of the package.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScormVersion {
    /// SCORM 1.2 with mastery scores.
    V12,
    /// SCORM 2004 4th Edition with sequencing.
    #[default]
    V2004,
}
impl ScormVersion {
    /// Name used by the playback adapter.
    pub const fn name(self) -> &'static str {
        match self {
            Self::V12 => "1.2",
            Self::V2004 => "2004",
        }
    }
}
/// How course units display authored material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CourseLayout {
    /// Include each touched page with its complete typography.
    Fixed,
    /// Use the selected reading-order blocks with reflowable lines.
    #[default]
    Reflowable,
}
impl CourseLayout {
    /// Name used by the playback adapter.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Reflowable => "reflowable",
        }
    }
}
/// Organization of shareable content objects (SCOs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CourseItem {
    /// A single, launchable part of the book.
    Unit {
        /// Display name in the LMS.
        title: String,
        /// Zero-based index of the original chapter.
        chapter: usize,
        /// Original chapter UTF-16 range, or the entire chapter.
        range: Option<Range<usize>>,
    },
    /// A grouping of units in the table of contents.
    Group {
        /// Name of the parent topic.
        title: String,
        /// Ordered group members.
        children: Vec<Self>,
    },
}
/// Course policy. The default organization has one unit per chapter.
#[derive(Clone, Debug, Default)]
pub struct CourseOptions {
    /// Manifest and LMS API version.
    pub version: ScormVersion,
    /// Page or reflowable text.
    pub layout: CourseLayout,
    /// Optional tree selecting, grouping or reordering units.
    pub items: Option<Vec<CourseItem>>,
    /// Percentage required to pass, overriding the book. Zero disables it.
    pub passing_score: Option<f64>,
}
/// A selectable heading in the course outline. The first child covers the
/// opening paragraphs of its parent to avoid losing introductory content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topic {
    /// Stable identifier within this revision.
    pub id: String,
    /// Heading text or authored chapter title.
    pub title: String,
    /// Original heading level, zero for chapter roots.
    pub level: u8,
    /// Zero-based chapter number.
    pub chapter: usize,
    /// Original chapter UTF-16 range. A chapter root has no explicit range.
    pub range: Option<Range<usize>>,
    /// Subheadings through heading level three.
    pub children: Vec<Self>,
}
impl Topic {
    /// This complete topic as one SCO.
    pub fn unit(&self) -> CourseItem {
        CourseItem::Unit { title: self.title.clone(), chapter: self.chapter, range: self.range.clone() }
    }
    /// Collapse complete selections to one unit and preserve partial selections
    /// as nested groups. Empty branches are omitted.
    pub fn select(&self, ids: &BTreeSet<String>) -> Option<CourseItem> {
        if ids.contains(&self.id) {
            return Some(self.unit());
        }
        let children: Vec<_> = self.children.iter().filter_map(|node| node.select(ids)).collect();
        if children.is_empty() {
            return None;
        }
        if children.len() == self.children.len() && children.iter().all(|c| matches!(c, CourseItem::Unit { .. })) {
            return Some(self.unit());
        }
        Some(CourseItem::Group { title: self.title.clone(), children })
    }
}
struct Heading {
    at: usize,
    level: u8,
    title: String,
}
fn topics(c: usize, start: usize, end: usize, list: &[Heading]) -> Vec<Topic> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < list.len() {
        let h = &list[i];
        let mut j = i + 1;
        while j < list.len() && list[j].level > h.level {
            j += 1
        }
        let from = if i == 0 { start } else { h.at };
        let until = list.get(j).map_or(end, |v| v.at);
        out.push(Topic {
            id: format!("c{c}:{}", h.at),
            title: h.title.clone(),
            chapter: c,
            level: h.level,
            range: Some(from..until),
            children: topics(c, from, until, &list[i + 1..j]),
        });
        i = j;
    }
    out
}
impl Snapshot {
    /// List possible course units without recomposing the document.
    pub fn course_outline(&self) -> Vec<Topic> {
        self.document()
            .chapters()
            .enumerate()
            .map(|(chapter, source)| {
                let mut list = vec![];
                let mut title = None;
                if let Some(parsed) = self.chapter(chapter) {
                    let mut first = true;
                    for (i, b) in parsed.blocks().enumerate() {
                        if let BlockKind::Heading(level @ 1..=3) = b.kind
                            && let Some(range) = parsed.range(i)
                        {
                            let name = b.text.value.trim().to_owned();
                            if first && level == 1 && !name.is_empty() {
                                title = Some(name)
                            } else {
                                list.push(Heading { level, at: range.start.utf16, title: name })
                            }
                        }
                        if !b.text.value.trim().is_empty() {
                            first = false
                        }
                    }
                }
                Topic {
                    id: format!("c{chapter}"),
                    chapter,
                    level: 0,
                    range: None,
                    title: title.unwrap_or_else(|| {
                        if source.title.trim().is_empty() {
                            (chapter + 1).to_string()
                        } else {
                            source.title.to_string()
                        }
                    }),
                    children: topics(chapter, 0, source.source.len().utf16, &list),
                }
            })
            .collect()
    }
}
