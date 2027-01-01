//! The pages of a composed book as the writer takes them. They are read from
//! the document tree, which describes each page as the painters see it.
mod blocks;
mod comic;
mod frames;
mod lines;
mod marks;
mod objects;
mod place;
mod shapes;
mod slots;
mod source;
use super::{
    CancellationToken, ExportOptions, Layout, Result,
    conditions::{Place, Plan},
    input::*,
    sections::Target,
};
use crate::{
    BlockKind, Color, Equation, GlyphCache, GlyphRun, Page, Point, Rect, Snapshot, Transform,
    tree::value::Value,
    vdt::{self, Object},
};
use blocks::Site;
use slots::Slot;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub(super) fn ink(c: Color) -> String {
    if c.a == 255 { c.hex() } else { format!("{}{:02x}", c.hex(), c.a) }
}

/// The fields of the tree, with their usual values where it has none.
trait Map {
    fn num(&self, key: &str) -> f64;
    fn text(&self, key: &str) -> &str;
    fn yes(&self, key: &str) -> bool;
    fn list(&self, key: &str) -> &[Value];
    /// A box.
    fn area(&self) -> Option<Rect>;
}

impl Map for Value {
    fn num(&self, key: &str) -> f64 {
        self[key].as_f64().unwrap_or(0.)
    }
    fn text(&self, key: &str) -> &str {
        self[key].as_str().unwrap_or_default()
    }
    fn yes(&self, key: &str) -> bool {
        self[key] == true
    }
    fn list(&self, key: &str) -> &[Value] {
        self[key].as_array().map_or(&[], Vec::as_slice)
    }
    fn area(&self) -> Option<Rect> {
        self.is_object().then(|| Rect::new(self.num("x"), self.num("y"), self.num("width"), self.num("height")))
    }
}

impl Layout {
    /// Retain the placements of one immutable Rust composition for IDML.
    pub fn from_snapshot(view: &Snapshot) -> Result<Self> {
        Self::from_snapshot_with(view, &ExportOptions::default(), &CancellationToken::new())
    }

    /// Retain an IDML layout with a cancellable projection and bounded
    /// equation drawing size. File and font data are shared with the input.
    pub fn from_snapshot_with(view: &Snapshot, options: &ExportOptions, cancel: &CancellationToken) -> Result<Self> {
        let mut layout = Self::project(view, options, cancel)?;
        if let Some(settings) = &view.versions
            && let Some(plan) = &mut layout.plan
            && let Some((name, marks)) = plan.classroom(view)
        {
            // A second edition is optional. Its limits or missing assets
            // must not discard the active master. Keep the delivery warning.
            if let Ok(other) = settings.compose(view, &name, cancel)
                && other.exercises().digital.teacher != view.exercises().digital.teacher
                && other.page_count() == view.page_count()
            {
                // Inspect one sheet at a time. Only the changed placements
                // outlive this loop, even when the exercise is on the last page.
                let mut assets = HashMap::new();
                let next = Plan::read(&other);
                let mut scene = Scene::new(&other, cancel, options.max_bytes, &mut assets, next.as_ref());
                let pages = other.pages().map(|p| scene.sheet(p));
                plan.alternatives = super::audience::pair(&mut layout.pages, pages, &marks, cancel)?;
            }
            cancel.check()?;
        }
        Ok(layout)
    }

    fn project(view: &Snapshot, options: &ExportOptions, cancel: &CancellationToken) -> Result<Self> {
        cancel.check()?;
        let mut layout = Self {
            config: view.styles().settings.clone(),
            design: Some(view.styles.clone()),
            binding: view.styles().page.right_binding.then(|| "right".into()),
            fonts: Some(view.fonts().clone()),
            title: match view.document().manifest()["name"].as_str().map(str::trim) {
                Some(name) if !name.is_empty() => name.to_owned(),
                _ => options.metadata.resolve(view)?.title,
            },
            pages: Vec::with_capacity(view.page_count()),
            resources: HashMap::new(),
            plan: Plan::read(view),
        };
        let mut scene = Scene::new(view, cancel, options.max_bytes, &mut layout.resources, layout.plan.as_ref());
        for page in view.pages() {
            cancel.check()?;
            layout.pages.push(scene.sheet(page)?);
        }
        Ok(layout)
    }
}

/// The page that is being read.
struct Scene<'a> {
    view: &'a Snapshot,
    cancel: &'a CancellationToken,
    limit: usize,
    assets: &'a mut HashMap<String, Arc<[u8]>>,
    glyphs: GlyphCache,
    plan: Option<&'a Plan>,
    page: Option<&'a Page>,
    /// The conditions of the block that is read, in a book that has some.
    place: Option<Place>,
}

