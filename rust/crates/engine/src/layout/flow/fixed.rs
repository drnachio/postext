//! Fixed pages participate in the same folio stream and paragraph cache
//! as flowing content. A frame's measure is known before shaping. The
//! paginator reserves all sheets a story needs, including empty spreads.
mod design;
mod fit;
mod groups;
mod panels;
mod retained;
mod trials;
use super::{Content, Control, Geometry, Item, Job, Plan};
use crate::{
    BlockId, Column, Diagnostic, Error, Fragment, PageStyle, Result,
    composed::{PagePlan, PageSource, Side},
    vdt::ComposedPage,
};
use design::Format;
pub(crate) use retained::SheetPlan;
use std::collections::BTreeMap;
use std::sync::Arc;
pub(in crate::layout) use trials::Trials;

pub(in crate::layout) struct Prepared {
    source: PageSource,
    plan: PagePlan,
    chapter: usize,
    page: PageStyle,
    at: usize,
    formats: Vec<Format>,
    owners: Vec<Option<usize>>,
    pub start: usize,
}

pub(in crate::layout) struct Set {
    pub spread: bool,
    pub(super) pages: Vec<Sheet>,
}

pub(super) struct Sheet {
    pub info: Arc<ComposedPage>,
    pub style: PageStyle,
    pub fragments: Arc<[Fragment]>,
    pub columns: Arc<[Column]>,
}
impl Prepared {
    pub fn closes(&self, index: usize) -> bool {
        index + 1 == self.source.blocks.end
    }
    pub fn format(&self, index: usize) -> Option<&Format> {
        let story = self.owners.get(index.checked_sub(self.source.blocks.start)?)?.as_ref()?;
        let key = &self.plan.stories[*story].head;
        self.formats.get(self.plan.template.frame_index(key)?)
    }
    fn new(plan: &Plan<'_>, chapter: usize, source: PageSource, mut assignment: PagePlan) -> Result<Self> {
        let first = BlockId { chapter, index: source.blocks.start };
        let at = plan.positions.get(&first).copied().unwrap_or(source.index);
        let catalog = plan.styles.templates();
        if !assignment.template.spread() && catalog.has_variants(source.fence.template()) {
            let side = if at.is_multiple_of(2) { Side::Recto } else { Side::Verso };
            if let Some(template) = catalog.for_page(&source, side)? {
                assignment.template = template;
            }
        }
        let page = design::page_style(plan.styles, &assignment.template);
        page.validate()?;
        let areas = design::areas(&page, &assignment.template, at, plan.styles.body.text.size);
        let boxes = groups::solve(areas, &assignment.template, &[]);
        let formats = assignment
            .template
            .frames()
            .iter()
            .zip(boxes)
            .map(|(f, r)| Format::read(plan.styles, f, r))
            .collect::<Result<Vec<_>>>()?;
        let mut owners = vec![None; source.blocks.len()];
        for (i, story) in assignment.stories.iter().enumerate() {
            for &k in &story.indices {
                owners[k - source.blocks.start] = Some(i);
            }
        }
        Ok(Self { source, plan: assignment, chapter, page, at, formats, owners, start: 0 })
    }

    pub fn finish(
        mut self,
        plan: &Plan<'_>,
        list: &mut Vec<Item>,
        diagnostics: &mut Vec<Diagnostic>,
        job: &Job<'_>,
        mut trials: Trials<'_, '_>,
    ) -> Result<()> {
        let start = BlockId { chapter: self.chapter, index: self.source.blocks.start };
        let mut stories = (0..self.plan.stories.len()).map(|_| vec![]).collect::<Vec<Vec<Item>>>();
        let mut loose = vec![];
        for item in list.drain(self.start..) {
            let owner = item.id.index.checked_sub(start.index).and_then(|k| self.owners.get(k)).copied().flatten();
            if let Some(i) = owner
                && self.plan.template.frame(&self.plan.stories[i].head).is_some()
            {
                stories[i].push(item);
            } else {
                loose.push(item);
            }
        }
        for story in &mut stories {
            // Content of a linked frame can precede its chain head in
            // the source. Preserve the plan's chain ordering.
            if let Some(first) = story.first()
                && let Some(i) = self.owners[first.id.index - start.index]
            {
                let indices = &self.plan.stories[i].indices;
                if !indices.is_sorted() {
                    let order = indices.iter().enumerate().map(|(i, k)| (*k, i)).collect::<BTreeMap<_, _>>();
                    story.sort_by_key(|item| order.get(&item.id.index).copied().unwrap_or(usize::MAX));
                }
            }
        }
        let geometry = Geometry { styles: plan.styles, max_pages: plan.max_pages };
        let sheets = fit::place(&mut self, &geometry, &mut stories, diagnostics, job, &mut trials)?;
        if loose.is_empty() && retained::eligible(&self, &stories, &sheets, trials.work) {
            trials.work.sheets.insert(start, Box::new(SheetPlan::new(self, stories)));
        }
        list.push(Item::control(start, Control::Sheets(Arc::new(sheets)), plan.styles));
        list.append(&mut loose);
        Ok(())
    }
}

pub(in crate::layout) fn prepare(
    plan: &Plan<'_>,
    chapter: usize,
    diagnostics: &mut Vec<Diagnostic>,
    job: &Job<'_>,
) -> Result<BTreeMap<usize, Prepared>> {
    let mut result = BTreeMap::new();
    let parsed = &plan.chapters[chapter];
    let input = &plan.doc.chapter(chapter).ok_or(Error::InvalidPosition)?.source;
    let pages = parsed.composed_pages(input)?;
    if pages.is_empty() {
        return Ok(result);
    }
    let catalog = plan.styles.templates();
    for issue in catalog.check_slots(&pages)?.into_iter().chain(catalog.check_looks(&pages)) {
        diagnostics.push(
            Diagnostic::warning(issue.kind(), format!("{} in page template {}", issue.kind(), issue.template))
                .at(issue.range),
        );
    }
    for source in pages {
        job.cancel.check()?;
        if let Some(assignment) = catalog.plan(parsed, &source)? {
            result.insert(source.blocks.start, Prepared::new(plan, chapter, source, assignment)?);
        }
    }
    Ok(result)
}
