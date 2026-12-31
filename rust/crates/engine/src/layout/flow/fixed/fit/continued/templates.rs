//! Carry an unread story to the design chosen by its sender. A route
//! carries the cut and an address. The receiving sheet contributes the
//! measure, fit options and rectangles, including unoccupied slots.
use super::super::{
    identifier,
    linked::{Search, Window},
};
use super::{
    BTreeMap, BoxContent, Boxes, Cut, Geometry, Item, Job, Prepared, Run, Set, SheetBuilder, Sizing, Trials, Turn,
    empty, room,
};
use crate::layout::flow::fixed::Sheet;
use crate::layout::flow::fixed::design::Dress;
use crate::layout::flow::fixed::panels::Seated;
use crate::layout::flow::fixed::routes::{Delivery, Origin, link_sender};
use crate::layout::flow::fixed::upright::{Room, makes_way, only_objects};
use crate::{
    Diagnostic, Error, Result, Styles,
    composed::{PageSource, Side, Template},
};
use std::{collections::VecDeque, sync::Arc};

#[derive(Clone)]
struct Target {
    template: Arc<str>,
    rule: Arc<str>,
    collapse: bool,
    spread: bool,
}
impl Target {
    fn resolve(
        (source, design): (&PageSource, &Template),
        tail: usize,
        inherited: Option<&Self>,
        styles: &Styles,
    ) -> Option<Self> {
        let own = design.frames()[tail]["overflow"]["continueIn"].as_str();
        let own = own.map(|r| if source.jump(r).is_some() { "page:" } else { r });
        let rule = own
            .filter(|r| matches!(*r, "next-page" | "page:") || r.starts_with("template:"))
            .or_else(|| inherited.map(|s| s.rule.as_ref()))?;
        Self::to(design, rule, inherited, styles)
    }
    /// The sheet that a rule asks for. A story whose page does not come goes
    /// on as `next-page` says.
    fn to(design: &Template, rule: &str, inherited: Option<&Self>, styles: &Styles) -> Option<Self> {
        let (template, collapse) = if let Some(id) = rule.strip_prefix("template:") {
            (id, false)
        } else {
            let over = design.settings()["overflowTemplate"].as_str();
            let id = over.unwrap_or(design.id());
            (id, over.is_none() || (id == design.id() && inherited.is_some_and(|s| s.collapse)))
        };
        let base = styles.templates().shared(template, Side::Base)?;
        if base.frames().is_empty() {
            return None;
        }
        Some(Self { template: template.into(), rule: rule.into(), collapse, spread: base.spread() })
    }
    fn same_sheet(&self, other: &Self) -> bool {
        self.template == other.template && self.collapse == other.collapse
    }
}

/// What waits for an added page: the rest of a story, or the modules from
/// the first one that had no room.
enum Request {
    Story(Box<Transfer>),
    Modules(Modules),
}
struct Modules {
    first: usize,
    target: Target,
    /// Their stories, with the width that each was measured for.
    stories: Vec<(usize, f64)>,
}
impl Request {
    fn target(&self) -> &Target {
        match self {
            Self::Story(story) => &story.target,
            Self::Modules(modules) => &modules.target,
        }
    }
}

/// Whether modules without room go on to an added page.
fn modules_go(design: &Template) -> bool {
    let track = |g: &serde_json::Value| g["modules"] == true && g["overflow"]["continueIn"] == "next-page";
    !design.instances().is_empty() && design.groups().iter().any(track)
}

pub(super) struct Route {
    chain: Vec<usize>,
    slot: Arc<str>,
    from: Option<Arc<str>>,
    /// The chapter that it comes from, when it is another one.
    chapter: Option<usize>,
    target: Option<Target>,
}
// A repeated fixed route needs no natural height to place the
// receiving frame. The guarded fast path can therefore defer its
// suffix until the slot and the available depth are both known.
fn fixed_route(input: &Prepared, chain: &[usize], styles: &Styles) -> bool {
    let design = &input.plan.template;
    let base = &input.formats[chain[0]];
    chain.len() > 1
        && design.pushes().is_empty()
        && design.groups().is_empty()
        && !design.spread()
        && !styles.templates().has_variants(design.id())
        && chain.iter().all(|&k| {
            let frame = &design.frames()[k];
            frame["height"] != "auto" && frame["width"] != "auto" && input.formats[k].dress == base.dress
        })
}

fn name(design: &Template, k: usize) -> &str {
    design.frames()[k]["name"].as_str().unwrap_or_default()
}
impl Turn {
    pub(in crate::layout::flow::fixed) fn routed(&self) -> bool {
        self.routes.is_some()
    }
    pub(in crate::layout::flow::fixed) fn story_at(&self, k: usize) -> Option<usize> {
        self.runs.get(&k).map(|r| r.story)
    }
    pub(in crate::layout::flow::fixed) fn linked(&self, k: usize) -> bool {
        self.routes.as_ref().and_then(|routes| routes.get(&k)).is_some_and(|r| r.chain.len() > 1)
    }
    pub(in crate::layout::flow::fixed) fn can_send(&self, input: &Prepared, k: usize) -> bool {
        !self.terminal
            && self.routes.as_ref().map_or_else(
                || super::super::off_page(&input.source, &input.plan.template.frames()[k]),
                |routes| routes.get(&k).is_some_and(|r| r.target.is_some()),
            )
    }
    /// Whether a named page sent the story of this frame.
    pub(super) fn arrived(&self, k: usize) -> bool {
        self.generation == 0 && self.routes.as_ref().and_then(|r| r.get(&k)).is_some_and(|r| r.from.is_some())
    }
    pub(super) fn collapses(&self, input: &Prepared, k: usize) -> bool {
        self.routes.as_ref().map_or_else(
            || !input.plan.template.settings()["overflowTemplate"].is_string(),
            |routes| routes.get(&k).and_then(|r| r.target.as_ref()).is_some_and(|t| t.collapse),
        )
    }
}

