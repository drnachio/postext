//! Remeasure only a story that can change the fit decision. Do not
//! overwrite its cached, full-size measurement with a rejected trial.
use super::{Content, Format, Item, Job, Prepared};
use crate::{Composer, Measures, Result, Statistics, Styles, layout::reuse::Working};
use serde_json::Value;

/// The story, its measure and the placement have to win the scale
/// search together, including when a later trial divides a word.
struct ScaleTrial {
    scale: f64,
    measure: f64,
    chosen: Vec<Item>,
    next: Option<super::groups::Boxes>,
    natural: f64,
    height: f64,
    turned: Option<f64>,
    mark: Option<super::marks::Mark>,
    title: Option<crate::Paragraph>,
    split: bool,
}

pub(in crate::layout) struct Trials<'a, 'b> {
    pub(super) plan: &'a super::Plan<'a>,
    pub(super) originals: Option<super::pictures::Originals>,
    /// The page as it was read, when it holds more than text, and those that
    /// sent it a story that does.
    pub(super) sheets: Vec<std::sync::Arc<Prepared>>,
    pub(super) routes: &'a mut super::Routes,
    pub(super) outgoing: Vec<super::routes::Delivery>,
    /// The frame that a story goes on in.
    pub(super) facing: Option<super::design::Facing>,
    pub work: &'a mut Working<'b>,
    pub worker: &'a mut Composer,
    pub stats: &'a mut Statistics,
}
impl<'a, 'b> Trials<'a, 'b> {
    pub(in crate::layout) fn new(
        plan: &'a super::Plan<'a>,
        routes: &'a mut super::Routes,
        work: &'a mut Working<'b>,
        worker: &'a mut Composer,
        stats: &'a mut Statistics,
    ) -> Self {
        Self { plan, routes, originals: None, sheets: vec![], outgoing: vec![], facing: None, work, worker, stats }
    }
}
pub(super) fn divides(story: &[Item]) -> bool {
    story.iter().any(|item| match &item.content {
        Content::Inset(frame) => frame.breaks(0..frame.rows(), &parted),
        content => content.words().is_some_and(|p| parted(&p.lines)),
    })
}
/// A line that holds nothing but the head of a word wider than it.
pub(super) fn parted(lines: &[std::sync::Arc<crate::Line>]) -> bool {
    lines.iter().any(|line| line.hyphenated && !line.text.trim().contains(char::is_whitespace))
}
pub(super) fn scales(min: f64) -> Vec<f64> {
    below(1., min)
}
/// The sizes to try under `from`, which was tried before.
pub(super) fn below(from: f64, min: f64) -> Vec<f64> {
    let mut result = Vec::new();
    for k in 1..40 {
        let s = from - f64::from(k) * 0.025;
        if s <= min + 1e-6 {
            break;
        }
        result.push((s * 10000.).round() / 10000.);
    }
    if min < from - 1e-6 {
        result.push((min * 10000.).round() / 10000.)
    }
    result
}
/// The sizes to try for the text of a frame. A trial of a smaller least one
/// starts under the size the text already has.
pub(super) fn text_scales(fit: &Value) -> Vec<f64> {
    below(fit["tried"].as_f64().unwrap_or(1.), fit["minScale"].as_f64().unwrap_or(0.9).clamp(0.1, 1.))
}
pub(super) const BUDGET: usize = 95;
pub(super) fn initial_fit(
    k: usize,
    pictures: &mut super::pictures::Groups,
    fitter: &mut super::pictures::Fitter<'_>,
    stories: &mut [Vec<Item>],
    trial: super::pictures::Trial<'_, '_>,
) -> Result<bool> {
    let super::pictures::Trial { input, sizing, boxes, em, budget, job } = trial;
    if let Some(&s) = pictures.anchored.get(&k)
        && sizing.heights[k] - boxes.rects[k].height > 0.5
    {
        job.cancel.check()?;
        fitter.fit_frame(input, (k, s, super::fit::Cursor::default(), 0.), &mut stories[s], sizing, boxes, false);
    }
    let mut lacks = sizing.short(input, k, boxes);
    if lacks && *budget > 0 {
        job.cancel.check()?;
        let f = &input.plan.template.frames()[k];
        let px = |v: &Value| crate::style::dim(v, input.page.dpi, em, 0.);
        let h = px(&f["height"]);
        if f["pin"] != true && f["height"].is_object() && px(&f["maxHeight"]) > h + 0.5 {
            sizing.grown.insert(k, h.max(px(&f["minHeight"])));
            *boxes = sizing.resolve(input, em);
            *budget -= 1;
            lacks = sizing.short(input, k, boxes);
        }
        if lacks && pictures.request(k, super::pictures::Trial { input, sizing, boxes, em, budget, job })? {
            lacks = sizing.short(input, k, boxes);
        }
    }
    Ok(lacks)
}

