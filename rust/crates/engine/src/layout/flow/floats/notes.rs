//! Anchor column notes to the slice containing their first citation.
//! An earlier column may need to stay short when reserving a note
//! moves its marker onto the next page.
mod pending;
use super::super::fixed::Sheet;
use super::{BTreeMap, Content, Geometry, Item, Pagination, Slice, Space};
use crate::{
    BlockId, Error, Result,
    layout::{Control, Plan},
    runtime::Job,
    style::dim,
    vdt::{LineRole, Role},
};

fn sheet_passages(sheet: &Sheet, visit: &mut impl FnMut(BlockId, usize)) {
    for f in sheet.fragments.iter() {
        if let Some(line) = f.lines.iter().find(|line| line.role == LineRole::Body) {
            visit(f.block, line.line.source.start);
        }
    }
}

type Frame = (u32, u32);

pub(super) struct Citation {
    owner: BlockId,
    offset: usize,
    pub item: usize,
}

#[derive(Clone, Copy)]
enum Site {
    Body(usize),
    Inset(usize),
    Sheet,
}

#[derive(Clone, Copy)]
struct Location {
    frame: Frame,
    from: usize,
    site: Site,
}

impl Location {
    // The part before a direct call stays put if its note cannot fit.
    // Charge only the lines before that call within a split paragraph.
    fn preceding(self, note: &Citation, flow: &Pagination, items: &[Item], prior: &Space) -> Option<f64> {
        let Site::Body(index) = self.site else { return None };
        let s = &flow.slices[index];
        let Content::Text { paragraph, .. } = &items[s.item].content else { return None };
        let lines = paragraph.lines.get(s.lines.clone())?;
        let line = lines.iter().rposition(|l| l.source.start <= note.offset).unwrap_or(0);
        if line == 0
            && !index.checked_sub(1).is_some_and(|i| {
                let previous = &flow.slices[i];
                (previous.page, previous.column) == (s.page, s.column)
            })
        {
            // Moving a first line because of its own space above
            // would repeat the same move on every fresh page.
            return Some(0.);
        }
        let top = prior.slot(self.frame.0, self.frame.1).head;
        Some((s.y - top + lines[..line].iter().map(|l| l.height).sum::<f64>()).max(0.))
    }
}

struct Trace(BTreeMap<BlockId, Vec<Location>>);

impl Trace {
    fn first(&self, note: &Citation) -> Result<Location> {
        let slices = self.0.get(&note.owner).map_or(&[][..], Vec::as_slice);
        slices
            .iter()
            .rev()
            .find(|at| at.from <= note.offset)
            .or_else(|| slices.first())
            .copied()
            .ok_or_else(|| Error::Layout("a note lost its citing text during pagination".into()))
    }
}

#[derive(Clone, Default)]
pub(super) struct Reservations {
    locations: BTreeMap<usize, Frame>,
    pub limits: BTreeMap<Frame, f64>,
    // These are the only reservations on the closing sheet, and all
    // are priced below the last inset after its cuts have been chosen.
    pub(super) terminal: Option<(u32, usize)>,
}

impl Reservations {
    fn cap(&mut self, frame: Frame, depth: f64) {
        self.limits.entry(frame).and_modify(|h| *h = h.min(depth)).or_insert(depth);
    }
}

// Associate each passage with the enclosing solver slice and the
// source offset of its first line, including nested and split boxes.
fn passages(item: &Item, rows: Option<crate::layout::inset::Span>, visit: &mut impl FnMut(BlockId, usize)) {
    match &item.content {
        Content::Control(Control::Sheets(set)) => {
            for sheet in &set.pages {
                sheet_passages(sheet, visit);
            }
        }
        Content::Inset(frame) => {
            for p in frame.pieces(rows.unwrap_or_else(|| (0..frame.rows()).into())) {
                passages(p.item, Some(p.rows), visit);
            }
        }
        Content::Text { paragraph, .. } if !matches!(item.role, Role::Note(_)) => {
            if let Some(line) = paragraph.lines.get(rows.map_or(0, |r| r.start.row)) {
                visit(item.id, line.source.start);
            }
        }
        _ => (),
    }
}

