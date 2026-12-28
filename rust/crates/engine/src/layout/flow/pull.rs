//! Bring a figure back to the page that names it
//! (`layout.pullFloatsToCitation`): paragraphs above the citation run a
//! line shorter, and a picture gives what lies outside its safe area.
use super::{
    BTreeMap, Content, Geometry, Item, Pagination, Result, Slice,
    floats::{Floats, PAD_ROUNDS, same_pads},
    stretch::{Levers, Round},
};
use crate::{BlockId, Paragraph, layout::reuse, vdt::Influence, vdt::Role};
use std::collections::BTreeSet;

/// Lines that the paragraphs of a page are asked to give a figure.
const MOST: f64 = 4.;

struct Off {
    item: usize,
    /// The page of the citation, and the item that holds it.
    page: usize,
    anchor: usize,
}

/// What every later placement keeps.
#[derive(Default)]
pub(super) struct Pulled {
    /// Paragraphs a line shorter, and the measure they were set at.
    pub tight: BTreeMap<usize, f64>,
    /// Figures that are back on the page of their citation.
    pub back: BTreeSet<usize>,
}

impl Pulled {
    /// The figures brought back stay.
    pub fn held(&self, floats: &Floats, items: &[Item], flow: &Pagination) -> bool {
        self.lost(floats, items, flow).is_empty()
    }

    /// The pages of `flow` that name a figure brought back and no longer
    /// hold it.
    pub fn lost(&self, floats: &Floats, items: &[Item], flow: &Pagination) -> Vec<usize> {
        if self.back.is_empty() {
            return vec![];
        }
        off(floats, items, flow).into_iter().filter(|o| self.back.contains(&o.item)).map(|o| o.page).collect()
    }
}

fn landings(flow: &Pagination) -> BTreeMap<usize, usize> {
    let mut out = BTreeMap::new();
    for s in flow.slices.iter().filter(|s| s.floating) {
        let page = out.entry(s.item).or_insert(s.page);
        *page = s.page.min(*page);
    }
    out
}

/// The figures set on a later page than the first line that names them.
fn off(floats: &Floats, items: &[Item], flow: &Pagination) -> Vec<Off> {
    let landed = landings(flow);
    let cited = floats.citations(items, flow);
    cited
        .into_iter()
        .filter(|(item, page, _)| landed.get(item).is_some_and(|at| at > page))
        .map(|(item, page, anchor)| Off { item, page, anchor })
        .collect()
}

fn improves(
    floats: &Floats,
    items: &[Item],
    (best, before): (&Pagination, usize),
    next: &Pagination,
    back: &BTreeSet<usize>,
) -> bool {
    let last = |p: &Pagination| p.slices.last().map_or(0, |s| s.page);
    let was = landings(best);
    let now = off(floats, items, next);
    last(next) <= last(best)
        && landings(next).iter().all(|(item, page)| was.get(item).is_none_or(|old| page <= old))
        && best.caps.iter().all(|(key, cut)| cut.closing || next.caps.contains_key(key))
        && floats.lost_heads(items, next).is_empty()
        && !now.iter().any(|o| back.contains(&o.item))
        && now.len() < before
}

