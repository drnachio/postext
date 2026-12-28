//! The Markdown of the text panels of a comic, set in their panels as in the
//! frames of a composed page. A frameless text follows the slants of its
//! cell. A box drawn round the text keeps to straight sides.
use super::{
    BTreeMap, Content, Control, Diagnostic, Geometry, Item, Job, PagePlan, PageSource, Plan, Prepared, Trials, design,
    exclusions::Obstacle, fit, groups::Boxes, remake,
};
use crate::{
    BlockId, Error, Point, Rect, Result,
    comics::{Sheet, Side},
    composed::{Fence, Story, Template},
    layout::{flow::comic, scopes::Palette},
    style::dim,
    vdt::{ComicText, Object},
};
use serde_json::json;
use std::{ops::Range, sync::Arc};

struct Cell {
    /// The page of a spread.
    half: usize,
    name: Arc<str>,
    /// From the edge of the cell to the text.
    edge: f64,
    /// Slanted cells, on the axes of the page.
    outline: Option<Vec<Point>>,
    /// Text in the middle or at the foot: the part of the free room above.
    align: f64,
}

pub(super) struct Cells {
    comic: BlockId,
    list: Vec<Cell>,
    rects: Vec<Rect>,
    /// The half of the spine in each page of a spread.
    gutters: [Option<Rect>; 2],
    /// How much lower the text of each slanted cell stands.
    shifts: Vec<f64>,
    halves: usize,
}

/// `shrink` alone lets the text go down to half its size.
fn shrink(value: Option<&String>) -> Option<f64> {
    let v = value?.trim().to_lowercase();
    match v.as_str() {
        "false" | "no" => return None,
        "" | "true" | "shrink" => return Some(0.5),
        _ => (),
    }
    let (n, part) = v.strip_suffix('%').map_or((v.as_str(), 1.), |n| (n, 0.01));
    Some(n.trim().parse::<f64>().ok().filter(|n| n.is_finite()).map_or(0.5, |n| (n * part).clamp(0.25, 1.)))
}

/// Where a line at this height, or at this distance from the left, crosses
/// a convex outline.
fn crossing(outline: &[Point], at: f64, upright: bool) -> Option<[f64; 2]> {
    let axes = |p: Point| if upright { (p.x, p.y) } else { (p.y, p.x) };
    let mut span = [f64::INFINITY, f64::NEG_INFINITY];
    let mut meet = |v: f64| span = [span[0].min(v), span[1].max(v)];
    for (i, &a) in outline.iter().enumerate() {
        let ((a, u), (b, v)) = (axes(a), axes(outline[(i + 1) % outline.len()]));
        if (a - at) * (b - at) > 0. || a == b {
            if a == at {
                meet(u);
            }
            continue;
        }
        meet(u + (at - a) / (b - a) * (v - u));
    }
    (span[0] <= span[1]).then_some(span)
}

/// The largest box with straight sides in a slanted cell, of the one that
/// keeps its height and the one that keeps its width.
fn inner(outline: &[Point], b: Rect) -> Rect {
    let shared = |upright: bool, [a, z]: [f64; 2], mut span: [f64; 2]| {
        for i in 0..=16 {
            if span[1] <= span[0] {
                break;
            }
            let at = a + 0.001 + (z - a - 0.002) * f64::from(i) / 16.;
            if let Some([lo, hi]) = crossing(outline, at, upright) {
                span = [span[0].max(lo), span[1].min(hi)];
            }
        }
        span
    };
    let (xs, ys) = ([b.x, b.right()], [b.y, b.bottom()]);
    let long = |s: [f64; 2]| s[1] - s[0] > 1.;
    let ax = shared(false, ys, xs);
    let ay = if long(ax) { shared(true, ax, ys) } else { [0.; 2] };
    let by = shared(true, xs, ys);
    let bx = if long(by) { shared(false, by, xs) } else { [0.; 2] };
    let area = |x: [f64; 2], y: [f64; 2]| if long(x) && long(y) { (x[1] - x[0]) * (y[1] - y[0]) } else { 0. };
    let boxed = |x: [f64; 2], y: [f64; 2]| Rect::new(x[0], y[0], x[1] - x[0], y[1] - y[0]);
    match (area(ax, ay), area(bx, by)) {
        (0., 0.) => b,
        (first, second) if first >= second => boxed(ax, ay),
        _ => boxed(bx, by),
    }
}

