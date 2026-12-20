//! Step three of the frame fit ladder. The body of a picture scales
//! independently. A caption, its background and a note remain typeset.
use super::{
    Content, Item, Job, Prepared, Trials, fit,
    groups::{Boxes, Sizing},
};
use crate::{
    Document, Point, Result,
    layout::{Display, objects::Frame},
    vdt::Object,
};
use std::sync::Arc;

fn height(d: &Display) -> Option<f64> {
    if matches!(d.frame, Some(Frame::Turn { .. } | Frame::Upright { .. })) {
        return None;
    }
    let Object::Image(img) = d.object.as_deref()? else { return None };
    Some(img.bounds.height)
}

// All unchanged glyphs and clusters stay shared, including the text
// above the picture. Change only the physical origins below it.
fn reduce(doc: &Document, d: &mut Display, measure: f64, mirror: bool, scale: f64) {
    if height(d).is_none() {
        return;
    }
    let Some(Object::Image(img)) = d.object.as_mut().map(Arc::make_mut) else { return };
    let width = if let Some(Frame::Narrow { width, .. }) = d.frame { width } else { measure };
    let align = doc.resource(&img.id).and_then(|r| r.placement(doc, "align").as_str());
    let edge = match align {
        Some("center") => 0.5,
        Some("right" | "end") => 1.,
        _ => 0.,
    };
    let edge = if mirror { 1. - edge } else { edge };
    let old = img.bounds;
    img.bounds.width *= scale;
    img.bounds.x = (width - img.bounds.width) * edge;
    img.bounds.height *= scale;
    let dy = img.bounds.height - old.height;
    d.depth += dy;
    if let Some(bg) = d.caption_background.as_mut()
        && bg.0.y >= old.bottom() - fit::EPS
    {
        Arc::make_mut(bg).0.y += dy;
    }
    for line in Arc::make_mut(&mut d.lines) {
        if line.bounds.y >= old.bottom() - fit::EPS {
            line.bounds = line.bounds.translate(Point::new(0., dy));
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

impl Trials<'_, '_> {
    pub(super) fn fit_pictures(
        &self,
        input: &Prepared,
        stories: &mut [Vec<Item>],
        sizing: &mut Sizing,
        boxes: &mut Boxes,
        job: &Job<'_>,
    ) -> Result<()> {
        if input.pictures.is_empty() {
            return Ok(());
        }
        let template = &input.plan.template;
        let em = self.plan.styles.body.text.size;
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
            let short = |b: &Boxes| natural - b.rects[k].height;
            if short(boxes) <= 0.5 {
                continue;
            }
            job.cancel.check()?;
            let dim = |key: &str| crate::style::dim(&f[key], input.page.dpi, em, 0.);
            let h = dim("height");
            if f["height"].is_object() && dim("maxHeight") > h + 0.5 {
                sizing.grown.insert(k, h.max(dim("minHeight")));
                *boxes = sizing.resolve(input, em);
                if short(boxes) <= 0.5 {
                    continue;
                }
            }
            let fit = &f["fit"];
            let min = fit["imageMinScale"].as_f64().unwrap_or(0.8);
            let sends = sizing.turn.as_ref().map_or_else(|| fit::off_page(&input.source, f), |t| t.can_send(input, k));
            if fit["scaleImages"] == false || min >= 1. || sends && fit["preferContinue"] != false {
                continue;
            }
            let story = &mut stories[s];
            let images = story[at.item..]
                .iter()
                .filter_map(|it| match &it.content {
                    Content::Display(d) => height(d),
                    _ => None,
                })
                .sum::<f64>();
            if images <= 0. {
                continue;
            }
            let scale = steps(min, images, short(boxes));
            for it in &mut story[at.item..] {
                if let Content::Display(d) = &mut it.content {
                    reduce(self.plan.doc, d, format.measure, input.page.mirrored_flow, scale);
                }
            }
            if let Some(turn) = &mut sizing.turn {
                turn.clear_extent(k);
            }
            sizing.heights[k] = fit::tail_height(story, format, at, format.scale) + inset;
            if !template.groups().is_empty() || f["height"] == "auto" || sizing.grown.contains_key(&k) {
                *boxes = sizing.resolve(input, em);
            }
        }
        Ok(())
    }
}
