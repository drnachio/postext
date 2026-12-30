//! Resolve pushing frames in page flow coordinates, before turning the
//! receiving frame for paint. A push can depend on its own receiver's
//! rectangle, so the first placement supplies the occupied areas.
pub(in crate::layout) mod contour;
use super::{
    Content, Control, Item, Job, Prepared, Trials,
    fit::{self, Cursor, EPS},
    groups::{Boxes, Sizing},
};
use crate::{Measures, ParagraphStyle, Rect, Result};

pub(super) struct Obstacle {
    owner: usize,
    /// The only frame that keeps off it, if it is not for all.
    only: Option<usize>,
    area: Rect,
    spans: Box<[Rect]>,
}

impl Obstacle {
    /// Parts of the page that the text of one frame keeps off.
    pub fn only(frame: usize, area: Rect, spans: Vec<Rect>) -> Self {
        Self { owner: usize::MAX, only: Some(frame), area, spans: spans.into() }
    }
    fn stops(&self, frame: usize) -> bool {
        self.owner != frame && self.only.is_none_or(|k| k == frame)
    }
}

pub(super) struct Band<'a> {
    obstacles: &'a [Obstacle],
    frame: usize,
    inner: Rect,
    scale: f64,
    mirror: bool,
    width: f64,
}

impl Prepared {
    fn boxes(&self, boxes: &Boxes, sizing: &Sizing, stories: &[Vec<Item>], plan: &super::Plan<'_>) -> Vec<Obstacle> {
        if let Some(cells) = &self.comic {
            return cells.obstacles(&self.page);
        }
        let styles = plan.styles;
        let template = &self.plan.template;
        let mut result = Vec::new();
        if template.pushes().is_empty() {
            return result;
        }
        let flow = self.page.page_to_flow(self.page.trim());
        let text = &styles.body.text;
        let wrap = &styles.settings["layout"]["wrap"];
        let gap = crate::style::dim(&wrap["gap"], self.page.dpi, text.size, text.leading).max(0.);
        let pictures = contour::Pictures {
            doc: plan.doc,
            dpi: self.page.dpi,
            em: text.size,
            gap,
            mirrored: self.page.mirrored_flow,
        };
        let mut heads = vec![];
        for &k in template.pushes() {
            if boxes.skip(k) {
                continue;
            }
            let rect = flow.bounds(boxes.rects[k]);
            let angle = template.frames()[k]["rotate"].as_f64().unwrap_or_default();
            let area = fit::turn(rect, angle).bounds(rect).expand(gap);
            let mut shape = contour::Shape::default();
            if angle == 0. && template.frames()[k]["wrap"] == "contour" && !self.formats[k].body.writing.vertical() {
                let story = if let Some(turn) = &sizing.turn {
                    turn.story_at(k)
                } else {
                    if heads.is_empty() {
                        heads.resize(self.formats.len(), None);
                        for (s, story) in self.plan.stories.iter().enumerate() {
                            if let Some(i) = template.frame_index(&story.head) {
                                heads[i] = Some(s);
                            }
                        }
                    }
                    heads[k]
                };
                if let Some(s) = story {
                    shape = pictures.shape(&stories[s], flow.bounds(self.formats[k].column(boxes.rects[k], 0)));
                }
            }
            result.push(Obstacle { owner: k, only: None, area: shape.area.unwrap_or(area), spans: shape.spans.into() });
        }
        result
    }

    pub(super) fn band(&self, k: usize, rect: Rect, scale: f64) -> Option<Band<'_>> {
        let f = &self.formats[k];
        if self.obstacles.is_empty() || f.body.writing.vertical() != self.page.writing.vertical() {
            return None;
        }
        let flow = self.page.page_to_flow(self.page.trim());
        let outer = flow.bounds(rect);
        if !self.obstacles.iter().any(|o| o.stops(k) && o.area.intersects(outer)) {
            return None;
        }
        let inner = flow.bounds(f.column_at(rect, 0, 1.));
        let width = (inner.width / scale).max(1.);
        Some(Band { obstacles: &self.obstacles, frame: k, inner, scale, mirror: flow.0[0] < 0., width })
    }
}

