//! A linked story has a single text scale. Retry its own slots only
//! after the final receiver overflows. As in the ordinary fit ladder,
//! try the smallest scale first and bisect toward the largest fit.
use super::{
    super::{
        Format, Prepared, Trials,
        groups::{Boxes, Sizing},
        upright::Room,
    },
    BoxContent, Cursor, EPS, Item, Job, columns,
};
use crate::Result;
use serde_json::Value;

/// The sizes that a linked story was given: its text, and the bodies of its
/// pictures.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::layout::flow::fixed) struct Sizes {
    pub text: Option<f64>,
    pub pictures: Option<f64>,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Step {
    #[default]
    Free,
    Pictures,
    Text,
    /// A size at which one of the frames divides no word.
    Whole(usize),
    /// No size did.
    After(usize),
}

/// Pictures get smaller first, and the text only when that is not enough.
#[derive(Default)]
pub(super) struct Search {
    settled: Sizes,
    step: Step,
    steps: Vec<f64>,
    current: usize,
    lo: usize,
    hi: usize,
}
impl Search {
    /// The sizes that were found before.
    pub fn found(settled: Option<Sizes>) -> Self {
        Self { settled: settled.unwrap_or_default(), ..Self::default() }
    }
    fn tried(&self, step: Step) -> Option<f64> {
        self.steps.get(self.current).copied().filter(|_| self.step == step)
    }
    pub fn scale(&self) -> Option<f64> {
        let own = matches!(self.step, Step::Text | Step::Whole(_));
        self.steps.get(self.current).copied().filter(|_| own).or(self.settled.text)
    }
    pub fn pictures(&self) -> Option<f64> {
        self.tried(Step::Pictures).or(self.settled.pictures)
    }
    pub fn sizes(&self) -> Sizes {
        Sizes { text: self.scale(), pictures: self.pictures() }
    }
    /// Go to another step of the fit, from its smallest size.
    fn start(&mut self, step: Step, least: f64) -> bool {
        self.begin(step, super::super::trials::scales(least.clamp(0.1, 1.)))
    }
    fn begin(&mut self, step: Step, steps: Vec<f64>) -> bool {
        self.settled = self.sizes();
        self.steps = steps;
        self.step = step;
        (self.lo, self.hi) = (0, self.steps.len().saturating_sub(1));
        self.current = self.hi;
        !self.steps.is_empty()
    }
    /// To divide a word is the last resort. Text that fits is set smaller when
    /// that leaves the words of one of its frames whole. `divides` tells
    /// whether a frame divides one, by its place in the chain.
    pub fn undivide(
        &mut self,
        trials: &Trials<'_, '_>,
        story: &[Item],
        (design, chain): (&crate::composed::Template, &[usize]),
        divides: impl Fn(usize) -> bool,
        overflow: f64,
    ) -> bool {
        let last = chain.len() - 1;
        let fails = |p: usize| p == last && overflow > 0.5 || divides(p);
        let from = match self.step {
            Step::Free if self.settled == Sizes::default() => 0,
            Step::Text => last,
            Step::After(p) => p + 1,
            Step::Whole(p) => {
                if fails(p) {
                    if self.current == self.steps.len() - 1 {
                        // The smallest size does not help either.
                        self.steps.clear();
                        self.step = Step::After(p);
                        return true;
                    }
                    self.lo = self.current + 1;
                } else {
                    self.hi = self.current;
                }
                let next = (self.lo + self.hi) / 2;
                if next != self.current {
                    self.current = next;
                    return true;
                }
                p + 1
            }
            _ => return false,
        };
        if overflow > 0.5 {
            return false;
        }
        for (p, &k) in chain.iter().enumerate().skip(from) {
            let f = &design.frames()[k];
            let held = f["height"].is_object() || f["maxHeight"].is_object();
            if held && f["fit"]["shrinkText"] != false && divides(p) && trials.shrinks(story, 0) {
                let now = self.scale().unwrap_or(1.);
                self.start(Step::Whole(p), f["fit"]["minScale"].as_f64().unwrap_or(0.9));
                self.steps.retain(|&s| s < now - 1e-6);
                self.hi = self.steps.len().saturating_sub(1);
                self.current = self.hi;
                if !self.steps.is_empty() {
                    return true;
                }
                self.step = Step::After(p);
            }
        }
        false
    }
    pub fn retry(&mut self, trials: &Trials<'_, '_>, story: &[Item], fit: &Value, overflow: f64) -> bool {
        if matches!(self.step, Step::Whole(_) | Step::After(_)) {
            return false;
        }
        let short = overflow > 0.5;
        let least = |key: &str, usual: f64| fit[key].as_f64().unwrap_or(usual);
        let settled = self.steps.is_empty() || self.lo == self.hi || (short && self.current == self.hi);
        if settled {
            // What was found before is not looked for again.
            let known = self.step == Step::Free && self.settled != Sizes::default();
            if !short || known {
                return false;
            }
            if self.step == Step::Free
                && fit["scaleImages"] != false
                && super::super::pictures::picture_depth(story) > 0.
                && trials.pliable(story)
                && self.start(Step::Pictures, least("imageMinScale", 0.8))
            {
                return true;
            }
            return self.step != Step::Text
                && fit["shrinkText"] != false
                && trials.shrinks(story, 0)
                && self.begin(Step::Text, super::super::trials::text_scales(fit));
        }
        if short {
            self.lo = self.current + 1;
        } else {
            self.hi = self.current;
        }
        let next = (self.lo + self.hi) / 2;
        if next == self.current {
            return false;
        }
        self.current = next;
        true
    }
}