pub(super) fn first(input: &Prepared, styles: &Styles, repeat: bool) -> Option<Box<Turn>> {
    let design = &input.plan.template;
    let waits = |story: &usize| input.received.get(story).is_some_and(|origin| origin.leaf > 0);
    let arrives = !input.received.is_empty();
    let modules = modules_go(design);
    let mut switched = modules && design.spread() || arrives;
    for (frame, format) in design.frames().iter().zip(&input.formats) {
        let Some(rule) = frame["overflow"]["continueIn"].as_str() else { continue };
        switched |= rule.starts_with("template:")
            || (rule == "next-page"
                && (modules
                    || design.settings()["overflowTemplate"].is_string()
                    // It looks for its height again on every page.
                    || format.turned
                    || repeat && design.groups().is_empty()));
    }
    if !switched {
        return None;
    }
    let mut turn = Turn::default();
    let mut routes = BTreeMap::new();
    for (story, meta) in input.plan.stories.iter().enumerate().filter(|(story, _)| !waits(story)) {
        let chain = design.chain(&meta.head);
        let head = *chain.first()?;
        let tail = *chain.last()?;
        let origin = input.received.get(&story);
        // A story from another page goes on from here as it came.
        let came = origin.and_then(|_| Target::to(design, "next-page", None, styles));
        let target = Target::resolve((&input.source, design), tail, came.as_ref(), styles);
        let from = origin.map(|o| o.from.clone());
        let chapter = origin.filter(|o| o.remote || o.chapter != input.chapter).map(|o| o.chapter);
        routes.insert(head, Route { chain, slot: name(design, tail).into(), from, chapter, target });
        let start = origin.map_or_else(Default::default, |o| o.cursor);
        turn.runs.insert(head, Run { story, start, ..Default::default() });
    }
    turn.routes = Some(routes);
    Some(Box::new(turn))
}

/// A story that comes from another page of the book has a mark at its head,
/// and only its rest takes room.
fn welcome(
    input: &Prepared,
    stories: &mut [Vec<Item>],
    sizing: &mut Sizing,
    trials: &mut Trials<'_, '_>,
    styles: &Styles,
    job: &Job<'_>,
) -> Result<()> {
    let Some(turn) = &mut sizing.turn else { return Ok(()) };
    for (&k, run) in &mut turn.runs {
        let Some(origin) = input.received.get(&run.story) else { continue };
        let format = &input.formats[k];
        if origin.cursor != super::super::Cursor::default() {
            let f = &input.plan.template.frames()[k];
            run.top = trials.mark(styles, format, f, true, origin.page + 1, origin.mark.as_deref())?;
            run.sent = Some((origin.page + 1, origin.mark.clone()));
        }
        let inset = run.top.as_ref().map_or(0., |p| p.paragraph.depth);
        let goes =
            turn.routes.as_ref().and_then(|r| r.get(&k)).is_some_and(|r| r.chain.len() > 1 || r.target.is_some());
        let deeper = goes && trials.deeper(input, k, origin.cursor == super::super::Cursor::default(), job)?;
        let room = Room {
            whole: format.across(input.area(), 1.) - inset,
            mark: inset,
            foot: 0.,
            goes,
            deeper,
            fresh: true,
            search: false,
        };
        trials.stand(&mut stories[run.story], origin.cursor, (format, format.measure, 1.), room, job)?;
        sizing.heights[k] = inset + super::super::tail_height(&stories[run.story], format, origin.cursor, 1.);
    }
    Ok(())
}

/// Gives the turned frames of a page their height before it decides which
/// stories go on. The chains take theirs frame by frame.
fn turned(
    input: &mut Prepared,
    stories: &mut [Vec<Item>],
    sizing: &mut Sizing,
    trials: &mut Trials<'_, '_>,
    job: &Job<'_>,
) -> Result<()> {
    let Some(mut turn) = sizing.turn.take() else { return Ok(()) };
    let Turn { runs, routes, hidden, .. } = &mut *turn;
    for (&k, run) in runs {
        let Some(route) = routes.as_ref().and_then(|routes| routes.get(&k)) else { continue };
        if !input.formats[k].turned || route.chain.len() > 1 || sizing.turned.contains_key(&k) || hidden.contains(&k) {
            continue;
        }
        let story = &mut stories[run.story];
        if run.start.item >= story.len() {
            continue;
        }
        let goes = route.target.is_some();
        let deeper = goes && trials.deeper(input, k, run.start == super::super::Cursor::default(), job)?;
        let top = run.top.take();
        run.top = trials.turned_head(input, k, (story, run.start), (goes, deeper), top, sizing, job)?;
        run.unread = None;
    }
    sizing.turn = Some(turn);
    Ok(())
}

