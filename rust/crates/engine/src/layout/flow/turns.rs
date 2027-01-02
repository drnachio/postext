//! Text in a main column and a side column can cross the same boundary
//! several times. Change the measure at the cursor that really receives
//! the text, including a retry after a keep or a balance trial.
use super::{Content, Geometry, Item, Job, Pagination, Plan, Slice, fixed, floats, kept::Kept, others, placement_with};
use crate::{
    CancellationToken, Composer, Error, Measures, Paragraph, Result, Statistics,
    layout::{Measured, Working},
    vdt::{LineRole, Role},
};
use postext_layout::paginate::{AGAIN, ColumnTurn, FlowMargins};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

mod rows;
use rows::Rows;

const WIDTH_TOLERANCE: f64 = 0.5;

pub(in crate::layout) fn eligible(role: &Role) -> bool {
    matches!(role, Role::Paragraph | Role::Quote | Role::ListItem(_) | Role::Heading(_) | Role::Note(_))
}

/// A generated chapter note shares a block address with its caller, but
/// has its own numbered text. Only its first column carries a QR code.
pub(super) fn generated_note(item: &Item) -> Option<(&crate::vdt::Generated, &Paragraph)> {
    let Content::Text { paragraph, generated: Some(note), .. } = &item.content else { return None };
    matches!(item.role, Role::Note(_)).then_some((note, paragraph))
}

/// One set of float reservations. A subsequent pass can change the
/// column at which an earlier paragraph starts, including its first
/// line, so restore the original measurement before trying again.
pub(super) struct Fitting<'a, 'p> {
    pub plan: &'a Plan<'p>,
    pub worker: &'a mut Composer,
    pub work: &'a Working<'p>,
    pub figures: &'a mut floats::widths::Widths,
    pub others: &'a others::Others,
    pub stats: &'a mut Statistics,
    pub original: &'a mut BTreeMap<usize, Paragraph>,
    /// What the placements leave to the decision about later edits.
    pub trace: &'a mut Trace,
    /// Paragraphs that balancing set a line longer or shorter, and the
    /// measure they were set at.
    pub keep: BTreeMap<usize, f64>,
    /// The placement before, when this one changes a few of its items.
    pub kept: Option<&'a mut Kept>,
}

/// What no line of the last placement shows, and an edit has to know.
#[derive(Default)]
pub(super) struct Trace {
    /// Items whose lines were broken for another place.
    pub tried: BTreeSet<usize>,
    /// What each chapter asks of balancing.
    pub asks: Vec<super::Asks>,
    /// A decision belongs to more than one chapter.
    pub whole: bool,
}

