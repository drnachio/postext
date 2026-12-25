//! Step three of the frame fit ladder. The body of a picture scales
//! independently. A caption, its background and a note remain typeset.
use super::{
    Content, Item, Job, Prepared, fit,
    groups::{Boxes, Sizing},
};
use crate::{Document, Result, layout::Display};
mod neighbours;
pub(super) use neighbours::{Groups, Trial};

pub(super) fn picture_depth(story: &[Item]) -> f64 {
    story
        .iter()
        .filter_map(|it| match &it.content {
            Content::Display(d) => d.picture_height(),
            _ => None,
        })
        .sum()
}

/// Make the pictures of a story smaller, from an item on.
pub(super) fn reduce(items: &mut [Item], doc: &Document, measure: f64, mirror: bool, scale: f64) {
    for item in items {
        if let Content::Display(d) = &mut item.content
            && d.picture_height().is_some()
        {
            d.reduce_picture(doc, measure, mirror, scale);
        }
    }
}

fn steps(minimum: f64, images: f64, extra: f64) -> f64 {
    // At fixed measure all immutable text and inter-block gaps have
    // constant depth. Select the rung numerically before moving ink.
    let values = super::trials::scales(minimum);
    let at = values.partition_point(|s| extra - images * (1. - s) > 0.5);
    values.get(at).copied().unwrap_or(minimum)
}

// An isolated sheet plan must start the next edit with full-size
// pictures. Only capture displays that actually changed. The source,
// object, lines, runs and glyphs are shared by these shallow clones.
#[derive(Default)]
pub(super) struct Originals(Vec<(usize, usize, Display)>);
impl Originals {
    pub fn restore(self, stories: &mut [Vec<Item>]) {
        for (story, at, d) in self.0 {
            stories[story][at].content = Content::Display(d);
        }
    }
}

pub(super) struct Fitter<'a> {
    pub doc: &'a Document,
    pub em: f64,
    pub originals: Option<Originals>,
}
impl Fitter<'_> {
    fn place(&mut self, input: &Prepared, k: usize, s: usize, from: fit::Cursor, story: &mut [Item], scale: f64) {
        let format = &input.formats[k];
        for (index, it) in story.iter_mut().enumerate().skip(from.item) {
            if let Content::Display(d) = &mut it.content
                && d.picture_height().is_some()
            {
                if let Some(originals) = &mut self.originals {
                    originals.0.push((s, index, d.clone()));
                }
                d.reduce_picture(self.doc, format.measure, input.page.mirrored_flow, scale);
            }
        }
    }

    pub(super) fn fit_pictures(
        &mut self,
        input: &Prepared,
        stories: &mut [Vec<Item>],
        sizing: &mut Sizing,
        boxes: &mut Boxes,
        job: &Job<'_>,
    ) -> Result<Groups> {
        let mut peers = Groups::default();
        if input.pictures.is_empty() {
            return Ok(peers);
        }
        let template = &input.plan.template;
        let count = if sizing.turn.is_some() { input.formats.len() } else { input.pictures.len() };
        for index in 0..count {
            let (s, k, at, inset) = if let Some(turn) = &sizing.turn {
                let Some(s) = turn.story_at(index) else { continue };
                if turn.linked(index) || input.pictures.binary_search(&s).is_err() {
                    continue;
                }
                (s, index, turn.start(index), turn.inset(index))
            } else {
                let s = input.pictures[index];
                let Some(k) = template.frame_index(&input.plan.stories[s].head) else { continue };
                if input.received.contains_key(&s) {
                    continue;
                }
                (s, k, fit::Cursor::default(), 0.)
            };
            let format = &input.formats[k];
            if boxes.skip(k) || sizing.hidden(k) || format.body.writing.vertical() || format.count != 1 {
                continue;
            }
            let f = &template.frames()[k];
            if f["next"].is_string() {
                continue;
            }
            let natural = sizing.heights[k];
            if let Some(&Some(g)) = template.picture_groups().get(k) {
                let images = picture_depth(&stories[s][at.item..]) * format.scale;
                if images > 0. {
                    peers.include(g, k, s, at, natural, images);
                }
                continue;
            }
            let short = |b: &Boxes| natural - b.rects[k].height;
            if short(boxes) <= 0.5 {
                continue;
            }
            job.cancel.check()?;
            let sends = sizing.turn.as_ref().map_or_else(|| fit::off_page(&input.source, f), |t| t.can_send(input, k));
            self.fit_frame(input, (k, s, at, inset), &mut stories[s], sizing, boxes, sends);
        }
        Ok(peers)
    }

    /// The pictures of one frame, as large as its height allows. `sends` says
    /// that its story can go on to another page.
    pub(super) fn fit_frame(
        &mut self,
        input: &Prepared,
        (k, s, at, inset): (usize, usize, fit::Cursor, f64),
        story: &mut [Item],
        sizing: &mut Sizing,
        boxes: &mut Boxes,
        sends: bool,
    ) {
        let template = &input.plan.template;
        let (f, format, em) = (&template.frames()[k], &input.formats[k], self.em);
        let natural = sizing.heights[k];
        let short = |b: &Boxes| natural - b.rects[k].height;
        let dim = |key: &str| crate::style::dim(&f[key], input.page.dpi, em, 0.);
        let h = dim("height");
        if f["pin"] != true && f["height"].is_object() && dim("maxHeight") > h + 0.5 {
            sizing.grown.insert(k, h.max(dim("minHeight")));
            *boxes = sizing.resolve(input, em);
            if short(boxes) <= 0.5 {
                return;
            }
        }
        let fit = &f["fit"];
        let min = fit["imageMinScale"].as_f64().unwrap_or(0.8);
        if fit["scaleImages"] == false || min >= 1. || sends && fit["preferContinue"] != false {
            return;
        }
        let images = picture_depth(&story[at.item..]);
        if images <= 0. {
            return;
        }
        let scale = steps(min, images, short(boxes));
        self.place(input, k, s, at, story, scale);
        sizing.pictures.insert(k, (scale, k));
        if let Some(turn) = &mut sizing.turn {
            turn.clear_extent(k);
        }
        sizing.heights[k] = fit::tail_height(story, format, at, format.scale) + inset;
        if !template.groups().is_empty() || f["height"] == "auto" || sizing.grown.contains_key(&k) {
            *boxes = sizing.resolve(input, em);
        }
    }
}