impl Round<'_, '_, '_, '_> {
    pub(super) fn pull(
        &mut self,
        placed: &mut Pagination,
        levers: &mut Levers,
        influence: &mut BTreeMap<BlockId, Influence>,
    ) -> Result<()> {
        if !self.floats.pulls {
            return Ok(());
        }
        let grid = self.plan.styles.body.text.leading;
        let reach = |placed: &Pagination, items: &[Item], floats: &Floats| {
            let short = |o: &Off| {
                let s = placed.space.short(o.item)?;
                (s.0 as usize == o.page && s.1 <= MOST * grid).then_some(s.1)
            };
            off(floats, items, placed).into_iter().filter_map(|o| Some((short(&o)?, o))).collect::<Vec<_>>()
        };
        let missed = reach(placed, self.items, self.floats);
        // Whether the figures of one chapter come back depends on those of
        // the others.
        self.fit.trace.whole |= !missed.is_empty() && self.plan.chapters.len() > 1;
        let mut pages: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
        for (px, o) in &missed {
            let need = (((px - 0.5) / grid).ceil() as usize).max(1);
            let page = pages.entry(o.page).or_insert((o.anchor, need));
            page.1 = page.1.max(need);
        }
        let mut former: BTreeMap<usize, (usize, f64, Paragraph)> = BTreeMap::new();
        for (&page, &(upto, need)) in &pages {
            self.tighten(placed, (page, upto, need), &mut former, influence)?;
        }
        if !former.is_empty() {
            let before = off(self.floats, self.items, placed).len();
            let trial = self.again(levers, &former)?;
            let gone: BTreeSet<usize> = off(self.floats, self.items, &trial).iter().map(|o| o.item).collect();
            let came: BTreeSet<usize> =
                missed.iter().filter(|(_, o)| !gone.contains(&o.item)).map(|(_, o)| o.page).collect();
            let all = former.len();
            let (kept, others): (BTreeMap<_, _>, BTreeMap<_, _>) =
                former.into_iter().partition(|(_, (page, ..))| came.contains(page));
            self.put_back(others);
            let next = match kept.len() {
                0 => None,
                n if n == all => Some(trial),
                _ => Some(self.again(levers, &kept)?),
            };
            match next {
                Some(next) if improves(self.floats, self.items, (placed, before), &next, &self.pulled.back) => {
                    *placed = next;
                    self.pulled.tight.extend(kept.into_iter().map(|(item, (_, width, _))| (item, width)));
                    self.pulled.back.extend(missed.iter().filter(|(_, o)| came.contains(&o.page)).map(|(_, o)| o.item));
                }
                _ => {
                    self.put_back(kept);
                    *placed = self.again(levers, &BTreeMap::new())?;
                }
            }
        }
        // What is still away may lose a part of the picture.
        let still: Vec<usize> = reach(placed, self.items, self.floats).iter().map(|(_, o)| o.item).collect();
        if still.is_empty() {
            return Ok(());
        }
        let before = off(self.floats, self.items, placed).len();
        levers.crops.extend(&still);
        let next = self.again(levers, &BTreeMap::new())?;
        let gone: BTreeSet<usize> = off(self.floats, self.items, &next).iter().map(|o| o.item).collect();
        let back: Vec<usize> = still.iter().copied().filter(|i| !gone.contains(i)).collect();
        if !back.is_empty() && improves(self.floats, self.items, (placed, before), &next, &self.pulled.back) {
            *placed = next;
            levers.crops.retain(|i| back.contains(i));
            self.pulled.back.extend(back);
        } else {
            levers.crops.clear();
            *placed = self.again(levers, &BTreeMap::new())?;
        }
        Ok(())
    }

    fn put_back(&mut self, former: BTreeMap<usize, (usize, f64, Paragraph)>) {
        for (item, (_, _, old)) in former {
            self.fit.original.remove(&item);
            if let Content::Text { paragraph, .. } = &mut self.items[item].content {
                *paragraph = old;
            }
        }
    }

    fn again(&mut self, levers: &Levers, more: &BTreeMap<usize, (usize, f64, Paragraph)>) -> Result<Pagination> {
        self.fit.keep = self.pulled.tight.clone();
        self.fit.keep.extend(more.iter().map(|(&i, v)| (i, v.1)));
        self.set(levers)
    }

