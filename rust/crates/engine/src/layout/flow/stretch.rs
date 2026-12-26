//! Fill columns that end short. Whole grid lines go to the places where a
//! reader expects space, in editorial order, and then paragraphs run a line
//! long. Each round is placed again and kept only where it leaves fewer
//! empty lines. The pages between two forced breaks are judged on their own.
use super::{
    BTreeMap, Content, Cut, Diagnostic, FlowHead, Geometry, Item, Pagination, Result, floats::Floats, pull::Pulled,
    turns::Fitting,
};
use crate::{BlockId, Paragraph, runtime::Job, vdt::Influence};
use std::collections::BTreeSet;

mod gaps;
mod propose;
use gaps::{Candidate, Key, Kind, Segment};

/// Rounds in which one run of pages can try something new.
const ROUNDS: usize = 10;
/// Rounds of a document, before and again after its closing cuts.
const DOCUMENT_ROUNDS: usize = ROUNDS * 3;
/// Room under a box that no longer counts, in layout units.
const BOX_EPS: f64 = 0.5;

/// Adjustments that one placement of the document applies.
pub(super) struct Levers {
    lines: BTreeMap<usize, f64>,
    /// White at the head of a column, by page and band.
    heads: BTreeMap<(u32, u32), Vec<FlowHead>>,
    /// Cuts to reuse. Without them each closing band looks for its own.
    pub caps: Option<BTreeMap<(usize, usize), Cut>>,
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
            heads: BTreeMap::new(),
            caps: None,
            open: false,
            pads: BTreeMap::new(),
            crops: BTreeSet::new(),
        }
    }
    pub fn above(&self, item: usize) -> f64 {
        if self.lines.is_empty() { 0. } else { self.lines.get(&item).copied().unwrap_or(0.) }
    }
    pub fn head(&self, page: u32, band: usize, column: u32) -> f64 {
        let heads = self.heads.get(&(page, band as u32));
        heads.and_then(|h| h.iter().find(|h| h.column == column)).map_or(0., |h| h.height)
    }
    /// What the text finds from one band on. It enters every other page at
    /// the first band.
    pub fn run_heads(&self, page: u32, band: u32) -> Vec<FlowHead> {
        if self.heads.is_empty() {
            return vec![];
        }
        let own = self.heads.get(&(page, band)).into_iter().flatten();
        let after = self.heads.range((page + 1, 0)..).filter(|((_, band), _)| *band == 0).flat_map(|(_, heads)| heads);
        own.chain(after).copied().collect()
    }
    fn set(&mut self, lines: &BTreeMap<Key, f64>, grid: f64) {
        self.lines.clear();
        self.heads.clear();
        for (key, n) in lines {
            match *key {
                Key::Block(item) => drop(self.lines.insert(item, n * grid)),
                Key::Head(page, band, column) => {
                    self.heads.entry((page, band)).or_default().push(FlowHead { page, column, height: n * grid });
                }
            }
        }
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
    loose: BTreeMap<usize, Reset>,
}

/// What one segment asks of the next placement.
#[derive(Default)]
struct Trial {
    lines: Vec<Key>,
    /// Paragraphs offered, tried or not, and the lines asked of each.
    offered: Vec<(usize, i8)>,
    won: Vec<(usize, i8)>,
    failed: Vec<(usize, i8)>,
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
    let segments = gaps::collect(round.plan, &policy, round.items, placed);
    // The column that such a box leaves can still fill up without the cut.
    let exits = placed.caps.values().any(|c| c.exit.is_some());
    if !exits && segments.iter().all(Segment::settled) {
        return Ok(Outcome::default());
    }
    for gap in segments.iter().flat_map(|s| &s.gaps) {
        influence.extend(gap.candidates.iter().map(|c| (round.items[c.item].id, Influence::Offered)));
    }
    if !exits && segments.iter().flat_map(|s| &s.gaps).all(|g| g.candidates.is_empty()) {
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
    };
    driver.settle(placed)?;
    let moved = !driver.applied.lines.is_empty() || !driver.applied.loose.is_empty();
    let Driver { applied, notes, mut read, exhausted, mut levers, .. } = driver;
    levers.set(&applied.lines, grid);
    levers.caps = Some(placed.caps.clone());
    round.fit.keep = kept(&round.pulled, &applied);
    if moved {
        influence.extend(applied.loose.keys().map(|&i| (round.items[i].id, Influence::Offered)));
        influence.extend(applied.lines.keys().filter_map(|k| match k {
            Key::Block(i) => Some((round.items[*i].id, Influence::Offered)),
            Key::Head(..) => None,
        }));
        diagnostics.extend(notes);
    }
    influence.append(&mut read);
    Ok(Outcome { moved, exhausted, levers: Some(levers) })
}

/// The paragraphs that are not set as they were measured first.
fn kept(pulled: &Pulled, applied: &Applied) -> BTreeMap<usize, f64> {
    let loose = applied.loose.iter().map(|(&i, r)| (i, r.width));
    pulled.tight.iter().map(|(&i, &w)| (i, w)).chain(loose).collect()
}