impl Trials<'_, '_> {
    /// Measure the rest of a linked story in one of its frames.
    pub(super) fn resize(
        &mut self,
        items: &mut [Item],
        from: Cursor,
        measure: f64,
        (pictures, mirror): (Option<f64>, bool),
        job: &Job<'_>,
    ) -> Result<()> {
        self.reflow(items, from, measure, job)?;
        if let Some(scale) = pictures {
            let rest = &mut items[from.item + usize::from(from.line > 0)..];
            super::super::pictures::reduce(rest, self.plan.doc, measure, mirror, scale);
        }
        Ok(())
    }
}

/// The chains whose boxes follow their text: a frame with a height of its
/// content takes what the frames before it left, at the size that the text
/// has in the end, and the last frame can grow up to its greatest height.
/// Says whether the page has any.
pub(super) fn follow(
    input: &Prepared,
    geometry: &super::Geometry<'_>,
    stories: &[Vec<Item>],
    sizing: &mut Sizing,
    boxes: &mut Boxes,
    job: &Job<'_>,
    trials: &mut Trials<'_, '_>,
) -> Result<bool> {
    if !input.obstacles.is_empty() {
        return Ok(false);
    }
    let em = geometry.styles.body.text.size;
    let design = &input.plan.template;
    let mut followed = false;
    for (s, story) in stories.iter().enumerate() {
        let chain = design.chain(&input.plan.stories[s].head);
        let [_, rest @ ..] = &chain[..] else { continue };
        let Some(&last) = rest.last() else { continue };
        let f = &design.frames()[last];
        let px = |v: &Value| crate::style::dim(v, input.page.dpi, em, 0.);
        let h = px(&f["height"]);
        let mut grows = f["pin"] != true && f["height"].is_object() && px(&f["maxHeight"]) > h + 0.5;
        let auto = |k: usize| design.frames()[k]["height"] == "auto";
        if story.is_empty()
            || !(grows || chain.iter().any(|&k| auto(k)))
            || input.received.contains_key(&s)
            || chain.iter().any(|&k| boxes.skip(k))
        {
            continue;
        }
        followed = true;
        // A story that can go on to another page does so before its text gets
        // smaller.
        let goes = trials.plan.max_continuations > 0
            && f["fit"]["preferContinue"] != false
            && super::off_page(&input.source, f);
        // The lines of these trials are not those of the page.
        let mut story = story.clone();
        let mut measured = Window::new(&story, input.formats[chain[0]].measure, true, false);
        let mut search = Search::default();
        loop {
            job.cancel.check()?;
            measured.rewind();
            let mut at = Cursor::default();
            let mut lacks = 0.;
            for (p, &k) in chain.iter().enumerate() {
                let mut face = super::opened(&input.formats[k], &story, at, p == 0);
                if let Some(scale) = search.scale() {
                    let measure = face.body.writing.measure(face.column_at(boxes.rects[k], 0, scale));
                    face = trials.retitled(face, measure.max(1.))?;
                }
                let format = &*face;
                if at == Cursor::default() {
                    super::lead(&mut story, format.keeps_lead());
                }
                let mode = format.body.writing;
                let scale = search.scale().unwrap_or(format.scale);
                if format.turned {
                    let height = trials.turned(input, &story, at, (format, boxes.rects[k], scale), None, job)?;
                    sizing.turned.insert(k, height);
                    *boxes = sizing.resolve(input, em);
                }
                let measure = format.own_measure(boxes.rects[k], scale, search.scale().is_some());
                measured.face(mode);
                trials.facing = Some(format.facing(scale));
                measured.ensure(&mut story, at, measure, None, |items, from| {
                    trials.resize(items, from, measure, (search.pictures(), input.page.mirrored_flow), job)
                })?;
                let whole = format.left(boxes.rects[k], input.area(), scale);
                let deeper = k != last && trials.deeper(input, k, false, job)?;
                let fresh = p > 0 || search.scale().is_some();
                let room = Room { whole, mark: 0., foot: 0., goes: k != last, deeper, fresh, search: false };
                trials.stand(&mut story, at, (format, measure, scale), room, job)?;
                // Its text can end past the place of the frame. What stands
                // upright then has the room of its box.
                for held in [false, true] {
                    if held
                        && !trials.stand_held(&mut story, at, (format, measure, scale), (boxes.rects[k], room), job)?
                    {
                        break;
                    }
                    if auto(k) || p > 0 && sizing.grown.contains_key(&k) {
                        let boxed = at.item < story.len() || format.panel.is_some();
                        let height = if boxed { super::tail_height(&story, format, at, scale) } else { 0. };
                        if (sizing.heights[k] - height).abs() > 1e-8 {
                            sizing.heights[k] = height;
                            *boxes = sizing.resolve(input, em);
                        }
                    }
                }
                let room = mode.depth(format.column_at(boxes.rects[k], 0, scale));
                let mut content = BoxContent::default();
                let settings = &geometry.styles.settings;
                let start = at;
                content.place(measured.story(&story), &mut at, format, room, k == last, settings);
                if k != last && at.item < story.len() {
                    let mark = trials.chained(geometry.styles, format, &design.frames()[k])?;
                    let depth = trials.resized(mark, format, measure)?.map_or(0., |mark| mark.paragraph.depth);
                    if depth > 0. && content.used() + depth > room + EPS {
                        at = start;
                        content.place(measured.story(&story), &mut at, format, room - depth, false, settings);
                    }
                }
                if k == last {
                    lacks = (content.used() - room).max(0.) * scale;
                }
            }
            if lacks > 0.5 && std::mem::take(&mut grows) {
                sizing.grown.insert(last, h.max(px(&f["minHeight"])));
                continue;
            }
            if goes || !search.retry(trials, &story, &f["fit"], lacks) {
                break;
            }
        }
        trials.facing = None;
        if search.sizes() != Sizes::default() {
            sizing.linked.insert(s, search.sizes());
        }
    }
    Ok(followed)
}