type Slot = (Option<usize>, Option<(usize, bool)>);
fn stack_order(input: &Prepared, pictures: bool) -> Option<Vec<Slot>> {
    let template = &input.plan.template;
    let mut order = pictures.then(|| vec![(None, None); template.frames().len()]);
    for step in template.order() {
        let Some(g) = step.group else { continue };
        let group = &template.groups()[g];
        if group["kind"] != "stack" || group["modules"] == true {
            continue;
        }
        let slots = order.get_or_insert_with(|| vec![(None, None); template.frames().len()]);
        for &k in &step.frames {
            slots[k].1 = Some((g, step.frames.len() > 1));
        }
    }
    let mut slots = order?;
    for (s, meta) in input.plan.stories.iter().enumerate() {
        if let Some(k) = template.frame_index(&meta.head) {
            slots[k].0 = Some(s);
        }
    }
    Some(slots)
}
impl Trials<'_, '_> {
    fn try_width(&mut self, story: &[Item], width: f64, job: &Job<'_>) -> Result<Vec<Item>> {
        let mut next = story.to_vec();
        self.remake(&mut next, super::fit::Cursor::default(), width, job)?;
        for item in &mut next {
            job.cancel.check()?;
            if crate::layout::contents::remeasure(item, self.plan, self.worker, width, 0)? {
                self.stats.measured += 1;
                continue;
            }
            if self.retitle(item, width, None)? {
                continue;
            }
            if let Content::Text { paragraph, .. } = &mut item.content
                && let Some(measured) = self.work.measured[item.id.chapter][item.id.index].as_ref()
            {
                *paragraph = measured.reflow(self.worker, &item.style, &Measures::uniform(&width))?;
                self.stats.measured += 1;
            }
        }
        Ok(next)
    }
    // The advance used for a shrink-wrapped frame must be independent
    // of paragraph alignment. Use the original measurement for a single
    // line, or form a wide trial to recover the width before wrapping.
    pub(super) fn intrinsic(
        &mut self,
        input: &mut Prepared,
        stories: &mut [Vec<Item>],
        sizing: &mut super::groups::Sizing,
        job: &Job<'_>,
    ) -> Result<()> {
        use crate::vdt::Object;
        let design = &input.plan.template;
        for (i, f) in design.frames().iter().enumerate() {
            if f["width"] == "auto" && input.formats[i].body.writing == input.page.writing {
                sizing.widths.insert(i, 0.);
            }
        }
        if sizing.widths.is_empty() {
            return Ok(());
        }
        for (s, story) in stories.iter_mut().enumerate() {
            let Some(k) = design.frame_index(&input.plan.stories[s].head) else { continue };
            let Some(width) = sizing.widths.get_mut(&k) else { continue };
            let f = &input.formats[k];
            let room = f.measure;
            let wrap = story.iter().any(|item| item.content.words().is_some_and(|p| p.lines.len() > 1));
            let wider;
            let sample = if wrap {
                wider = self.try_width(story, room * 8., job)?;
                &wider
            } else {
                &*story
            };
            let mut end = 0f64;
            for item in sample {
                for l in item.content.words().iter().flat_map(|p| p.lines.iter()) {
                    if !l.text.is_empty() {
                        end = end.max(l.offset + l.natural)
                    }
                }
                if let Content::Display(d) = &item.content
                    && let Some(obj) = d.object.as_deref()
                {
                    let r = match obj {
                        Object::Comic(c) => c.sheet().frame,
                        Object::Image(v) => v.bounds,
                        Object::Table(t) => t.bounds,
                        Object::Vector { bounds, .. } => *bounds,
                    };
                    end = end.max(if f.body.writing.vertical() { r.bottom() } else { r.right() });
                }
            }
            let pad = f.padding.left + f.padding.right;
            *width = if sample.is_empty() { 0. } else { end + pad + 0.25 };
        }
        // A new measure can change a centred line or a following
        // anchor even when the text still fits on a single line.
        let boxes = sizing.resolve(input, self.plan.styles.body.text.size);
        for (s, story) in stories.iter_mut().enumerate() {
            let Some(k) = design.frame_index(&input.plan.stories[s].head) else { continue };
            if !sizing.widths.contains_key(&k) {
                continue;
            }
            let f = &mut input.formats[k];
            let width = f.body.writing.measure(f.column(boxes.rects[k], 0)).max(1.);
            if (f.measure - width).abs() > 1e-8 {
                *story = self.try_width(story, width, job)?;
                f.measure = width;
                sizing.heights[k] = super::fit::height(story, f, f.scale);
            }
        }
        Ok(())
    }

