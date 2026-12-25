//! A linked story has a single text scale. Retry its own slots only
//! after the final receiver overflows. As in the ordinary fit ladder,
//! try the smallest scale first and bisect toward the largest fit.
use super::{
    super::{
        Format, Prepared, Trials,
        groups::{Boxes, Sizing},
    },
    BoxContent, Content, Cursor, EPS, Item, Job, columns,
};
use crate::Result;
use serde_json::Value;

#[derive(Default)]
pub(super) struct Search {
    steps: Vec<f64>,
    current: usize,
    lo: usize,
    hi: usize,
}
impl Search {
    /// A scale that was found before.
    pub fn found(scale: Option<f64>) -> Self {
        Self { steps: scale.into_iter().collect(), ..Self::default() }
    }
    pub fn scale(&self) -> Option<f64> {
        self.steps.get(self.current).copied()
    }
    pub fn retry(&mut self, story: &[Item], fit: &Value, overflow: f64) -> bool {
        let short = overflow > 0.5;
        if self.steps.is_empty() {
            if !short
                || fit["shrinkText"] == false
                || !story.iter().all(|i| matches!(i.content, Content::Text { .. } | Content::Control(_)))
            {
                return false;
            }
            self.steps = super::super::trials::scales(fit["minScale"].as_f64().unwrap_or(0.9).clamp(0.1, 1.));
            if self.steps.is_empty() {
                return false;
            }
            self.current = self.steps.len() - 1;
            self.hi = self.current;
            return true;
        }
        if self.lo == self.hi || (short && self.current == self.hi) {
            return false;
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

/// The chains whose boxes follow their text: a frame with a height of its
/// content takes what the frames before it left, and the last frame can grow
/// up to its greatest height. Says whether the page has any.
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
            || !(grows || rest.iter().any(|&k| auto(k)))
            || input.received.contains_key(&s)
            || chain.iter().any(|&k| boxes.skip(k))
        {
            continue;
        }
        followed = true;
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
                let format = &input.formats[k];
                let mode = format.body.writing;
                let scale = search.scale().unwrap_or(format.scale);
                let measure = match search.scale() {
                    Some(_) => mode.measure(format.column_at(boxes.rects[k], 0, scale)).max(1.),
                    None => format.measure,
                };
                measured
                    .ensure(&mut story, at, measure, None, |items, from| trials.reflow(items, from, measure, job))?;
                if p > 0 && (auto(k) || sizing.grown.contains_key(&k)) {
                    let height = if at.item < story.len() { super::tail_height(&story, format, at, scale) } else { 0. };
                    if (sizing.heights[k] - height).abs() > 1e-8 {
                        sizing.heights[k] = height;
                        *boxes = sizing.resolve(input, em);
                    }
                }
                let room = mode.depth(format.column_at(boxes.rects[k], 0, scale));
                let mut content = BoxContent::default();
                let settings = &geometry.styles.settings;
                content.place(measured.story(&story), &mut at, format, room, k == last, settings);
                if k == last {
                    lacks = (content.used() - room).max(0.) * scale;
                }
            }
            if lacks > 0.5 && std::mem::take(&mut grows) {
                sizing.grown.insert(last, h.max(px(&f["minHeight"])));
                continue;
            }
            if !search.retry(&story, &f["fit"], lacks) {
                break;
            }
        }
        if let Some(scale) = search.scale() {
            sizing.linked.insert(s, scale);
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
}

impl Window {
    pub fn new(story: &[Item], width: f64, multi: bool, bounded: bool) -> Self {
        Self { width, ready: story.len(), floor: columns::Story::new(story, multi || bounded).floor, multi }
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