// A cursor can be well inside a story with thousands of future turns.
// The issued prefix is immutable. Between the cursor and `ready`, all
// paragraphs use `width`. Nothing beyond that point may be placed until
// ensure() extends the window or changes the measure again.
pub(super) struct Window {
    width: f64,
    ready: usize,
    floor: Option<f64>,
    multi: bool,
    mode: Option<crate::WritingMode>,
}

impl Window {
    pub fn new(story: &[Item], width: f64, multi: bool, bounded: bool) -> Self {
        Self { width, ready: story.len(), floor: columns::Story::new(story, multi || bounded).floor, multi, mode: None }
    }
    /// The story goes on in a frame. Its words stand in the writing mode of
    /// that frame.
    pub fn face(&mut self, mode: crate::WritingMode) {
        if self.mode.replace(mode).is_some_and(|old| old != mode) {
            self.rewind();
        }
    }
    pub fn rewind(&mut self) {
        self.width = 0.;
    }
    pub fn story<'a>(&self, story: &'a [Item]) -> columns::Story<'a> {
        columns::Story::with_floor(story, if self.multi { self.floor } else { None })
    }

    pub fn ensure(
        &mut self,
        story: &mut [Item],
        at: Cursor,
        width: f64,
        slot: Option<(&Format, f64)>,
        mut shape: impl FnMut(&mut [Item], Cursor) -> Result<()>,
    ) -> Result<()> {
        if (width - self.width).abs() > 1e-8 {
            self.ready = at.item;
            self.width = width;
        }
        if self.ready >= story.len() {
            return Ok(());
        }
        debug_assert!(at.item <= self.ready);
        let cursor = |i| if i == at.item { at } else { Cursor { item: i, line: 0 } };
        if let Some((format, room)) = slot
            && let Some(mut floor) = self.floor
        {
            // The old number of lines can be wrong in either direction.
            // Count only results of the new measurement. Ignore gaps and
            // use the entire depth before reserving any notices.
            let mut rows = 0usize;
            for i in at.item..story.len() {
                let from = cursor(i);
                if i == self.ready {
                    shape(&mut story[..=i], from)?;
                    self.ready += 1;
                    if story[i].lines() != 0 {
                        let Some(least) = columns::Story::minimum(&story[i..=i]) else {
                            self.floor = None;
                            break;
                        };
                        floor = floor.min(least);
                        self.floor = Some(floor);
                    }
                }
                rows = rows.saturating_add(story[i].lines().saturating_sub(from.line));
                let needed = if format.count > 1 {
                    columns::Story::row_limit(format, room, floor)
                } else {
                    // Both fit and the orphan guard can read beyond the
                    // last placed row, including inside the next child.
                    let fit = ((room.max(0.) + EPS) / floor).ceil() as usize;
                    fit.saturating_add(format.min_lines)
                };
                if rows >= needed {
                    return Ok(());
                }
            }
        }
        if self.ready < story.len() {
            shape(story, cursor(self.ready))?;
            self.ready = story.len();
            self.floor = columns::Story::new(story, self.multi).floor;
        }
        Ok(())
    }
}
