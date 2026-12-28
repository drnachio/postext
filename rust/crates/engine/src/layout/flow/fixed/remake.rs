//! What holds no text of its own, at another width. The lines of a paragraph
//! come from its shaped text. A box, a picture or a table is made again from
//! the manuscript, with the styles that the page had in its place.
use super::{Content, Item, Prepared, Trials, fit::Cursor};
use crate::{
    BlockId, BlockKind, Error, Measures, Result,
    layout::{
        headings::{Head, Room},
        inset::Frame,
        measure,
        scopes::Local,
    },
    runtime::Job,
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
};

/// The state of the manuscript where a page opens.
#[derive(Clone)]
pub(in crate::layout) struct Opening {
    pub local: Local,
    /// The next number of what an exercise makes.
    pub ordinal: usize,
}

/// The page to go through again, and what is asked of it.
pub(in crate::layout) struct Again<'a> {
    pub page: &'a Prepared,
    pub opening: &'a Opening,
    wanted: BTreeSet<usize>,
    /// The pictures that an earlier page did not place.
    placed: BTreeSet<Arc<str>>,
}

impl Again<'_> {
    pub fn chapter(&self) -> usize {
        self.page.chapter
    }
    pub fn start(&self) -> usize {
        self.page.source.blocks.start + 1
    }
    /// A copy of the page that the text goes into.
    pub fn sheet(&self) -> Prepared {
        self.page.again(self.page.plan.template.clone(), self.page.formats.clone())
    }
    pub fn places(&self, key: &str) -> bool {
        self.placed.contains(key)
    }
    /// Passages give their style to what they hold.
    pub fn skips(&self, index: usize, kind: &BlockKind) -> bool {
        let passage = matches!(kind, BlockKind::Begin(name) | BlockKind::End(name)
            if !crate::layout::inset::boxed(name) && !matches!(name.as_ref(), "columns" | "part"));
        !passage && !self.wanted.contains(&index)
    }
}

/// Text takes another width by itself, and so does the design of a heading.
pub(super) fn supple(item: &Item) -> bool {
    matches!(
        item.content,
        Content::Text { .. } | Content::Control(_) | Content::HeadingAnchor(_) | Content::Designed(_)
    )
}

fn placed(item: &Item, out: &mut BTreeSet<Arc<str>>) {
    match &item.content {
        Content::Display(_) => out.extend(item.anchor.clone()),
        Content::Inset(frame) => frame.items().for_each(|child| placed(child, out)),
        _ => (),
    }
}

fn standing(d: &crate::layout::Display) -> bool {
    matches!(d.frame, Some(crate::layout::objects::Frame::Upright { .. }))
}

/// The room that each upright object of a box takes across its lines.
fn stood(frame: &Frame, out: &mut Vec<f64>) {
    for item in frame.items() {
        match &item.content {
            Content::Display(d) if standing(d) => out.push(d.depth),
            Content::Inset(inner) => stood(inner, out),
            _ => (),
        }
    }
}

impl super::groups::Boxes {
    /// Whether a frame of a vertical page that sets its own depth was cut and
    /// holds something that stands upright.
    pub(super) fn cuts_upright(&self, input: &Prepared, story: &[Item], natural: f64, k: usize) -> bool {
        let format = &input.formats[k];
        let upright = |item: &Item| match &item.content {
            Content::Display(d) => standing(d),
            Content::Inset(frame) => {
                let mut widths = vec![];
                stood(frame, &mut widths);
                !widths.is_empty()
            }
            _ => false,
        };
        format.body.writing.vertical()
            && format.max_depth.is_none()
            && !self.skip(k)
            && natural - format.body.writing.depth(self.rects[k]) > 0.5
            && story.iter().any(upright)
    }
}

/// Whether an item has text to set smaller. A picture, a table or a box with
/// nothing else has none.
pub(super) fn worded(item: &Item) -> bool {
    match &item.content {
        Content::Display(_) | Content::Control(_) => false,
        Content::Inset(frame) => frame.items().any(worded),
        _ => true,
    }
}

impl Trials<'_, '_> {
    /// Whether everything from here on can take another width.
    pub(super) fn pliable(&self, items: &[Item]) -> bool {
        let own = |id: BlockId| {
            self.sheet.as_ref().is_some_and(|p| p.chapter == id.chapter && p.source.blocks.contains(&id.index))
        };
        items.iter().all(|item| supple(item) || own(item.id))
    }

    /// Whether a story has text to set smaller, before `from` or after it.
    pub(super) fn shrinks(&self, items: &[Item], from: usize) -> bool {
        items.iter().any(worded) && items.get(from..).is_some_and(|rest| self.pliable(rest))
    }