pub(super) fn take(items: &mut Vec<Item>, plan: &Plan<'_>, extra: &mut Vec<Item>) -> Vec<Citation> {
    if plan.outline.notes.is_empty() || plan.styles.settings["footnotes"]["placement"] == "chapterEnd" {
        return Vec::new();
    }
    let mut notes = Vec::new();
    let mut offsets = BTreeMap::new();
    for item in items.iter() {
        passages(item, None, &mut |owner, _| {
            let b = plan.chapters[owner.chapter].block(owner.index).unwrap();
            for (i, span) in b.text.spans.iter().enumerate() {
                if let Some(key) = plan.outline.note_key(owner, i, &span.role) {
                    offsets
                        .entry((owner.chapter, key.clone()))
                        .or_insert_with(|| (owner, b.text.original(span.range.start).unwrap_or(0)));
                }
                if let Some(key) = plan.outline.links.call(owner, i) {
                    offsets
                        .entry((owner.chapter, key.clone()))
                        .or_insert_with(|| (owner, b.text.original(span.range.end - 1).unwrap_or(0)));
                }
            }
        });
    }
    items.retain(|item| {
        let Role::Note(key) = &item.role else { return true };
        let k = (item.id.chapter, key.clone());
        let Some(&(owner, offset)) = offsets.get(&k) else { return true };
        notes.push(Citation { owner, offset, item: extra.len() });
        extra.push(item.clone());
        false
    });
    notes
}

struct Stack {
    depth: f64,
    direct: bool,
    parts: Vec<(usize, std::ops::Range<usize>, f64)>,
}

impl Stack {
    fn continued(&self) -> bool {
        self.parts.first().is_some_and(|(_, range, _)| range.start > 0)
    }
}