struct Transfer {
    run: Run,
    head: Arc<str>,
    sender: Arc<str>,
    from: Arc<str>,
    page: usize,
    slot: Arc<str>,
    target: Target,
    mark: Option<Arc<str>>,
    width: f64,
    columns: (usize, f64),
    dress: Dress,
    trailing: Vec<Arc<str>>,
    /// The chapter that it comes from, when it is another one.
    chapter: Option<usize>,
}

/// The stories from other pages of the book that found no free frame on this
/// one. They go on after it, behind its own.
fn waiting(input: &Prepared, styles: &Styles) -> Result<Vec<Request>> {
    let design = &input.plan.template;
    let mut out = vec![];
    for (&story, origin) in input.received.iter().filter(|(_, origin)| origin.leaf > 0) {
        let head: Arc<str> = input.plan.stories[story].head.as_str().into();
        let format = &input.formats[design.frame_index(&head).ok_or(Error::InvalidPosition)?];
        let target = Target::to(design, "next-page", None, styles).unwrap_or_else(|| Target {
            template: design.id().into(),
            rule: "next-page".into(),
            collapse: true,
            spread: design.spread(),
        });
        out.push(Request::Story(Box::new(Transfer {
            run: Run { story, start: origin.cursor, ..Default::default() },
            sender: head.clone(),
            slot: origin.slot.clone(),
            head,
            from: origin.from.clone(),
            page: origin.page,
            target,
            mark: origin.mark.clone(),
            width: format.measure,
            columns: origin.columns,
            dress: format.dress.clone(),
            trailing: vec![],
            chapter: Some(origin.chapter).filter(|&chapter| origin.remote || chapter != input.chapter),
        })));
    }
    Ok(out)
}

fn receiver(design: &Template, req: &Transfer, free: &[bool]) -> Option<usize> {
    let flow = design.frames().iter().position(|f| f["flow"] == true);
    [design.frame_index(&req.head), flow, design.frame_index(&req.sender)]
        .into_iter()
        .flatten()
        .find(|&k| free[k])
        .or_else(|| {
            let own = |k: usize| design.instances().iter().any(|m| m.frames().any(|i| i == k));
            (0..free.len()).find(|&k| free[k] && !own(k))
        })
}

/// The stories that a page receives, by frame, and its modules.
type Arrivals = (BTreeMap<usize, Box<Transfer>>, Option<Modules>);

// A physical page takes requests of one template and collapse policy.
// Unassigned requests for the batch have priority on the next sheet.
// Requests generated by this page wait until all its peers are placed.
fn assign(design: &Template, queue: &mut VecDeque<Request>) -> Result<Arrivals> {
    let key = queue.front().ok_or(Error::InvalidPosition)?.target().clone();
    let mut occupied = BTreeMap::new();
    let mut free = vec![true; design.frames().len()];
    let mut window = None;
    let mut left = VecDeque::new();
    let mut rest = VecDeque::new();
    for req in queue.drain(..) {
        if !key.same_sheet(req.target()) {
            rest.push_back(req);
            continue;
        }
        match req {
            Request::Modules(modules) if window.is_none() => window = Some(modules),
            Request::Story(req) => {
                if let Some(k) = receiver(design, &req, &free) {
                    for index in design.chain(name(design, k)) {
                        free[index] = false;
                    }
                    occupied.insert(k, req);
                } else {
                    left.push_back(Request::Story(req));
                }
            }
            Request::Modules(_) => left.push_back(req),
        }
    }
    left.append(&mut rest);
    *queue = left;
    if occupied.is_empty() && window.is_none() {
        return Err(Error::InvalidPosition);
    }
    Ok((occupied, window))
}