    pub(super) fn adjust(
        &mut self,
        input: &mut Prepared,
        stories: &mut [Vec<Item>],
        sizing: &mut super::groups::Sizing,
        boxes: &mut super::groups::Boxes,
        job: &Job<'_>,
    ) -> Result<()> {
        let keep = !input.pictures.is_empty()
            && sizing.turn.is_none()
            && !input.plan.template.spread()
            && input.plan.template.pushes().is_empty()
            && input.received.is_empty();
        let mut fitter = super::pictures::Fitter {
            doc: self.plan.doc,
            em: self.plan.styles.body.text.size,
            originals: keep.then(Default::default),
            full: Default::default(),
        };
        let mut pictures = fitter.fit_pictures(input, stories, sizing, boxes, job)?;
        self.exclusions(input, stories, sizing, boxes, job)?;
        let template = &input.plan.template;
        let em = self.plan.styles.body.text.size;
        let mut budget = BUDGET;
        // The fit ladder follows the template rather than source order.
        // Include unoccupied reservations. A short one may release a sibling.
        let routed = sizing.turn.as_ref().is_some_and(|t| t.routed());
        let order = stack_order(input, pictures.active());
        let responsive = template.groups().iter().any(|g| g["kind"] == "grid" || g["modules"] == true);
        // A whole-module turn uses the natural height even for a
        // fixed box. Its transfer decision can change when text shrinks.
        let moving_rows = responsive
            && template.groups().iter().any(|g| g["modules"] == true && g["overflow"]["continueIn"] == "next-page");
        let count = if routed { template.frames().len() } else { order.as_ref().map_or(stories.len(), Vec::len) };
        for n in 0..count {
            let (index, group) = order.as_ref().map_or((Some(n), None), |o| o[n]);
            let index = match &sizing.turn {
                Some(t) => t.story_at(n),
                None => index,
            };
            if sizing.hidden(n) && order.is_some() {
                continue;
            }
            if !routed && index.is_some_and(|s| input.received.contains_key(&s)) {
                continue;
            }
            let k = if routed && index.is_some() {
                if sizing.turn.as_ref().is_some_and(|t| t.linked(n)) {
                    continue;
                }
                n
            } else if let Some(s) = index {
                let chain = template.chain(&input.plan.stories[s].head);
                // One scale applies to a whole linked chain. Never
                // shrink one receiver's contents in isolation.
                let [k] = chain[..] else { continue };
                k
            } else if group.is_some() && boxes.missing(n) > 0. {
                n
            } else {
                continue;
            };
            if boxes.skip(k) {
                continue;
            }
            let owner = index;
            let format = &input.formats[k];
            let f = &template.frames()[k];
            let fit = &f["fit"];
            let mode = format.body.writing;
            let start = sizing.turn.as_ref().map(|t| t.start(k)).unwrap_or_default();
            let top = sizing.turn.as_ref().map_or(0., |t| t.inset(k));
            let mut lacks = initial_fit(
                k,
                &mut pictures,
                &mut fitter,
                stories,
                super::pictures::Trial { input, sizing, boxes, em, budget: &mut budget, job },
            )?;
            if lacks
                && let Some((g, true)) = group
                && budget > 0
                && sizing.redistribute.insert(g)
            {
                *boxes = sizing.resolve(input, em);
                budget -= 1;
                lacks = sizing.short(input, k, boxes);
            }
            let story = owner.map_or(&[][..], |i| stories[i].as_slice());
            let r = boxes.rects[k];
            let capacity = mode.depth(format.column(r, 0));
            let deferred = sizing.turn.is_none()
                && format.count > 1
                && f["overflow"]["continueIn"] == "next-page"
                && !story.is_empty()
                && super::fit::columns::deferred(story, format, capacity);
            if deferred {
                input.formats[k].deferred = true
            }
            let format = &input.formats[k];
            let mut can_continue = !deferred
                && sizing
                    .turn
                    .as_ref()
                    .map_or_else(|| super::fit::off_page(&input.source, f), |t| t.can_send(input, k));
            let parted = sizing.turn.is_some() && super::fit::parted(story, start);
            if can_continue && (parted || lacks && fit["preferContinue"] != false) {
                if let Some(s) = owner {
                    fitter.enlarge(format, (k, start, top), &mut stories[s], sizing);
                }
                if sizing.turn.is_none() || self.send_on(input, k, stories, sizing, boxes, job)? {
                    continue;
                }
                can_continue = false;
                // It stays, so its pictures get smaller before its text.
                if let Some(s) = owner
                    && f["next"].is_null()
                    && !mode.vertical()
                    && template.picture_groups().get(k).is_none_or(Option::is_none)
                {
                    fitter.fit_frame(input, (k, s, start, top), &mut stories[s], sizing, boxes, false);
                    lacks = sizing.short(input, k, boxes);
                }
            }
            // A story that stays has all the room that its pictures can leave.
            if lacks
                && !can_continue
                && mode.vertical()
                && let Some(s) = owner
            {
                let whole = format.limited(r, input.area(), format.scale, sizing.heights[k]) - top;
                let room = super::upright::Room {
                    whole,
                    mark: top,
                    foot: 0.,
                    goes: false,
                    deeper: false,
                    fresh: false,
                    search: false,
                };
                self.stand(&mut stories[s], start, (format, format.measure, format.scale), room, job)?;
                let height = super::fit::tail_height(&stories[s], format, start, format.scale) + top * format.scale;
                if (height - sizing.heights[k]).abs() > 1e-8 {
                    sizing.heights[k] = height;
                    *boxes = sizing.resolve(input, em);
                    lacks = sizing.short(input, k, boxes);
                }
            }
            let story = owner.map_or(&[][..], |i| stories[i].as_slice());
            let shrink = fit["shrinkText"] != false && budget > 0 && self.shrinks(story, start.item);
            if !shrink {
                if lacks && can_continue {
                    pictures.release(input, k, sizing, boxes, em);
                    if let Some(s) = owner {
                        fitter.enlarge(&input.formats[k], (k, start, top), &mut stories[s], sizing);
                    }
                    self.send_on(input, k, stories, sizing, boxes, job)?;
                }
                continue;
            }
            // A frame held to its height can divide a word wider than its lines.
            let held = f["height"].is_object() || f["maxHeight"].is_object();
            let mut whole = !lacks && held && divides(&story[start.item..]);
            if !(lacks || whole) {
                continue;
            }
            let mut candidates = text_scales(fit);
            if candidates.is_empty() {
                if lacks && can_continue {
                    pictures.release(input, k, sizing, boxes, em);
                    if let Some(s) = owner {
                        fitter.enlarge(&input.formats[k], (k, start, top), &mut stories[s], sizing);
                    }
                    self.send_on(input, k, stories, sizing, boxes, job)?;
                }
                continue;
            }
            let mut hi = candidates.len() - 1;
            let mut lo = 0;
            let mut best = None;
            let mut last_resort = None;
            // The largest text that fits, while a smaller one is sought.
            let mut kept = None;
            let mut index = hi;
            let base = sizing.heights[k];
            // Only automatic heights feed grid placement. Stack
            // redistribution and whole-row transfer have additional
            // dependencies on natural content height.
            let refit = group.is_some()
                || sizing.grown.contains_key(&k)
                || responsive && (f["height"] == "auto" || moving_rows || !sizing.redistribute.is_empty());
            loop {
                let scale = candidates[index];
                // For text running across the page's writing direction,
                // the available line length is itself a result of fitting.
                let mut next = None;
                let mut mark = None;
                let turned = if format.turned {
                    mark = sizing.turn.as_ref().and_then(|t| t.head_mark(k)).cloned();
                    let h = self.turned(input, story, start, (format, r, scale), mark.as_ref(), job)?;
                    sizing.heights[k] = base;
                    next = Some(sizing.trial_bounds(input, em, k, Some(h)));
                    Some(h)
                } else {
                    None
                };
                let r = next.as_ref().map_or(r, |layout| layout.rects[k]);
                let measure = format.own_measure(r, scale, true);
                let mark = self.resized(mark, format, measure)?;
                let top = mark.as_ref().map_or(top, |p| p.paragraph.depth);
                // The story can come from a frame of another depth.
                self.facing = Some(format.facing(scale));
                let mut candidate = if start == super::fit::Cursor::default() {
                    self.try_width(story, measure, job)?
                } else {
                    let mut next = story.to_vec();
                    self.reflow(&mut next, start, measure, job)?;
                    next
                };
                self.facing = None;
                let title = format.rewrap_title(measure, self)?;
                let left = format.limited(r, input.area(), scale, base) - top - format.title_change(&title);
                let room = super::upright::Room {
                    whole: left,
                    mark: top,
                    foot: 0.,
                    goes: false,
                    deeper: false,
                    fresh: false,
                    search: false,
                };
                self.stand(&mut candidate, start, (format, measure, scale), room, job)?;
                // The pictures keep the size on the page that they already have.
                if let Some(&(by, _)) = sizing.pictures.get(&k) {
                    let items = &mut candidate[start.item..];
                    super::pictures::reduce(items, self.plan.doc, measure, input.page.mirrored_flow, by);
                }
                if let Some(band) = input.band(k, r, scale) {
                    self.wrap(&band, &mut candidate, start, top, job)?;
                }
                budget -= 1;
                // Scaling changes both the measured story and how far
                // siblings may move. Re-solve only when this can matter.
                let natural = super::fit::tail_height(&candidate, format, start, scale)
                    + top * scale
                    + format.title_change(&title) * scale;
                let height = pictures.chosen(input, k).map_or(natural, |by| {
                    natural - super::pictures::picture_depth(&candidate[start.item..]) * scale * (1. - by)
                });
                sizing.heights[k] = height;
                if refit && height != base {
                    next = Some(sizing.trial_bounds(input, em, k, turned));
                }
                let bounds = next.as_ref().unwrap_or(boxes);
                let fits = bounds.missing(k) <= 0.5
                    && height - mode.depth(bounds.rects[k]) <= 0.5
                    && !sizing.turn.as_ref().is_some_and(|t| t.squeezes(input, k, bounds))
                    && (!whole || !divides(&candidate[start.item..]));
                let split = fits && !whole && divides(&candidate[start.item..]);
                if fits
                    || (best.is_none() && lacks && !whole && (!can_continue || format.turned && sizing.turn.is_some()))
                {
                    let trial = ScaleTrial {
                        scale,
                        measure,
                        chosen: candidate,
                        next,
                        natural,
                        height,
                        turned,
                        mark,
                        title,
                        split,
                    };
                    if !fits && can_continue {
                        last_resort = Some(trial);
                    } else {
                        best = Some(trial);
                    }
                }
                let mut done = !fits && index == hi;
                if fits {
                    hi = index
                } else {
                    lo = index + 1
                }
                done |= lo >= hi || budget == 0;
                // To divide a word is the last resort: a size at which it
                // is whole comes first.
                if done
                    && !whole
                    && budget > 0
                    && let Some(ScaleTrial { scale, split: true, .. }) = best
                {
                    candidates.retain(|&s| s < scale);
                    if !candidates.is_empty() {
                        kept = best.take();
                        whole = true;
                        (lo, hi) = (0, candidates.len() - 1);
                        index = hi;
                        continue;
                    }
                }
                if done {
                    break;
                }
                index = (lo + hi) / 2;
            }
            if best.is_none() && kept.is_none() && lacks && can_continue {
                sizing.heights[k] = base;
                pictures.release(input, k, sizing, boxes, em);
                if let Some(s) = owner {
                    fitter.enlarge(format, (k, start, top), &mut stories[s], sizing);
                }
                // A receiver may be unable to pass even one word on. Keep
                // the smallest trial on that sheet, with its own limits.
                if self.send_on(input, k, stories, sizing, boxes, job)? {
                    continue;
                }
                best = last_resort;
            }
            let smaller = kept.is_some() && best.is_some();
            if let Some(ScaleTrial { scale, measure, chosen, next, natural, height, turned, mark, title, .. }) =
                best.or(kept)
            {
                if let Some(h) = turned {
                    sizing.turned.insert(k, h);
                }
                if let (Some(turn), Some(mark)) = (&mut sizing.turn, mark) {
                    turn.replace_head_mark(k, mark);
                }
                pictures.resized(input, k, natural, super::pictures::picture_depth(&chosen[start.item..]) * scale);
                stories[owner.ok_or(crate::Error::InvalidPosition)?] = chosen;
                sizing.heights[k] = height;
                if let Some(next) = next {
                    *boxes = next;
                } else if !refit && f["height"] == "auto" && height != base {
                    // Independent trials share a capacity, but the winning
                    // height moves bottom-aligned frames and their dependants.
                    *boxes = sizing.resolve(input, em);
                }
                input.formats[k].measure = measure;
                input.formats[k].scale = scale;
                input.formats[k].whole = smaller;
                input.formats[k].apply_title(title);
            } else if !(lacks && can_continue) {
                sizing.heights[k] = base;
            }
        }
        if pictures.place(&mut fitter, input, stories, sizing) && !template.pushes().is_empty() {
            self.exclusions(input, stories, sizing, boxes, job)?;
        }
        self.originals = fitter.originals;
        boxes.drawn = sizing.draw(input, em, boxes);
        Ok(())
    }
    /// Measures the marks under the frames whose stories go on, so that a
    /// frame with a height of its content has room for its own.
    pub(super) fn sends(&mut self, input: &mut Prepared, styles: &Styles) -> Result<()> {
        (0..input.formats.len()).try_for_each(|k| self.send(input, styles, k))
    }
    /// Measures the mark of one frame, which can go on by its own rule or by
    /// that of the story that it receives.
    pub(super) fn send(&mut self, input: &mut Prepared, styles: &Styles, k: usize) -> Result<()> {
        let design = input.plan.template.clone();
        let (f, format) = (&design.frames()[k], &input.formats[k]);
        if f["height"] != "auto" {
            return Ok(());
        }
        let mark = if !f["next"].is_null() {
            self.chained(styles, format, f)?
        } else if format.onward || super::fit::off_page(&input.source, f) {
            self.mark(styles, format, f, false, input.at + 2, None)?
        } else {
            None
        };
        input.formats[k].sends = mark.map_or(0., |mark| mark.paragraph.depth);
        Ok(())
    }
    /// The title of a frame in the lines that it has where the text of a
    /// linked story is set at another size.
    pub(super) fn retitled<'f>(
        &mut self,
        mut format: std::borrow::Cow<'f, Format>,
        measure: f64,
    ) -> Result<std::borrow::Cow<'f, Format>> {
        let title = format.rewrap_title(measure, self)?;
        if title.is_some() {
            format.to_mut().apply_title(title);
        }
        Ok(format)
    }
    /// A mark in the lines of a frame with text of another size.
    pub(super) fn resized(
        &mut self,
        mark: Option<super::marks::Mark>,
        format: &Format,
        measure: f64,
    ) -> Result<Option<super::marks::Mark>> {
        mark.map(|mark| mark.resized(self.worker, format.spread(measure))).transpose()
    }
    /// The mark under a piece that goes on in the next frame of its chain,
    /// when the style of the frame asks for one.
    pub(super) fn chained(
        &mut self,
        styles: &Styles,
        format: &Format,
        frame: &Value,
    ) -> Result<Option<super::marks::Mark>> {
        let list = styles.settings["calloutStyles"].as_array();
        let style = list.and_then(|list| list.iter().find(|it| it["id"] == frame["style"]));
        if style.is_none_or(|style| style["continuesMarkerEnabled"] != true) {
            return Ok(None);
        }
        self.mark(styles, format, &serde_json::json!({"style": frame["style"]}), false, 0, None)
    }
    pub(super) fn mark(
        &mut self,
        styles: &Styles,
        format: &Format,
        frame: &Value,
        incoming: bool,
        page: usize,
        inherited: Option<&str>,
    ) -> Result<Option<super::marks::Mark>> {
        let tag = &format.body.text.language;
        let style = styles.settings["calloutStyles"]
            .as_array()
            .and_then(|list| list.iter().find(|it| it["id"] == frame["style"]));
        let style = style.unwrap_or(&Value::Null);
        let value = &frame["overflow"][if incoming { "fromMark" } else { "mark" }];
        if value == false || (incoming && !value.is_string() && inherited.is_none()) {
            return Ok(None);
        }
        let text = value
            .as_str()
            .or(inherited)
            .or_else(|| style["continuesMarker"].as_str())
            .unwrap_or_else(|| crate::project::continued(&styles.settings, tag).0)
            .trim();
        if text.is_empty() {
            return Ok(None);
        }
        let opts = format.body.onward(style);
        self.stats.measured += 1;
        super::marks::Mark::measure(self.worker, text, incoming, page, opts, format.whole_measure()).map(Some)
    }
}