#[derive(Default)]
struct Rows {
    widths: Vec<f64>,
    indents: Vec<f64>,
}
impl Rows {
    fn measures(&self) -> Measures<'_> {
        Measures { widths: &self.widths, indents: &self.indents, looseness: 0, avoid_hyphens: &[], whole_words: false }
    }
}
impl Band<'_> {
    fn rows(&self, style: &ParagraphStyle, y: f64, cap: usize, first: bool) -> Rows {
        let mut rows = Rows::default();
        let leading = style.text.leading;
        if leading <= 0. {
            return rows;
        }
        let w = self.width;
        for mask in self.obstacles {
            if !mask.stops(self.frame) {
                continue;
            }
            let r = mask.area;
            let left = (r.x - self.inner.x) / self.scale;
            let right = (r.right() - self.inner.x) / self.scale;
            let bottom = (r.bottom() - self.inner.y) / self.scale - y;
            if right <= EPS || left >= w - EPS || bottom <= EPS {
                continue;
            }
            let top = (r.y - self.inner.y) / self.scale - y;
            let from = ((top + EPS) / leading).floor() as usize;
            let end = (((bottom - EPS) / leading).ceil() as usize).min(cap);
            if end <= from {
                continue;
            }
            // Include the first unobstructed line. All following lines
            // inherit that measure. Accumulate simultaneous insets.
            if rows.widths.len() <= end {
                let initial = rows.indents.is_empty();
                rows.widths.resize(end + 1, w);
                rows.indents.resize(end + 1, style.indent);
                if first && initial {
                    rows.indents[0] = style.first_indent;
                }
            }
            let start = left <= w - right;
            let extent = if start { right.min(w) } else { (w - left).min(w) };
            let leading_edge = (start != self.mirror) != (style.rtl && !style.writing.vertical());
            let mut previous = 0.;
            for i in from..end {
                let mut inset = extent;
                if !mask.spans.is_empty() {
                    let top = self.inner.y + (y + i as f64 * leading + EPS) * self.scale;
                    let bottom = self.inner.y + (y + (i + 1) as f64 * leading - EPS) * self.scale;
                    inset = 0.;
                    for span in &mask.spans {
                        if span.y >= bottom || span.bottom() <= top {
                            continue;
                        }
                        let occupied = if start { span.right() - self.inner.x } else { self.inner.right() - span.x };
                        inset = inset.max(occupied / self.scale);
                    }
                    inset = inset.min(w);
                    if inset <= EPS {
                        previous = 0.;
                        continue;
                    }
                    if (inset - previous).abs() < EPS {
                        inset = previous;
                    }
                    previous = inset;
                }
                if leading_edge {
                    rows.indents[i] += inset
                } else {
                    rows.widths[i] = (rows.widths[i] - inset).max(0.01);
                }
            }
        }
        rows
    }
}
impl Trials<'_, '_> {
    pub(super) fn exclusions(
        &mut self,
        input: &mut Prepared,
        stories: &mut [Vec<Item>],
        sizing: &mut Sizing,
        layout: &mut Boxes,
        job: &Job<'_>,
    ) -> Result<()> {
        let carried = !input.obstacles.is_empty();
        input.obstacles = input.boxes(layout, sizing, stories, self.plan);
        if !carried && input.obstacles.is_empty() {
            return Ok(());
        }
        let mut changed = false;
        let count = if sizing.turn.is_some() { input.formats.len() } else { input.plan.stories.len() };
        for n in 0..count {
            let (k, s, at, top) = if let Some(turn) = sizing.turn.as_mut() {
                let k = n;
                if layout.skip(k) {
                    continue;
                }
                let Some(s) = turn.story_at(k) else { continue };
                turn.clear_extent(k);
                (k, s, turn.start(k), turn.inset(k))
            } else {
                let s = n;
                let Some(k) = input.plan.template.frame_index(&input.plan.stories[s].head) else {
                    continue;
                };
                if layout.skip(k) {
                    continue;
                }
                (k, s, input.received.get(&s).map_or_else(Cursor::default, |c| c.cursor), 0.)
            };
            let format = &input.formats[k];
            let story = &mut stories[s];
            if carried {
                self.reflow(story, at, format.measure, job)?;
                let whole = format.left(layout.rects[k], input.area(), format.scale) - top;
                let goes = fit::goes_on(input, k);
                let deeper = goes && self.deeper(input, k, !input.received.contains_key(&s), job)?;
                let room =
                    super::upright::Room { whole, mark: top, foot: 0., goes, deeper, fresh: false, search: false };
                let face = (format, format.measure, format.scale);
                self.stand(story, at, face, room, job)?;
                self.stand_held(story, at, face, (layout.rects[k], room), job)?;
            }
            let Some(band) = input.band(k, layout.rects[k], format.scale) else {
                if !carried {
                    continue;
                }
                sizing.heights[k] = fit::tail_height(story, format, at, format.scale) + top;
                changed = true;
                continue;
            };
            if self.wrap(&band, story, at, top, job)? || carried {
                let height = fit::tail_height(story, format, at, format.scale) + top;
                changed |= (height - sizing.heights[k]).abs() > 1e-8;
                sizing.heights[k] = height;
            }
        }
        if changed {
            *layout = sizing.resolve(input, self.plan.styles.body.text.size)
        }
        Ok(())
    }