impl<'p> Fitting<'_, 'p> {
    /// The same measurements for one more placement.
    pub fn again(&mut self) -> Fitting<'_, 'p> {
        Fitting {
            plan: self.plan,
            worker: self.worker,
            work: self.work,
            figures: self.figures,
            others: self.others,
            stats: self.stats,
            original: self.original,
            trace: self.trace,
            keep: self.keep.clone(),
            kept: None,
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
    let guard = Guard::read(&plan.styles.settings["bodyText"]["hyphenateAcrossColumns"]);
    let slots = page.frames(0, plan.styles.body.rtl);
    let widths = slots.iter().map(|f| page.writing.measure(*f)).collect::<Vec<_>>();
    let uniform = widths.iter().all(|w| (w - widths[0]).abs() <= WIDTH_TOLERANCE);
    let uneven = page.side.is_some() && page.side_text && !uniform;
    let part = others::taken(plan.styles, items);
    let sets = uneven || part.is_some() || guard.is_some() || seats.beside();
    let Some(fit) = fit else { return placement_with(plan, items, seats, job, None, None) };
    let kept = fit.kept.as_deref_mut();
    if !sets {
        return placement_with(plan, items, seats, job, None, kept);
    }
    for (index, prior) in std::mem::take(fit.original) {
        let item = &mut items[index];
        if let Content::Text { paragraph, .. } = &mut item.content {
            *paragraph = prior;
        }
    }
    // Two references in one paragraph can have different notes. Index
    // by flow item, leaving the source block's measurement untouched.
    let mut notes = BTreeMap::new();
    if (uneven || part.is_some()) && plan.styles.settings["footnotes"]["placement"] == "chapterEnd" {
        for (index, item) in items.iter().enumerate() {
            let Some((note, paragraph)) = generated_note(item) else { continue };
            let Some(block) = plan.chapters.get(item.id.chapter).and_then(|c| c.block(item.id.index)) else { continue };
            let base =
                Measured::new(note.text.clone(), block.length.utf16, item.style.clone(), widths[0], paragraph.clone());
            notes.insert(index, base);
        }
    }
    let mut turns = Turns {
        widths,
        part: part.unwrap_or(f64::INFINITY),
        others: fit.others,
        wide: BTreeMap::new(),
        uniform,
        guard,
        full: page.writing.depth(page.content_area(0)),
        below: (super::gap_below(plan), plan.styles.page.banded()),
        asked: None,
        worker: fit.worker,
        measured: &fit.work.measured,
        notes: &notes,
        cancel: job.cancel,
        stats: fit.stats,
        proposals: fit.original,
        tried: &mut fit.trace.tried,
        keep: &fit.keep,
        shaped: BTreeMap::new(),
        active: None,
        refused: None,
        crowded: None,
        sent: None,
        failure: None,
    };
    let mut result = placement_with(plan, items, seats, job, Some(&mut turns), kept)?;
    turns.check()?;
    // Exchange each winning proposal for the previous measurement.
    // The next reservation pass can reset just these paragraphs.
    for (&index, proposal) in turns.proposals.iter_mut() {
        // A wide opening owns its own symbol. Its continuations share
        // the final breaks and keep the original first-line offsets.
        if generated_note(&items[index]).is_some_and(|(g, _)| g.code.is_some()) {
            for (_, piece) in result.pieces.range_mut((index, 0)..=(index, usize::MAX)) {
                if let Content::Text { paragraph, .. } = &mut Arc::make_mut(piece).content {
                    *paragraph = proposal.clone();
                }
            }
        }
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
    /// Lines, counted from one, that were broken again to end on a word.
    guarded: Vec<usize>,
    /// What each line loses beside an object.
    insets: floats::Insets,
}

/// Which ends of a column keep a divided word off their last line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Guard {
    Columns,
    Pages,
}

impl Guard {
    fn read(value: &serde_json::Value) -> Option<Self> {
        match value.as_str() {
            Some("withinPage") => Some(Self::Pages),
            _ => (*value == false).then_some(Self::Columns),
        }
    }
}

/// Whether a word is kept whole at the foot of a column.
pub(in crate::layout) fn guarded(styles: &crate::Styles) -> bool {
    Guard::read(&styles.settings["bodyText"]["hyphenateAcrossColumns"]).is_some()
}

/// Where a column cuts a paragraph.
pub(super) struct Ends {
    /// Lines the column takes, of those that `remaining` counts.
    pub at: u32,
    pub remaining: u32,
    /// Columns of the page that can still take text after this one.
    pub later: usize,
}

pub(super) struct Turns<'a> {
    widths: Vec<f64>,
    /// The measure of a part page that text stands in.
    part: f64,
    pub others: &'a others::Others,
    /// Items that take another measure, and which one (`Others::choice`).
    wide: BTreeMap<usize, bool>,
    uniform: bool,
    guard: Option<Guard>,
    /// Paragraphs with a line more or less, and their measure.
    keep: &'a BTreeMap<usize, f64>,
    /// Depth of a full column.
    full: f64,
    /// The gap under a resource set in the text.
    below: (Option<f64>, bool),
    /// The paragraph and first line whose end was looked at last.
    asked: Option<(usize, usize)>,
    worker: &'a mut Composer,
    measured: &'a [Vec<Option<Arc<Measured>>>],
    notes: &'a BTreeMap<usize, Measured>,
    stats: &'a mut Statistics,
    cancel: &'a CancellationToken,
    proposals: &'a mut BTreeMap<usize, Paragraph>,
    tried: &'a mut BTreeSet<usize>,
    /// What the lines of a proposal lose beside an object.
    shaped: BTreeMap<usize, floats::Insets>,
    active: Option<Current>,
    /// The item and first line that go under an object, not beside it.
    refused: Option<(usize, usize)>,
    /// First row without room for a word beside the objects.
    crowded: Option<CrowdedLine>,
    /// The same, while the place under the object is looked at.
    sent: Option<(usize, usize)>,
    failure: Option<Error>,
}

