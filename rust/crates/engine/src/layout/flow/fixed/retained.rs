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

#[derive(Debug)]
pub(crate) enum SheetPlan {
    Isolated(Box<Isolated>),
    Linked(Box<[f64]>),
}
pub(crate) struct Isolated {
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
impl fmt::Debug for Isolated {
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
        || input.plan.template.frames().iter().any(|f| fit::off_page(&input.source, f) || f["width"] == "auto")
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
// A linked cut can depend on an item that ultimately landed elsewhere.
// Record every measure on the route once, without retaining its blocks,
// glyphs, source or pages. The VDT identifies the visible measure.
pub(super) fn linked(
    input: &Prepared,
    stories: &[Vec<Item>],
    sheets: &Set,
    work: &Working<'_>,
    styles: &crate::Styles,
) -> Option<SheetPlan> {
    let [story] = stories else { return None };
    let template = &input.plan.template;
    if input.formats.len() < 2
        || sheets.spread
        || input.source.unclosed
        || !input.received.is_empty()
        || !template.groups().is_empty()
        || template.id() != input.source.fence.template()
        || template.settings()["overflowTemplate"].is_string()
        || styles.templates().has_variants(template.id())
        || trials::divides(story)
    {
        return None;
    }
    let chain = template.chain(&input.plan.stories.first()?.head);
    if chain.len() != input.formats.len() {
        return None;
    }
    // A fixed chain that ends on this sheet has the same invariant
    // as a repeating one when all of the story fits at natural size.
    // Transfers to other designs still need the publication plan.
    match template.frames()[*chain.last()?]["overflow"]["continueIn"].as_str() {
        Some("next-page") => (),
        None if sheets.pages.len() == 1 => (),
        _ => return None,
    }
    let head = &input.formats[chain[0]];
    let mut widths = Vec::new();
    for &k in &chain {
        let config = &template.frames()[k];
        let f = &input.formats[k];
        if !config["width"].is_object()
            || !config["height"].is_object()
            || f.panel.is_some()
            || f.count != 1
            || f.scale != 1.
            || f.dress != head.dress
            || f.body != head.body
        {
            return None;
        }
        widths.push(f.measure);
    }
    widths.sort_unstable_by(f64::total_cmp);
    widths.dedup();
    // Distinct widths inside the reuse tolerance are indistinguishable
    // during handoff. Their history would be needed to pick a line.
    if widths.windows(2).any(|p| p[1] - p[0] <= 1e-8) {
        return None;
    }
    if sheets.pages.iter().any(|p| {
        let frames = &p.info.frames;
        p.info.template.as_ref() != template.id()
            || frames.len() != input.formats.len()
            || frames.iter().zip(&input.formats).any(|(f, format)| {
                f.scale != 1.
                    || f.overflow > fit::EPS
                    || !f.marks.is_empty()
                    || f.columns.len() != 1
                    || f.panel.is_some()
                    || f.writing != format.body.writing
                    || f.writing.measure(p.columns[f.columns.start].bounds).max(1.) != format.measure
            })
    }) {
        return None;
    }
    for item in story {
        if item.role != crate::vdt::Role::Paragraph
            || !matches!(item.content, Content::Text { kind: LineRole::Body, generated: None, marker: None, .. })
        {
            return None;
        }
        let record = work.measured[item.id.chapter][item.id.index].as_ref()?;
        if record.width != head.measure || (!Arc::ptr_eq(&record.style, &item.style) && record.style != item.style) {
            return None;
        }
    }
    Some(SheetPlan::Linked(widths.into_boxed_slice()))
}

impl Isolated {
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
        let geometry = Geometry {
            start: 0,
            chapters: &[],
            exercises: None,
            rows: super::super::RowOrigin::Frame,
            styles: self.prepared.colours().map_or(old.styles(), |local| &local.design),
            max_pages: 1,
            levers: &super::super::stretch::NONE,
            joint: crate::layout::flow::Joint::WHOLE,
            left: None,
        };
        let mut found = false;
        // What stands upright has the room that the text leaves, so the text
        // must stay as deep as it was.
        let mut stands = self
            .stories
            .iter()
            .flatten()
            .any(|member| matches!(member, Member::Display(item) if super::upright::upright(item)));
        if stands {
            let before = old.entry(id).and_then(|e| e.measured.as_deref());
            stands = before.is_none_or(|m| {
                let (a, b) = (&m.paragraph, &change.paragraph);
                a.lines.len() != b.lines.len() || a.depth != b.depth
            });
        }
        if stands {
            return Ok(None);
        }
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
                            skip: 0.,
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
        let em = geometry.styles.body.text.size;
        let mut sizing = fit::measurements(input, &stories);
        let mut placement = sizing.resolve(input, em);
        if !input.pictures.is_empty() {
            let mut fitter =
                super::pictures::Fitter { doc: old.document(), em, originals: None, full: Default::default() };
            let mut pictures = fitter.fit_pictures(input, &mut stories, &mut sizing, &mut placement, job)?;
            let mut budget = trials::BUDGET;
            if pictures.active() {
                for k in 0..input.formats.len() {
                    if placement.skip(k) {
                        continue;
                    }
                    // Fall back to the full pipeline when text, a cut or
                    // redistribution must also change.
                    if trials::initial_fit(
                        k,
                        &mut pictures,
                        &mut fitter,
                        &mut stories,
                        super::pictures::Trial {
                            input,
                            sizing: &mut sizing,
                            boxes: &mut placement,
                            em,
                            budget: &mut budget,
                            job,
                        },
                    )? {
                        return Ok(None);
                    }
                }
                pictures.place(&mut fitter, input, &mut stories, &mut sizing);
            }
        }
        if !placement.short.is_empty() {
            return Ok(None);
        }
        placement.drawn = sizing.draw(input, em, &placement);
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
            || match (page.composed.as_ref().and_then(|c| c.backdrop.as_ref()), sheet.info.backdrop.as_ref()) {
                (Some(before), Some(now)) => !before.stands(now),
                (before, now) => before.is_some() != now.is_some(),
            }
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