impl Trials<'_, '_> {
    // Same-measure stories cost no new shaping. At a different width
    // only the remaining text changes. Prefix lines keep their numbers
    // and source and glyph objects in every previously emitted page.
    pub(super) fn reflow(
        &mut self,
        items: &mut [Item],
        cursor: super::fit::Cursor,
        width: f64,
        job: &Job<'_>,
    ) -> Result<()> {
        self.remeasure(items, cursor, width, None, false, job)
    }

    /// Whether the frame that a story goes on in has another writing mode.
    pub(super) fn turns(&self, items: &[Item], from: super::fit::Cursor) -> bool {
        let rest = items.get(from.item..).unwrap_or_default();
        self.facing.is_some_and(|f| rest.iter().any(|item| item.style.writing != f.mode))
    }

    pub(super) fn remeasure(
        &mut self,
        items: &mut [Item],
        cursor: super::fit::Cursor,
        width: f64,
        receiver: Option<&Format>,
        same_width: bool,
        job: &Job<'_>,
    ) -> Result<()> {
        use crate::layout::measure::lists::{Lists, Options};
        use crate::{Error, vdt::Role};
        use std::sync::Arc;
        let mut lists = Lists::default();
        let facing = receiver.map(|frame| frame.body.writing).or(self.facing.map(|f| f.mode));
        let same_width = same_width && !self.turns(items, cursor);
        if !same_width {
            self.remake(items, cursor, width, job)?;
        }
        for i in cursor.item..items.len() {
            job.cancel.check()?;
            let area = items.get(i + 1).is_some_and(Item::written);
            let item = &mut items[i];
            if let Some(mode) = facing.filter(|&mode| mode != item.style.writing) {
                Arc::make_mut(&mut item.style).writing = mode;
            }
            let list = matches!(item.role, Role::ListItem(_));
            if !list {
                lists.active = None;
                lists.parted |= item.written();
                if same_width {
                    continue;
                }
            }
            let cut = if i == cursor.item { cursor.line } else { 0 };
            if crate::layout::contents::remeasure(item, self.plan, self.worker, width, cut)? {
                self.stats.measured += 1;
                continue;
            }
            if cut == 0 && self.retitle(item, width, None)? {
                continue;
            }
            let Content::Text { paragraph, marker, .. } = &mut item.content else { continue };
            let Some(record) = self.work.measured[item.id.chapter][item.id.index].as_deref() else { continue };
            // Only a new list context needs new labels. Reuse the original
            // number column even when the remaining portion has fewer digits.
            let mut placed = None;
            if list && let Some(frame) = receiver {
                let b = self.plan.chapters[item.id.chapter].block(item.id.index).ok_or(Error::InvalidPosition)?;
                let mut style = self.plan.styles.of_in(b, &frame.body);
                let mut_style = Arc::make_mut(&mut style);
                mut_style.span = false;
                mut_style.writing = frame.body.writing;
                if let Some(dir) = frame.direction
                    && b.direction.is_none()
                {
                    mut_style.rtl = dir;
                }
                let options = Options {
                    label: self.plan.exercises.blocks.get(&item.id).and_then(|ex| ex.marker.as_deref()),
                    previous: marker.as_deref(),
                    local: frame.lists(self.plan.styles),
                    area,
                    held: true,
                };
                placed = lists.marker(self.worker, self.plan, item.id, options, mut_style, job)?;
                item.style = style;
            }
            if cut == 0 {
                *paragraph = if (record.width - width).abs() < 1e-8 && *record.style == *item.style {
                    record.paragraph.clone()
                } else {
                    self.stats.measured += 1;
                    record.reflow(self.worker, &item.style, &Measures::uniform(&width))?
                };
                if list && receiver.is_some() {
                    *marker = placed.map(|label| label.place(paragraph));
                }
                continue;
            }
            tail(self.worker, record, &item.style, paragraph, cut, &Measures::uniform(&width))?;
            self.stats.measured += 1;
        }
        Ok(())
    }
}