    // The slot owns its exclusions. At equal widths the ordinary linked
    // window can keep a sender's variable measures. Restore the original
    // measure before fitting around the new slot. Preserve the issued
    // prefix of a cut child. Its suffix starts at the receiver's top.
    pub(super) fn receive_band(
        &mut self,
        story: &mut [Item],
        at: Cursor,
        restore: Option<f64>,
        band: Option<Band<'_>>,
        top: f64,
        job: &Job<'_>,
    ) -> Result<()> {
        if let Some(width) = restore {
            self.reflow(story, at, width, job)?;
        }
        if let Some(band) = band {
            self.wrap(&band, story, at, top, job)?;
        }
        Ok(())
    }

    pub(super) fn wrap(
        &mut self,
        band: &Band<'_>,
        story: &mut [Item],
        at: Cursor,
        top: f64,
        job: &Job<'_>,
    ) -> Result<bool> {
        let mut y = top;
        let mut after = 0.;
        let mut has_piece = false;
        let mut changed = false;
        for (i, item) in story.iter_mut().enumerate().skip(at.item) {
            job.cancel.check()?;
            if let Content::Control(Control::Skip(px)) = item.content {
                if has_piece || at == Cursor::default() {
                    y += px;
                }
                continue;
            }
            if fit::count(item) == 0 || fit::unseen(item) {
                continue;
            }
            if has_piece {
                y += fit::spacing(after, item.style.before)
            }
            let cut = if i == at.item { at.line } else { 0 };
            if matches!(item.content, Content::Designed(_))
                && let Some(record) = self.work.measured[item.id.chapter][item.id.index].as_deref()
            {
                // The lines of the title go round, and its design does not.
                let rows = band.rows(&item.style, y, record.length.saturating_add(1).min(999_999), true);
                if !rows.widths.is_empty() {
                    changed |= self.retitle(item, band.width, Some(&rows.measures()))?;
                }
            } else if let Content::Text { paragraph, generated: None, .. } = &mut item.content
                && let Some(record) = self.work.measured[item.id.chapter][item.id.index].as_deref()
            {
                let cap = record.length.saturating_add(1).min(999_999);
                let rows = band.rows(&item.style, y, cap, cut == 0);
                if !rows.widths.is_empty() {
                    let m = rows.measures();
                    if cut == 0 {
                        *paragraph = record.reflow(self.worker, &item.style, &m)?;
                    } else {
                        // 1.x cuts the text itself here, and the words after
                        // the cut keep no line.
                        let cut = super::Cut { line: cut, shorten: false, given: false };
                        super::rest(self.worker, record, &item.style, paragraph, cut, &m)?;
                    }
                    // An RTL indent moves the logical leading edge. A mask at
                    // the physical left also moves the native line origin.
                    if item.style.rtl && !item.style.writing.vertical() {
                        use std::sync::Arc;
                        for (l, w) in Arc::make_mut(&mut paragraph.lines)[cut..].iter_mut().zip(rows.widths) {
                            if w < band.width {
                                Arc::make_mut(l).offset += band.width - w;
                            }
                        }
                    }
                    self.stats.measured += 1;
                    changed = true;
                }
            }
            y += fit::depth(item, cut..fit::count(item));
            has_piece = true;
            after = item.style.after;
        }
        Ok(changed)
    }
}
