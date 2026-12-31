//! Fill columns that end short. Whole grid lines go to the places where a
//! reader expects space, in editorial order, and then paragraphs run a line
//! long. Each round is placed again and kept only where it leaves fewer
//! empty lines. The pages between two forced breaks are judged on their own.
use super::{
    BTreeMap, Content, Cut, Diagnostic, FlowHead, Geometry, Item, Pagination, Result,
    floats::Floats,
    kept::{Kept, Marks},
    pull::Pulled,
    turns::Fitting,
};
use crate::{BlockId, Paragraph, runtime::Job, vdt::Influence};
use std::{cell::OnceCell, collections::BTreeSet, ops::Range};

mod ahead;
mod common;
mod gaps;
mod propose;
pub(crate) use common::{Asks, Steps};
use gaps::{Candidate, GROWN, Key, Kind, Segment};
use propose::Trial;

/// Rounds in which one run of pages can try something new.
const ROUNDS: usize = 10;
/// Rounds of a document, before and again after its closing cuts.
const DOCUMENT_ROUNDS: usize = ROUNDS * 3;
// Asks has a bit for each round, before the closing cuts and after.
const _: () = assert!(DOCUMENT_ROUNDS * 2 <= u64::BITS as usize);
/// Room under a box that no longer counts, in layout units.
const BOX_EPS: f64 = 0.5;

/// Adjustments that one placement of the document applies.
pub(super) struct Levers {
    /// White above a piece of an item, in layout units.
    lines: BTreeMap<Key, f64>,
    /// The formulas among those. They only move under an object that heads
    /// their column.
    formulas: BTreeSet<usize>,
    /// Depth of the lines that some paragraphs run long.
    longer: BTreeMap<usize, f64>,
    /// Cuts to reuse. Without them each closing band looks for its own.
    pub caps: Option<BTreeMap<(usize, usize), Cut>>,
    /// The accepted cut above each full-width box, keyed by what opens its band.
    pub spans: BTreeMap<super::cuts::Opens, Cut>,
    /// The first cut of each closing band of a chapter, by the item after it.
    pub asked: BTreeMap<usize, super::cuts::Asked>,
    /// Leave the bands that end a section uncut.
    pub open: bool,
    /// White that keeps figures level.
    pub pads: super::floats::Pads,
    /// Pictures that can lose a part to stay with their citation.
    pub crops: BTreeSet<usize>,
}

pub(super) static NONE: Levers = Levers::none();

impl Levers {
    pub const fn none() -> Self {
        Self {
            lines: BTreeMap::new(),
            formulas: BTreeSet::new(),
            longer: BTreeMap::new(),
            caps: None,
            spans: BTreeMap::new(),
            asked: BTreeMap::new(),
            open: false,
            pads: BTreeMap::new(),
            crops: BTreeSet::new(),
        }
    }
    /// Room above an item where it begins, under others of its column.
    pub fn above(&self, item: usize) -> f64 {
        if self.formulas.contains(&item) { 0. } else { self.piece(item, 0) }
    }
    /// Room above a piece of an item, `piece` others standing before it.
    pub fn piece(&self, item: usize, piece: u32) -> f64 {
        if self.lines.is_empty() { 0. } else { self.lines.get(&(item, piece)).copied().unwrap_or(0.) }
    }
    pub fn longer(&self, item: usize) -> f64 {
        if self.longer.is_empty() { 0. } else { self.longer.get(&item).copied().unwrap_or(0.) }
    }
    /// The part of the depth of a piece that balancing added: the white
    /// above it, at most `before`, and the lines that it runs long.
    pub fn added(&self, item: usize, piece: u32, before: f64) -> f64 {
        self.piece(item, piece).min(before).max(0.) + if piece == 0 { self.longer(item) } else { 0. }
    }
    pub fn idle(&self) -> bool {
        self.lines.is_empty() && self.longer.is_empty()
    }
    /// What the pieces of the items of a run take under an object at the head
    /// of a column. The run may start with the rest of an item, some pieces
    /// of which are `out` already.
    pub fn heads(&self, items: Range<usize>, out: &Pagination) -> Vec<FlowHead> {
        if self.lines.is_empty() {
            return vec![];
        }
        let own = self.lines.range((items.start, 0)..(items.end, 0));
        let placed = out.standing(items.start);
        own.filter_map(|(&(item, piece), &height)| {
            let piece = piece.checked_sub(if item == items.start { placed } else { 0 })?;
            Some(FlowHead { block: item - items.start, piece, height })
        })
        .collect()
    }
    fn set(&mut self, applied: &Applied, items: &[Item], grid: f64) {
        self.longer = applied
            .loose
            .iter()
            .filter_map(|(&i, r)| {
                let more = items[i].lines().checked_sub(r.paragraph.lines.len()).filter(|n| *n > 0)?;
                Some((i, more as f64 * items[i].height()))
            })
            .collect();
        // No lever moves a resource of the text down.
        let moves = |&(&(item, _), _): &(&Key, &f64)| !super::embedded(&items[item]);
        self.lines = applied.lines.iter().filter(moves).map(|(&key, n)| (key, n * grid)).collect();
        let formula = |&i: &usize| items[i].role == crate::vdt::Role::Formula;
        self.formulas = self.lines.keys().map(|k| k.0).filter(formula).collect();
    }
}