fn receive(
    input: &mut Prepared,
    generation: usize,
    queue: &mut VecDeque<Request>,
    stories: &mut [Vec<Item>],
    trials: &mut Trials<'_, '_>,
    job: &Job<'_>,
) -> Result<Sizing> {
    let plan = trials.plan;
    let target = queue.front().ok_or(Error::InvalidPosition)?.target();
    let mut turn = Turn { generation, ..Default::default() };
    let side = if target.spread {
        input.at = plan.styles.page.spread_from(input.at);
        Side::Base
    } else if plan.styles.page.recto(input.at) {
        Side::Recto
    } else {
        Side::Verso
    };
    let book = plan.styles.templates().shared(&target.template, side).ok_or(Error::InvalidPosition)?;
    // The frames wear the colours of the sheet that receives, as its
    // decoration does. The text keeps those it was measured with.
    let own = [book.settings()["palette"].as_str(), input.source.fence.attrs.get("palette").map(String::as_str)];
    let local = plan.scopes.sheet(plan.doc, input.chapter, &input.place, own)?;
    let styles = &*local.design;
    let design = styles.templates().shared(&target.template, side).ok_or(Error::InvalidPosition)?.clone();
    // The page of the fence is added again with its own modules.
    let own = input.modules.is_some() && design.id() == input.source.fence.template();
    let design = if own { styles.templates().for_page(&input.source, side)?.unwrap_or(design) } else { design };
    let design = input.onward.clone().filter(|t| t.id() == design.id()).unwrap_or(design);
    if target.collapse {
        turn.hidden.extend(0..design.frames().len());
    }
    let (assigned, modules) = assign(&design, queue)?;
    let look = |req: &Transfer| Prepared::named_look(&input.source, input.plan.stories.get(req.run.story)?);
    let cards = modules.iter().flat_map(|m| &m.stories).filter_map(|&(s, _)| input.plan.stories.get(s));
    let cards = cards.map(|s| (s.head.as_str(), Prepared::named_look(&input.source, s))).collect::<Vec<_>>();
    let heads = assigned.iter().map(|(&k, req)| (name(&design, k), look(req))).chain(cards);
    (input.page, input.formats) =
        Prepared::design(styles, &design, input.at, heads, |i| assigned.get(&i).map(|req| req.columns))?;
    input.plan.template = design.clone();
    let cards = modules.iter().flat_map(|m| &m.stories).filter_map(|&(s, _)| {
        let k = design.frame_index(&input.plan.stories[s].head)?;
        Some(Seated::new(k, s, Default::default(), &stories[s]))
    });
    let runs = assigned.iter().map(|(&k, req)| Seated::new(k, req.run.story, req.run.start, &stories[req.run.story]));
    let seats = cards.chain(runs).collect::<Vec<_>>();
    super::super::super::panels::prepare(input, styles, &seats, trials, job)?;
    trials.sends(input, styles)?;
    let mut heights = vec![0.; design.frames().len()];
    let mut routes = BTreeMap::new();
    for (k, req) in assigned {
        job.cancel.check()?;
        let chain = design.chain(name(&design, k));
        let tail = *chain.last().ok_or(Error::InvalidPosition)?;
        let target = if generation >= trials.plan.max_continuations {
            None
        } else {
            Target::resolve((&input.source, &design), tail, Some(&req.target), styles)
        };
        for i in &chain {
            turn.hidden.remove(i);
        }
        // The story goes on to a frame of any width.
        if let Some(target) = &target {
            let format = &mut input.formats[tail];
            format.onward = true;
            format.even |= chain.len() == 1 && target.template.as_ref() == design.id();
            trials.send(input, styles, tail)?;
        }
        for n in req.trailing {
            if let Some(i) = design.frame_index(&n) {
                turn.hidden.remove(&i);
            }
        }
        let mut run = req.run;
        let format = &input.formats[k];
        let story = &mut stories[run.story];
        if run.start == Default::default() {
            super::super::lead(story, format.keeps_lead());
        }
        let same_width = (req.width - format.measure).abs() <= 1e-8;
        let receiver = (req.dress != format.dress).then_some(format);
        if run.measured.is_some()
            && (receiver.is_some() || !fixed_route(input, &chain, styles))
            && let Some(mut pending) = run.measured.take()
        {
            // Complete the sender's pending measure before falling back to
            // an assigned receiver with a different context.
            pending
                .ensure(story, run.start, req.width, None, |items, from| trials.reflow(items, from, req.width, job))?;
        }
        trials.facing = Some(format.facing(1.));
        if run.measured.is_none() && (!same_width || receiver.is_some() || trials.turns(story, run.start)) {
            trials.remeasure(story, run.start, format.measure, receiver, same_width, job)?;
            run.unread = None;
        }
        // A story that the page before held nothing of begins here.
        trials.facing = None;
        run.top = if run.start == super::super::Cursor::default() {
            None
        } else {
            run.sent = Some((req.page + 1, req.mark.clone()));
            trials.mark(styles, format, &design.frames()[k], true, req.page + 1, req.mark.as_deref())?
        };
        let inset = run.top.as_ref().map_or(0., |p| p.paragraph.depth);
        if run.measured.is_none() && format.body.writing.vertical() {
            let goes = target.is_some() || chain.len() > 1;
            let deeper = goes && trials.deeper(input, k, run.start == super::super::Cursor::default(), job)?;
            let room = Room {
                whole: format.across(input.area(), 1.) - inset,
                mark: inset,
                foot: 0.,
                goes,
                deeper,
                fresh: true,
                search: false,
            };
            trials.stand(story, run.start, (format, format.measure, 1.), room, job)?;
            run.unread = None;
        }
        if format.count != 1 {
            run.unread = None;
        }
        if run.measured.is_none() {
            heights[k] = inset
                + run.unread.map_or_else(
                    || super::super::tail_height(story, format, run.start, 1.),
                    |u| u.depth + super::super::padding(format),
                );
        }
        turn.runs.insert(k, run);
        routes.insert(k, Route { chain, slot: req.slot, from: Some(req.from), chapter: req.chapter, target });
    }
    let first_module = modules.as_ref().map_or(design.instances().len(), |m| m.first);
    if let Some(modules) = modules {
        for k in design.instances()[first_module..].iter().flat_map(|m| m.frames()) {
            turn.hidden.remove(&k);
        }
        for (s, width) in modules.stories {
            let Some(k) = design.frame_index(&input.plan.stories[s].head) else { continue };
            let format = &input.formats[k];
            if (width - format.measure).abs() > 1e-8 {
                trials.reflow(&mut stories[s], Default::default(), format.measure, job)?;
            }
            heights[k] = super::super::height(&stories[s], format, 1.);
            let chain = design.chain(name(&design, k));
            let tail = *chain.last().ok_or(Error::InvalidPosition)?;
            let slot = name(&design, tail).into();
            turn.runs.insert(k, Run { story: s, ..Default::default() });
            routes.insert(k, Route { chain, slot, from: None, chapter: None, target: None });
        }
    }
    turn.routes = Some(routes);
    let final_module_turn = generation >= trials.plan.max_continuations;
    Ok(Sizing { heights, turn: Some(Box::new(turn)), first_module, final_module_turn, ..Default::default() })
}

