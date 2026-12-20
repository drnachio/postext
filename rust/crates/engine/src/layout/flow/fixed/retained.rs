//! Bounded replay for an independently placed sheet. A retained plan has
//! no back-reference to the document. Resolve paragraphs from the current
//! revision even when two edits touch different stories on the same page.
use super::{Content, Geometry, Item, Job, Prepared, Set, fit, trials};
use crate::{
    BlockId, Page, Result, Snapshot,
    layout::{Measured, reuse::Working},
    vdt::LineRole,
};
use std::fmt;
use std::sync::Arc;

pub(crate) struct SheetPlan {
    prepared: Prepared,
    stories: Box<[Box<[Member]>]>,
}

// Do not pin glyphs or obsolete text in the placement plan. A display
// object is immutable for the lifetime of a locally editable revision.
enum Member {
    Display(Box<Item>),
    Text {
        id: BlockId,
        role: crate::vdt::Role,
        anchor: Option<Arc<str>>,
        style: Arc<crate::ParagraphStyle>,
        marker: Option<Arc<crate::layout::ListMarker>>,
    },
}

impl From<Item> for Member {
    fn from(item: Item) -> Self {
        match item.content {
            Content::Text { marker, .. } => {
                Self::Text { id: item.id, role: item.role, anchor: item.anchor, style: item.style, marker }
            }
            _ => Self::Display(Box::new(item)),
        }
    }
}
impl fmt::Debug for SheetPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SheetPlan")
            .field("template", &self.prepared.plan.template.id())
            .field("stories", &self.stories.len())
            .finish_non_exhaustive()
    }
}
pub(super) fn eligible(input: &Prepared, stories: &[Vec<Item>], sheets: &Set, work: &Working<'_>) -> bool {
    if sheets.spread
        || !input.received.is_empty()
        || sheets.pages.len() != 1
        || input.source.unclosed
        || sheets.pages[0]
            .info
            .frames
            .iter()
            .any(|f| f.scale != 1. || f.overflow > fit::EPS || f.continues_to.is_some())
        || input.plan.template.frames().iter().any(|f| {
            fit::off_page(&input.source, f)
                || f["overflow"]["continueIn"].as_str().is_some_and(|r| r.starts_with("template:"))
                || f["width"] == "auto"
        })
    {
        return false;
    }
    let mut simple = false;
    for (i, story) in stories.iter().enumerate() {
        if input.plan.template.chain(&input.plan.stories[i].head).len() != 1 || trials::divides(story) {
            return false;
        }
        for item in story {
            match &item.content {
                Content::Display(_) => (),
                Content::Text { paragraph, kind: LineRole::Body, generated: None, .. } => {
                    let Some(record) = &work.measured[item.id.chapter][item.id.index] else { return false };
                    if !Arc::ptr_eq(&record.paragraph.lines, &paragraph.lines) {
                        return false;
                    }
                    simple |= item.role == crate::vdt::Role::Paragraph;
                }
                _ => return false,
            }
        }
    }
    simple
}
impl SheetPlan {
    pub(super) fn new(mut prepared: Prepared, stories: Vec<Vec<Item>>) -> Self {
        // All slot selection and tab shaping is complete. Retain the
        // small source handles used for page identity, never the source.
        let s = &mut prepared.source;
        s.frames = vec![];
        s.modules = vec![];
        s.pieces = vec![];
        s.scope = Default::default();
        s.slots.clear();
        s.toc = vec![];
        s.nested = vec![];
        prepared.owners = vec![];
        for story in &mut prepared.plan.stories {
            story.indices = vec![]
        }
        let stories = stories.into_iter().map(|s| s.into_iter().map(Member::from).collect()).collect();
        Self { prepared, stories }
    }

    pub(in crate::layout) fn repeat(
        &self,
        old: &Snapshot,
        page: &Page,
        id: BlockId,
        change: &Measured,
        job: &Job<'_>,
    ) -> Result<Option<Page>> {
        let mut stories = Vec::with_capacity(self.stories.len());
        let geometry = Geometry { styles: old.styles(), max_pages: 1 };
        let mut found = false;
        for members in &self.stories {
            job.cancel.check()?;
            let mut story = Vec::with_capacity(members.len());
            for member in members {
                match member {
                    Member::Display(display) => story.push((**display).clone()),
                    Member::Text { id: key, role, anchor, style, marker } => {
                        let record = if *key == id {
                            found = true;
                            change
                        } else {
                            let Some(record) = old.entry(*key).and_then(|e| e.measured.as_deref()) else {
                                return Ok(None);
                            };
                            record
                        };
                        story.push(Item {
                            id: *key,
                            role: role.clone(),
                            anchor: anchor.clone(),
                            style: style.clone(),
                            content: Content::Text {
                                paragraph: record.paragraph.clone(),
                                kind: LineRole::Body,
                                marker: marker.clone(),
                                generated: None,
                            },
                        });
                    }
                }
            }
            stories.push(story);
        }
        if !found {
            return Ok(None);
        }
        let input = &self.prepared;
        let placement = fit::measurements(input, &stories).resolve(input, geometry.styles.body.text.size);
        if !placement.short.is_empty() {
            return Ok(None);
        }
        let rects = &placement.rects;
        for (i, story) in stories.iter().enumerate() {
            let Some(k) = input.plan.template.frame_index(&input.plan.stories[i].head) else { return Ok(None) };
            let format = &input.formats[k];
            let column = format.column(rects[k], 0);
            let mode = format.body.writing;
            if (mode.measure(column).max(1.) - format.measure).abs() > 1e-8
                || fit::excess(story, format, mode.depth(column)) > fit::EPS
                || trials::divides(story)
            {
                return Ok(None);
            }
        }
        let mut warnings = vec![];
        let mut result = fit::assemble(input, &geometry, &mut stories, &mut warnings, job, &placement, None)?;
        if !warnings.is_empty() || result.pages.len() != 1 {
            return Ok(None);
        }
        let mut sheet = result.pages.pop().unwrap();
        // Existing reverse indices must still identify the same objects.
        if sheet.fragments.len() != page.fragments.len()
            || sheet.fragments.iter().zip(page.fragments.iter()).any(|(new, prior)| {
                new.block != prior.block
                    || new.role != prior.role
                    || new.first_line != prior.first_line
                    || new.last != prior.last
            })
            || sheet.info.frames.iter().any(|f| f.overflow > fit::EPS)
        {
            return Ok(None);
        }
        // A retained sheet has one frame per story and the exact same
        // source children. Reuse the invisible edges, which are absent
        // from the compact replay plan. Offsets resolve on the new source.
        if let Some(info) = page.composed.as_ref().filter(|s| !s.limits.is_empty()) {
            Arc::make_mut(&mut sheet.info).limits.clone_from(&info.limits);
        }
        let mut updated = page.clone();
        updated.composed = Some(sheet.info);
        updated.columns = sheet.columns;
        updated.fragments = sheet.fragments;
        Ok(Some(updated))
    }
}