/// `headings.balancing`, read once.
struct Policy {
    heading: f64,
    heading_first: f64,
    list: f64,
    display: f64,
    float: f64,
    flush: bool,
    boxes: Boxes,
    loose: usize,
    tight: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Boxes {
    First,
    Last,
    Off,
}

impl Policy {
    fn read(styles: &crate::Styles) -> Option<Self> {
        let v = &styles.settings["headings"]["balancing"];
        if v["enabled"] == false {
            return None;
        }
        let rows = v["gridLines"] != "off" || styles.settings["cjk"]["grid"]["enabled"] != true;
        let cap = |name: &str, default: f64| if rows { v[name].as_f64().unwrap_or(default).max(0.) } else { 0. };
        let on = |name: &str| v[name] != false;
        let heading = cap("maxLinesPerHeading", 4.);
        let loose = on("looseParagraphs") && styles.body.optimal;
        Some(Self {
            heading,
            heading_first: cap("maxLinesBeforeLoose", heading).min(heading),
            list: if on("stretchAfterLists") { cap("maxLinesAfterList", 1.) } else { 0. },
            // Nobody wants two lines of white under a formula.
            display: if on("stretchAfterDisplays") && rows { 1. } else { 0. },
            float: if on("stretchAfterFloats") { cap("maxLinesAfterFloat", 1.) } else { 0. },
            flush: v["stretchAfterWideFloats"] == "flush",
            boxes: match v["closingBox"].as_str() {
                Some("off") => Boxes::Off,
                Some("last") => Boxes::Last,
                _ => Boxes::First,
            },
            loose: if loose { v["maxLooseParagraphs"].as_u64().unwrap_or(2) as usize } else { 0 },
            tight: loose && v["fillShortColumns"] == true,
        })
    }
}

/// A paragraph set a line longer or shorter, with its former setting.
struct Reset {
    lines: i8,
    /// The measure of its column, where it has the lines asked for.
    width: f64,
    paragraph: Paragraph,
}

#[derive(Default)]
struct Applied {
    lines: BTreeMap<Key, f64>,
    /// Part of `lines` earned by an inset at the foot of a column.
    /// The same key can also hold the gap after a list or display.
    boxes: BTreeMap<Key, f64>,
    loose: BTreeMap<usize, Reset>,
    /// Pictures set taller, as they were before, and their added lines.
    grown: BTreeMap<usize, (f64, Box<crate::layout::Display>)>,
}

/// The placement of a round, as its segments judge it.
struct After<'a> {
    placed: &'a Pagination,
    found: &'a [Segment],
    /// The segments before this one stand on the pages of the last round.
    level: bool,
    /// Pages that lost a float they had with its citation.
    gone: &'a OnceCell<BTreeSet<usize>>,
}

