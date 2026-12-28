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
use crate::layout::flow::fixed::design::Dress;
use crate::layout::flow::fixed::routes::{Delivery, Origin};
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
    let mut switched = modules && design.spread() || input.received.keys().any(waits);
    for frame in design.frames() {
        let Some(rule) = frame["overflow"]["continueIn"].as_str() else { continue };
        switched |= rule.starts_with("template:")
            || (rule == "next-page"
                && (modules
                    || design.settings()["overflowTemplate"].is_string()
                    || repeat && !arrives && design.groups().is_empty()));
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
        let target = Target::resolve((&input.source, design), tail, None, styles);
        let origin = input.received.get(&story);
        let from = origin.map(|o| o.from.clone());
        let chapter = origin.map(|o| o.chapter).filter(|&chapter| chapter != input.chapter);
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
    stories: &[Vec<Item>],
    sizing: &mut Sizing,
    trials: &mut Trials<'_, '_>,
    styles: &Styles,
) -> Result<()> {
    let Some(turn) = &mut sizing.turn else { return Ok(()) };
    for (&k, run) in &mut turn.runs {
        let Some(origin) = input.received.get(&run.story) else { continue };
        let format = &input.formats[k];
        if origin.cursor != super::super::Cursor::default() {
            let f = &input.plan.template.frames()[k];
            run.top = trials.mark(styles, format, f, true, origin.page + 1, origin.mark.as_deref())?;
        }
        let inset = run.top.as_ref().map_or(0., |p| p.paragraph.depth);
        sizing.heights[k] = inset + super::super::tail_height(&stories[run.story], format, origin.cursor, 1.);
    }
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
            slot: head.clone(),
            head,
            from: origin.from.clone(),
            page: origin.page,
            target,
            mark: origin.mark.clone(),
            width: format.measure,
            columns: origin.columns,
            dress: format.dress.clone(),
            trailing: vec![],
            chapter: Some(origin.chapter).filter(|&chapter| chapter != input.chapter),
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
    super::super::super::panels::prepare(input, styles, true, trials, job)?;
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
        }
        for n in req.trailing {
            if let Some(i) = design.frame_index(&n) {
                turn.hidden.remove(&i);
            }
        }
        let mut run = req.run;
        let format = &input.formats[k];
        let story = &mut stories[run.story];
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
        trials.facing = Some(format.facing(1., true));
        if run.measured.is_none() && (!same_width || receiver.is_some() || trials.turns(story, run.start)) {
            trials.remeasure(story, run.start, format.measure, receiver, same_width, job)?;
            run.unread = None;
        }
        // A story that the page before held nothing of begins here.
        trials.facing = None;
        run.top = if run.start == super::super::Cursor::default() {
            None
        } else {
            trials.mark(styles, format, &design.frames()[k], true, req.page + 1, req.mark.as_deref())?
        };
        let inset = run.top.as_ref().map_or(0., |p| p.paragraph.depth);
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
        // The page that sent it only guessed on which sheet it goes on.
        let origin = input.received.get(&run.story).filter(|origin| origin.from == req.from);
        if let Some(origin) = origin.filter(|origin| origin.leaf != generation) {
            trials.routes.relink(origin, identifier(input.source.index, &req.slot, generation));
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

struct PageFit<'a> {
    input: &'a Prepared,
    layout: &'a Boxes,
    content: Vec<BoxContent>,
    generation: usize,
    outgoing: &'a mut VecDeque<Request>,
    diagnostics: &'a mut Vec<Diagnostic>,
}
impl PageFit<'_> {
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
        let first = run.start;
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
                let id = if i == 0 && generation > 0 { address(generation) } else { super::id(input, k, generation) };
                if let Some(p) = previous {
                    let prior: &mut BoxContent = &mut self.content[p];
                    prior.to = Some(id.clone());
                }
                if i > 0 && run.start.item >= story.len() {
                    // A chain still addresses its empty next column. It
                    // has no manuscript range and must not send a new turn.
                    self.content[k].from = from.clone();
                    self.content[k].linked_scale = search.scale();
                    lacks = Some(0.);
                    continue;
                }
                let format = &input.formats[k];
                let scale = search.scale().unwrap_or(format.scale);
                let mode = format.body.writing;
                let column = format.column_at(self.layout.rects[k], 0, scale);
                let sized = search.scale().is_some();
                let measure = if sized { mode.measure(column).max(1.) } else { format.measure };
                let same_width = (measure - width).abs() <= 1e-8;
                let receiver = (*dress != format.dress).then_some(format);
                let trying = search.sizes() != Default::default();
                let mut send = last && route.target.is_some() && if linked { !trying } else { leaving };
                let capacity = if sized { mode.depth(column) } else { room(format, self.layout, k) };
                if let Some(p) = previous
                    && run.start.line > 0
                    && let Some(item) = story.get(run.start.item)
                    && matches!(item.content, crate::layout::Content::Inset(_))
                {
                    self.content[p].cut = Some(item.clone());
                }
                trials.facing = Some(format.facing(scale, !last || send));
                if let Some(window) = &mut run.measured {
                    window.face(mode);
                    let slot = (!last || send).then_some((format, capacity));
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
                    dress = &format.dress;
                    run.unread = None;
                    width = measure;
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
                if linked && send {
                    let to = trials.aim(input, k, job)?.map_or(input.at + 2, |named| named + 1);
                    run.bottom = trials.mark(styles, format, &design.frames()[k], false, to, None)?;
                }
                let cut = Cut { format, story, settings: &styles.settings };
                let (mut slot, mut at) = if whole && send {
                    (BoxContent { story: Some(run.story), ..Default::default() }, run.start)
                } else {
                    cut.place(&run, capacity, !last || send, if send { run.bottom.as_ref() } else { None })
                };
                if send && came && at == first && at.item < story.len() {
                    if let Some(window) = &mut run.measured {
                        window.ensure(story, run.start, format.measure, None, |items, from| {
                            trials.reflow(items, from, format.measure, job)
                        })?;
                    }
                    (slot, at) = Cut { format, story, settings: &styles.settings }.place(&run, capacity, false, None);
                    send = false;
                }
                if linked && last && !send {
                    lacks = Some((slot.used() - capacity).max(0.) * scale);
                }
                slot.linked_scale = search.scale();
                slot.linked_pictures = search.pictures().map(|s| (s, k));
                if i == 0 && generation > 0 {
                    slot.address = Some(id.clone());
                }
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
                        slot.to = Some(seat.id());
                        slot.transfer = true;
                        slot.to_chapter = (seat.chapter() != input.chapter).then_some(seat.chapter());
                        let origin = Origin {
                            item: input.start,
                            cursor: at,
                            leaf: seat.leaf,
                            from: id.clone(),
                            chapter: input.chapter,
                            page: input.at,
                            mark: design.frames()[k]["overflow"]["fromMark"].as_str().map(Arc::from),
                            width: measure,
                            columns: (format.count, format.gap),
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
                self.content[k] = slot;
                if at != run.start && !super::super::empty_box(&self.content[k]) || !linked {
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
                break 'chain;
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
    welcome(input, stories, &mut sizing, trials, geometry.styles)?;
    let mut pages = vec![];
    let mut spread = false;
    let mut queue = VecDeque::new();
    let mut next = VecDeque::new();
    let mut waiting = waiting(input, geometry.styles)?;
    let mut generation = 0;
    loop {
        job.cancel.check()?;
        if pages.len() >= geometry.max_pages {
            return Err(Error::Limit("pages"));
        }
        let mut layout = sizing.resolve(input, geometry.styles.body.text.size);
        trials.adjust(input, stories, &mut sizing, &mut layout, job)?;
        let mut turn = sizing.turn.take().ok_or(Error::InvalidPosition)?;
        let routes = turn.routes.take().ok_or(Error::InvalidPosition)?;
        let mut fit = PageFit {
            input,
            layout: &layout,
            content: empty(layout.rects.len()),
            generation,
            outgoing: &mut next,
            diagnostics,
        };
        let mut later = vec![];
        for (k, route) in routes {
            if layout.skip(k) {
                later.extend(turn.runs.remove(&k).map(|run| (run.story, input.formats[k].measure)));
                continue;
            }
            let run = turn.runs.remove(&k).ok_or(Error::InvalidPosition)?;
            let story = &mut stories[run.story];
            fit.layout_story(run, route, &turn, story, trials, job)?;
        }
        if let Some(first) = layout.next {
            if first <= sizing.first_module {
                return Err(Error::Layout("a module row made no progress".into()));
            }
            let design = &input.plan.template;
            let (template, spread) = (design.id().into(), design.spread());
            let target = Target { template, rule: "next-page".into(), collapse: true, spread };
            fit.outgoing.push_back(Request::Modules(Modules { first, target, stories: later }));
        }
        fit.outgoing.extend(waiting.drain(..));
        for (k, slot) in fit.content.iter_mut().enumerate() {
            super::check_overflow(input, &layout, k, slot);
        }
        let pair = input.plan.template.spread();
        spread |= pair;
        SheetBuilder { input, geometry, placement: &layout, stories, continuation: generation, half: None }.append(
            &mut pages,
            &fit.content,
            job,
        )?;
        if queue.is_empty() {
            if next.is_empty() {
                break;
            }
            std::mem::swap(&mut queue, &mut next);
            generation += 1;
        }
        if pages.len() >= geometry.max_pages {
            return Err(Error::Limit("pages"));
        }
        input.at += if pair { 2 } else { 1 };
        sizing = receive(input, generation, &mut queue, stories, trials, job)?;
    }
    Ok(Set { spread, pages })
}