/// The first line that cannot be set in the remaining measure.
#[derive(Clone, Copy)]
pub(super) struct CrowdedLine {
    pub row: usize,
    /// The actual start, after paragraph spacing in a pierced column.
    pub top: Option<f64>,
    pub leading: f64,
    pub minimum: f64,
}

impl<'a> Turns<'a> {
    pub fn begin(&mut self) {
        self.active = None;
        self.asked = None;
    }

    /// The measure of the column that receives the text.
    fn width(&self, t: ColumnTurn) -> f64 {
        // A part page as wide as every column has no measure of its own.
        let part = self.others.part.get() == Some(t.page) && self.part.is_finite();
        if part { self.part } else { self.widths[t.column as usize] }
    }

    pub fn columns(&self) -> u32 {
        self.widths.len() as u32
    }

    /// The text from item `index` on is about to be set again.
    pub fn forget(&mut self, index: usize) {
        self.proposals.split_off(&index);
        self.shaped.split_off(&index);
    }

    /// The paragraphs that some items have broken again.
    pub fn broken(&self, items: std::ops::Range<usize>) -> BTreeMap<usize, Paragraph> {
        self.proposals.range(items).map(|(&i, p)| (i, p.clone())).collect()
    }

    pub fn restore(&mut self, broken: &BTreeMap<usize, Paragraph>) {
        self.proposals.extend(broken.iter().map(|(&i, p)| (i, p.clone())));
    }

