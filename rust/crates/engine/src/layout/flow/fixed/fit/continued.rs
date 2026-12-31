//! Place one generation of stacked frames at a time. A receiver owns a
//! cursor into the original measured story. A sheet owns its rectangles,
//! cuts and marks. The next one never borrows their available height.
mod templates;
use super::super::{
    Format, Trials,
    groups::{Boxes, Sizing},
    upright::{self, Room},
};
use super::Mark;
use super::unread::Unread;
use super::{BoxContent, Cursor, Geometry, Item, Job, Prepared, Set, SheetBuilder, columns, empty, id};
use crate::{Error, Result};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Run {
    story: usize,
    start: Cursor,
    unread: Option<Unread>,
    measured: Option<super::linked::Window>,
    top: Option<Mark>,
    /// The page that sent the story, and the words of the mark that it gives.
    sent: Option<(usize, Option<std::sync::Arc<str>>)>,
    bottom: Option<Mark>,
    /// The room that what stands upright leaves for the mark at the foot.
    foot: f64,
    trailing: Vec<usize>,
}
#[derive(Default)]
pub(in crate::layout::flow::fixed) struct Turn {
    generation: usize,
    terminal: bool,
    runs: BTreeMap<usize, Run>,
    routes: Option<BTreeMap<usize, templates::Route>>,
    pub hidden: BTreeSet<usize>,
    pub leaving: BTreeSet<usize>,
}

impl Turn {
    pub fn first(input: &Prepared, styles: &crate::Styles, repeat: bool) -> Option<Box<Self>> {
        let design = &input.plan.template;
        // An unchanged single slot can reuse the same measured ladder
        // as a stack. Spreads, side patches and title panels need the
        // receiving design and its own reservations on every turn.
        let steady = design.frames().len() == 1
            && design.groups().is_empty()
            && !design.spread()
            && input.formats[0].count == 1
            && input.formats[0].panel.is_none()
            && !input.formats[0].turned
            && !styles.templates().has_variants(design.id());
        if let Some(turn) = templates::first(input, styles, repeat && !steady) {
            return Some(turn);
        }
        if (!steady && design.groups().is_empty()) || !input.received.is_empty() || design.spread() {
            return None;
        }
        let mut active = false;
        for (k, f) in design.frames().iter().enumerate() {
            let Some(rule) = f["overflow"]["continueIn"].as_str() else { continue };
            if rule != "next-page" || input.formats[k].count != 1 {
                return None;
            }
            let stack = design.order().iter().any(|step| {
                step.frames.contains(&k)
                    && step
                        .group
                        .is_some_and(|g| design.groups()[g]["kind"] == "stack" && design.groups()[g]["modules"] != true)
            });
            if !steady && !stack {
                return None;
            }
            active = true;
        }
        if !active {
            return None;
        }
        let mut turn = Self::default();
        for (story, meta) in input.plan.stories.iter().enumerate() {
            let chain = design.chain(&meta.head);
            let [k] = chain[..] else { return None };
            turn.runs.insert(k, Run { story, ..Default::default() });
        }
        Some(Box::new(turn))
    }
    pub(in crate::layout::flow::fixed) fn clear_extent(&mut self, k: usize) {
        if let Some(run) = self.runs.get_mut(&k) {
            run.unread = None;
        }
    }
    pub fn has_story(&self, k: usize) -> bool {
        self.runs.contains_key(&k)
    }
    pub fn start(&self, k: usize) -> Cursor {
        self.runs.get(&k).map_or_else(Cursor::default, |r| r.start)
    }
    pub fn head_mark(&self, k: usize) -> Option<&Mark> {
        self.runs.get(&k)?.top.as_ref()
    }
    pub fn inset(&self, k: usize) -> f64 {
        self.head_mark(k).map_or(0., |p| p.paragraph.depth)
    }
    pub fn replace_head_mark(&mut self, k: usize, mark: Mark) {
        if let Some(run) = self.runs.get_mut(&k) {
            run.top = Some(mark);
        }
    }
    fn keep_foot(&mut self, k: usize, foot: f64) {
        if let Some(run) = self.runs.get_mut(&k) {
            run.foot = foot;
        }
    }
    // Return the siblings that follow the sender in its stack,
    // with addresses in the template's frame array.
    fn following<'a>(&self, input: &'a Prepared, k: usize) -> impl Iterator<Item = usize> + 'a {
        let design = &input.plan.template;
        design
            .order()
            .iter()
            .find_map(|step| {
                if !step.group.is_some_and(|g| design.groups()[g]["kind"] == "stack") {
                    return None;
                }
                let i = step.frames.iter().position(|&i| i == k)?;
                Some(&step.frames[i + 1..])
            })
            .unwrap_or_default()
            .iter()
            .copied()
    }
    pub fn squeezes(&self, input: &Prepared, k: usize, boxes: &Boxes) -> bool {
        !boxes.short.is_empty() && self.can_send(input, k) && self.following(input, k).any(|i| boxes.missing(i) > 0.5)
    }
    fn attached(&self, input: &Prepared, k: usize) -> Vec<usize> {
        let design = &input.plan.template;
        if !self.collapses(input, k) {
            return vec![];
        }
        self.following(input, k)
            .filter(|i| !self.hidden.contains(i))
            .take_while(|i| design.frames()[*i]["pin"] != true && !self.has_story(*i))
            .collect()
    }
    fn change(&mut self, slots: &[usize], release: bool) {
        for &i in slots {
            if release {
                self.hidden.insert(i);
            } else {
                self.hidden.remove(&i);
            }
        }
    }
}