fn block(v: &Value) -> Block {
    let number = |key: &str| v[key].as_u64().map(|n| n as usize);
    Block {
        id: v.text("id").into(),
        bbox: v["bbox"].area().unwrap_or_default(),
        kind: v.text("type").into(),
        container_id: number("containerId"),
        callout_path: v.list("calloutPath").iter().filter_map(|n| Some(n.as_u64()? as usize)).collect(),
        content_index: number("contentIndex"),
        footnote_note: v["footnoteNote"].as_str().map(Into::into),
        style_id: v["callout"]["styleId"].as_str().map(Into::into),
        hidden: v.yes("hidden"),
    }
}

/// The lines between the columns of a page, each as long as the taller of
/// the two beside it.
fn gutters(page: &Value) -> Vec<(f64, f64, f64)> {
    let columns = page.list("columns");
    let area = |c: &Value| c["bbox"].area().unwrap_or_default();
    let hides = |b: &Value| b["type"] == "heading" && b.yes("hidden");
    // The heading of an opener is painted across the page.
    let top = |c: &Value| {
        let under = c.list("blocks").iter().take_while(|b| hides(b)).map(|b| area(b).bottom());
        under.chain(c["headFloatFoot"].as_f64()).fold(area(c).y, f64::max)
    };
    let foot = |c: &Value| {
        let notes = page.list("footnoteAreas").iter().filter(|a| a["columnIndex"] == c["index"]);
        notes.map(|a| area(a).bottom()).fold(area(c).bottom(), f64::max)
    };
    let nothing = |c: &Value| c.list("blocks").iter().all(hides);
    let any = columns.iter().any(|c| c["kind"] != "span" && !nothing(c));
    let empty = |c: &Value| c["kind"] != "side" && nothing(c);
    let tall = |c: &Value| area(c).height > 0.5;
    let mut bands: Vec<(u64, Vec<&Value>)> = vec![];
    for c in columns.iter().filter(|c| c["kind"] != "span") {
        let band = c["band"].as_u64().unwrap_or(0);
        match bands.iter_mut().find(|b| b.0 == band) {
            Some(b) => b.1.push(c),
            None => bands.push((band, vec![c])),
        }
    }
    let mut out = vec![];
    for (_, mut row) in bands {
        row.sort_by(|a, b| area(a).x.total_cmp(&area(b).x));
        for pair in row.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if !tall(a) && !tall(b) || any && empty(a) && empty(b) {
                continue;
            }
            let own = || [a, b].into_iter().filter(|c| tall(c));
            let from = own().map(top).fold(f64::INFINITY, f64::min);
            let to = own().map(foot).fold(f64::NEG_INFINITY, f64::max);
            out.push(((area(a).right() + area(b).x) / 2., from, to));
        }
    }
    out
}

/// Where a frame puts what stands in it.
fn inner(frame: &Value, flow: Transform) -> Transform {
    let Some(area) = frame["rect"].area() else { return flow };
    let scale = frame["scale"].as_f64().filter(|s| s.is_finite() && *s > 0.).unwrap_or(1.);
    let turn = |r: Rect| {
        let turned = Transform::rotation(frame.num("rotate").to_radians(), r.center());
        let own = Transform::scale_about(r.origin(), scale);
        if frame.num("rotate") % 360. == 0. { own } else { own.then(turned) }
    };
    match frame["unmirrorX"].as_f64() {
        // A frame of a page that is mirrored, but not its words.
        Some(x) => {
            let shown = Rect::new(x - area.right(), area.y, area.width, area.height);
            let moved = Transform::translation(Point::new(shown.x - area.x, 0.));
            moved.then(turn(shown)).then(Transform([-1., 0., 0., 1., x, 0.])).then(flow)
        }
        None => turn(area).then(flow),
    }
}

impl<'a> Scene<'a> {
    fn new(
        view: &'a Snapshot,
        cancel: &'a CancellationToken,
        limit: usize,
        assets: &'a mut HashMap<String, Arc<[u8]>>,
        plan: Option<&'a Plan>,
    ) -> Self {
        Self {
            view,
            cancel,
            limit,
            assets,
            glyphs: GlyphCache::new(view.fonts(), 64 * 1024),
            plan,
            page: None,
            place: None,
        }
    }

    fn page_of(&self, key: &str) -> Option<usize> {
        self.view.reference_location(key).map(|at| at.page)
    }

    fn destination(&self, link: &str) -> Option<Target> {
        match link.strip_prefix('#') {
            Some(key) => self.page_of(key).map(Target::Page),
            None => Some(Target::Url(link.to_owned())),
        }
    }