/// Assign once per logical sheet, before either half of a spread is built.
/// Several templates can receive stories in one generation. Reserve even
/// the empty frames: they are addressable in the document tree too.
fn addresses(
    input: &Prepared,
    turn: &Turn,
    routes: &BTreeMap<usize, Route>,
    used: &mut BTreeMap<Arc<str>, usize>,
    pages: &mut [Sheet],
    trials: &mut Trials<'_, '_>,
) -> Result<Vec<Arc<str>>> {
    let design = &input.plan.template;
    let generation = turn.generation;
    let mut ids = Vec::with_capacity(design.frames().len());
    for k in 0..design.frames().len() {
        if generation == 0 {
            ids.push(super::id(input, k, 0));
            continue;
        }
        let route = routes.get(&k);
        // Keep the sending slot unless that takes a neighbour's address (#2753).
        let slot = route
            .map(|r| r.slot.as_ref())
            .filter(|s| design.frame_index(s).is_none_or(|other| other == k))
            .unwrap_or_else(|| name(design, k));
        let mut id = identifier(input.source.index, slot, generation);
        let count = used.entry(id.clone()).or_default();
        *count += 1;
        if *count > 1 {
            id = format!("{id}.{count}").into();
        }
        if let Some(Route { from: Some(from), slot: predicted, .. }) = route {
            let story = turn.runs.get(&k).ok_or(Error::InvalidPosition)?.story;
            let renamed = *count > 1 || slot != predicted.as_ref();
            // The sender could only guess which slot and sheet would be free.
            if let Some(origin) = input.received.get(&story).filter(|o| o.leaf > 0 && o.from == *from) {
                if renamed || origin.leaf != generation {
                    trials.routes.relink(origin, id.clone());
                }
            } else if renamed {
                link_sender(pages, from, id.clone())?;
            }
        }
        ids.push(id);
    }
    Ok(ids)
}

