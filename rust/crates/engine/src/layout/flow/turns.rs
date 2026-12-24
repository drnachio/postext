//! Text in a main column and a side column can cross the same boundary
//! several times. Change the measure at the cursor that really receives
//! the text, including a retry after a keep or a balance trial.
use super::{Content, Geometry, Item, Job, Pagination, Plan, Slice, fixed, floats, placement_with};
use crate::{
    CancellationToken, Composer, Error, Measures, Paragraph, Result, Statistics,
    layout::{Measured, Working},
    vdt::{LineRole, Role},
};
use postext_layout::paginate::ColumnTurn;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const WIDTH_TOLERANCE: f64 = 0.5;

pub(in crate::layout) fn eligible(role: &Role) -> bool {
    matches!(role, Role::Paragraph | Role::Quote | Role::ListItem(_) | Role::Heading(_))
}

/// One set of float reservations. A subsequent pass can change the
/// column at which an earlier paragraph starts, including its first
/// line, so restore the original measurement before trying again.
pub(super) struct Fitting<'a, 'p> {
    pub plan: &'a Plan<'p>,
    pub worker: &'a mut Composer,
    pub work: &'a Working<'p>,
    pub figures: &'a mut floats::widths::Widths,
    pub stats: &'a mut Statistics,
    pub original: &'a mut BTreeMap<usize, Paragraph>,
    /// Paragraphs that balancing set a line longer or shorter.
    pub keep: BTreeSet<usize>,
}

impl<'p> Fitting<'_, 'p> {
    /// The same measurements for one more placement.
    pub fn again(&mut self) -> Fitting<'_, 'p> {
        Fitting {
            plan: self.plan,
            worker: self.worker,
            work: self.work,
            figures: self.figures,
            stats: self.stats,
            original: self.original,
            keep: self.keep.clone(),
        }
    }
    pub fn fit(&mut self, items: &mut [Item], proposals: &[Slice], slots: &floats::widths::Slots) -> Result<bool> {
        self.figures.fit(self.plan, self.worker, items, proposals, slots)
    }
}

pub(super) fn place(
    plan: &Geometry<'_>,
    items: &mut [Item],
    seats: &floats::Seats<'_>,
    job: &Job<'_>,
    fit: Option<&mut Fitting<'_, '_>>,
) -> Result<Pagination> {
    let page = &plan.styles.page;
    let Some(fit) = fit.filter(|_| page.side.is_some() && page.side_text) else {
        return placement_with(plan, items, seats, job, None);
    };
    let slots = page.frames(0, plan.styles.body.rtl);
    let [main, side] = slots.as_slice() else { return placement_with(plan, items, seats, job, None) };
    let widths = [page.writing.measure(*main), page.writing.measure(*side)];
    if (widths[0] - widths[1]).abs() <= WIDTH_TOLERANCE {
        return placement_with(plan, items, seats, job, None);
    }
    for (index, prior) in std::mem::take(fit.original) {
        let item = &mut items[index];
        // A tracking change selected by the final balancing pass
        // belongs to that paragraph even on a retry.
        if !fit.keep.contains(&index)
            && let Content::Text { paragraph, .. } = &mut item.content
        {
            *paragraph = prior;
        }
    }
    let mut turns = Turns {
        widths,
        worker: fit.worker,
        measured: &fit.work.measured,
        cancel: job.cancel,
        stats: fit.stats,
        proposals: fit.original,
        active: None,
        failure: None,
    };
    let result = placement_with(plan, items, seats, job, Some(&mut turns))?;
    turns.check()?;
    // Exchange each winning proposal for the previous measurement.
    // The next reservation pass can reset just these paragraphs.
    for (&index, proposal) in turns.proposals.iter_mut() {
        if let Content::Text { paragraph, .. } = &mut items[index].content {
            std::mem::swap(paragraph, proposal);
        }
    }
    Ok(result)
}

struct Current {
    index: usize,
    width: f64,
    paragraph: Paragraph,
}