    fn fragments(&self) -> impl Iterator<Item = &'a crate::Fragment> + use<'a> {
        self.page.into_iter().flat_map(|p| p.fragments.iter())
    }

    /// The picture that a figure of the page shows, and its axes.
    fn drawing(&self, id: &str) -> Option<(&'a vdt::Image, Transform)> {
        self.fragments().find_map(|f| match f.object.as_deref()? {
            Object::Image(image) => (*image.id == *id).then_some((image, f.transform)),
            Object::Table(t) => {
                let own = t.cells.iter().filter_map(|c| c.image.as_deref()).find(|i| *i.id == *id);
                own.map(|image| (image, f.transform))
            }
            _ => None,
        })
    }

    /// The music or the drawing of a figure that has no picture.
    fn artwork_of(&self, id: &str) -> Option<(Rect, &'a str, &'a str, Transform)> {
        self.fragments().filter(|f| f.anchor.as_deref() == Some(id)).find_map(|f| match f.object.as_deref()? {
            Object::Vector { bounds, svg, alt } => Some((*bounds, &**svg, &**alt, f.transform)),
            _ => None,
        })
    }

    /// The drawing of a formula, with its words for those who read it.
    fn equation(&mut self, math: &Value, color: &str) -> Option<Arc<str>> {
        let tex = math.text("tex");
        let near = |run: &GlyphRun, e: &Equation| {
            e.formula.tex() == tex
                && (e.layout.width - math.num("widthPx")).abs() < 0.01
                && (!math["color"].is_null() || ink(run.color) == color)
        };
        let lines = self.fragments().flat_map(|f| f.positioned_lines());
        let (run, equation) = lines
            .flat_map(|l| l.line.runs.iter())
            .filter_map(|r| Some((r, r.equation.as_deref()?)))
            .find(|(r, e)| near(r, e))?;
        let ink = crate::EquationInk { equation, run, transform: Transform::IDENTITY };
        crate::publication::svg::equation_picture(ink, &mut self.glyphs, self.limit).ok().map(Into::into)
    }

    /// Take note of the block whose words come next.
    fn enter(&mut self, block: &Value) {
        let Some(plan) = self.plan else { return };
        let named = block.text("id").strip_prefix("block-").and_then(|s| s.split('-').next()?.parse().ok());
        let chapter = named.or_else(|| self.fragments().next().map(|f| f.block.chapter)).unwrap_or(0);
        self.place = plan.place(chapter, block.num("sourceStart") as usize, block.num("sourceEnd") as usize);
    }

    /// Cut the runs of a text where its conditions change.
    fn mark(&self, lines: &mut [Line]) {
        let (Some(plan), Some(place)) = (self.plan, &self.place) else { return };
        for line in lines {
            for run in &mut line.runs {
                let own = line.map.get(run.text_start.unwrap_or(0)..).unwrap_or_default();
                run.cuts = plan.cuts(place, &run.text, own);
            }
        }
    }

    /// The same, for words that are not in the text of the block.
    fn mark_whole(&self, lines: &mut [Line]) {
        let (Some(plan), Some(place)) = (self.plan, &self.place) else { return };
        for run in lines.iter_mut().flat_map(|l| &mut l.runs) {
            run.cuts = plan.cuts(place, &run.text, &[]);
        }
    }