/// What the outline leaves out of an area, at its left and at its right.
fn slants(outline: &[Point], area: Rect, edge: f64) -> [Vec<Rect>; 2] {
    let mut sides = [vec![], vec![]];
    let mut y = area.y;
    while y < area.bottom() {
        let h = (area.bottom() - y).min(2.);
        let mut room = [f64::NEG_INFINITY, f64::INFINITY];
        for at in [y - edge, y, y + h / 2., y + h, y + h + edge] {
            if let Some([lo, hi]) = crossing(outline, at, false) {
                room = [room[0].max(lo + edge), room[1].min(hi - edge)];
            }
        }
        let [lo, hi] = room;
        if !lo.is_finite() || !hi.is_finite() {
            // Past the foot of the cell there is no room at all.
            sides[0].push(Rect::new(area.x, y, area.width, h));
        } else {
            if lo > area.x + 0.5 {
                sides[0].push(Rect::new(area.x, y, lo.min(area.right()) - area.x, h));
            }
            if hi < area.right() - 0.5 {
                let x = hi.max(area.x);
                sides[1].push(Rect::new(x, y, area.right() - x, h));
            }
        }
        y += 2.;
    }
    sides
}

impl Cells {
    pub(super) fn boxes(&self) -> Boxes {
        Boxes { rects: self.rects.clone(), ..Default::default() }
    }

    pub(super) fn obstacles(&self, page: &crate::PageStyle) -> Vec<Obstacle> {
        let flow = page.page_to_flow(page.trim());
        let mut found = vec![];
        let mut keep = |k: usize, spans: Vec<Rect>| {
            if let Some(area) = spans.iter().copied().reduce(Rect::union) {
                found.push(Obstacle::only(k, area, spans));
            }
        };
        for (k, cell) in self.list.iter().enumerate() {
            if let Some(gutter) = self.gutters[cell.half] {
                keep(k, vec![flow.bounds(gutter)]);
            }
            if let Some(outline) = &cell.outline {
                let by = Point::new(0., -self.shifts[k]);
                let moved: Vec<_> = outline.iter().map(|&p| flow.apply(p) + by).collect();
                slants(&moved, flow.bounds(self.rects[k]), cell.edge).into_iter().for_each(|side| keep(k, side));
            }
        }
        found
    }
}

/// The pages of a comic in reading order, with the drawing of each panel.
fn sheets(plan: &Plan<'_>, id: BlockId, strip: Option<&Sheet>) -> Result<(Vec<Sheet>, usize)> {
    if let Some(sheet) = strip {
        return Ok((vec![sheet.clone()], 0));
    }
    let at = plan.positions.get(&id).copied().unwrap_or(0);
    comic::grids(plan, id, at)
}