struct PageFit<'a> {
    ids: &'a [Arc<str>],
    input: &'a Prepared,
    sizing: &'a mut Sizing,
    layout: &'a mut Boxes,
    content: Vec<BoxContent>,
    generation: usize,
    outgoing: &'a mut VecDeque<Request>,
    diagnostics: &'a mut Vec<Diagnostic>,
}
impl PageFit<'_> {
    /// Gives a frame of a chain the height of the text that is left, as 1.x
    /// does when it comes to it.
    fn settle(&mut self, k: usize, height: f64, em: f64) {
        let known = if self.input.formats[k].turned {
            self.sizing.turned.insert(k, height)
        } else {
            Some(std::mem::replace(&mut self.sizing.heights[k], height))
        };
        if known.is_some_and(|known| (known - height).abs() <= 1e-8) {
            return;
        }
        let next = self.sizing.resolve(self.input, em);
        let last = std::mem::replace(self.layout, next);
        (self.layout.hidden, self.layout.drawn) = (last.hidden, last.drawn);
    }

    fn layout_story(
        &mut self,
        mut run: Run,
        route: Route,
        turn: &Turn,
        story: &mut [Item],
        trials: &mut Trials<'_, '_>,
        job: &Job<'_>,
    ) -> Result<()> {
        let input = self.input;
        let design = &input.plan.template;
        let styles = trials.plan.styles;
        let generation = self.generation;
        let head = route.chain[0];
        let leaving = turn.leaving.contains(&head);
        let whole = turn.hidden.contains(&head);
        let (first, sent) = (run.start, run.sent.take());
        let address = |n| identifier(input.source.index, &route.slot, n);
        let arrived = (route.from.clone(), run.top.clone());
        let came = generation > 0 || route.from.is_some();
        let mut chapter = route.chapter;
        let mut from = route.from;
        let mut previous: Option<usize> = None;
        // A story that cannot go on from here gets smaller, as on its first
        // page. Beside an obstacle its lines have no width of their own.
        let mut search = Search::default();
        let fit = &design.frames()[*route.chain.last().ok_or(Error::InvalidPosition)?]["fit"];
        let mut width = input.formats[head].measure;
        let mut dress = &input.formats[head].dress;
        let linked = route.chain.len() > 1;
        let mut masked = false;
        // Whether what stands upright leaves room for the mark under a frame.
        let mut tight = run.foot > 0.;
        // The depth past the foot before they did, in linked frames.
        let mut without = None::<f64>;
        let makes_way = |story: &[Item]| {
            let chain: Vec<_> = route.chain.iter().map(|&k| &input.formats[k]).collect();
            only_objects(story, first) && chain.iter().all(|f| f.count == 1) || makes_way(&chain, story, first)
        };
        // Whether the sizes are tried to keep the story on this page, though it
        // can go on. A trial of a smaller least size goes on as before.
        let mut stays = fit["tried"].is_number().then_some(false);
        if linked
            && run.measured.is_none()
            && route
                .target
                .as_ref()
                .is_some_and(|t| t.template.as_ref() == design.id() && t.rule.as_ref() == "next-page")
            && route.chain.iter().any(|&k| (width - input.formats[k].measure).abs() > 1e-8)
            && fixed_route(input, &route.chain, styles)
        {
            // Receiving slots may inherit the preceding column count.
            run.measured = Some(Window::new(story, width, true, true));
            run.unread = None;
        }
        'chain: loop {
            let mut lacks = None;
            for (i, &k) in route.chain.iter().enumerate() {
                job.cancel.check()?;
                let last = i + 1 == route.chain.len();
                let id = self.ids[k].clone();
                if let Some(p) = previous {
                    let prior: &mut BoxContent = &mut self.content[p];
                    prior.to = Some(id.clone());
                }
                if i > 0 && run.start.item >= story.len() {
                    if design.frames()[k]["height"] == "auto" {
                        self.settle(k, 0., styles.body.text.size);
                    }
                    // A chain still addresses its empty next column. It
                    // has no manuscript range and must not send a new turn.
                    self.content[k].from = from.clone();
                    self.content[k].linked_scale = search.scale();
                    self.content[k].face = Some((false, true));
                    lacks = Some(0.);
                    continue;
                }
                let mut face = super::super::opened(&input.formats[k], story, run.start, i == 0);
                if let Some(scale) = search.scale() {
                    let measure = face.body.writing.measure(face.column_at(self.layout.rects[k], 0, scale));
                    face = trials.retitled(face, measure.max(1.))?;
                }
                let format = &*face;
                if run.start == Default::default() {
                    super::super::lead(story, format.keeps_lead());
                }
                let scale = search.scale().unwrap_or(format.scale);
                let mode = format.body.writing;
                let sized = search.scale().is_some();
                if format.turned {
                    let height = trials.turned(
                        input,
                        story,
                        run.start,
                        (format, self.layout.rects[k], scale),
                        run.top.as_ref(),
                        job,
                    )?;
                    self.settle(k, height, styles.body.text.size);
                }
                let measure = face.own_measure(self.layout.rects[k], scale, sized);
                if face.turned {
                    face = trials.retitled(face, measure)?;
                }
                let format = &*face;
                let same_width = (measure - width).abs() <= 1e-8;
                let receiver = (*dress != input.formats[k].dress).then_some(format);
                let trying = search.sizes() != Default::default();
                let mut send = last && route.target.is_some() && if linked { !trying } else { leaving };
                if let Some(p) = previous
                    && run.start.line > 0
                    && let Some(item) = story.get(run.start.item)
                    && matches!(item.content, crate::layout::Content::Inset(_))
                {
                    self.content[p].cut = Some(item.clone());
                }
                trials.facing = Some(format.facing(scale));
                if let Some(window) = &mut run.measured {
                    window.face(mode);
                    // Only frames with a height of their own are read so.
                    let slot = (!last || send).then(|| (format, room(format, self.layout, k)));
                    window.ensure(story, run.start, measure, slot, |items, from| {
                        trials.reflow(items, from, measure, job)
                    })?;
                    width = measure;
                } else if !same_width || receiver.is_some() || trials.turns(story, run.start) {
                    trials.remeasure(story, run.start, measure, receiver, same_width, job)?;
                    if let Some(scale) = search.pictures() {
                        let rest = &mut story[run.start.item + usize::from(run.start.line > 0)..];
                        super::super::super::pictures::reduce(
                            rest,
                            trials.plan.doc,
                            measure,
                            input.page.mirrored_flow,
                            scale,
                        );
                    }
                    dress = &input.formats[k].dress;
                    run.unread = None;
                    width = measure;
                }
                if linked && send {
                    let to = trials.aim(input, k, job)?.map_or(input.at + 2, |named| named + 1);
                    run.bottom = trials.mark(styles, format, &design.frames()[k], false, to, None)?;
                }
                let below = if last { None } else { trials.chained(styles, format, &design.frames()[k])? };
                let below = trials.resized(if send { run.bottom.clone() } else { below }, format, measure)?;
                if i > 0
                    && run.start == first
                    && let Some((page, words)) = &sent
                {
                    // No frame before this one took any of the story.
                    let mark = trials.mark(styles, format, &design.frames()[k], true, *page, words.as_deref())?;
                    run.top = mark.map(|mark| mark.sent_by(arrived.0.clone(), route.chapter));
                }
                run.top = trials.resized(run.top.take(), format, measure)?;
                let inset = run.top.as_ref().map_or(0., |p| p.paragraph.depth);
                let left = format.left(self.layout.rects[k], input.area(), scale) - inset;
                let goes = !last || send;
                let away = !came || run.start != first || first == super::super::Cursor::default();
                let deeper = goes && trials.deeper(input, k, away, job)?;
                // The mark under the frame has its room too, when what stands
                // upright did not leave any.
                let foot = below.as_ref().filter(|_| tight && goes).map_or(0., |mark| mark.paragraph.depth);
                let fresh = i > 0 || came || sized || tight;
                let room = Room { whole: left - foot, mark: inset, foot, goes, deeper, fresh, search: false };
                trials.stand(story, run.start, (format, measure, scale), room, job)?;
                // Its text can end past the place of the frame. What stands
                // upright then has the room of its box.
                for held in [false, true] {
                    let place = (self.layout.rects[k], room);
                    if held && !trials.stand_held(story, run.start, (format, measure, scale), place, job)? {
                        break;
                    }
                    if linked && !format.turned && design.frames()[k]["height"] == "auto" {
                        let height = super::super::tail_height(story, format, run.start, scale) + inset * scale;
                        self.settle(k, height, styles.body.text.size);
                    }
                }
                if linked && !input.obstacles.is_empty() {
                    let band = input.band(k, self.layout.rects[k], format.scale);
                    let restore = (masked && same_width).then_some(format.measure);
                    masked = band.is_some();
                    if i > 0 && (masked || restore.is_some()) {
                        trials.receive_band(story, run.start, restore, band, 0., job)?;
                        run.unread = None;
                    }
                }
                let capacity = if sized {
                    mode.depth(format.column_at(self.layout.rects[k], 0, scale))
                } else {
                    self::room(format, self.layout, k)
                };
                let cut = Cut { format, story, settings: &styles.settings };
                let (mut slot, mut at) = if whole && send {
                    (BoxContent { story: Some(run.story), passed: true, ..Default::default() }, run.start)
                } else {
                    cut.place(&run, capacity, !last || send, below.as_ref())
                };
                let stuck = send
                    && came
                    && at == first
                    && at.item < story.len()
                    && !trials.passes_on(input, k, (story, first), job)?;
                // The other steps of the fit left too little room as well.
                let short =
                    !linked && came && !send && route.target.is_some() && slot.used() > capacity + super::super::SLACK;
                if stuck || short {
                    if let Some(window) = &mut run.measured {
                        window.ensure(story, run.start, format.measure, None, |items, from| {
                            trials.reflow(items, from, format.measure, job)
                        })?;
                    }
                    let below = if short {
                        let to = trials.aim(input, k, job)?.map_or(input.at + 2, |named| named + 1);
                        trials.mark(styles, format, &design.frames()[k], false, to, None)?
                    } else {
                        below
                    };
                    let cut = Cut { format, story, settings: &styles.settings };
                    (slot, at) = cut.past(&run, capacity, below.as_ref());
                    // Pictures and tables take all the room of a frame, so the
                    // mark under one can send it on from every frame. Then
                    // each frame leaves room for its mark, and takes one. When
                    // more then goes past the foot, they stand as before.
                    let over = slot.used() - capacity;
                    let again = match without {
                        None => {
                            over > super::super::SLACK
                                && below.is_some()
                                && input.obstacles.is_empty()
                                && makes_way(story)
                        }
                        Some(before) => tight && over > before + super::super::SLACK,
                    };
                    if linked && again {
                        tight = !tight;
                        without = without.or(Some(over));
                        for &k in &route.chain {
                            self.content[k] = BoxContent::default();
                        }
                        (from, run.top) = arrived.clone();
                        (run.start, run.measured, run.unread) = (first, None, None);
                        (previous, width, dress) = (None, f64::INFINITY, &input.formats[head].dress);
                        continue 'chain;
                    }
                    send = at.item < story.len();
                }
                // As in 1.x, a story from another page whose last frame takes
                // nothing ends here when smaller text makes it fit. When none
                // does it goes on as it was. 1.x prints it past the foot.
                if linked
                    && send
                    && came
                    && stays.is_none()
                    && at == run.start
                    && at != first
                    && input.obstacles.is_empty()
                {
                    stays = Some(search.retry(trials, story, fit, f64::INFINITY));
                    if stays == Some(true) {
                        for &k in &route.chain {
                            self.content[k] = BoxContent::default();
                        }
                        (from, run.top) = arrived.clone();
                        (run.start, run.measured, run.unread) = (first, None, None);
                        (previous, width, dress) = (None, f64::INFINITY, &input.formats[head].dress);
                        continue 'chain;
                    }
                }
                if linked && last && !send {
                    lacks = Some((slot.used() - capacity).max(0.) * scale);
                }
                slot.linked_scale = search.scale();
                slot.title = (sized || format.turned).then(|| format.titled()).flatten();
                slot.linked_pictures = search.pictures().map(|s| (s, k));
                slot.from = from.take();
                slot.from_chapter = chapter.take();
                let mut target = route.target.clone().filter(|_| send && at.item < story.len());
                if target.as_ref().is_some_and(|t| t.rule.as_ref() == "page:") {
                    if let Some(seat) = trials.jump(input, k, name(design, head), self.diagnostics, job)? {
                        if let Some(mut window) = run.measured.take() {
                            window.ensure(story, at, measure, None, |items, from| {
                                trials.reflow(items, from, measure, job)
                            })?;
                        }
                        slot.to = seat.id();
                        slot.transfer = true;
                        slot.to_chapter = seat.destination(input.chapter);
                        let origin = Origin {
                            remote: false,
                            slot: seat.slot.clone(),
                            item: input.start,
                            cursor: at,
                            leaf: seat.leaf,
                            from: id.clone(),
                            chapter: input.chapter,
                            page: input.at,
                            mark: design.frames()[k]["overflow"]["fromMark"].as_str().map(Arc::from),
                            width: measure,
                            columns: (format.count, format.gap),
                            attrs: input.attrs(run.story).map(|(id, attrs)| (id, attrs.into_owned())),
                        };
                        trials.outgoing.push(Delivery { seat, origin, story: run.story });
                        target = None;
                    } else {
                        target = Target::to(design, "next-page", None, styles);
                    }
                }
                if let Some(target) = target {
                    slot.to = Some(address(generation + 1));
                    slot.transfer = true;
                    let unread = run.unread.filter(|_| format.scale == 1. && !linked).map(|u| u.advance(story, &slot));
                    self.outgoing.push_back(Request::Story(Box::new(Transfer {
                        run: Run {
                            story: run.story,
                            start: at,
                            unread,
                            measured: run.measured.take(),
                            ..Default::default()
                        },
                        head: name(design, head).into(),
                        sender: name(design, k).into(),
                        from: id.clone(),
                        page: input.at,
                        slot: route.slot.clone(),
                        target,
                        mark: design.frames()[k]["overflow"]["fromMark"].as_str().map(Arc::from),
                        width,
                        columns: (format.count, format.gap),
                        dress: dress.clone(),
                        trailing: run.trailing.iter().map(|&n| name(design, n).into()).collect(),
                        chapter: None,
                    })));
                }
                slot.passed = at == run.start && !story.is_empty();
                self.content[k] = slot;
                if !linked || self.content[k].took(story, run.start, at) {
                    previous = Some(k);
                    from = Some(id);
                } else {
                    // A receiver without a single line still has its declared
                    // height. The next frame follows the last placed piece.
                    self.content[k].story = None;
                    from = previous.and_then(|_| self.content[k].from.clone());
                }
                run.top = None;
                run.start = at;
            }
            let short = lacks.filter(|_| came && input.obstacles.is_empty());
            if short.is_none_or(|lacks| !search.retry(trials, story, fit, lacks)) {
                if stays != Some(true) || short.is_none_or(|lacks| lacks <= super::super::SLACK) {
                    break 'chain;
                }
                stays = Some(false);
                search = Search::default();
            }
            for &k in &route.chain {
                self.content[k] = BoxContent::default();
            }
            (from, run.top) = arrived.clone();
            (run.start, run.measured, run.unread) = (first, None, None);
            (previous, width, dress) = (None, f64::INFINITY, &input.formats[head].dress);
        }
        trials.facing = None;
        Ok(())
    }
}