struct Cut<'a> {
    format: &'a Format,
    story: &'a [Item],
    settings: &'a serde_json::Value,
}
impl Cut<'_> {
    fn place(&self, run: &Run, room: f64, allow: bool, mark: Option<&Mark>) -> (BoxContent, Cursor) {
        let mut at = run.start;
        let face = Some((self.format.begins, self.format.bare));
        let mut content = BoxContent { story: Some(run.story), face, ..Default::default() };
        let top = run.top.as_ref().map_or(0., |p| p.paragraph.depth);
        let window = run.measured.as_ref().map_or_else(
            || columns::Story::with_floor(self.story, run.unread.filter(|_| self.format.scale == 1.).map(|u| u.floor)),
            |window| window.story(self.story),
        );
        content.place(window, &mut at, self.format, room - top, !allow, self.settings);
        let mut bottom = None;
        if allow
            && at.item < self.story.len()
            && let Some(m) = mark
        {
            if content.used() + top + m.paragraph.depth > room + super::EPS {
                at = run.start;
                content.place(window, &mut at, self.format, room - top - m.paragraph.depth, false, self.settings);
            }
            bottom = Some(m.clone());
        }
        content.marks(run.top.clone(), bottom, self.format.title_gap());
        (content, at)
    }
    /// Text that fits nowhere, up to the next column break of the author.
    fn past(&self, run: &Run, room: f64, mark: Option<&Mark>) -> (BoxContent, Cursor) {
        let mut at = run.start;
        let face = Some((self.format.begins, self.format.bare));
        let mut content = BoxContent { story: Some(run.story), face, ..Default::default() };
        content.past(columns::Story::new(self.story, false), &mut at, self.format, room, self.settings);
        let bottom = mark.filter(|_| at.item < self.story.len()).cloned();
        content.marks(run.top.clone(), bottom, self.format.title_gap());
        (content, at)
    }
}
fn room(format: &Format, boxes: &Boxes, k: usize) -> f64 {
    format.body.writing.depth(format.column(boxes.rects[k], 0))
}