impl Prepared {
    /// The text panels of a comic, whose blocks follow it. `strip` has the
    /// grid of a strip, which does not wait for its page.
    pub(in crate::layout) fn comic(
        plan: &Plan<'_>,
        id: BlockId,
        strip: Option<&Sheet>,
        place: (Option<usize>, Palette),
    ) -> Result<Option<Self>> {
        let chapter = &plan.chapters[id.chapter];
        let (fence, script) = chapter.comic_entry(id.index).ok_or(Error::InvalidPosition)?;
        if script.panels.iter().all(|p| p.text.as_ref().is_none_or(Range::is_empty)) {
            return Ok(None);
        }
        let range = chapter.range(id.index).ok_or(Error::InvalidPosition)?;
        // The blocks of each panel, in the order of the script.
        let mut inside = BTreeMap::<usize, Vec<usize>>::new();
        let mut end = id.index + 1;
        while let Some(r) = chapter.range(end).filter(|r| r.start.utf16 < range.end.utf16) {
            let at = r.start.utf16 - range.start.utf16;
            let own = script.panels.iter().position(|p| p.text.as_ref().is_some_and(|t| t.contains(&at)));
            inside.entry(own.ok_or(Error::InvalidPosition)?).or_default().push(end);
            end += 1;
        }
        if inside.is_empty() {
            return Ok(None);
        }
        let (sheets, at) = sheets(plan, id, strip)?;
        let styles = plan.styles;
        let page = &styles.page;
        let inset = dim(
            &styles.settings["comics"]["lettering"]["inset"],
            page.dpi,
            styles.body.text.size,
            1.5 / 25.4 * page.dpi,
        );
        let mut cells = vec![];
        let mut rects = vec![];
        let mut frames = vec![];
        let mut stories = vec![];
        let width = |half: usize, index: usize| -> f64 {
            let sheet: Option<&Sheet> = sheets.get(half);
            sheet.and_then(|s| s.panels.iter().find(|p| p.index == index)).map_or(-1., |p| p.bounds.width)
        };
        let left = |half: usize| sheets[half].side != Some(Side::Right);
        for (half, sheet) in sheets.iter().enumerate() {
            for panel in &sheet.panels {
                let (mine, other) = (width(half, panel.index), width(1 - half, panel.index));
                // Its page is the one with most of the panel.
                if other > mine || other == mine && !left(half) {
                    continue;
                }
                let Some(source) = panel.panel else { continue };
                let Some(blocks) = inside.remove(&source) else { continue };
                let attrs = &script.panels[source].properties.values;
                let style = attrs.get("box").map(|s| s.trim()).filter(|s| {
                    let list = styles.settings["calloutStyles"].as_array();
                    !s.is_empty() && list.is_some_and(|all| all.iter().any(|v| v["id"] == **s))
                });
                let edge = if style.is_some() { 0. } else { panel.border_width + inset };
                let align = match attrs.get("valign").map(|s| s.trim().to_lowercase()).as_deref() {
                    Some("middle") => ("middle", 0.5),
                    Some("bottom") => ("bottom", 1.),
                    _ => ("top", 0.),
                };
                let slanted = panel.needs_polygon();
                let mut b = panel.bounds;
                if slanted && style.is_some() {
                    b = inner(&panel.polygon, b);
                }
                let area = |b: Rect| {
                    let (w, h) = ((b.width - 2. * edge).max(1.), (b.height - 2. * edge).max(1.));
                    Rect::new(b.x + edge, b.y + edge, w, h)
                };
                let mut frame =
                    json!({"name": *panel.name, "width": "fill", "height": "fill", "verticalAlign": align.0});
                if let Some(style) = style {
                    frame["style"] = style.into();
                }
                if let Some(least) = shrink(attrs.get("shrink")) {
                    frame["fit"] = json!({"shrinkText": true, "minScale": least});
                }
                frames.push(frame);
                stories.push(Story { head: panel.name.to_string(), indices: blocks, fence: None, cap_heading: None });
                rects.push(area(b));
                cells.push(Cell {
                    half,
                    name: panel.frame_id.clone(),
                    edge,
                    outline: (slanted && style.is_none()).then(|| panel.polygon.clone()),
                    align: align.1,
                });
            }
        }
        let first = id.index + 1;
        let mut owners = vec![None; end - first];
        for (s, story) in stories.iter().enumerate() {
            for &k in &story.indices {
                owners[k - first] = Some(s);
            }
        }
        let template = Arc::new(Template::bare("comic", frames));
        let formats = template
            .frames()
            .iter()
            .zip(&rects)
            .map(|(f, &r)| design::Format::read(styles, f, None, r, false))
            .collect::<Result<Vec<_>>>()?;
        let gutter = |half: usize| sheets.get(half).and_then(|s| s.gutter(page.height));
        let source = PageSource {
            fence: Fence { range, attrs: Default::default(), sources: Default::default() },
            index: fence,
            blocks: first..end,
            range,
            unclosed: false,
            spread: false,
            slots: Default::default(),
            frames: vec![],
            pieces: vec![],
            scope: Default::default(),
            toc: vec![],
            modules: vec![],
            nested: vec![],
        };
        Ok(Some(Self {
            source,
            modules: None,
            plan: PagePlan { template, stories, loose: vec![] },
            chapter: id.chapter,
            page: page.clone(),
            at,
            formats,
            owners,
            obstacles: vec![],
            pictures: vec![],
            blank_text: BTreeMap::new(),
            received: BTreeMap::new(),
            start: 0,
            colours: None,
            place,
            opening: None,
            onward: None,
            comic: Some(Box::new(Cells {
                comic: id,
                shifts: vec![0.; cells.len()],
                gutters: [gutter(0), gutter(1)],
                halves: sheets.len(),
                list: cells,
                rects,
            })),
        }))
    }

    /// Whether the last block of the text panels of a comic was read.
    pub(in crate::layout) fn ends_comic(&self, index: usize) -> bool {
        self.comic.is_some() && index + 1 == self.source.blocks.end
    }