pub(super) fn paginate(
    input: &mut Prepared,
    geometry: &Geometry<'_>,
    stories: &mut [Vec<Item>],
    diagnostics: &mut Vec<Diagnostic>,
    job: &Job<'_>,
    trials: &mut Trials<'_, '_>,
    mut sizing: Sizing,
) -> Result<Set> {
    welcome(input, stories, &mut sizing, trials, geometry.styles, job)?;
    let mut pages = vec![];
    let mut spread = false;
    let mut queue = VecDeque::new();
    let mut next = VecDeque::new();
    let mut waiting = waiting(input, geometry.styles)?;
    let mut generation = 0;
    let mut used = BTreeMap::new();
    loop {
        job.cancel.check()?;
        if pages.len() >= geometry.max_pages {
            return Err(Error::Limit("pages"));
        }
        turned(input, stories, &mut sizing, trials, job)?;
        let mut layout = sizing.resolve(input, geometry.styles.body.text.size);
        trials.stand_heads(input, stories, &mut sizing, &mut layout, job)?;
        trials.adjust(input, stories, &mut sizing, &mut layout, job)?;
        let mut turn = sizing.turn.take().ok_or(Error::InvalidPosition)?;
        let routes = turn.routes.take().ok_or(Error::InvalidPosition)?;
        let ids = addresses(input, &turn, &routes, &mut used, &mut pages, trials)?;
        let content = empty(layout.rects.len());
        let mut fit = PageFit {
            ids: &ids,
            input,
            sizing: &mut sizing,
            layout: &mut layout,
            content,
            generation,
            outgoing: &mut next,
            diagnostics,
        };
        let mut later = vec![];
        for (k, route) in routes {
            if fit.layout.skip(k) {
                later.extend(turn.runs.remove(&k).map(|run| (run.story, input.formats[k].measure)));
                continue;
            }
            let run = turn.runs.remove(&k).ok_or(Error::InvalidPosition)?;
            let story = &mut stories[run.story];
            fit.layout_story(run, route, &turn, story, trials, job)?;
        }
        if let Some(first) = fit.layout.next {
            if first <= fit.sizing.first_module {
                return Err(Error::Layout("a module row made no progress".into()));
            }
            let design = &input.plan.template;
            let (template, spread) = (design.id().into(), design.spread());
            let target = Target { template, rule: "next-page".into(), collapse: true, spread };
            fit.outgoing.push_back(Request::Modules(Modules { first, target, stories: later }));
        }
        fit.outgoing.extend(waiting.drain(..));
        let mut content = fit.content;
        for (k, (slot, id)) in content.iter_mut().zip(ids).enumerate() {
            slot.address = Some(id);
            super::check_overflow(input, &layout, k, slot);
        }
        let pair = input.plan.template.spread();
        spread |= pair;
        SheetBuilder { input, geometry, placement: &layout, stories, continuation: generation, half: None }
            .append(&mut pages, &content, job)?;
        if queue.is_empty() {
            if next.is_empty() {
                break;
            }
            std::mem::swap(&mut queue, &mut next);
            generation += 1;
            used.clear();
        }
        if pages.len() >= geometry.max_pages {
            return Err(Error::Limit("pages"));
        }
        input.at += if pair { 2 } else { 1 };
        sizing = receive(input, generation, &mut queue, stories, trials, job)?;
    }
    Ok(Set { spread, pages })
}