    /// The design of a heading at another width, with the lines of its title
    /// in `measures` or all as wide. Says whether the item is one.
    pub(super) fn retitle(&mut self, item: &mut Item, width: f64, measures: Option<&Measures<'_>>) -> Result<bool> {
        let Content::Designed(title) = &mut item.content else { return Ok(false) };
        let id = item.id;
        let Some(record) = self.work.measured[id.chapter][id.index].as_deref() else { return Ok(true) };
        let block = self.plan.chapters[id.chapter].block(id.index).ok_or(Error::InvalidPosition)?;
        let Some(head) = Head::resolve(&self.plan.styles.settings, block, &item.style) else { return Ok(true) };
        let same = measures.is_none() && (record.width - width).abs() < 1e-8 && *record.style == *item.style;
        let paragraph = if same {
            record.paragraph.clone()
        } else {
            self.stats.measured += 1;
            record.reflow(self.worker, &item.style, measures.unwrap_or(&Measures::uniform(&width)))?
        };
        let place = self.work.heading_positions.get(&id).copied();
        let room = Room { width, boxed: true };
        *title = Arc::new(head.prepare(self.plan, id, room, paragraph, place, self.worker)?);
        Ok(true)
    }

    /// Make again what is not text from the cursor on. Says whether all of it
    /// was found.
    pub(super) fn remake(&mut self, items: &mut [Item], at: Cursor, width: f64, job: &Job<'_>) -> Result<bool> {
        self.remake_in(items, at, (width, None), job)
    }

    /// What stands upright in vertical text goes across it, and is as wide as
    /// the room that its frame has left there. The gap below it takes none if
    /// what follows goes on in another frame.
    pub(super) fn stand(
        &mut self,
        items: &mut [Item],
        from: Cursor,
        (format, measure, scale): (&super::Format, f64, f64),
        (area, goes): (f64, bool),
        job: &Job<'_>,
    ) -> Result<()> {
        if !format.body.writing.vertical() || format.count != 1 {
            return Ok(());
        }
        let whole = format.max_depth.unwrap_or(area - format.padding.top - format.padding.bottom) / scale;
        self.stand_in(items, from, measure, (whole, goes), job)
    }

    pub(super) fn stand_in(
        &mut self,
        items: &mut [Item],
        from: Cursor,
        measure: f64,
        (whole, goes): (f64, bool),
        job: &Job<'_>,
    ) -> Result<()> {
        for i in from.item..items.len() {
            let boxed = match &items[i].content {
                Content::Display(d) if standing(d) => None,
                Content::Inset(frame) if !frame.grouped() => {
                    let mut widths = vec![];
                    stood(frame, &mut widths);
                    if widths.is_empty() {
                        continue;
                    }
                    Some(widths)
                }
                _ => continue,
            };
            let above = super::fit::remaining(&items[..=i], from)
                - super::fit::depth(&items[i], 0..super::fit::count(&items[i]));
            let last = !items[i + 1..].iter().any(|item| item.lines() > 0);
            let below = if last || goes { 0. } else { items[i].style.after };
            let mut left = (whole - above - below).max(1.);
            if let Some(widths) = boxed {
                // What stands in a box shares the room that its words leave.
                let excess = super::fit::depth(&items[i], 0..super::fit::count(&items[i])) - left;
                if excess <= 0. {
                    continue;
                }
                left = ((widths.iter().sum::<f64>() - excess) / widths.len() as f64).max(1.);
            }
            self.remake_in(&mut items[i..=i], Cursor::default(), (measure, Some(left)), job)?;
        }
        Ok(())
    }

    /// What stands upright in a frame that its group cut is as wide as the
    /// room that the cut left. Says whether any changed.
    pub(super) fn stand_cut(
        &mut self,
        input: &Prepared,
        stories: &mut [Vec<Item>],
        sizing: &mut super::groups::Sizing,
        boxes: &super::groups::Boxes,
        job: &Job<'_>,
    ) -> Result<bool> {
        let mut changed = false;
        for (s, story) in stories.iter_mut().enumerate() {
            let Some(k) = input.plan.template.frame_index(&input.plan.stories[s].head) else { continue };
            if !boxes.cuts_upright(input, story, sizing.heights[k], k) {
                continue;
            }
            let format = &input.formats[k];
            let room = (format.body.writing.depth(boxes.rects[k]), super::fit::goes_on(input, k));
            self.stand(story, Cursor::default(), (format, format.measure, 1.), room, job)?;
            sizing.heights[k] = super::fit::height(story, format, format.scale);
            changed = true;
        }
        Ok(changed)
    }