    /// The item at the measure of the wide column, if it stands there.
    pub fn chosen(&self, index: usize) -> Option<&'a Arc<Item>> {
        self.wide.get(&index).and_then(|&part| self.others.set(index, part))
    }

    pub fn length(&self, index: usize) -> Option<usize> {
        self.proposals.get(&index).map(|p| p.lines.len()).or_else(|| self.chosen(index).map(|o| o.lines()))
    }

    /// The paragraph of an item as the open column breaks it.
    pub fn current(&self, index: usize) -> Option<&Paragraph> {
        self.active.as_ref().filter(|c| c.index == index).map(|c| &c.paragraph)
    }

    /// Whether the text goes under the objects of its column.
    pub fn under(&mut self, index: usize, first: usize) -> bool {
        self.sent = self.refused.take_if(|at| *at == (index, first));
        self.sent.is_some()
    }

    /// Which row of the unplaced text ran out of room.
    pub fn crowded(&self) -> Option<CrowdedLine> {
        self.crowded
    }

    /// The height of an object in the column that would receive it.
    pub fn height(&self, items: &[Item], offset: usize, t: ColumnTurn) -> Option<f64> {
        let index = offset + t.block;
        self.others
            .wide(index)
            .map(|_| self.others.at(index, (t.page, t.column)).map_or(&items[t.block], |o| o).height().max(0.005))
    }

    /// The space around an object that one of its columns has lines beside.
    pub fn margins(&self, items: &[Item], offset: usize, t: ColumnTurn) -> Option<FlowMargins> {
        let (index, item) = (offset + t.block, &items[t.block]);
        self.others.wide(index).filter(|o| o.wrap().is_some() || item.wrap().is_some())?;
        let shown = self.others.at(index, (t.page, t.column)).map_or(item, |o| o);
        let (style, carry) = (&shown.style, super::owed_below(self.below, shown));
        let bottom = if carry.is_some() && !super::inline(shown) { 0. } else { style.after.max(0.) };
        Some(FlowMargins { top: style.before, bottom, carry, snap: style.snap })
    }

    /// A box goes on in a column of another width, from one of its rows.
    pub fn resume(&mut self, prior: &Item, row: usize, next: &Item) -> Result<Option<Item>> {
        let (Content::Inset(a), Content::Inset(b)) = (&prior.content, &next.content) else { return Ok(None) };
        let frame = a.resumed(row, b, &mut |child, line, inner| {
            let base = self.measured.get(child.id.chapter).and_then(|c| c.get(child.id.index)?.as_deref());
            let Content::Text { paragraph, generated: None, .. } = &child.content else { return Ok(None) };
            let Some(base) = base.filter(|b| b.poem.is_none()) else { return Ok(None) };
            self.cancel.check()?;
            let mut p = paragraph.clone();
            fixed::tail(self.worker, base, &base.style, &mut p, line, &Measures::uniform(&inner))?;
            self.stats.measured += 1;
            Ok(Some(p))
        })?;
        Ok(frame.map(|f| Item { content: Content::Inset(Arc::new(f)), ..next.clone() }))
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
        let first = t.first_line as usize + skip;
        let alternate = self.others.wide(index).is_some();
        if first == 0 && alternate {
            let other = self.others.at(index, (t.page, t.column));
            if record && other.is_some() {
                self.wide.insert(index, self.others.choice(index, (t.page, t.column)) == Some(true));
            } else if record {
                self.wide.remove(&index);
            }
            let shown = other.map_or(item, |o| o);
            if let Some((_, opening)) = generated_note(shown) {
                if record {
                    self.proposals.remove(&index);
                }
                // At a turn the address gets the whole measure, even
                // when the next column is just as wide as the first.
                self.active = Some(Current {
                    index,
                    width: 0.,
                    paragraph: opening.clone(),
                    guarded: vec![],
                    insets: floats::Insets::new(),
                });
            }
            return Ok(Some(shown.lines() as u32));
        }
        let (base, paragraph) = if alternate {
            let Some(base) = self.notes.get(&index) else { return Ok(None) };
            let Some((_, paragraph)) = generated_note(self.chosen(index).map_or(item, |o| o)) else { return Ok(None) };
            (base, paragraph)
        } else {
            let Some(pair) = self.source(item, index) else { return Ok(None) };
            pair
        };
        let own = self.keep.get(&index).copied().unwrap_or(base.width);
        let width = self.width(t);
        let mut current = self.active.take().filter(|v| v.index == index);
        if self.uniform && self.others.part.get().is_none() && (base.width - width).abs() <= WIDTH_TOLERANCE {
            // Only a paragraph broken again for its ends has other lines.
            if skip > 0 && current.is_none() {
                let set = self.proposals.get(&index).cloned();
                current = set.map(|paragraph| Current {
                    index,
                    width,
                    paragraph,
                    guarded: vec![],
                    insets: self.shape(index),
                });
            }
            let count = current.as_ref().map(|c| (c.paragraph.lines.len() - skip) as u32);
            if first == 0 && count.is_none() && record {
                self.proposals.remove(&index);
                self.shaped.remove(&index);
            }
            self.active = current;
            return Ok(count);
        }
        if first == 0
            && current.as_ref().is_some_and(|c| !c.guarded.is_empty() && (c.width - width).abs() <= WIDTH_TOLERANCE)
        {
            let count = current.as_ref().map(|c| c.paragraph.lines.len() as u32);
            self.active = current;
            return Ok(count);
        }
        let mut kept = floats::Insets::new();
        let next = if first == 0 {
            // The whole paragraph can move back into its original
            // measure after a heading rewind or a tight reservation.
            if (width - own).abs() <= WIDTH_TOLERANCE {
                if record {
                    self.proposals.remove(&index);
                    self.shaped.remove(&index);
                }
                return Ok(Some(paragraph.lines.len() as u32));
            }
            self.cancel.check()?;
            self.stats.measured += 1;
            self.tried.insert(index);
            base.reflow(self.worker, &base.style, &Measures::uniform(&width))?
        } else {
            if let Some(c) = &current {
                kept = c.insets.iter().take(first).copied().collect();
            }
            let mut p = match current.take() {
                Some(c) if (c.width - width).abs() <= WIDTH_TOLERANCE => {
                    self.active = Some(c);
                    return Ok(None);
                }
                Some(c) => c.paragraph,
                // On the last sheet, the earlier trial may have
                // measured the remaining text at several widths.
                None if skip > 0 => self.proposals.get(&index).unwrap_or(paragraph).clone(),
                None if (own - width).abs() <= WIDTH_TOLERANCE => return Ok(None),
                None => paragraph.clone(),
            };
            self.cancel.check()?;
            self.tried.insert(index);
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
            self.shaped.insert(index, kept.clone());
        }
        self.active = Some(Current { index, width, paragraph: next, guarded: vec![], insets: kept });
        Ok(Some(remaining))
    }

    /// The lines of a title that is not set yet, in the column it comes to.
    pub fn title(&mut self, item: &Item, index: usize, (page, column): (u32, u32)) -> usize {
        let active = self.active.take();
        let turn = ColumnTurn { block: 0, first_line: 0, page, column };
        let lines = self.lines(std::slice::from_ref(item), index, 0, false, turn);
        self.active = active;
        lines.map_or_else(|| item.lines(), |n| n as usize)
    }

    /// Measure a heading before testing it against the cuts of a
    /// narrower column. Its word boundaries determine the actual depth.
    pub fn heading_at(&mut self, item: &Item, index: usize, (page, column): (u32, u32)) -> Option<Arc<Item>> {
        if self.uniform || !matches!(item.role, crate::vdt::Role::Heading(_)) {
            return None;
        }
        let active = self.active.take();
        let turn = ColumnTurn { block: 0, first_line: 0, page, column };
        self.lines(std::slice::from_ref(item), index, 0, false, turn);
        let measured = self.active.take();
        self.active = active;
        let measured = measured?;
        let mut own = item.clone();
        let Content::Text { paragraph, .. } = &mut own.content else { return None };
        *paragraph = measured.paragraph;
        Some(Arc::new(own))
    }

    fn shape(&self, index: usize) -> floats::Insets {
        self.shaped.get(&index).cloned().unwrap_or_default()
    }

    /// Whether the lines of an item can be set again.
    pub fn sets(&self, item: &Item, index: usize) -> bool {
        self.others.wide(index).is_none() && self.source(item, index).is_some()
    }

    /// The lines from the first unplaced one on lose `insets` at their ends.
    /// Set them again if they did not already.
    pub fn beside(
        &mut self,
        items: &[Item],
        offset: usize,
        continuation: usize,
        record: bool,
        (t, top): (ColumnTurn, Option<f64>),
        insets: &[[f64; 2]],
    ) -> Option<u32> {
        if self.failure.is_some() {
            return Some(0);
        }
        let skip = if t.block == 0 { continuation } else { 0 };
        match self.shorten((&items[t.block], offset + t.block), (t, skip), record, (insets, top)) {
            Ok(n) => n,
            Err(e) => {
                self.failure = Some(e);
                Some(0)
            }
        }
    }

    fn shorten(
        &mut self,
        (item, index): (&Item, usize),
        (t, skip): (ColumnTurn, usize),
        record: bool,
        (insets, top): (&[[f64; 2]], Option<f64>),
    ) -> Result<Option<u32>> {
        let first = t.first_line as usize + skip;
        let current = self.active.as_ref().filter(|c| c.index == index);
        let before = current.map_or(&[][..], |c| &c.insets);
        let at = |list: &[[f64; 2]], n: usize| list.get(n).copied().unwrap_or_default();
        let lines = insets.len().max(before.len().saturating_sub(first));
        let same = |n: usize| {
            let (a, b) = (at(before, first + n), at(insets, n));
            (a[0] - b[0]).abs() <= 0.01 && (a[1] - b[1]).abs() <= 0.01
        };
        if (0..lines).all(same) {
            return Ok(None);
        }
        let Some((base, natural)) = self.source(item, index) else { return Ok(None) };
        let width = self.width(t);
        // Holes at both sides of the column leave no room for a word.
        let room = insets.first().map_or(width, |[start, end]| width - start - end);
        // The entire unplaced paragraph starts again below the blockage.
        // Leave room for the first-line indent or marker when it returns.
        let indent = if first == 0 { base.style.first_indent } else { base.style.indent };
        let minimum = base.style.text.size + if top.is_some() { indent.max(0.) } else { 0. };
        let blocked = |row| CrowdedLine { row, top, minimum, leading: base.style.text.leading };
        self.crowded = (room < base.style.text.size).then(|| blocked(0));
        if self.crowded.is_some() && self.sent != Some((index, first)) {
            self.refused = Some((index, first));
            return Ok(Some(AGAIN));
        }
        let mut shape = (0..first).map(|n| at(before, n)).collect::<Vec<_>>();
        shape.extend_from_slice(insets);
        self.cancel.check()?;
        self.stats.measured += 1;
        self.tried.insert(index);
        let rows = Rows::new(insets, width, &base.style, first == 0);
        let mut next = if first == 0 {
            base.reflow(self.worker, &base.style, &rows.measures(&width))?
        } else {
            let placed = current.map_or(natural, |c| &c.paragraph);
            let tracked = placed.tightened.unwrap_or(0.) != 0.;
            let mut set = |shorten| -> Result<Paragraph> {
                let mut p = placed.clone();
                let cut = fixed::Cut { line: first, shorten, given: true };
                fixed::rest(self.worker, base, &base.style, &mut p, cut, &rows.measures(&width))?;
                Ok(p)
            };
            // Its placed lines cannot take the letters that the others need.
            match (!tracked).then(|| set(true)).transpose()? {
                Some(p) if p.tightened.unwrap_or(0.) == 0. => p,
                // A hole further down is still there once it was sent on.
                _ if insets.is_empty() || self.sent == Some((index, first)) => set(false)?,
                _ => {
                    self.refused = Some((index, first));
                    return Ok(Some(AGAIN));
                }
            }
        };
        // A hole and the one on the back of the leaf can close the
        // measure further down. Only rows with actual words count. An
        // empty strip below a short paragraph must not move that text.
        if top.is_some()
            && self.sent != Some((index, first))
            && let Some(n) = next.lines.iter().skip(first).zip(insets).position(|(line, [start, end])| {
                (*start > 0. || *end > 0.) && line.measure < base.style.text.size && line.natural > line.measure + 0.01
            })
        {
            self.crowded = Some(blocked(n));
            self.refused = Some((index, first));
            return Ok(Some(AGAIN));
        }
        rows.turn(&mut next, first, width, &base.style);
        let count = next.lines.len();
        if count <= first {
            return Err(Error::Layout("column reflow lost the unplaced text".into()));
        }
        if record {
            self.proposals.insert(index, next.clone());
            self.shaped.insert(index, shape.clone());
        }
        self.active = Some(Current { index, width, paragraph: next, guarded: vec![], insets: shape });
        Ok(Some((count - skip) as u32))
    }

    /// The measurement of a paragraph that can be set again, as it stands.
    fn source<'i>(&self, item: &'i Item, index: usize) -> Option<(&'a Measured, &'i Paragraph)> {
        if let Some((_, paragraph)) = generated_note(item).filter(|(g, _)| g.code.is_none()) {
            return Some((self.notes.get(&index)?, paragraph));
        }
        let Content::Text { paragraph, kind: LineRole::Body, generated: None, .. } = &item.content else {
            return None;
        };
        if item.style.span || !eligible(&item.role) {
            return None;
        }
        let id = item.id;
        let base = self.measured.get(id.chapter)?.get(id.index)?.as_deref()?;
        let own = (Arc::ptr_eq(&base.paragraph.lines, &paragraph.lines) || self.keep.contains_key(&index))
            && if base.poem.is_some() {
                // A stanza that its columns break again (`Others::turn_poems`).
                base.style.poem.is_some() && item.style.poem.is_none()
            } else {
                [self.widths[0], self.part].iter().any(|w| (base.width - w).abs() <= WIDTH_TOLERANCE)
            };
        own.then_some((base, paragraph))
    }

    /// The column cuts the paragraph. Break it again if a line that must
    /// not divide a word does, and if that helps.
    pub fn split(
        &mut self,
        items: &[Item],
        offset: usize,
        continuation: usize,
        record: bool,
        t: ColumnTurn,
        ends: Ends,
    ) -> Option<u32> {
        let guard = self.guard.filter(|_| self.failure.is_none())?;
        let index = offset + t.block;
        let skip = if t.block == 0 { continuation } else { 0 };
        let item = &items[t.block];
        match self.mend(guard, (item, index), (t, skip), record, ends) {
            Ok(n) => n,
            Err(e) => {
                self.failure = Some(e);
                Some(0)
            }
        }
    }

    fn mend(
        &mut self,
        guard: Guard,
        (item, index): (&Item, usize),
        (t, skip): (ColumnTurn, usize),
        record: bool,
        ends: Ends,
    ) -> Result<Option<u32>> {
        let first = t.first_line as usize + skip;
        if self.asked == Some((index, first)) || self.keep.contains_key(&index) {
            return Ok(None);
        }
        let Some((base, natural)) = self.source(item, index) else { return Ok(None) };
        let current = self.active.as_ref().filter(|c| c.index == index);
        let paragraph = current.map_or(natural, |c| &c.paragraph);
        let full = ((self.full + 0.01) / item.height()).floor().max(1.) as usize;
        let columns = self.widths.len();
        let closes = |j: usize| match guard {
            Guard::Columns => true,
            Guard::Pages => j >= ends.later && (j - ends.later).is_multiple_of(columns),
        };
        let later = (ends.at as usize..ends.remaining as usize).step_by(full).enumerate();
        let later = later.filter(|(j, _)| closes(*j)).map(|(_, n)| first + n).collect::<Vec<_>>();
        let here = first + ends.at as usize;
        let divided = |p: &Paragraph, n: usize| p.lines.get(n - 1).is_some_and(|l| l.hyphenated);
        let count = |p: &Paragraph| later.iter().filter(|&&n| divided(p, n)).count();
        // The end of this column is certain. The others assume full columns.
        let ours = later.first() == Some(&here) && divided(paragraph, here);
        if if first == 0 { count(paragraph) == 0 } else { !ours } {
            return Ok(None);
        }
        self.asked = Some((index, first));
        self.tried.insert(index);
        self.cancel.check()?;
        self.stats.measured += 1;
        let width = self.width(t);
        // Broken as a whole, the paragraph often keeps the lines that are
        // placed. If not, only the rest is broken again.
        let before = current.map_or(&[][..], |c| &c.guarded).iter().copied().filter(|&n| n <= first);
        let kept = before.chain(later.iter().copied()).collect::<Vec<_>>();
        let avoid = |ends: &[usize], from: usize| ends.iter().map(|n| (n - from) as u32).collect::<Vec<_>>();
        let insets = current.map_or_else(floats::Insets::new, |c| c.insets.clone());
        let rows = Rows::new(&insets, width, &base.style, true);
        let whole = Measures { avoid_hyphens: &avoid(&kept, 0), ..rows.measures(&width) };
        let mut next = base.reflow(self.worker, &base.style, &whole)?;
        let placed = |p: &Paragraph| p.lines.iter().take(first).map(|l| l.plain.clone()).collect::<Vec<_>>();
        if first > 0 && (!self.uniform || placed(&next) != placed(paragraph)) {
            next = paragraph.clone();
            let rows = Rows::new(insets.get(first..).unwrap_or_default(), width, &base.style, false);
            let rest = Measures { avoid_hyphens: &avoid(&later, first), ..rows.measures(&width) };
            fixed::tail(self.worker, base, &base.style, &mut next, first, &rest)?;
        }
        let still = divided(&next, here);
        let better = if first == 0 && ours != (later.first() == Some(&here) && still) {
            ours
        } else {
            first > 0 && !still || count(&next) < count(paragraph)
        };
        if !better || next.tightened != paragraph.tightened || next.lines.len() <= first {
            return Ok(None);
        }
        let total = (next.lines.len() - skip) as u32;
        if record {
            self.proposals.insert(index, next.clone());
        }
        self.active = Some(Current { index, width, paragraph: next, guarded: kept, insets });
        Ok(Some(total))
    }
}