    /// Set the text in its panels, and hand it to the comic. A panel without
    /// a cell leaves its text to the flow after the comic.
    pub(in crate::layout) fn finish_comic(
        mut self,
        plan: &Plan<'_>,
        list: &mut Vec<Item>,
        diagnostics: &mut Vec<Diagnostic>,
        job: &Job<'_>,
        mut trials: Trials<'_, '_>,
    ) -> Result<()> {
        let first = self.source.blocks.start;
        let mut stories = (0..self.plan.stories.len()).map(|_| vec![]).collect::<Vec<Vec<Item>>>();
        let mut loose = vec![];
        for item in list.drain(self.start..) {
            match item.id.index.checked_sub(first).and_then(|k| self.owners.get(k)).copied().flatten() {
                Some(s) => stories[s].push(item),
                None => loose.push(item),
            }
        }
        for (s, story) in stories.iter().enumerate() {
            let image = |d: &crate::layout::Display| matches!(d.object.as_deref(), Some(Object::Image(_)));
            if story.iter().any(|item| matches!(&item.content, Content::Display(d) if image(d))) {
                self.pictures.push(s);
            }
        }
        let geometry = Geometry {
            start: 0,
            chapters: plan.chapters,
            exercises: Some(plan.exercises),
            rows: super::super::RowOrigin::Frame,
            styles: plan.styles,
            max_pages: plan.max_pages,
            levers: &super::super::stretch::NONE,
            joint: crate::layout::flow::Joint::WHOLE,
            left: None,
        };
        if !stories.iter().flatten().all(remake::supple) {
            // The page to go through again has a fence before its text and
            // another after it.
            let mut page = self.again(self.plan.template.clone(), self.formats.clone());
            page.source.blocks = first - 1..self.source.blocks.end + 1;
            page.owners.insert(0, None);
            trials.sheet = Some(Box::new(page));
        }
        self.settle(&geometry, &stories, job, &mut trials)?;
        let sheet = self.lay(&geometry, &mut stories, diagnostics, job, &mut trials)?;
        let mut cells = self.comic.take().ok_or(Error::InvalidPosition)?;
        let halves = std::mem::take(&mut cells.halves);
        let text: Arc<[_]> = (0..halves)
            .map(|half| {
                let mut frames = vec![];
                let mut fragments = vec![];
                for (cell, frame) in cells.list.iter().zip(sheet.info.frames.iter()).filter(|(c, _)| c.half == half) {
                    let mut frame = frame.clone();
                    let start = fragments.len();
                    for f in &sheet.fragments[frame.fragments.clone()] {
                        let mut f = f.clone();
                        f.parent = f.parent.map(|p| p - frame.fragments.start + start);
                        if let Some(c) = f.callout.as_mut() {
                            let c = Arc::make_mut(c);
                            let at = |n: usize| n - frame.fragments.start + start;
                            c.children = at(c.children.start)..at(c.children.end);
                        }
                        f.column = 0;
                        f.floating = true;
                        fragments.push(f);
                    }
                    frame.fragments = start..fragments.len();
                    frame.columns = 0..0;
                    frame.id = cell.name.clone();
                    frames.push(frame);
                }
                (!frames.is_empty()).then(|| Arc::new(ComicText { frames: frames.into(), fragments: fragments.into() }))
            })
            .collect();
        let owner = list.iter_mut().rev().find(|item| item.id == cells.comic).ok_or(Error::InvalidPosition)?;
        match &mut owner.content {
            Content::Control(Control::Comic { text: slot, .. }) => *slot = Some(text),
            Content::Display(d) => {
                if let Some(Object::Comic(board)) = d.object.as_deref() {
                    d.object = Some(Arc::new(Object::Comic(board.clone().with_text(text[0].clone()))));
                }
            }
            _ => return Err(Error::InvalidPosition),
        }
        list.append(&mut loose);
        Ok(())
    }

    fn lay(
        &mut self,
        geometry: &Geometry<'_>,
        stories: &mut [Vec<Item>],
        diagnostics: &mut Vec<Diagnostic>,
        job: &Job<'_>,
        trials: &mut Trials<'_, '_>,
    ) -> Result<super::Sheet> {
        self.obstacles.clear();
        for (format, &r) in self.formats.iter_mut().zip(&self.comic.as_ref().ok_or(Error::InvalidPosition)?.rects) {
            format.scale = 1.;
            format.measure = format.body.writing.measure(format.column(r, 0)).max(1.);
        }
        let set = fit::place(self, geometry, stories, diagnostics, job, trials)?;
        trials.originals = None;
        set.pages.into_iter().next().ok_or(Error::InvalidPosition)
    }