    /// Set paragraphs of a page a line shorter, in reading order up to the
    /// citation, until the figure has the lines it lacks.
    fn tighten(
        &mut self,
        placed: &Pagination,
        (page, upto, mut need): (usize, usize, usize),
        former: &mut BTreeMap<usize, (usize, f64, Paragraph)>,
        influence: &mut BTreeMap<BlockId, Influence>,
    ) -> Result<()> {
        let styles = self.plan.styles;
        let sheet = &styles.page;
        let frames = sheet.frames(0, styles.body.rtl);
        let on_page = |s: &&Slice| !s.floating && s.item <= upto && s.lines.len() > 1;
        let mut seen = BTreeSet::new();
        let first = placed.slices.partition_point(|s| s.page < page);
        for s in placed.slices[first..].iter().take_while(|s| s.page == page).filter(on_page) {
            let item = &self.items[s.item];
            if need == 0 {
                break;
            }
            if !matches!(item.role, Role::Paragraph) || !seen.insert(s.item) || former.contains_key(&s.item) {
                continue;
            }
            influence.insert(item.id, Influence::Pinned);
            let width = sheet.writing.measure(frames[s.column.min(frames.len() - 1)]);
            let Some(set) = self.shorter(s.item, width)? else { continue };
            let base = self.fit.original.remove(&s.item);
            let Content::Text { paragraph, .. } = &mut self.items[s.item].content else { continue };
            let old = std::mem::replace(paragraph, set);
            former.insert(s.item, (page, width, base.unwrap_or(old)));
            need -= 1;
        }
        Ok(())
    }

    /// The paragraph with one line less, its letters as they are.
    fn shorter(&mut self, index: usize, width: f64) -> Result<Option<Paragraph>> {
        let (plan, item) = (self.fit.plan, &self.items[index]);
        let Some(b) = plan.chapters[item.id.chapter].block(item.id.index) else { return Ok(None) };
        let Content::Text { paragraph, generated: None, .. } = &item.content else { return Ok(None) };
        if b.verse {
            return Ok(None);
        }
        let text = plan.outline.text(item.id, b, plan.labels, plan.exercises, &mut vec![]);
        let mut limits = reuse::Limits::new(plan.styles, &text, &item.style, paragraph);
        limits.tracking = 0.;
        let source = self.fit.work.measured[item.id.chapter][item.id.index].as_deref();
        let of = reuse::Tried {
            text: &text,
            units: b.length.utf16,
            style: &item.style,
            paragraph,
            opening: source.and_then(|r| r.opening.as_deref()),
        };
        of.set(self.fit.worker, self.fit.stats, self.job.cancel, (limits, width), -1)
    }

    /// Read the white of the figures again off the last placement. It goes
    /// where the figures beside them left. What does not keep the other
    /// decisions is not kept.
    pub(super) fn settle(&mut self, placed: &mut Pagination, mut levers: Levers) -> Result<()> {
        if !self.floats.levels {
            return Ok(());
        }
        let mut pads = self.floats.level(self.items, placed, &levers.pads);
        self.fit.trace.whole |= (!pads.is_empty() || !levers.pads.is_empty()) && self.plan.chapters.len() > 1;
        if same_pads(&pads, &levers.pads) {
            return Ok(());
        }
        let former = levers.pads.clone();
        levers.caps = Some(placed.caps.clone());
        for _ in 0..PAD_ROUNDS {
            levers.pads = pads;
            let next = self.set(&levers)?;
            if !self.keeps(placed, &next) {
                break;
            }
            pads = self.floats.level(self.items, &next, &levers.pads);
            if same_pads(&pads, &levers.pads) {
                *placed = next;
                return Ok(());
            }
        }
        if !former.is_empty() {
            levers.pads.clear();
            let next = self.set(&levers)?;
            if self.keeps(placed, &next) {
                *placed = next;
                return Ok(());
            }
        }
        levers.pads = former;
        *placed = self.set(&levers)?;
        Ok(())
    }

    fn set(&mut self, levers: &Levers) -> Result<Pagination> {
        self.job.cancel.check()?;
        let plan = Geometry { levers, ..*self.plan };
        self.floats.place(&plan, self.items, self.job, &mut vec![], Some(self.fit.again()))
    }

    fn keeps(&self, best: &Pagination, next: &Pagination) -> bool {
        let last = |p: &Pagination| p.slices.last().map_or(0, |s| s.page);
        last(next) <= last(best)
            && best.caps.iter().all(|(key, cut)| cut.closing || next.caps.contains_key(key))
            && self.floats.lost_heads(self.items, next).is_empty()
            && self.pulled.held(self.floats, self.items, next)
    }
}
