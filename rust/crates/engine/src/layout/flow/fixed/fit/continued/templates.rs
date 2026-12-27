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
use crate::{
    Error, Result, Styles,
    composed::{Side, Template},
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
    fn resolve(design: &Template, tail: usize, inherited: Option<&Self>, styles: &Styles) -> Option<Self> {
        let own = design.frames()[tail]["overflow"]["continueIn"].as_str();
        let rule = own
            .filter(|r| *r == "next-page" || r.starts_with("template:"))
            .or_else(|| inherited.map(|s| s.rule.as_ref()))?;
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

pub(super) struct Route {
    chain: Vec<usize>,
    slot: Arc<str>,
    from: Option<Arc<str>>,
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
    pub(super) fn collapses(&self, input: &Prepared, k: usize) -> bool {
        self.routes.as_ref().map_or_else(
            || !input.plan.template.settings()["overflowTemplate"].is_string(),
            |routes| routes.get(&k).and_then(|r| r.target.as_ref()).is_some_and(|t| t.collapse),
        )
    }
}

pub(super) fn first(input: &Prepared, styles: &Styles, repeat: bool) -> Option<Box<Turn>> {
    let design = &input.plan.template;
    if !input.received.is_empty() {
        return None;
    }
    let mut switched = false;
    for frame in design.frames() {
        let Some(rule) = frame["overflow"]["continueIn"].as_str() else { continue };
        if rule.starts_with("page:") || input.source.jump(rule).is_some() {
            return None;
        }
        switched |= rule.starts_with("template:")
            || (rule == "next-page"
                && (design.settings()["overflowTemplate"].is_string() || repeat && design.groups().is_empty()));
    }
    if !switched {
        return None;
    }
    let mut turn = Turn::default();
    let mut routes = BTreeMap::new();
    for (story, meta) in input.plan.stories.iter().enumerate() {
        let chain = design.chain(&meta.head);
        let head = *chain.first()?;
        let tail = *chain.last()?;
        let target = Target::resolve(design, tail, None, styles);
        routes.insert(head, Route { chain, slot: name(design, tail).into(), from: None, target });
        turn.runs.insert(head, Run { story, ..Default::default() });
    }
    turn.routes = Some(routes);
    Some(Box::new(turn))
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
}

fn receiver(design: &Template, req: &Transfer, free: &[bool]) -> Option<usize> {
    let flow = design.frames().iter().position(|f| f["flow"] == true);
    [design.frame_index(&req.head), flow, design.frame_index(&req.sender)]
        .into_iter()
        .flatten()
        .find(|&k| free[k])
        .or_else(|| free.iter().position(|b| *b))
}

// A physical page takes requests of one template and collapse policy.
// Unassigned requests for the batch have priority on the next sheet.
// Requests generated by this page wait until all its peers are placed.
fn assign(design: &Template, queue: &mut VecDeque<Transfer>) -> Result<BTreeMap<usize, Transfer>> {
    let key = queue.front().ok_or(Error::InvalidPosition)?.target.clone();
    let mut occupied = BTreeMap::new();
    let mut free = vec![true; design.frames().len()];
    let mut left = VecDeque::new();
    let mut rest = VecDeque::new();
    for req in queue.drain(..) {
        if !key.same_sheet(&req.target) {
            rest.push_back(req);
            continue;
        }
        if let Some(k) = receiver(design, &req, &free) {
            for index in design.chain(name(design, k)) {
                free[index] = false;
            }
            occupied.insert(k, req);
        } else {
            left.push_back(req);
        }
    }
    left.append(&mut rest);
    *queue = left;
    if occupied.is_empty() {
        return Err(Error::InvalidPosition);
    }
    Ok(occupied)
}

fn receive(
    input: &mut Prepared,
    generation: usize,
    queue: &mut VecDeque<Transfer>,
    stories: &mut [Vec<Item>],
    trials: &mut Trials<'_, '_>,
    job: &Job<'_>,
) -> Result<Sizing> {
    let plan = trials.plan;
    let target = &queue.front().ok_or(Error::InvalidPosition)?.target;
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
    let design = input.onward.clone().filter(|t| t.id() == design.id()).unwrap_or(design);
    if target.collapse {
        turn.hidden.extend(0..design.frames().len());
    }
    let assigned = assign(&design, queue)?;
    let look = |req: &Transfer| Prepared::named_look(&input.source, input.plan.stories.get(req.run.story)?);
    let heads = assigned.iter().map(|(&k, req)| (name(&design, k), look(req)));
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
            Target::resolve(&design, tail, Some(&req.target), styles)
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
        if run.measured.is_none() && (!same_width || receiver.is_some()) {
            trials.remeasure(story, run.start, format.measure, receiver, same_width, job)?;
            run.unread = None;
        }
        // A story that the page before held nothing of begins here.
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
        turn.runs.insert(k, run);
        routes.insert(k, Route { chain, slot: req.slot, from: Some(req.from), target });
    }
    turn.routes = Some(routes);
    Ok(Sizing { heights, turn: Some(Box::new(turn)), ..Default::default() })
}

struct PageFit<'a> {
    input: &'a Prepared,
    layout: &'a Boxes,
    content: Vec<BoxContent>,
    generation: usize,
    outgoing: &'a mut VecDeque<Transfer>,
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
                if let Some(window) = &mut run.measured {
                    let slot = (!last || send).then_some((format, capacity));
                    window.ensure(story, run.start, measure, slot, |items, from| {
                        trials.reflow(items, from, measure, job)
                    })?;
                    width = measure;
                } else if !same_width || receiver.is_some() {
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
                    run.bottom = trials.mark(styles, format, &design.frames()[k], false, input.at + 2, None)?;
                }
                let cut = Cut { format, story, settings: &styles.settings };
                let (mut slot, mut at) = if whole && send {
                    (BoxContent { story: Some(run.story), ..Default::default() }, run.start)
                } else {
                    cut.place(&run, capacity, !last || send, if send { run.bottom.as_ref() } else { None })
                };
                if send && generation > 0 && at == first && at.item < story.len() {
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
                if send && at.item < story.len() {
                    slot.to = Some(address(generation + 1));
                    slot.transfer = true;
                    let unread = run.unread.filter(|_| format.scale == 1. && !linked).map(|u| u.advance(story, &slot));
                    self.outgoing.push_back(Transfer {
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
                        target: route.target.clone().ok_or(Error::InvalidPosition)?,
                        mark: design.frames()[k]["overflow"]["fromMark"].as_str().map(Arc::from),
                        width,
                        columns: (format.count, format.gap),
                        dress: dress.clone(),
                        trailing: run.trailing.iter().map(|&n| name(design, n).into()).collect(),
                    });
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
            let short = lacks.filter(|_| generation > 0 && input.obstacles.is_empty());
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
        Ok(())
    }
}

pub(super) fn paginate(
    input: &mut Prepared,
    geometry: &Geometry<'_>,
    stories: &mut [Vec<Item>],
    job: &Job<'_>,
    trials: &mut Trials<'_, '_>,
    mut sizing: Sizing,
) -> Result<Set> {
    let mut pages = vec![];
    let mut spread = false;
    let mut queue = VecDeque::new();
    let mut next = VecDeque::new();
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
        let mut fit =
            PageFit { input, layout: &layout, content: empty(layout.rects.len()), generation, outgoing: &mut next };
        for (k, route) in routes {
            let run = turn.runs.remove(&k).ok_or(Error::InvalidPosition)?;
            let story = &mut stories[run.story];
            fit.layout_story(run, route, &turn, story, trials, job)?;
        }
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