    /// Text in the middle or at the foot of a slanted cell is as wide as the
    /// cell is where it stands, and where it stands depends on its lines. Its
    /// place is sought by halves. Where no place holds every line inside, the
    /// text takes a box with straight sides.
    fn settle(
        &mut self,
        geometry: &Geometry<'_>,
        stories: &[Vec<Item>],
        job: &Job<'_>,
        trials: &mut Trials<'_, '_>,
    ) -> Result<()> {
        struct Search {
            k: usize,
            low: f64,
            high: f64,
            best: Option<(f64, f64)>,
        }
        let cells = self.comic.as_ref().ok_or(Error::InvalidPosition)?;
        let depth = |k: usize| self.page.writing.depth(cells.rects[k]);
        let mut open: Vec<Search> = (0..cells.list.len())
            .filter(|&k| cells.list[k].outline.is_some() && cells.list[k].align > 0.)
            .map(|k| Search { k, low: 0., high: depth(k), best: None })
            .collect();
        if open.is_empty() {
            return Ok(());
        }
        let flow = self.page.page_to_flow(self.page.trim());
        for round in 0..10 {
            for s in &open {
                let shift = if round == 0 { 0. } else { (s.low + s.high) / 2. };
                self.comic.as_mut().ok_or(Error::InvalidPosition)?.shifts[s.k] = shift;
            }
            let sheet = self.lay(geometry, &mut stories.to_vec(), &mut vec![], job, trials)?;
            let cells = self.comic.as_ref().ok_or(Error::InvalidPosition)?;
            let mut waiting = false;
            for s in &mut open {
                if s.best.is_some_and(|(gap, _)| gap <= 1.) {
                    continue;
                }
                let (cell, frame) = (&cells.list[s.k], &sheet.info.frames[s.k]);
                let column = &sheet.columns[frame.columns.start];
                let room = self.page.writing.depth(column.bounds) - column.used;
                let landed = room.max(0.) * cell.align * frame.scale;
                let shift = cells.shifts[s.k];
                let gap = (landed - shift).abs();
                let outline: Vec<_> = cell.outline.iter().flatten().map(|&p| flow.apply(p)).collect();
                let lines = sheet.fragments[frame.fragments.clone()]
                    .iter()
                    .flat_map(|f| f.lines.iter().map(move |l| ink(l, f.transform.factor(), f.transform.then(flow))));
                if s.best.is_none_or(|(best, _)| gap < best) && inside(lines, &outline, cell.edge) {
                    s.best = Some((gap, shift));
                }
                if round > 0 {
                    if landed > shift { s.low = shift } else { s.high = shift }
                }
                waiting |= s.best.is_none_or(|(gap, _)| gap > 1.);
            }
            if !waiting {
                break;
            }
        }
        let limit = 3. * geometry.styles.body.text.size;
        let cells = self.comic.as_mut().ok_or(Error::InvalidPosition)?;
        for s in open {
            match s.best.filter(|&(gap, _)| gap <= limit) {
                Some((_, shift)) => cells.shifts[s.k] = shift,
                None => {
                    let cell = &mut cells.list[s.k];
                    if let Some(outline) = cell.outline.take() {
                        let b = inner(&outline, crate::comics::polygon_bounds(&outline));
                        let e = cell.edge;
                        cells.rects[s.k] =
                            Rect::new(b.x + e, b.y + e, (b.width - 2. * e).max(1.), (b.height - 2. * e).max(1.));
                    }
                }
            }
        }
        Ok(())
    }
}

/// The words of a line on the axes of the page.
fn ink(l: &crate::PlacedLine, scale: f64, map: crate::Transform) -> Rect {
    let b = map.bounds(l.bounds);
    let (start, width) = (l.line.offset * scale, l.line.natural * scale);
    let x = if map.0[0] < 0. { b.right() - start - width } else { b.x + start };
    Rect::new(x, b.y, width, b.height)
}

/// Whether every line lies in the outline, this far from its edge.
fn inside(mut lines: impl Iterator<Item = Rect>, outline: &[Point], edge: f64) -> bool {
    lines.all(|b| {
        [b.y + 0.5, b.bottom() - 0.5].into_iter().all(|y| {
            crossing(outline, y, false).is_some_and(|[lo, hi]| b.x >= lo + edge - 1. && b.right() <= hi - edge + 1.)
        })
    })
}