#[derive(Default)]
struct Refused {
    lines: BTreeSet<Key>,
    loose: BTreeSet<usize>,
    tight: BTreeSet<usize>,
}

pub(super) struct Round<'a, 'b, 'p, 'j> {
    pub plan: &'a Geometry<'a>,
    pub floats: &'a Floats,
    pub items: &'a mut [Item],
    pub job: &'a mut Job<'j>,
    pub fit: Fitting<'b, 'p>,
    pub pulled: Pulled,
}

struct Driver<'r, 'a, 'b, 'p, 'j> {
    on: &'r mut Round<'a, 'b, 'p, 'j>,
    policy: Policy,
    levers: Levers,
    applied: Applied,
    refused: Refused,
    segments: Vec<Segment>,
    notes: Vec<Diagnostic>,
    /// Blocks whose letters were read to try them another way. Those
    /// without a record of what came out are pinned.
    read: BTreeMap<BlockId, Influence>,
    // The items or the placement at hand belong to a refused round.
    stale: bool,
    exhausted: bool,
    kept: Kept,
    /// The last placement that was read, and what was found in it.
    found: (Marks, Vec<Segment>),
    ahead: ahead::Ahead,
    /// The chapters in the placement whose cuts are kept, from which the
    /// segments come.
    stand: common::Stand,
}

/// What balancing did to a run.
#[derive(Default)]
pub(super) struct Outcome {
    /// Something moved.
    pub moved: bool,
    /// The rounds of the document ran out, so that what one stretch of
    /// pages got depends on the others.
    pub exhausted: bool,
    /// The levers of the placement that was kept.
    pub levers: Option<Levers>,
}

/// Improve `placed`. The blocks whose place depended on it are added to
/// those held.
pub(super) fn balance(
    round: &mut Round<'_, '_, '_, '_>,
    given: &Levers,
    placed: &mut Pagination,
    diagnostics: &mut Vec<Diagnostic>,
    influence: &mut BTreeMap<BlockId, Influence>,
) -> Result<Outcome> {
    let Some(policy) = Policy::read(round.plan.styles) else { return Ok(Outcome::default()) };
    let grid = round.plan.styles.body.text.leading;
    if grid <= 0. {
        return Ok(Outcome::default());
    }
    let segments = gaps::collect(round.plan, &policy, round.items, placed, &gaps::Known::default());
    // The column that such a box leaves can still fill up without the cut.
    let exits = placed.caps.values().any(|c| c.exit.is_some());
    // A band that its cut left level can have been short before it.
    let exits = exits || placed.caps.values().any(|c| c.closing && c.short);
    // A chapter set again alone goes on where its book does.
    let steps = round.fit.plan.only.and_then(|o| o.steps);
    let runs = steps.is_some_and(|s| s.runs);
    common::look(&mut round.fit.trace.asks, (round.items, round.floats), placed, &segments);
    if !exits && !runs && segments.iter().all(Segment::settled) {
        return Ok(Outcome::default());
    }
    for gap in segments.iter().flat_map(|s| s.gaps.iter()) {
        influence.extend(gap.candidates.iter().map(|c| (round.items[c.item].id, Influence::Offered)));
    }
    if !exits && !runs && segments.iter().flat_map(|s| s.gaps.iter()).all(|g| g.candidates.is_empty()) {
        return Ok(Outcome::default());
    }
    let (pads, crops) = (given.pads.clone(), given.crops.clone());
    let mut driver = Driver {
        on: round,
        policy,
        levers: Levers { pads, crops, ..Levers::none() },
        applied: Applied::default(),
        refused: Refused::default(),
        segments,
        notes: vec![],
        read: BTreeMap::new(),
        stale: false,
        exhausted: false,
        kept: Kept::default(),
        found: Default::default(),
        ahead: ahead::Ahead::default(),
        stand: common::Stand::default(),
    };
    driver.settle(placed, steps)?;
    let moved = !driver.applied.lines.is_empty() || !driver.applied.loose.is_empty();
    let Driver { applied, notes, mut read, exhausted, mut levers, .. } = driver;
    levers.set(&applied, round.items, grid);
    levers.caps = Some(placed.caps.clone());
    round.fit.keep = kept(&round.pulled, &applied);
    if moved {
        influence.extend(applied.loose.keys().map(|&i| (round.items[i].id, Influence::Offered)));
        influence.extend(applied.lines.keys().map(|(i, _)| (round.items[*i].id, Influence::Offered)));
        diagnostics.extend(notes);
    }
    influence.append(&mut read);
    Ok(Outcome { moved, exhausted, levers: Some(levers) })
}