impl Sizing {
    // At the continuation step the sender yields first. The same
    // declaration may reserve answer lines that must follow its text.
    pub fn forward(
        &mut self,
        input: &Prepared,
        k: usize,
        stories: &[Vec<Item>],
        boxes: &mut Boxes,
        trials: &mut Trials<'_, '_>,
        job: &Job<'_>,
    ) -> Result<bool> {
        let Some(turn) = self.turn.as_ref() else { return Ok(false) };
        let Some(run) = turn.runs.get(&k) else { return Ok(false) };
        let story = &stories[run.story];
        if story.is_empty() {
            return Ok(false);
        }
        let generation = turn.generation;
        let trailing = turn.attached(input, k);
        let styles = trials.plan.styles;
        let em = styles.body.text.size;
        let format = &input.formats[k];
        let mark = trials.leaving_mark(input, k, turn, job)?;
        let cut = Cut { format, story, settings: &styles.settings };
        let passes = trials.passes_on(input, k, (story, turn.start(k)), job)?;
        let turn = self.turn.as_mut().unwrap();
        let came = generation > 0 || turn.arrived(k);
        if !came && format.count == 1 && format.scale == 1. {
            turn.runs.get_mut(&k).unwrap().unread = Unread::measure(story);
        }
        // An earlier member may have moved whole only because it was
        // the sole donor. Re-evaluate those cuts when another joins it.
        let retry = turn.leaving.iter().filter(|i| turn.hidden.contains(i)).copied().collect::<Vec<_>>();
        turn.change(&retry, false);
        turn.leaving.insert(k);
        turn.change(&trailing, true);
        let mut layout = self.resolve(input, em);
        if !retry.is_empty() {
            let turn = self.turn.as_mut().unwrap();
            let mut moved = false;
            for &i in &retry {
                let run = &turn.runs[&i];
                let prior = Cut { story: &stories[run.story], format: &input.formats[i], settings: cut.settings };
                let (_, end) = prior.place(run, room(prior.format, &layout, i), true, run.bottom.as_ref());
                if end == run.start {
                    moved |= turn.hidden.insert(i);
                }
            }
            if moved {
                layout = self.resolve(input, em);
            }
        }
        let test = |flow: &Turn, b: &Boxes| {
            let run = &flow.runs[&k];
            cut.place(run, room(format, b, k), true, mark.as_ref()).1
        };
        let mut at = test(self.turn.as_ref().unwrap(), &layout);
        let mut carry = !trailing.is_empty();
        let mut whole = false;
        if carry && at.item == story.len() {
            self.turn.as_mut().unwrap().change(&trailing, false);
            layout = self.resolve(input, em);
            let turn = self.turn.as_ref().unwrap();
            whole = turn.squeezes(input, k, &layout);
            at = test(turn, &layout);
            carry = whole;
        }
        let turn = self.turn.as_mut().unwrap();
        whole |= turn.start(k) == at;
        // With a compulsory cut the space for the mark is known on
        // the first page too. Try it before sending an empty frame on.
        let reserve = || {
            format.count > 1
                && format.body.writing.vertical()
                && mark.is_some()
                && input.obstacles.is_empty()
                && turn.runs[&k].foot == 0.
                && super::story_break(story, turn.start(k), story.len()).is_some()
                && upright::makes_way(&[format], story, turn.start(k))
        };
        if whole && !passes && (came || reserve()) {
            // A receiver unable to take a legal piece must try the
            // remaining fit options. It must not forward itself forever.
            turn.leaving.remove(&k);
            turn.change(&retry, true);
            turn.change(&trailing, false);
            return Ok(false);
        }
        if whole {
            turn.hidden.insert(k);
            turn.change(&trailing, true);
            carry = true;
            layout = self.resolve(input, em);
        }
        let run = self.turn.as_mut().unwrap().runs.get_mut(&k).unwrap();
        run.bottom = mark;
        if carry {
            run.trailing = trailing;
        }
        *boxes = layout;
        Ok(true)
    }
}