// Preserve every line and cluster that has already been issued. A new
// measure can be rectangular or vary by line beside an obstacle.
pub(in crate::layout::flow) fn tail(
    worker: &mut Composer,
    record: &crate::layout::Measured,
    base: &crate::ParagraphStyle,
    paragraph: &mut crate::Paragraph,
    cut: usize,
    measures: &Measures<'_>,
) -> Result<()> {
    rest(worker, record, base, paragraph, Cut { line: cut, shorten: false, given: true }, measures)
}

/// Where a paragraph goes on in another measure.
#[derive(Clone, Copy)]
pub(in crate::layout::flow) struct Cut {
    pub line: usize,
    /// The lines after the cut take up a short last one, as those of a whole
    /// paragraph do.
    pub shorten: bool,
    /// They still end where the paragraph says.
    pub given: bool,
}

pub(in crate::layout::flow) fn rest(
    worker: &mut Composer,
    record: &crate::layout::Measured,
    base: &crate::ParagraphStyle,
    paragraph: &mut crate::Paragraph,
    Cut { line: cut, shorten, given }: Cut,
    measures: &Measures<'_>,
) -> Result<()> {
    use crate::Error;
    use std::sync::Arc;
    if record.poem.is_some() {
        // The lines that were not placed are those of the poem at its new
        // measure. A line that turns over at the cut keeps its breaks.
        let next = record.reflow(worker, base, measures)?;
        let kept = |line: &Arc<crate::Line>| next.lines.binary_search_by_key(&line.plain.start, |l| l.plain.start);
        let found = paragraph.lines.iter().enumerate().skip(cut).find_map(|(n, line)| Some((n, kept(line).ok()?)));
        let (whole, from) = found.unwrap_or((paragraph.lines.len(), next.lines.len()));
        let lines: Vec<_> = paragraph.lines[..whole].iter().chain(&next.lines[from..]).cloned().collect();
        paragraph.depth = lines.iter().map(|l| l.height).sum();
        paragraph.lines = lines.into();
        return Ok(());
    }
    let first = paragraph.lines.get(cut).ok_or(Error::InvalidPosition)?;
    let start = first.plain.start;
    // The 1.x exchange always uses word spans after a forced text cut
    // beside a mask, even after the story resumes in an open measure.
    let resumed_wrap = first.resumed_wrap || !measures.indents.is_empty();
    let (mut tail, drop_spans) = record.text.remainder(start)?;
    if !given {
        tail = tail.unpinned();
    }
    let mut style = base.clone();
    // The leading lines are already placed. A runt in the
    // suffix cannot change their tracking or their first indent.
    // Keep the tracking that shortened them (#2677).
    style.first_indent = style.indent;
    style.tighten = style.tighten.filter(|_| shorten);
    style.text.tracking -= paragraph.tightened.unwrap_or(0.) / 1000. * style.text.size;
    let mut rest = worker.again(&tail, record.length, &style, measures)?;
    rest.tightened = rest.tightened.or(paragraph.tightened);
    let mut lines = paragraph.lines[..cut].to_vec();
    for (n, next) in Arc::make_mut(&mut rest.lines).iter_mut().enumerate() {
        let line = Arc::make_mut(next);
        if n == 0 {
            line.source.start = first.source.start;
        }
        line.resumed_wrap = resumed_wrap;
        line.rebase(start, drop_spans)?;
        lines.push(next.clone());
    }
    rest.depth = lines.iter().map(|l| l.height).sum();
    rest.opening = paragraph.opening.clone();
    if let Some(cap) = rest.initial() {
        rest.depth += cap.rise;
    }
    rest.lines = lines.into();
    *paragraph = rest;
    Ok(())
}
