//! Frames whose lines run against those of the page, with a height that
//! follows their text. Their lines run down the box, so the height is the
//! length of the lines. As in 1.x, it is the least one at which the lines,
//! one after the other, fit in the width of the frame.
use super::{Format, Item, Job, Prepared, Trials, fit::Cursor, groups::Sizing, marks::Mark, upright::Room};
use crate::{Rect, Result};
use std::borrow::Cow;

impl Sizing {
    /// Resolve a candidate without assigning its automatic height to the
    /// next trial or a continuation that might keep the original text.
    pub(super) fn trial_bounds(
        &mut self,
        input: &Prepared,
        em: f64,
        k: usize,
        height: Option<f64>,
    ) -> super::groups::Boxes {
        let Some(height) = height else { return self.resolve(input, em) };
        let original = self.turned.insert(k, height);
        let boxes = self.resolve(input, em);
        if let Some(original) = original {
            self.turned.insert(k, original);
        } else {
            self.turned.remove(&k);
        }
        boxes
    }
}

impl Format {
    /// The length of the lines in the rectangle that the frame has now, or
    /// the one that its text was measured at.
    pub(super) fn own_measure(&self, r: Rect, scale: f64, sized: bool) -> f64 {
        if sized || self.turned {
            return self.body.writing.measure(self.column_at(r, 0, scale)).max(1.);
        }
        self.measure
    }
}

impl Trials<'_, '_> {
    /// The height that a turned frame needs for what is left of its story,
    /// under a mark `top` deep. The whole height of the page when even that
    /// is not enough. `r` is the frame at any height.
    pub(super) fn turned(
        &mut self,
        input: &Prepared,
        items: &[Item],
        from: Cursor,
        (format, r, scale): (&Format, Rect, f64),
        mark: Option<&Mark>,
        job: &Job<'_>,
    ) -> Result<f64> {
        if from.item >= items.len() {
            return Ok(0.);
        }
        let mode = format.body.writing;
        let em = self.plan.styles.body.text.size;
        let most = input.area().max(em);
        let mut fits = |height: f64| -> Result<bool> {
            job.cancel.check()?;
            let r = if mode.vertical() { Rect { height, ..r } } else { Rect { width: height, ..r } };
            let measure = format.own_measure(r, scale, true);
            let mut face = self.retitled(Cow::Borrowed(format), measure)?;
            face.to_mut().onward = false;
            let mut items = items.to_vec();
            self.facing = Some(face.facing(scale));
            self.reflow(&mut items, from, measure, job)?;
            let top = self.resized(mark.cloned(), &face, measure)?.map_or(0., |p| p.paragraph.depth);
            // An object in a box counts here with the depth that it has lying,
            // also when no frame is so deep. With the limit of an empty frame
            // every height would do.
            let whole = face.left(r, input.area(), scale) - top;
            let room = Room { whole, mark: top, foot: 0., goes: false, deeper: true, fresh: true, search: true };
            self.stand(&mut items, from, (&face, measure, scale), room, job)?;
            let depth = super::fit::tail_height(&items, &face, from, scale) + top * scale;
            Ok(depth <= mode.depth(r) + 0.5)
        };
        if !fits(most)? {
            return Ok(most);
        }
        let mut lo = em.min(most);
        if fits(lo)? {
            return Ok(lo);
        }
        let mut hi = most;
        // Whole pixels are enough.
        while hi - lo > 1. {
            let middle = (lo + hi) / 2.;
            if fits(middle)? { hi = middle } else { lo = middle }
        }
        Ok(hi)
    }

    /// The same for the first frame of each story of a page.
    pub(super) fn turned_heads(
        &mut self,
        input: &mut Prepared,
        stories: &mut [Vec<Item>],
        sizing: &mut Sizing,
        job: &Job<'_>,
    ) -> Result<()> {
        for (s, story) in stories.iter_mut().enumerate() {
            let Some(k) = input.plan.template.frame_index(&input.plan.stories[s].head) else { continue };
            if !input.formats[k].turned || input.received.contains_key(&s) || story.is_empty() {
                continue;
            }
            let goes = super::fit::goes_on(input, k);
            let deeper = goes && self.deeper(input, k, true, job)?;
            self.turned_head(input, k, (story, Cursor::default()), (goes, deeper), None, sizing, job)?;
        }
        Ok(())
    }

    /// Gives a turned frame its height for the story that begins or goes on in
    /// it, and the story the lines of that height. This comes before the frame
    /// decides whether it sends the story on or sets its text smaller. Returns
    /// the mark at its head in the same lines.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn turned_head(
        &mut self,
        input: &mut Prepared,
        k: usize,
        (story, from): (&mut [Item], Cursor),
        (goes, deeper): (bool, bool),
        top: Option<Mark>,
        sizing: &mut Sizing,
        job: &Job<'_>,
    ) -> Result<Option<Mark>> {
        let em = self.plan.styles.body.text.size;
        let format = input.formats[k].clone();
        let r = sizing.resolve(input, em).rects[k];
        let height = self.turned(input, story, from, (&format, r, format.scale), top.as_ref(), job)?;
        sizing.turned.insert(k, height);
        let r = sizing.resolve(input, em).rects[k];
        let measure = format.own_measure(r, format.scale, true);
        let mut format = self.retitled(Cow::Owned(format), measure)?.into_owned();
        format.measure = measure;
        self.facing = Some(format.facing(format.scale));
        self.reflow(story, from, measure, job)?;
        let top = self.resized(top, &format, measure)?;
        let inset = top.as_ref().map_or(0., |p| p.paragraph.depth);
        let whole = format.left(r, input.area(), format.scale) - inset;
        let room = Room { whole, mark: inset, foot: 0., goes, deeper, fresh: true, search: false };
        self.stand(story, from, (&format, measure, format.scale), room, job)?;
        self.facing = None;
        sizing.heights[k] = super::fit::tail_height(story, &format, from, format.scale) + inset * format.scale;
        input.formats[k] = format;
        Ok(top)
    }
}