impl Trials<'_, '_> {
    /// The mark under a frame that sends its story on.
    fn leaving_mark(&mut self, input: &Prepared, k: usize, turn: &Turn, job: &Job<'_>) -> Result<Option<Mark>> {
        let page = if turn.routed() { input.at } else { input.at + turn.generation };
        let to = self.aim(input, k, job)?.map_or(page + 2, |named| named + 1);
        self.mark(self.plan.styles, &input.formats[k], &input.plan.template.frames()[k], false, to, None)
    }

    /// Sends the story of a frame on. What stands upright takes all the room
    /// of a frame of columns, so the mark at the foot can leave nothing of the
    /// story here. It then stands again with room for the mark.
    pub(in crate::layout::flow::fixed) fn send_on(
        &mut self,
        input: &Prepared,
        k: usize,
        stories: &mut [Vec<Item>],
        sizing: &mut Sizing,
        boxes: &mut Boxes,
        job: &Job<'_>,
    ) -> Result<bool> {
        if sizing.forward(input, k, stories, boxes, self, job)? {
            return Ok(true);
        }
        let Some(turn) = &sizing.turn else { return Ok(false) };
        let Some(run) = turn.runs.get(&k) else { return Ok(false) };
        let (s, from, top, format) = (run.story, run.start, turn.inset(k), &input.formats[k]);
        if !input.obstacles.is_empty() || !upright::makes_way(&[format], &stories[s], from) {
            return Ok(false);
        }
        let Some(mark) = self.leaving_mark(input, k, turn, job)? else { return Ok(false) };
        let foot = mark.paragraph.depth;
        let whole = format.left(boxes.rects[k], input.area(), format.scale) - top - foot;
        let deeper = self.deeper(input, k, from == Cursor::default(), job)?;
        let room = Room { whole, mark: top, foot, goes: true, deeper, fresh: true, search: false };
        let face = (format, format.measure, format.scale);
        let (before, height) = (stories[s].clone(), sizing.heights[k]);
        self.stand(&mut stories[s], from, face, room, job)?;
        self.stand_held(&mut stories[s], from, face, (boxes.rects[k], room), job)?;
        sizing.heights[k] = super::tail_height(&stories[s], format, from, format.scale) + top * format.scale;
        if let Some(turn) = &mut sizing.turn {
            turn.keep_foot(k, foot);
        }
        if sizing.forward(input, k, stories, boxes, self, job)? {
            return Ok(true);
        }
        (stories[s], sizing.heights[k]) = (before, height);
        if let Some(turn) = &mut sizing.turn {
            turn.keep_foot(k, 0.);
        }
        Ok(false)
    }
}