pub(super) fn reserve(
    plan: &Geometry<'_>,
    notes: &[Citation],
    items: &[Item],
    flow: &Pagination,
    prior: &Space,
    space: &mut Space,
    job: &Job<'_>,
) -> Result<()> {
    if notes.is_empty() {
        return Ok(());
    }
    let style = &plan.styles.page;
    let settings = &plan.styles.settings["footnotes"];
    let spread = settings["placement"] == "spread";
    let size = plan.styles.body.text.size;
    let head = plan.styles.note.before
        + if settings["separator"]["enabled"] == false {
            0.
        } else {
            dim(&settings["separator"]["lineWidth"], style.dpi, size, 0.).max(0.)
        };
    let frames = style.frames(0, plan.styles.body.rtl);
    let frame = frames[0];
    let capacity = style.writing.depth(frame);
    let count = frames.len() as u32;
    // Keep slice history only for actual citing blocks. On a long
    // publication one note must not allocate a row for every paragraph.
    let mut trace = Trace(notes.iter().map(|n| (n.owner, Vec::new())).collect());
    let mut has_pending = false;
    let mut visit = |frame: Frame, id: BlockId, from: usize, site: Site| {
        if let Some(places) = trace.0.get_mut(&id) {
            has_pending |= matches!(site, Site::Inset(_));
            places.push(Location { frame, from, site });
        }
    };
    let mut last_page = 0;
    for (index, s) in flow.slices.iter().enumerate() {
        let item = &items[s.item];
        let frame = (s.page as u32, s.column as u32);
        let span = flow.stream(s).copied().unwrap_or_else(|| s.lines.clone().into());
        let site = if matches!(item.content, Content::Inset(_)) { Site::Inset(index) } else { Site::Body(index) };
        passages(item, Some(span), &mut |id, from| visit(frame, id, from, site));
        last_page = last_page.max(s.page as u32);
    }
    // A fixed page has no ordinary solver slices. Its actual fragments
    // identify both halves of a spread and every continuation separately.
    for (&page, &(item, k)) in &flow.fixed {
        job.cancel.check()?;
        if matches!(items[item].content, Content::Control(Control::Comic { .. })) {
            last_page = last_page.max(page as u32);
            continue;
        }
        let Content::Control(Control::Sheets(set)) = &items[item].content else { return Err(Error::InvalidPosition) };
        let leaf = &set.pages[k];
        let frame = (page as u32, 0);
        sheet_passages(leaf, &mut |id, from| visit(frame, id, from, Site::Sheet));
        last_page = last_page.max(frame.0);
    }
    let depth_at = |page: u32| {
        let index = page as usize;
        let Some(&(i, k)) = flow.fixed.get(&index) else { return capacity };
        let Content::Control(Control::Sheets(set)) = &items[i].content else { return capacity };
        let style = &set.pages[k].style;
        style.writing.depth(style.content_area(index))
    };
    space.notes.limits.clone_from(&prior.notes.limits);
    let destinations = if has_pending {
        pending::Settings { capacity, head, columns: count, spread, prior }.routes(
            notes,
            items,
            flow,
            &trace,
            &mut space.notes,
            job,
        )?
    } else {
        BTreeMap::new()
    };
    // A terminal inset can send its calls past the final body slice.
    // These new frames owe no space to an imaginary receiving row.
    let last_inset = flow
        .slices
        .last()
        .filter(|s| matches!(items[s.item].content, Content::Inset(_)))
        .map(|s| (s.page as u32, s.column as u32));
    let mut terminal = last_inset.and_then(|(page, _)| {
        let last = flow.slices.last()?;
        (0..count)
            .all(|c| {
                let band = space.slot(page, c);
                band.head == 0. && band.foot == 0.
            })
            .then_some((page, last.item))
    });
    let mut stacks = BTreeMap::<Frame, Stack>::new();
    for note in notes {
        job.cancel.check()?;
        let site = trace.first(note)?;
        let (mut page, mut column) = destinations.get(&note.item).copied().unwrap_or(site.frame);
        let item = &items[note.item];
        let leading = item.height();
        let body = plan.styles.body.text.leading;
        let oversized =
            postext_layout::paginate::note_rows(depth_at(page), body, head, leading, item.lines()) < item.lines();
        // The text before the citing line has already been accepted.
        // Price the definition against the space left at that line.
        // Otherwise removing its full height from the old column first
        // can also evict an unrelated paragraph. Deferred insets and
        // spread halves have their own reservation policy.
        if (oversized || !spread)
            && let Some(stop) = site.preceding(note, flow, items, prior)
            && stop > 0.
            && (oversized || {
                let frame = (page, column);
                let band = space.slot(page, column);
                let before = stacks.get(&frame).map_or(head, |s| s.depth + item.style.after.max(0.));
                postext_layout::paginate::note_rows(
                    depth_at(page) - band.head - band.foot,
                    stop + body,
                    before,
                    leading,
                    item.lines(),
                ) < item.lines()
            })
        {
            space.notes.cap((page, column), stop);
            if column + 1 < count {
                column += 1;
            } else {
                column = 0;
                page += 1;
            }
        } else if spread && page % 2 == 1 && page < last_page && (!oversized || !matches!(site.site, Site::Body(_))) {
            page += 1;
            column = 0;
        }
        let anchor = (page, column);
        space.notes.locations.insert(note.item, anchor);
        if let Some(&old) = prior.notes.locations.get(&note.item)
            && old < anchor
            && prior.bands.contains_key(&old)
        {
            let h = prior.area(old.0, old.1, depth_at(old.0)).1;
            space.notes.cap(old, h);
        }
        let mut start = 0;
        while start < item.lines() {
            job.cancel.check()?;
            if page as usize >= plan.max_pages {
                return Err(Error::Limit("note pages"));
            }
            let fixed = flow.fixed.contains_key(&(page as usize));
            if fixed && (page, column) != anchor {
                page += 1;
                column = 0;
                continue;
            }
            let frame = (page, column);
            let band = space.slot(page, column);
            let current = stacks.get(&frame);
            let before = current.map_or(head, |s| s.depth + item.style.after.max(0.));
            // Leave room for the citing line. A very long definition
            // continues in the next frame and keeps its source ranges.
            let note_only = destinations.contains_key(&note.item) && last_inset.is_some_and(|end| frame > end);
            let keep = if frame == anchor && !note_only { plan.styles.body.text.leading } else { 0. };
            let room = depth_at(page) - band.head - band.foot;
            let fit = postext_layout::paginate::note_rows(room, keep, before, leading, item.lines() - start);
            if fit == 0
                && frame == site.frame
                && keep > 0.
                && current.is_some_and(Stack::continued)
                && let Some(stop) = site.preceding(note, flow, items, prior)
            {
                // A continuation that leaves no space for a new caller
                // and its own note moves that caller to the next frame.
                space.notes.cap(frame, stop);
            }
            if fit == 0 && band.foot + band.head == 0. && current.is_none() && keep == 0. {
                return Err(Error::Layout("note separator and one line exceed a full frame".into()));
            }
            if fit > 0 {
                if let Some((sheet, last)) = terminal
                    && page == sheet
                    && !matches!(site.site, Site::Inset(i) if flow.slices[i].item == last)
                {
                    terminal = None;
                }
                let end = start + fit;
                let stack = stacks.entry(frame).or_insert_with(|| Stack { depth: 0., parts: Vec::new(), direct: true });
                stack.direct &= !spread && matches!(site.site, Site::Body(_)) && start == 0 && end == item.lines();
                stack.parts.push((note.item, start..end, before));
                stack.depth = before + (end - start) as f64 * leading;
                start = end;
            }
            if !fixed && column + 1 < count {
                column += 1
            } else {
                column = 0;
                page += 1;
            }
        }
    }
    space.notes.terminal = terminal;
    for ((page, column), stack) in stacks {
        let band = space.bands.entry((page, column)).or_default();
        band.direct_notes = stack.direct && band.foot == 0.;
        band.foot += stack.depth;
        let top = depth_at(page) - band.foot;
        for (item, lines, offset) in stack.parts {
            let depth = items[item].height() * lines.len() as f64;
            space.placed.push(Slice {
                item,
                page: page as usize,
                column: column as usize,
                lines,
                y: top + offset,
                depth,
                wide: false,
                before: 0.,
                grid_end: false,
                floating: true,
            });
        }
    }
    Ok(())
}