    fn remake_in(
        &mut self,
        items: &mut [Item],
        at: Cursor,
        (width, depth): (f64, Option<f64>),
        job: &Job<'_>,
    ) -> Result<bool> {
        // A box that was divided goes on at the new width from its cut.
        let cut = matches!(items.get(at.item), Some(Item { content: Content::Inset(_), .. }) if at.line > 0);
        let from = at.item + usize::from(at.line > 0 && !cut);
        let Some(items) = items.get_mut(from..).filter(|items| !items.iter().all(supple)) else { return Ok(true) };
        if !self.pliable(items) {
            return Ok(false);
        }
        let Some(mut page) = self.sheet.take() else { return Ok(false) };
        // The room of one object is not that of the next one to be made.
        let rooms: Vec<_> = page.formats.iter().map(|format| format.max_depth).collect();
        for format in &mut page.formats {
            format.measure = width;
            if let Some(frame) = self.facing {
                if frame.mode != format.body.writing {
                    Arc::make_mut(&mut format.body).writing = frame.mode;
                }
                format.max_depth = frame.room.or(format.max_depth);
            }
            format.max_depth = depth.or(format.max_depth);
        }
        let made = self.make(&page, items, job);
        for (format, room) in page.formats.iter_mut().zip(rooms) {
            format.max_depth = room;
        }
        self.sheet = Some(page);
        let Some(made) = made? else { return Ok(false) };
        let mut found = BTreeMap::<BlockId, VecDeque<Content>>::new();
        for item in made.into_iter().filter(|item| !supple(item)) {
            found.entry(item.id).or_default().push_back(item.content);
        }
        let old = || items.iter().filter(|item| !supple(item));
        let mut counts = BTreeMap::<BlockId, usize>::new();
        old().for_each(|item| *counts.entry(item.id).or_default() += 1);
        if counts.iter().any(|(id, n)| found.get(id).is_none_or(|list| list.len() != *n)) {
            return Ok(false);
        }
        for (n, item) in items.iter_mut().enumerate().filter(|(_, item)| !supple(item)) {
            if let Some(content) = found.get_mut(&item.id).and_then(VecDeque::pop_front) {
                item.content = match (&item.content, content) {
                    (Content::Inset(old), Content::Inset(new)) if cut && n == 0 => {
                        let resumed = self.resumed(old, at.line, &new, job)?;
                        Content::Inset(resumed.map_or_else(|| old.clone(), Arc::new))
                    }
                    (_, content) => content,
                };
            }
        }
        Ok(true)
    }

    /// A box at the measure of `next` from one of its rows on.
    fn resumed(&mut self, old: &Frame, row: usize, next: &Frame, job: &Job<'_>) -> Result<Option<Frame>> {
        old.resumed(row, next, &mut |child, line, inner| {
            let base = self.work.measured.get(child.id.chapter).and_then(|c| c.get(child.id.index)?.as_deref());
            let Content::Text { paragraph, generated, .. } = &child.content else { return Ok(None) };
            let mut paragraph = paragraph.clone();
            // What cannot be broken again keeps its lines, and the rest of
            // the box takes the new measure.
            let Some(base) = base.filter(|_| generated.is_none()) else { return Ok(Some(paragraph)) };
            job.cancel.check()?;
            super::tail(self.worker, base, &base.style, &mut paragraph, line, &Measures::uniform(&inner))?;
            self.stats.measured += 1;
            Ok(Some(paragraph))
        })
    }

    fn make(&mut self, page: &Prepared, items: &[Item], job: &Job<'_>) -> Result<Option<Vec<Item>>> {
        let Some(opening) = page.opening.as_ref() else { return Ok(None) };
        let (mut wanted, mut keys) = (BTreeSet::new(), BTreeSet::new());
        for item in items.iter().filter(|item| !supple(item)) {
            wanted.insert(item.id.index);
            placed(item, &mut keys);
        }
        let again = Again { page, opening, wanted, placed: keys };
        // The page keeps its measures of full size. A trial leaves no trace.
        let blocks = &page.source.blocks;
        let range = blocks.start..blocks.end.min(self.work.measured[page.chapter].len());
        let kept = self.work.measured[page.chapter][range.clone()].to_vec();
        let ends = (self.work.media.len(), self.work.callout_overflows.len());
        let mut quiet = |_: crate::runtime::Progress<'_>| ();
        let mut job = Job { cancel: job.cancel, report: &mut quiet, pass: job.pass };
        let made = measure::again(self.plan, self.worker, self.stats, self.work, &mut job, &again);
        self.work.measured[page.chapter][range].clone_from_slice(&kept);
        self.work.media.truncate(ends.0);
        self.work.callout_overflows.truncate(ends.1);
        made.map(Some)
    }
}