pub(super) fn paginate(
    input: &mut Prepared,
    geometry: &Geometry<'_>,
    stories: &mut [Vec<Item>],
    diagnostics: &mut Vec<crate::Diagnostic>,
    job: &Job<'_>,
    trials: &mut Trials<'_, '_>,
    mut sizing: Sizing,
) -> Result<Set> {
    if sizing.turn.as_ref().is_some_and(|t| t.routed()) {
        return templates::paginate(input, geometry, stories, diagnostics, job, trials, sizing);
    }
    let mut pages = vec![];
    let design = input.plan.template.clone();
    let em = geometry.styles.body.text.size;
    loop {
        job.cancel.check()?;
        if pages.len() >= geometry.max_pages {
            return Err(Error::Limit("pages"));
        }
        let mut layout = sizing.resolve(input, em);
        trials.stand_heads(input, stories, &mut sizing, &mut layout, job)?;
        trials.adjust(input, stories, &mut sizing, &mut layout, job)?;
        let turn = sizing.turn.take().unwrap();
        let generation = turn.generation;
        let mut next = Turn {
            generation: generation + 1,
            terminal: generation + 1 >= trials.plan.max_continuations,
            ..Default::default()
        };
        if !design.settings()["overflowTemplate"].is_string() {
            next.hidden.extend(0..design.frames().len());
        }
        let mut content = empty(layout.rects.len());
        let mut heights = vec![0.; layout.rects.len()];
        for (k, slot) in content.iter_mut().enumerate() {
            let format = &input.formats[k];
            let capacity = room(format, &layout, k);
            if let Some(run) = turn.runs.get(&k) {
                let story = &stories[run.story];
                let send = turn.leaving.contains(&k);
                let cut = Cut { format, story, settings: &geometry.styles.settings };
                let mut at;
                if send && turn.hidden.contains(&k) {
                    slot.story = Some(run.story);
                    slot.passed = true;
                    at = run.start;
                } else {
                    (*slot, at) = cut.place(run, capacity, send, run.bottom.as_ref());
                }
                if generation > 0 {
                    slot.from = Some(id(input, k, generation - 1));
                }
                // A sibling may have changed the available height after the
                // sender's last trial. Keep its text visible.
                let stuck = at.item < story.len() && at == run.start;
                let short = !send && !turn.terminal && slot.used() > capacity + super::SLACK;
                if generation > 0 && (stuck || short) {
                    let to = input.at + generation + 2;
                    let mark = trials.mark(geometry.styles, format, &design.frames()[k], false, to, None)?;
                    (*slot, at) = cut.past(run, capacity, mark.as_ref());
                    slot.from = Some(id(input, k, generation - 1));
                }
                if at.item < story.len() {
                    slot.to = Some(id(input, k, generation + 1));
                    let top = if at == Cursor::default() {
                        None
                    } else {
                        trials.mark(
                            geometry.styles,
                            format,
                            &design.frames()[k],
                            true,
                            input.at + generation + 1,
                            None,
                        )?
                    };
                    let inset = top.as_ref().map_or(0., |p| p.paragraph.depth);
                    let unread = run.unread.filter(|_| format.scale == 1.).map(|u| u.advance(story, slot));
                    let later = super::opened(format, story, at, true);
                    heights[k] = unread.map_or_else(
                        || super::tail_height(story, &later, at, 1.),
                        |u| u.depth + super::padding(&later),
                    ) + inset;
                    next.runs.insert(k, Run { story: run.story, start: at, top, unread, ..Default::default() });
                    next.hidden.remove(&k);
                    next.change(&run.trailing, false);
                }
            }
            check_overflow(input, &layout, k, slot);
        }
        let sheet = SheetBuilder { input, geometry, placement: &layout, stories, continuation: generation, half: None };
        pages.push(sheet.single(&content));
        if next.runs.is_empty() {
            break;
        }
        for (k, f) in input.formats.iter_mut().enumerate() {
            f.scale = 1.;
            let run = next.runs.get(&k);
            *f = run
                .map_or_else(|| f.face(false, true), |run| super::opened(f, &stories[run.story], run.start, true))
                .into_owned();
        }
        for (&k, run) in &mut next.runs {
            // What stands upright has the room of this frame, and not what
            // the one before it had left.
            let (format, inset) = (&input.formats[k], run.top.as_ref().map_or(0., |p| p.paragraph.depth));
            if !format.body.writing.vertical() {
                continue;
            }
            let room = Room {
                whole: format.across(input.area(), 1.) - inset,
                mark: inset,
                foot: 0.,
                goes: !next.terminal,
                deeper: false,
                fresh: true,
                search: false,
            };
            let story = &mut stories[run.story];
            trials.stand(story, run.start, (format, format.measure, 1.), room, job)?;
            run.unread = None;
            heights[k] = super::tail_height(story, format, run.start, 1.) + inset;
        }
        sizing = Sizing { heights, turn: Some(Box::new(next)), ..Default::default() };
    }
    Ok(Set { spread: false, pages })
}

fn check_overflow(input: &Prepared, layout: &Boxes, k: usize, slot: &mut BoxContent) {
    let format = slot.faced(&input.formats[k]);
    let scale = slot.linked_scale.unwrap_or(format.scale);
    let capacity = format.body.writing.depth(format.column_at(layout.rects[k], 0, scale));
    slot.overflow = ((slot.used() - capacity) * scale).max(layout.missing(k));
}