    fn sheet(&mut self, p: &'a Page) -> Result<Sheet> {
        self.page = Some(p);
        self.place = None;
        let tree = self.view.sheet_tree(p.index).unwrap_or_default();
        let style = self.view.styles();
        let flow = &tree["flow"];
        let vertical = p.writing.vertical();
        let mirrored = !vertical && flow["direction"] == "rtl";
        let map = if vertical {
            let r = &flow["rotation"];
            Transform([0., 1., -1., 0., r.num("originX"), r.num("originY")])
        } else if flow.is_object() {
            Transform([-1., 0., 0., 1., flow["mirror"].num("originX"), 0.])
        } else {
            Transform::IDENTITY
        };
        let area = tree["contentArea"].area();
        let mut s = Sheet {
            index: p.index,
            width: p.bounds.width,
            height: p.bounds.height,
            dpi: style.page.dpi,
            label: Some(p.label.to_string()),
            area: if vertical { area.map(|r| map.bounds(r)) } else { area.filter(|_| flow.is_null()) },
            trim: Some(p.trim),
            die: p.die_cut.clone(),
            background: (p.background.a != 0).then(|| ink(p.background)),
            rtl: mirrored,
            vertical,
            ..Default::default()
        };
        for c in tree.list("columns") {
            s.columns.push(Column {
                bbox: c["bbox"].area().unwrap_or_default(),
                band: c["band"].as_u64().map(|n| n as usize),
                kind: c.text("kind").into(),
                blocks: c.list("blocks").iter().map(block).collect(),
                forced_break: c.list("blocks").last().is_some_and(|b| self.breaks_after(b)),
            });
        }
        s.floats.extend(tree.list("floats").iter().map(block));
        if let Some(composed) = &p.composed {
            s.frames = Some(Self::frames(composed, tree["composed"].list("frames"), flow.is_object()));
        }
        let site = Site { map, vertical, mirrored, clip: None };
        let boards = self.boards(&tree, map);
        // The panels that hold text go under it: those of the page under
        // all, and those of a strip under what floats.
        for board in boards.iter().filter(|b| b.under() && !b.strip) {
            self.panels(&mut s.items, board)?;
        }
        self.columns(&mut s, p, &tree, &site)?;
        for board in boards.iter().filter(|b| b.under() && b.strip) {
            self.panels(&mut s.items, board)?;
        }
        self.floats(&mut s, &tree, &boards, &site)?;
        self.composed(&mut s, p, &tree, &site)?;
        for rule in tree.list("footnoteAreas").iter().map(|a| &a["rule"]).filter(|r| r.is_object()) {
            let (x, y) = (rule.num("x"), rule.num("y"));
            let (x2, color) = (x + rule.num("width"), rule.text("color").into());
            let rule = Rule { x1: x, x2, y1: y, y2: y, color, width_px: rule.num("lineWidthPx"), ..Default::default() };
            s.items.push(Item::Rule(place::rule(map, rule)));
        }
        self.place = None;
        for board in &boards {
            if !board.under() {
                self.panels(&mut s.items, board)?;
            }
            self.letters(&mut s.items, board)?;
        }
        let mut slot = |s: &mut Sheet, role: &'static str| {
            let own = Slot { role, key: format!("p{}:{role}", p.index), ..Default::default() };
            let key = if role == "label" { "lineNumbers" } else { role };
            self.slot(&mut s.items, tree[key].list("blocks"), &own)
        };
        slot(&mut s, "label")?;
        // The elements that every page repeats go to the masters.
        let any = tree["header"].is_object() || tree["footer"].is_object();
        s.start = (any && p.composed.is_none() && flow.is_null()).then_some(s.items.len());
        for role in ["header", "footer"] {
            slot(&mut s, role)?;
            let named = |v: &Value, key: &str| v[key].as_str().map(str::to_owned);
            s.blocks.extend(tree[role].list("blocks").iter().map(|v| Furniture {
                bbox: v["bbox"].area().unwrap_or_default(),
                kind: v.text("kind").into(),
                config_path: named(v, "configPath"),
                element_id: named(v, "elementId"),
            }));
        }
        Ok(s)
    }

    /// A command after this block ends the column.
    fn breaks_after(&self, block: &Value) -> bool {
        let mut parts = block.text("id").split('-').skip(1).map_while(|n| n.parse().ok());
        let (Some(chapter), Some(index)) = (parts.next(), parts.next()) else { return false };
        let Some(chapter) = self.view.chapter(chapter) else { return false };
        for next in chapter.blocks.iter().skip(index + 1) {
            match &next.kind {
                BlockKind::Directive(name) if &**name == "columnbreak" => return true,
                BlockKind::Directive(_) | BlockKind::Begin(_) | BlockKind::End(_) => (),
                _ => return false,
            }
        }
        false
    }

    /// The columns of the text, and the lines between them.
    fn columns(&mut self, s: &mut Sheet, p: &Page, tree: &Value, site: &Site) -> Result<()> {
        let settings = &self.view.styles().settings["layout"]["columnRule"];
        let own = tree.get("columnRule").filter(|r| r.is_object());
        let on = own.map_or(settings["enabled"] == true, |r| r.yes("enabled"));
        if on && tree.list("columns").len() > 1 {
            let color =
                own.map_or_else(|| ink(Color::read(&settings["color"], Color::BLACK)), |r| r.text("color").into());
            let width = own.map_or_else(
                || crate::style::dim(&settings["lineWidth"], self.view.styles().page.dpi, 0., 0.),
                |r| r.num("lineWidthPx"),
            );
            for (x, y1, y2) in gutters(tree) {
                let rule = Rule { x1: x, x2: x, y1, y2, color: color.clone(), width_px: width, ..Default::default() };
                s.items.push(Item::Rule(place::rule(site.map, rule)));
            }
        }
        if tree["openerBand"].is_object() {
            let slot = Slot {
                map: site.map,
                upright: site.vertical,
                role: "opener",
                key: format!("p{}:opener", p.index),
                level: None,
            };
            self.slot(&mut s.items, tree["openerBand"].list("blocks"), &slot)?;
        }
        for column in tree.list("columns") {
            let inside = Site { clip: column["bbox"].area(), ..site.clone() };
            let part = |b: &&Value| !b["tocPart"].is_null() && b["designOverlay"].is_object();
            for block in column.list("blocks").iter().filter(|b| !part(b)) {
                if block["comic"].is_object() {
                    self.strip(&mut s.items, block, &inside);
                } else {
                    self.block(&mut s.items, block, &inside)?;
                }
            }
            for block in column.list("blocks").iter().filter(part) {
                self.block(&mut s.items, block, site)?;
            }
        }
        Ok(())
    }

    /// The figures and the boxes out of the text.
    fn floats(&mut self, s: &mut Sheet, tree: &Value, boards: &[comic::Board<'_, '_>], site: &Site) -> Result<()> {
        let own = Self::framed(boards);
        let frames = tree["composed"].list("frames").iter().flat_map(|f| f.list("blockIds"));
        let framed: HashSet<_> = frames.filter_map(Value::as_str).collect();
        for block in tree.list("floats") {
            let id = block.text("id");
            if framed.contains(id) {
                continue;
            }
            if block["comic"].is_object() {
                self.strip(&mut s.items, block, site);
            } else if let Some(&panel) = own.get(id) {
                let site = Site { map: panel.then(site.map), ..site.clone() };
                self.block(&mut s.items, block, &site)?;
            } else {
                self.block(&mut s.items, block, site)?;
            }
        }
        for note in tree.list("marginNotes") {
            self.block(&mut s.items, note, site)?;
        }
        Ok(())
    }

    /// The frames of a page with a template, by their layers, and what the
    /// template draws under them and over them.
    fn composed(&mut self, s: &mut Sheet, p: &'a Page, tree: &Value, site: &Site) -> Result<()> {
        let Some(composed) = &p.composed else { return Ok(()) };
        let own = &tree["composed"];
        let slot = Slot { role: "design", key: format!("p{}:decoration", p.index), ..Default::default() };
        let drawn = own["decoration"].list("blocks");
        let mut order: Vec<_> = composed.frames.iter().zip(own.list("frames")).enumerate().collect();
        order.sort_by(|a, b| a.1.0.layer.total_cmp(&b.1.0.layer));
        let facing = p.facing_page().and_then(|n| self.view.page(n)).and_then(|p| p.composed.as_ref());
        let shared = composed.frames.iter().chain(facing.iter().flat_map(|c| c.frames.iter()));
        let shared = shared.into_iter().any(|f| f.facing.is_some());
        let blocks: HashMap<_, _> = tree.list("floats").iter().map(|b| (b.text("id"), b)).collect();
        let mut decorated = false;
        for (n, (frame, v)) in order {
            if !decorated && frame.layer >= 0. {
                self.slot(&mut s.items, drawn.iter().filter(|b| !b.yes("over")), &slot)?;
                s.under = shared.then_some(s.items.len());
                decorated = true;
            }
            let from = s.items.len();
            if frame.facing.is_some() {
                self.facing(&mut s.items, p.index, frame)?;
                s.copies.push(from..s.items.len());
                continue;
            }
            let vertical = v["writingMode"].as_str().map_or(site.vertical, |m| m == "vertical-rl");
            let site = Site { map: inner(v, site.map), vertical, ..site.clone() };
            // The words that say where a story goes on close the box of the
            // frame. They are no part of the story, so they stand alone.
            let mut marks = composed.continuation_marks(n).len();
            for id in v.list("blockIds").iter().filter_map(Value::as_str) {
                if let Some(block) = blocks.get(id) {
                    self.block(&mut s.items, block, &site)?;
                }
                let texts = s.items[from..].iter_mut().rev();
                let texts = texts.filter_map(|i| if let Item::Text(t) = i { Some(t) } else { None });
                texts.take(std::mem::take(&mut marks)).for_each(|t| t.role = "mark".into());
            }
            for item in &mut s.items[from..] {
                match item {
                    Item::Text(t) if t.role != "mark" => t.frame = Some(v.text("id").into()),
                    Item::Rect(r) => r.frame = Some(v.text("id").into()),
                    _ => (),
                }
            }
        }
        if !decorated {
            self.slot(&mut s.items, drawn.iter().filter(|b| !b.yes("over")), &slot)?;
            s.under = shared.then_some(s.items.len());
        }
        self.slot(&mut s.items, drawn.iter().filter(|b| b.yes("over")), &slot)
    }
}
