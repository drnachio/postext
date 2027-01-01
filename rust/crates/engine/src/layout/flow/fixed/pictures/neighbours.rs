//! Picture trials at fixed measure for one sheet. A trial changes
//! natural heights. The selected bodies are placed only once.
use super::{Boxes, Fitter, Item, Job, Prepared, Sizing, fit};
use crate::Result;
use std::collections::BTreeMap;

struct Body {
    frame: usize,
    story: usize,
    from: fit::Cursor,
    natural: f64,
    images: f64,
}

#[derive(Default)]
struct Set {
    bodies: Vec<Body>,
    chosen: Option<(usize, f64)>,
}

impl Set {
    fn apply(&self, sizing: &mut Sizing, factor: f64) {
        for b in &self.bodies {
            sizing.heights[b.frame] = b.natural - b.images * (1. - factor);
        }
    }
}

#[derive(Default)]
pub(in crate::layout::flow::fixed) struct Groups {
    sets: BTreeMap<usize, Set>,
    /// Independent automatic frames whose anchors can still move.
    pub(in crate::layout::flow::fixed) anchored: BTreeMap<usize, usize>,
}

impl Groups {
    pub(super) fn include(
        &mut self,
        group: usize,
        frame: usize,
        story: usize,
        from: fit::Cursor,
        natural: f64,
        images: f64,
    ) {
        self.sets.entry(group).or_default().bodies.push(Body { frame, story, from, natural, images });
    }

    pub(in crate::layout::flow::fixed) fn active(&self) -> bool {
        !self.sets.is_empty() || !self.anchored.is_empty()
    }

    fn set(&mut self, input: &Prepared, k: usize) -> Option<&mut Set> {
        if self.sets.is_empty() {
            return None;
        }
        self.sets.get_mut(&input.plan.template.picture_groups()[k]?)
    }

    /// The scale of the pictures of a frame that its group chose.
    pub(in crate::layout::flow::fixed) fn chosen(&self, input: &Prepared, k: usize) -> Option<f64> {
        let set = self.sets.get(&input.plan.template.picture_groups().get(k).copied()??)?;
        set.chosen.map(|(_, scale)| scale).filter(|_| set.bodies.iter().any(|b| b.frame == k))
    }

    /// The text of a frame got another size, and its pictures with it.
    pub(in crate::layout::flow::fixed) fn resized(&mut self, input: &Prepared, k: usize, natural: f64, images: f64) {
        let bodies = self.set(input, k).map(|set| &mut set.bodies);
        if let Some(body) = bodies.into_iter().flatten().find(|b| b.frame == k) {
            (body.natural, body.images) = (natural, images);
        }
    }

    /// The requester controls the limit, including when a peer's
    /// own fit settings would leave its pictures at full size.
    pub(in crate::layout::flow::fixed) fn request(&mut self, k: usize, trial: Trial<'_, '_>) -> Result<bool> {
        let Trial { input, sizing, boxes, em, budget, job } = trial;
        let Some(set) = self.set(input, k) else { return Ok(false) };
        let frame = &input.plan.template.frames()[k];
        let policy = &frame["fit"];
        let min = policy["imageMinScale"].as_f64().unwrap_or(0.8);
        let sends = sizing.turn.as_ref().map_or_else(|| fit::off_page(&input.source, frame), |t| t.can_send(input, k));
        if *budget == 0 || policy["scaleImages"] == false || min >= 1. || sends && policy["preferContinue"] != false {
            return Ok(false);
        }
        let scales = super::super::trials::scales(min);
        let Some(mut hi) = scales.len().checked_sub(1) else { return Ok(false) };
        let mut lo = 0;
        let mut at = hi;
        let mut best = None;
        // Test the minimum first. An insufficient minimum stays in
        // force for the later text and redistribution steps.
        loop {
            job.cancel.check()?;
            set.apply(sizing, scales[at]);
            let resolved = sizing.resolve(input, em);
            *budget -= 1;
            let short = sizing.short(input, k, &resolved);
            if !short || best.is_none() {
                best = Some((scales[at], resolved));
            }
            if short && at == hi {
                break;
            }
            if short {
                lo = at + 1
            } else {
                hi = at
            }
            if lo >= hi || *budget == 0 {
                break;
            }
            at = (lo + hi) / 2;
        }
        if let Some((scale, next)) = best {
            set.apply(sizing, scale);
            set.chosen = Some((k, scale));
            *boxes = next;
        }
        Ok(true)
    }

    /// Continuing a story releases only the reduction requested by
    /// that story. A successful independent request is unaffected.
    pub(in crate::layout::flow::fixed) fn release(
        &mut self,
        input: &Prepared,
        k: usize,
        sizing: &mut Sizing,
        boxes: &mut Boxes,
        em: f64,
    ) {
        if let Some(set) = self.set(input, k)
            && set.chosen.is_some_and(|(by, _)| by == k)
        {
            set.apply(sizing, 1.);
            set.chosen = None;
            *boxes = sizing.resolve(input, em);
        }
    }

    pub(in crate::layout::flow::fixed) fn place(
        self,
        fitter: &mut Fitter<'_>,
        input: &Prepared,
        stories: &mut [Vec<Item>],
        sizing: &mut Sizing,
    ) -> bool {
        let mut moved = false;
        for set in self.sets.into_values() {
            let Some((by, scale)) = set.chosen else { continue };
            for b in set.bodies {
                fitter.place(input, b.frame, b.story, b.from, &mut stories[b.story], scale);
                sizing.pictures.insert(b.frame, (scale, by));
                if let Some(turn) = &mut sizing.turn {
                    turn.clear_extent(b.frame);
                }
                moved = true;
            }
        }
        moved
    }
}

pub(in crate::layout::flow::fixed) struct Trial<'a, 'b> {
    pub input: &'a Prepared,
    pub sizing: &'a mut Sizing,
    pub boxes: &'a mut Boxes,
    pub em: f64,
    pub budget: &'a mut usize,
    pub job: &'a Job<'b>,
}
