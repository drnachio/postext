use super::super::{Document, geometry::ItemIndex};
use super::{FramePlace, StoryFlags};
use std::collections::{HashMap, HashSet};

pub(super) fn placements<'a>(doc: &'a Document, index: &ItemIndex<'a>) -> HashMap<&'a str, Vec<FramePlace<'a>>> {
    let hidden_layers: HashSet<_> = doc.design.layers.iter().filter(|l| !l.visible).map(|l| l.id.as_str()).collect();
    let mut out = HashMap::<&'a str, Vec<FramePlace<'a>>>::new();
    for (_, at) in index.iter() {
        let item = at.item;
        if item.text_frame.is_none() && item.text_paths.is_empty() {
            continue;
        }
        let mut hidden = false;
        let mut nonprinting = false;
        let mut layer = None;
        for obj in at.parents.iter().copied().chain(std::iter::once(item)) {
            hidden |= !obj.visible;
            nonprinting |= obj.nonprinting;
            layer = layer.or(obj.layer.as_deref());
        }
        let hidden_layer = layer.is_some_and(|s| hidden_layers.contains(s));
        let geometry = at.placement();
        let page = geometry.as_ref().and_then(|g| g.page);
        let mut add = |id: &'a str, text_path: bool| {
            if !id.is_empty() {
                out.entry(id).or_default().push(FramePlace {
                    item,
                    spread: at.spread,
                    page,
                    page_index: page.map_or(-1, |p| p.index),
                    bounds: geometry.as_ref().map(|g| g.bounds),
                    text_path,
                    hidden,
                    hidden_layer,
                    nonprinting,
                    pasteboard: page.is_none(),
                });
            }
        };
        if let Some(frame) = &item.text_frame {
            add(&frame.story, false)
        }
        for path in &item.text_paths {
            add(&path.story, true)
        }
    }
    out
}
pub(super) fn threaded(frames: Vec<FramePlace<'_>>) -> Vec<FramePlace<'_>> {
    if frames.len() < 2 {
        return frames;
    }
    let mut by_id = HashMap::new();
    for (i, p) in frames.iter().enumerate() {
        if !p.text_path && !p.item.id.is_empty() {
            by_id.entry(p.item.id.as_str()).or_insert(i);
        }
    }
    let mut done = vec![false; frames.len()];
    let mut out = Vec::with_capacity(frames.len());
    let heads = frames.iter().enumerate().filter_map(|(i, f)| {
        let previous = f.item.text_frame.as_ref().and_then(|v| v.previous.as_deref());
        (!f.text_path && !previous.is_some_and(|p| by_id.contains_key(p))).then_some(i)
    });
    // Valid heads first, then broken or cyclic threads and text paths.
    for mut i in heads.chain(0..frames.len()) {
        while !done[i] {
            done[i] = true;
            out.push(frames[i]);
            let Some(next) =
                frames[i].item.text_frame.as_ref().and_then(|v| v.next.as_deref()).and_then(|key| by_id.get(key))
            else {
                break;
            };
            i = *next;
        }
    }
    out
}
impl StoryFlags {
    pub(super) fn classify(frames: &[FramePlace<'_>], endnotes: bool) -> Self {
        let Some(first) = frames.first() else { return Self { unplaced: true, endnotes, ..Default::default() } };
        Self {
            pasteboard: frames.iter().all(|f| f.pasteboard && !f.spread.master),
            hidden_layer: frames.iter().all(|f| f.hidden_layer),
            hidden: frames.iter().all(|f| f.hidden),
            nonprinting: frames.iter().all(|f| f.nonprinting),
            master: first.spread.master,
            text_path: frames.iter().all(|f| f.text_path),
            unplaced: false,
            anchored: false,
            endnotes,
        }
    }
}