pub(super) struct Turns<'a> {
    widths: [f64; 2],
    worker: &'a mut Composer,
    measured: &'a [Vec<Option<Arc<Measured>>>],
    stats: &'a mut Statistics,
    cancel: &'a CancellationToken,
    proposals: &'a mut BTreeMap<usize, Paragraph>,
    active: Option<Current>,
    failure: Option<Error>,
}

impl Turns<'_> {
    pub fn begin(&mut self) {
        self.active = None;
    }

    /// The text from item `index` on is about to be set again.
    pub fn forget(&mut self, index: usize) {
        self.proposals.split_off(&index);
    }

    pub fn length(&self, index: usize) -> Option<usize> {
        self.proposals.get(&index).map(|p| p.lines.len())
    }

    pub fn check(&mut self) -> Result<()> {
        self.failure.take().map_or(Ok(()), Err)
    }

    pub fn lines(
        &mut self,
        items: &[Item],
        offset: usize,
        continuation: usize,
        record: bool,
        t: ColumnTurn,
    ) -> Option<u32> {
        if self.failure.is_some() {
            return Some(0);
        }
        let index = offset + t.block;
        let skip = if t.block == 0 { continuation } else { 0 };
        match self.visit(&items[t.block], index, skip, record, t) {
            Ok(n) => n,
            Err(e) => {
                self.failure = Some(e);
                Some(0)
            }
        }
    }

    fn visit(&mut self, item: &Item, index: usize, skip: usize, record: bool, t: ColumnTurn) -> Result<Option<u32>> {
        let Content::Text { paragraph, kind: LineRole::Body, generated: None, .. } = &item.content else {
            return Ok(None);
        };
        if item.style.span || !eligible(&item.role) {
            return Ok(None);
        }
        let id = item.id;
        let Some(base) = self.measured.get(id.chapter).and_then(|v| v.get(id.index)).and_then(Option::as_deref) else {
            return Ok(None);
        };
        if !Arc::ptr_eq(&base.paragraph.lines, &paragraph.lines)
            || (base.width - self.widths[0]).abs() > WIDTH_TOLERANCE
            || base.poem.is_some()
        {
            return Ok(None);
        }
        let width = self.widths[t.column as usize];
        let first = t.first_line as usize + skip;
        let mut current = self.active.take().filter(|v| v.index == index);
        let next = if first == 0 {
            // The whole paragraph can move back into its original
            // measure after a heading rewind or a tight reservation.
            if (width - base.width).abs() <= WIDTH_TOLERANCE {
                if record {
                    self.proposals.remove(&index);
                }
                return Ok(Some(paragraph.lines.len() as u32));
            }
            self.cancel.check()?;
            self.stats.measured += 1;
            base.reflow(self.worker, &base.style, &Measures::uniform(&width))?
        } else {
            let mut p = match current.take() {
                Some(c) if (c.width - width).abs() <= WIDTH_TOLERANCE => {
                    self.active = Some(c);
                    return Ok(None);
                }
                Some(c) => c.paragraph,
                // On the last sheet, the earlier trial may have
                // measured the remaining text at several widths.
                None if skip > 0 => self.proposals.get(&index).unwrap_or(paragraph).clone(),
                None if (base.width - width).abs() <= WIDTH_TOLERANCE => return Ok(None),
                None => paragraph.clone(),
            };
            self.cancel.check()?;
            fixed::tail(self.worker, base, &base.style, &mut p, first, &Measures::uniform(&width))?;
            self.stats.measured += 1;
            p
        };
        let count = next.lines.len();
        if count <= first {
            return Err(Error::Layout("column reflow lost the unplaced text".into()));
        }
        let remaining = u32::try_from(count - skip).map_err(|_| Error::Limit("paragraph lines"))?;
        if record {
            self.proposals.insert(index, next.clone());
        }
        self.active = Some(Current { index, width, paragraph: next });
        Ok(Some(remaining))
    }
}