/// Visit the keys whose value is not the same in both.
fn changed<K: Ord>(a: &BTreeMap<K, f64>, b: &BTreeMap<K, f64>, mut visit: impl FnMut(&K)) {
    a.iter().filter(|(k, v)| b.get(k) != Some(v)).for_each(|(k, _)| visit(k));
    b.keys().filter(|k| !a.contains_key(k)).for_each(visit);
}

/// The paragraphs that are not set as they were measured first.
fn kept(pulled: &Pulled, applied: &Applied) -> BTreeMap<usize, f64> {
    let loose = applied.loose.iter().map(|(&i, r)| (i, r.width));
    pulled.tight.iter().map(|(&i, &w)| (i, w)).chain(loose).collect()
}

impl Driver<'_, '_, '_, '_, '_> {
    /// Fill the columns with the closing bands open, then cut those bands
    /// and fill what the cuts left short.
    fn settle(&mut self, placed: &mut Pagination, steps: Option<Steps>) -> Result<()> {
        let page = &self.on.plan.styles.page;
        let cuts = page.balance && page.columns > 1;
        let closing = steps.map_or_else(|| placed.caps.values().any(|c| c.closing), |s| s.closing);
        let mut given = None;
        self.levers.open = cuts;
        if closing {
            // Lines set for a column of another width, and figures at the
            // size of their place, belong to the last placement.
            let mut own = self.on.fit.original.is_empty();
            let sizes = super::floats::widths::sizes(self.on.items);
            self.ask_set(Asks::RESET);
            let open = self.place()?;
            let now = super::floats::widths::sizes(self.on.items);
            let resized = sizes.iter().zip(&now).filter(|(a, b)| a != b).map(|(a, _)| a.0).collect::<Vec<_>>();
            own &= self.on.fit.original.is_empty() && resized.is_empty();
            self.ask_set(Asks::RESET);
            self.ask(resized, Asks::RESET);
            let last = std::mem::replace(placed, open);
            // A chapter set again alone can need what its book did not. The
            // book is then set as a whole, but this placement still ends.
            given = (own && steps.is_none_or(|s| !s.again)).then_some(last);
            self.reset(placed);
        }
        // A chapter is cut by the height of its text before balancing, and
        // stays uncut if no cut held then.
        self.levers.asked = std::mem::take(&mut placed.asked);
        self.rounds(placed, false)?;
        self.stale |= steps.is_some_and(|s| s.again);
        if !cuts {
            return self.finish(placed);
        }
        self.levers.open = false;
        self.levers.caps = None;
        // Search again for closing cuts only. A gap just stretched to fill
        // a column would count as extra text above the next wide box.
        self.levers.spans =
            placed.caps.values().filter(|cut| cut.for_box).filter_map(|cut| Some((cut.opens?, *cut))).collect();
        self.kept.forget();
        let idle = self.applied.lines.is_empty() && self.applied.loose.is_empty();
        match given.filter(|_| idle && !self.stale) {
            Some(cut) => *placed = cut,
            None if idle && !closing => return self.finish(placed),
            None => {
                *placed = self.place()?;
                self.stale = false;
            }
        }
        // The closing cut can put text below a box which used to end
        // its column. Keep the chosen cuts but give back that box's
        // extra space before measuring the gaps of the new columns.
        if placed.caps.values().any(|c| c.closing) && self.release_boxes(placed) {
            self.levers.caps = Some(placed.caps.clone());
            self.kept.forget();
            *placed = self.place()?;
        }
        let cut: Vec<usize> = common::cut(self.on.items, placed, |c| c.closing).collect();
        let fills = !cut.is_empty() || steps.is_some_and(|s| s.cut);
        self.ask(cut, Asks::CUT);
        if fills {
            self.refused = Refused::default();
            self.segments.clear();
            self.reset(placed);
            self.rounds(placed, true)?;
            self.stale |= steps.is_some_and(|s| s.last);
        }
        self.finish(placed)
    }

    /// Only a column-ending box can earn space above an inset. Its
    /// next neighbour in the same column disqualifies it. A float or
    /// a new band across the page does not.
    fn release_boxes(&mut self, placed: &Pagination) -> bool {
        let Applied { lines, boxes, .. } = &mut self.applied;
        if boxes.is_empty() {
            return false;
        }
        let mut changed = false;
        let body = placed.slices.iter().filter(|s| !s.floating);
        for (s, next) in body.clone().zip(body.skip(1)) {
            // At the head the placement already suppressed the top
            // margin. Removing the offer there can split the box again
            // across the very cut that kept it whole.
            if s.wide
                || s.before <= 0.
                || s.page != next.page
                || s.column != next.column
                || placed.opens(next)
                || !matches!(self.on.items[s.item].content, Content::Inset(_))
            {
                continue;
            }
            let key = (s.item, placed.before(s));
            if let Some(award) = boxes.remove(&key)
                && let Some(n) = lines.get_mut(&key)
            {
                *n -= award;
                if *n <= f64::EPSILON {
                    lines.remove(&key);
                }
                changed = true;
            }
        }
        changed
    }

    fn finish(&mut self, placed: &mut Pagination) -> Result<()> {
        if std::mem::take(&mut self.stale) {
            *placed = self.place()?;
            // The cuts go by the page. A chapter that starts on another one
            // gets those of its neighbours.
            if self.levers.caps.is_some() && self.on.plan.chapters.len() > 1 {
                self.on.fit.trace.whole |= common::Stand::read(self.on.items, placed).starts != self.stand.starts;
            }
        }
        Ok(())
    }

    fn reset(&mut self, placed: &Pagination) {
        self.segments = self.collect(placed);
    }

    /// Set the pictures to the lines they have at hand.
    fn grow(&mut self) {
        let Applied { lines, grown, .. } = &mut self.applied;
        let kept = &mut self.kept;
        let wanted = |item: usize| lines.get(&(item, GROWN)).copied().unwrap_or(0.);
        let items = &mut *self.on.items;
        grown.retain(|&i, (now, before)| {
            let keep = wanted(i) == *now;
            if !keep {
                kept.change(i);
                items[i].content = Content::Display((**before).clone());
            }
            keep
        });
        let grid = self.on.plan.styles.body.text.leading;
        for (&(i, _), &rows) in lines.iter().filter(|((_, piece), _)| *piece == GROWN) {
            if grown.contains_key(&i) {
                continue;
            }
            let Content::Display(d) = &mut items[i].content else { continue };
            if d.adjust.crop.is_none()
                && let Some(whole) = d.adjust.whole.take()
            {
                *d = (*whole).clone();
            }
            if let Some(next) = d.picture_fit.as_ref().and_then(|fit| fit.grow(d, rows, grid)) {
                kept.change(i);
                grown.insert(i, (rows, Box::new(std::mem::replace(d, next))));
            }
        }
    }

    fn place(&mut self) -> Result<Pagination> {
        self.grow();
        let round = &mut *self.on;
        round.job.cancel.check()?;
        let lines = std::mem::take(&mut self.levers.lines);
        let longer = std::mem::take(&mut self.levers.longer);
        self.levers.set(&self.applied, round.items, round.plan.styles.body.text.leading);
        changed(&lines, &self.levers.lines, |key| self.kept.change(key.0));
        changed(&longer, &self.levers.longer, |&item| self.kept.change(item));
        self.notes.clear();
        round.fit.keep = kept(&round.pulled, &self.applied);
        let plan = Geometry { levers: &self.levers, ..*round.plan };
        let fit = Fitting { kept: Some(&mut self.kept), ..round.fit.again() };
        round.floats.place(&plan, round.items, round.job, &mut self.notes, Some(fit))
    }

    /// `later` after the closing cuts.
    fn rounds(&mut self, placed: &mut Pagination, later: bool) -> Result<()> {
        let what = |ask: Asks| if later { ask.later() } else { ask };
        let grid = self.on.plan.styles.body.text.leading;
        self.levers.caps = Some(placed.caps.clone());
        self.stand = common::Stand::read(self.on.items, placed);
        self.kept.forget();
        let mut ended = false;
        let mut renewed = false;
        for n in 0..DOCUMENT_ROUNDS {
            // Lines set for a side column. A trial puts others in their place.
            let set = !self.on.fit.original.is_empty();
            let accepted = std::mem::take(&mut self.applied.lines);
            let mut lines = accepted.clone();
            self.ahead(&lines, grid)?;
            let mut trials = Vec::with_capacity(self.segments.len());
            for at in 0..self.segments.len() {
                let trial = if self.segments[at].done { None } else { self.propose(at, &mut lines, grid)? };
                trials.push(trial);
            }
            if trials.iter().all(Option::is_none) {
                self.applied.lines = accepted;
                ended = true;
                break;
            }
            let quiet = trials.iter().flatten().all(|t| t.lines.is_empty() && t.won.is_empty());
            if !quiet {
                let pages = &self.stand.of;
                let own = trials.iter().zip(&self.segments).filter_map(|(t, s)| {
                    let t = t.as_ref()?;
                    let moves = !t.lines.is_empty() || !t.won.is_empty();
                    pages.get(&s.text).copied().filter(|_| moves)
                });
                let own: Vec<usize> = own.collect();
                self.ask(own, what(Asks::TRIED));
                self.ask_set(what(Asks::BROKEN));
            }
            self.applied.lines = lines;
            let next = if quiet {
                None
            } else {
                let next = self.place()?;
                let found = self.collect(&next);
                Some((next, found))
            };
            let proposed = std::mem::replace(&mut self.applied.lines, accepted);
            // The segments before this one stand on the pages of the last round.
            let level = next.as_ref().map_or(0, |(_, found)| {
                let pairs = || self.segments.iter().zip(found);
                pairs().position(|(a, b)| a.pages != b.pages).unwrap_or(pairs().len())
            });
            // The text before all that was tried stands on other pages, so the
            // last placement no longer holds. The round has nothing to say.
            let other = next.is_some() && trials.iter().take(level + 1).all(Option::is_none);
            let mut moved = BTreeSet::new();
            if let Some((next, found)) = next.as_ref().filter(|_| self.on.plan.chapters.len() > 1) {
                let stand = common::Stand::read(self.on.items, next);
                moved = common::moved((&self.stand, &self.segments), (&stand, found));
                let of = &self.stand.of;
                let tried = trials.iter().zip(&self.segments).filter(|(t, _)| t.is_some());
                let tried = tried.filter_map(|(_, s)| of.get(&s.text).copied()).collect();
                self.round(n + if later { DOCUMENT_ROUNDS } else { 0 }, &moved, tried);
            }
            let gone = OnceCell::new();
            let mut kept = vec![];
            let mut refused = 0;
            for (at, trial) in trials.into_iter().enumerate() {
                let Some(trial) = trial else { continue };
                let after =
                    next.as_ref().map(|(placed, found)| After { placed, found, level: at <= level, gone: &gone });
                if self.judge(at, trial, &proposed, after) {
                    kept.push(self.segments[at].text);
                } else {
                    refused += 1;
                }
            }
            self.grow();
            if let Some((next, _)) = next {
                if !kept.is_empty() {
                    let texts = kept.clone();
                    let of = &self.stand.of;
                    let kept: Vec<usize> = kept.iter().filter_map(|page| of.get(page).copied()).collect();
                    self.on.fit.trace.whole |= kept.iter().any(|c| moved.contains(c));
                    self.ask(kept, what(Asks::MOVED));
                    *placed = next;
                    if !later {
                        self.ask_cuts(placed, &texts);
                    }
                    self.stale = refused > 0;
                } else if set || !self.on.fit.original.is_empty() || !self.on.floats.is_empty() {
                    self.ask_set(what(Asks::BROKEN));
                    self.stale = true;
                }
            }
            if other && level < self.segments.len() && !std::mem::replace(&mut renewed, true) {
                *placed = self.place()?;
                self.stale = false;
                self.reset(placed);
                self.levers.caps = Some(placed.caps.clone());
                self.stand = common::Stand::read(self.on.items, placed);
                self.on.fit.trace.whole = true;
            }
        }
        self.exhausted |= !ended;
        Ok(())
    }

    /// The end of a section asks for its cut again when the pages of the item
    /// after it were set again. Another chapter changes nothing here.
    fn ask_cuts(&mut self, placed: &Pagination, texts: &[usize]) {
        let items = &*self.on.items;
        let kept = self.segments.iter().filter(|s| texts.contains(&s.text));
        for s in kept {
            let opens = placed.slices.iter().filter(|p| s.pages.contains(&p.page)).map(|p| p.item).min();
            if let Some(at) = opens.filter(|&at| at > 0 && items[at].id.chapter == items[at - 1].id.chapter)
                && let Some(&asked) = placed.asked.get(&at)
            {
                self.levers.asked.insert(at, asked);
            }
        }
    }

    /// Keep or refuse the share of one segment in the round just placed.
    fn judge(&mut self, at: usize, trial: Trial, proposed: &BTreeMap<Key, f64>, next: Option<After<'_>>) -> bool {
        let Trial { lines, boxes, offered, won, failed } = trial;
        // An earlier segment that changed its pages moved this one. The
        // round says nothing about its own levers.
        let aligned = next.as_ref().is_none_or(|n| n.found.len() > at && n.level);
        if aligned {
            // Remember a failed length only in a round that can judge
            // this segment. Otherwise a rejected earlier page break
            // changes which length this paragraph tries next.
            for &(i, n) in &failed {
                self.fail(i, n);
            }
        }
        let s = &self.segments[at];
        let framed = s.frames(&lines);
        let only_frames = !lines.is_empty() && framed.len() == lines.len() && offered.is_empty();
        let mut divergent = None;
        if aligned && let Some(next) = next {
            divergent = s.divergence(&next.found[at..]);
            let after = &next.found[at];
            // Objects alone on the last page may find room on those before it.
            if s.stands(after) && self.held(s, &next) {
                let (old, new) = (s.empty(), after.empty());
                // A box that settles onto the last line closes less than
                // a line, which the count does not see.
                let settles = only_frames && new == old && divergent.is_none();
                if new < old || settles && after.box_room() < s.box_room() - BOX_EPS {
                    for (key, award) in boxes {
                        *self.applied.boxes.entry(key).or_default() += award;
                    }
                    for key in lines {
                        self.applied.lines.insert(key, proposed[&key]);
                    }
                    let s = &mut self.segments[at];
                    s.pages.clone_from(&after.pages);
                    s.gaps.clone_from(&after.gaps);
                    s.shape.clone_from(&after.shape);
                    s.rounds += 1;
                    // A box that moved down can let the one beside it follow.
                    s.done = !settles && new == 0 || s.rounds >= ROUNDS;
                    return true;
                }
            }
        }
        // Put the refused paragraphs back before the next proposal.
        for (i, _) in &won {
            if let Some(reset) = self.applied.loose.remove(i)
                && let Content::Text { paragraph, .. } = &mut self.on.items[*i].content
            {
                *paragraph = reset.paragraph;
                self.kept.change(*i);
                self.on.fit.original.remove(i);
            }
        }
        if !aligned {
            return false;
        }
        if !divergent.is_some_and(|place| self.contain(at, place, &lines, &offered)) {
            if !framed.is_empty() && !only_frames {
                // Try the closing box again without the levers beside it.
                self.refused.lines.extend(lines.iter().filter(|k| !framed.contains(k)));
                offered.iter().for_each(|&(i, n)| self.fail(i, n));
            } else if !failed.is_empty() || !won.is_empty() {
                won.iter().for_each(|&(i, n)| self.fail(i, n));
            } else {
                self.segments[at].done = true;
            }
        }
        let s = &mut self.segments[at];
        s.rounds += 1;
        s.done |= s.rounds >= ROUNDS;
        false
    }

    /// The cuts of the segment still hold their bands, and so do the
    /// sheets that a float shares with its citation. No object leaves the
    /// pages of the text for those after it.
    fn held(&self, s: &Segment, next: &After<'_>) -> bool {
        let placed = next.placed;
        // The pages are those of a sheet, and no segment shares one: what a
        // former segment put back says nothing about the pages of this one.
        let gone = next.gone.get_or_init(|| {
            let heads = self.on.floats.lost_heads(self.on.items, placed);
            let mut pages: BTreeSet<usize> = heads.into_iter().map(|h| h.1).collect();
            pages.extend(self.on.pulled.lost(self.on.floats, self.on.items, placed));
            pages
        });
        let own = (*s.pages.start(), 0)..=(*s.pages.end(), usize::MAX);
        // A cut that closes the text is missed where its band still opens.
        let due = |(key, cut): (_, &super::Cut)| {
            placed.caps.contains_key(key) || cut.closing && cut.opens.is_some_and(|at| !placed.heads(at))
        };
        let objects = s.objects();
        let after = placed.slices.partition_point(|p| p.page <= s.text);
        // It can also pass the break that ends the segment.
        let mut after = placed.slices[after..].iter().take_while(|p| p.page <= *s.pages.end() + 2);
        !after.any(|p| p.floating && p.lines.start == 0 && objects.contains(&p.item))
            && self.levers.caps.iter().all(|caps| caps.range(own.clone()).all(due))
            && gone.range(s.pages.clone()).next().is_none()
    }

    fn fail(&mut self, item: usize, lines: i8) {
        let list = if lines < 0 { &mut self.refused.tight } else { &mut self.refused.loose };
        list.insert(item);
    }

    /// A round that moved content over a column break changes the pages
    /// after it. Refuse what it added where the first change shows, so
    /// that the levers before that column can be tried without it.
    fn contain(&mut self, at: usize, place: (usize, usize), lines: &[Key], loose: &[(usize, i8)]) -> bool {
        if lines.is_empty() && loose.is_empty() {
            return false;
        }
        let first = self.policy.heading_first < self.policy.heading;
        let near = |column: Option<usize>| -> (BTreeSet<Key>, BTreeSet<usize>) {
            let gaps = &self.segments[at].gaps;
            let found = gaps.iter().filter(|g| g.page == place.0 && column.is_none_or(|c| c == g.column));
            let (texts, spaces): (Vec<&Candidate>, Vec<&Candidate>) =
                found.flat_map(|g| &g.candidates).partition(|c| c.kind == Kind::Loose);
            (spaces.iter().map(|c| c.key).collect(), texts.iter().map(|c| c.item).collect())
        };
        for area in [Some(near(Some(place.1))), Some(near(None)), None] {
            let (spaces, texts) = area.as_ref().map_or((None, None), |(a, b)| (Some(a), Some(b)));
            let mut hit = false;
            for &(i, n) in loose.iter().filter(|(i, _)| texts.is_none_or(|t| t.contains(i))) {
                self.fail(i, n);
                hit = true;
            }
            // Paragraphs that run long are what moves text over a break.
            // The headings that waited for them are tried again alone.
            if hit && first {
                return true;
            }
            for &key in lines.iter().filter(|k| spaces.is_none_or(|t| t.contains(k))) {
                self.refused.lines.insert(key);
                hit = true;
            }
            if hit {
                return true;
            }
        }
        false
    }
}