impl Driver<'_, '_, '_, '_, '_> {
    /// Fill the columns with the closing bands open, then cut those bands
    /// and fill what the cuts left short.
    fn settle(&mut self, placed: &mut Pagination) -> Result<()> {
        let page = &self.on.plan.styles.page;
        let cuts = page.balance && page.columns > 1;
        let closing = placed.caps.values().any(|c| c.closing);
        let mut given = None;
        self.levers.open = cuts;
        if closing {
            // Lines set for a column of another width, and reduced
            // pictures, belong to the last placement.
            let mut own = self.on.fit.original.is_empty() && !self.on.floats.growth;
            let open = self.place()?;
            own &= self.on.fit.original.is_empty();
            let last = std::mem::replace(placed, open);
            given = own.then_some(last);
            self.reset(placed);
        }
        self.rounds(placed)?;
        if !cuts {
            return self.finish(placed);
        }
        self.levers.open = false;
        self.levers.caps = None;
        let idle = self.applied.lines.is_empty() && self.applied.loose.is_empty();
        match given.filter(|_| idle && !self.stale) {
            Some(cut) => *placed = cut,
            None if idle && !closing => return self.finish(placed),
            None => {
                *placed = self.place()?;
                self.stale = false;
            }
        }
        if placed.caps.values().any(|c| c.closing) {
            self.refused = Refused::default();
            self.segments.clear();
            self.reset(placed);
            self.rounds(placed)?;
        }
        self.finish(placed)
    }

    fn finish(&mut self, placed: &mut Pagination) -> Result<()> {
        if std::mem::take(&mut self.stale) {
            *placed = self.place()?;
        }
        Ok(())
    }

    fn reset(&mut self, placed: &Pagination) {
        self.segments = gaps::collect(self.on.plan, &self.policy, self.on.items, placed);
    }

    fn place(&mut self) -> Result<Pagination> {
        let round = &mut *self.on;
        round.job.cancel.check()?;
        self.levers.set(&self.applied.lines, round.plan.styles.body.text.leading);
        self.notes.clear();
        round.fit.keep = kept(&round.pulled, &self.applied);
        let plan = Geometry { levers: &self.levers, ..*round.plan };
        round.floats.place(&plan, round.items, round.job, &mut self.notes, Some(round.fit.again()))
    }

    fn rounds(&mut self, placed: &mut Pagination) -> Result<()> {
        let grid = self.on.plan.styles.body.text.leading;
        self.levers.caps = Some(placed.caps.clone());
        let mut ended = false;
        for _ in 0..DOCUMENT_ROUNDS {
            let accepted = std::mem::take(&mut self.applied.lines);
            let mut lines = accepted.clone();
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
            self.applied.lines = lines;
            let next = if quiet {
                None
            } else {
                let next = self.place()?;
                let found = gaps::collect(self.on.plan, &self.policy, self.on.items, &next);
                Some((next, found))
            };
            let proposed = std::mem::replace(&mut self.applied.lines, accepted);
            let mut kept = 0;
            let mut refused = 0;
            for (at, trial) in trials.into_iter().enumerate() {
                let Some(trial) = trial else { continue };
                let after = next.as_ref().map(|(p, found)| (p, found.as_slice()));
                if self.judge(at, trial, &proposed, after) {
                    kept += 1;
                } else {
                    refused += 1;
                }
            }
            if let Some((next, _)) = next {
                if kept > 0 {
                    *placed = next;
                    self.stale = refused > 0;
                } else if !self.on.fit.original.is_empty() || !self.on.floats.is_empty() {
                    self.stale = true;
                }
            }
        }
        self.exhausted |= !ended;
        Ok(())
    }

    /// Keep or refuse the share of one segment in the round just placed.
    fn judge(
        &mut self,
        at: usize,
        trial: Trial,
        proposed: &BTreeMap<Key, f64>,
        next: Option<(&Pagination, &[Segment])>,
    ) -> bool {
        let Trial { lines, offered, won, failed } = trial;
        for &(i, n) in &failed {
            self.fail(i, n);
        }
        let s = &self.segments[at];
        // An earlier segment that changed its pages moved this one. The
        // round says nothing about its own levers.
        let aligned = next.is_none_or(|(_, found)| {
            found.len() > at && self.segments[..at].iter().zip(found).all(|(a, b)| a.pages == b.pages)
        });
        let framed: Vec<_> = lines.iter().copied().filter(|k| s.frames(*k)).collect();
        let only_frames = !lines.is_empty() && framed.len() == lines.len() && offered.is_empty();
        let mut divergent = None;
        if aligned && let Some((placed, found)) = next {
            divergent = s.divergence(&found[at..]);
            let after = &found[at];
            if after.pages == s.pages && self.held(s, placed) {
                let (old, new) = (s.empty(), after.empty());
                // A box that settles onto the last line closes less than
                // a line, which the count does not see.
                let settles = only_frames && new == old && divergent.is_none();
                if new < old || settles && after.box_room() < s.box_room() - BOX_EPS {
                    for key in lines {
                        self.applied.lines.insert(key, proposed[&key]);
                    }
                    let s = &mut self.segments[at];
                    s.gaps.clone_from(&after.gaps);
                    s.shape.clone_from(&after.shape);
                    s.rounds += 1;
                    s.done = s.empty() == 0 || s.rounds >= ROUNDS;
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
    /// sheets that a float shares with its citation.
    fn held(&self, s: &Segment, placed: &Pagination) -> bool {
        self.levers.caps.iter().flatten().all(|(key, _)| !s.pages.contains(&key.0) || placed.caps.contains_key(key))
            && self.on.floats.lost_heads(self.on.items, placed, |page| s.pages.contains(&page)).is_empty()
            && self.on.pulled.held(self.on.floats, self.on.items, placed, |page| s.pages.contains(&page))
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
