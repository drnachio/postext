//! Resolve one placement in physical units. Presentation and page
//! furniture use the same style, even for an occasional foldout.
use crate::{
    Color, PageStyle, ParagraphStyle, Point, Rect, Result, Styles, WritingMode,
    composed::{Areas, Template},
    style::dim,
};
use serde_json::{Value, json};
use std::sync::Arc;

pub(super) fn page_style(styles: &Styles, template: &Template) -> PageStyle {
    let mut result = styles.page.clone();
    let px = |v: &Value, default: f64| dim(v, styles.page.dpi, styles.body.text.size, default);
    let p = &mut result;
    // The leaf of a host whose own page is not one.
    let leaf = &styles.settings["composedViewerLeaf"];
    if leaf.is_object() {
        let m = &leaf["margins"];
        p.width = px(&leaf["width"], p.width);
        p.height = px(&leaf["height"], p.height);
        p.margins.top = px(&m["top"], 0.);
        p.margins.right = px(&m["right"], 0.);
        p.margins.bottom = px(&m["bottom"], 0.);
        p.margins.left = px(&m["left"], 0.);
        p.mirror = m["mirror"] == true;
        p.cut_lines = None;
    }
    let cfg = &template.settings()["page"];
    if !cfg.is_object() {
        return result;
    }
    let (width, height) = cfg["sizePreset"]
        .as_str()
        .and_then(crate::style::trim::preset)
        .map_or((p.width, p.height), |size| size.pixels(p.dpi));
    p.width = px(&cfg["width"], width);
    p.height = px(&cfg["height"], height);
    let m = &cfg["margins"];
    p.mirror = m["mirror"].as_bool().unwrap_or(p.mirror);
    p.margins.top = px(&m["top"], p.margins.top);
    p.margins.right = px(&m["right"], p.margins.right);
    p.margins.bottom = px(&m["bottom"], p.margins.bottom);
    p.margins.left = px(&m["left"], p.margins.left);
    result
}

// The first side in writing order can be the recto in a book whose
// binding and line axes disagree.
pub(super) fn reverse_sides(page: &PageStyle) -> bool {
    (page.mirrored_flow || page.writing == WritingMode::VerticalRl) != page.right_binding
}

pub(super) const SPINE_EPS: f64 = 0.5;

fn keep_off(at: &mut f64, size: &mut f64, spine: f64, gutter: f64) {
    let lo = spine - gutter / 2.;
    let hi = spine + gutter / 2.;
    let end = *at + *size;
    if end <= lo + SPINE_EPS || *at >= hi - SPINE_EPS {
        return;
    }
    if *at + *size / 2. <= spine + SPINE_EPS {
        if end > hi {
            *size = (lo - *at).max(0.);
        } else {
            *at = lo - *size;
        }
    } else {
        if *at < lo {
            *size = (end - hi).max(0.)
        }
        *at = hi;
    }
}

/// Frames that the band at the spine moved, before and after.
pub(super) type Spine = std::cell::RefCell<std::collections::BTreeMap<usize, [Rect; 2]>>;

pub(super) fn boxes(
    style: &PageStyle,
    template: &Template,
    at: usize,
    em: f64,
    sizing: &super::groups::Sizing,
) -> super::groups::Boxes {
    boxes_with(style, template, at, em, sizing, None)
}

// Template widths, heights, offsets and anchors all use page flow.
pub(super) fn boxes_with(
    style: &PageStyle,
    template: &Template,
    at: usize,
    em: f64,
    sizing: &super::groups::Sizing,
    spine: Option<&Spine>,
) -> super::groups::Boxes {
    let axes = style.page_to_flow(style.trim());
    let mut page = axes.bounds(style.trim());
    let mut bleed = axes.bounds(style.bleed());
    let first = usize::from(template.spread() && reverse_sides(style));
    let mut content = axes.bounds(style.content_area(at + first));
    if template.spread() {
        let across = if style.writing.vertical() { Point::new(0., style.width) } else { Point::new(style.width, 0.) };
        content = content.union(axes.bounds(style.content_area(at + 1 - first)).translate(across));
        page.width += across.x;
        page.height += across.y;
        bleed.width += across.x;
        bleed.height += across.y;
    }
    let area = match template.settings()["area"].as_str() {
        Some("bleed") => bleed,
        Some("trim") => page,
        _ => content,
    };
    let areas = Areas { area, page, bleed, dpi: style.dpi, em };
    let gutter = template.spread().then(|| dim(&template.settings()["gutter"], style.dpi, em, 0.).max(0.));
    let trim = axes.bounds(style.trim());
    let mut rects = super::groups::solve(areas, template, sizing, |f, rect| {
        if let Some(gutter) = gutter
            && f["crossGutter"] != true
        {
            let before = *rect;
            if style.writing.vertical() {
                keep_off(&mut rect.y, &mut rect.height, trim.bottom(), gutter)
            } else {
                keep_off(&mut rect.x, &mut rect.width, trim.right(), gutter)
            }
            if let Some(log) = spine
                && let Some(k) = f["name"].as_str().and_then(|name| template.frame_index(name))
            {
                if before == *rect {
                    log.borrow_mut().remove(&k);
                } else {
                    log.borrow_mut().insert(k, [before, *rect]);
                }
            }
        }
    });
    if axes != crate::Transform::IDENTITY {
        let physical = style.flow_to_page(style.trim());
        for rect in &mut rects.rects {
            *rect = physical.bounds(*rect)
        }
    }
    rects
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Insets {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}
impl Insets {
    fn physical(self, writing: WritingMode, mirror: bool) -> Self {
        let Self { left, right, top, bottom } = self;
        match writing {
            WritingMode::VerticalRl => Self { left: bottom, right: top, top: left, bottom: right },
            WritingMode::VerticalLr => Self { left: top, right: bottom, top: left, bottom: right },
            WritingMode::Horizontal if mirror => Self { left: right, right: left, top, bottom },
            _ => self,
        }
    }
    pub fn within(self, r: Rect) -> Rect {
        Rect::new(
            r.x + self.left,
            r.y + self.top,
            (r.width - self.left - self.right).max(0.),
            (r.height - self.top - self.bottom).max(0.),
        )
    }
}

#[derive(Clone)]
pub(in crate::layout) struct Format {
    pub path: Option<Arc<crate::paragraph::baseline::Baseline>>,
    pub(super) panel: Option<super::panels::Panel>,
    pub(super) min_lines: usize,
    pub(super) child_min: usize,
    pub(super) keep_heading: bool,
    pub(super) split_columns: bool,
    /// The frame that the story goes on to has lines of the same length, so
    /// a group of columns can be divided between both.
    pub(super) even: bool,
    /// The story goes on to a frame, of any width.
    pub(super) onward: bool,
    /// The depth of a column of the page. A box that is longer can always be
    /// divided.
    pub(super) full: f64,
    // Nothing fits on the first attempt. Move once, then allow shrink or
    // visible overflow on the receiving copy instead of forwarding forever.
    pub(super) deferred: bool,
    /// Its text is smaller than it needs to be to fit, for the sake of a
    /// word that is wider than the frame.
    pub(super) whole: bool,
    /// Nothing of its story stands before it, so it shows its label and its
    /// title.
    pub(super) begins: bool,
    /// It holds nothing with ink.
    pub(super) bare: bool,
    /// The depth of the mark that it prints when its story goes on in a page.
    pub(super) sends: f64,
    pub scale: f64,
    pub body: Arc<ParagraphStyle>,
    pub(super) dress: Dress,
    pub measure: f64,
    pub max_depth: Option<f64>,
    /// The room of what stands upright in its groups of columns, one by one.
    pub rooms: Option<Rooms>,
    // Logical sides until the final conversion to physical columns.
    pub(super) padding: Insets,
    pub(super) mirror: bool,
    pub count: usize,
    pub gap: f64,
    pub direction: Option<bool>,
    /// Its lines run against those of the page, and its height follows them.
    pub(super) turned: bool,
}

/// The frame that a story goes on in.
#[derive(Clone, Copy)]
pub(super) struct Facing {
    pub mode: crate::WritingMode,
    /// The room across the lines of vertical text.
    pub room: Option<f64>,
}
/// The room of some upright objects, across the lines.
pub(in crate::layout) type Rooms = Arc<std::collections::BTreeMap<crate::BlockId, f64>>;
/// The box style of a frame, with what its looks change in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Dress {
    // Preserve the difference between a bare frame and an authored
    // style whose list overrides are all inherited.
    slot: Option<usize>,
    look: Option<Arc<Value>>,
}
impl Dress {
    fn new(styles: &Styles, frame: &Value, named: Option<&str>) -> Self {
        let list = |key: &str| styles.settings[key].as_array().map_or(&[][..], Vec::as_slice);
        let slot = nonempty(&frame["style"]).and_then(|id| list("calloutStyles").iter().position(|s| s["id"] == id));
        let named = named.and_then(|id| list("frameLooks").iter().find(|v| v["id"] == id));
        let named = named.and_then(crate::composed::look);
        let own = Some(&frame["look"]).filter(|v| v.is_object());
        if own.is_none() && named.is_none() {
            return Self { slot, look: None };
        }
        let mut look = own.cloned().unwrap_or_else(|| json!({}));
        named.iter().for_each(|v| crate::composed::lay(&mut look, v));
        // Without a style there is a box only where the look fills it.
        let mut style = slot.map_or_else(|| json!({"backgroundEnabled":false}), |i| list("calloutStyles")[i].clone());
        let fields = look.as_object_mut().into_iter().flatten();
        for (key, value) in fields {
            if key == "label" && !style["label"].is_object() {
                continue;
            }
            if key == "border"
                && let Some(sides) = style.pointer_mut("/border/sides").and_then(Value::as_object_mut)
            {
                for name in ["top", "right", "bottom", "left"] {
                    let side = sides.entry(name).or_insert_with(|| json!({}));
                    if side.is_object() {
                        side["color"] = value["color"].clone();
                    }
                }
            }
            if key == "background" {
                style["backgroundEnabled"] = true.into();
            }
            crate::composed::lay(&mut style, &json!({key.as_str(): value.take()}));
        }
        Self { slot, look: Some(Arc::new(style)) }
    }
    pub fn settings<'a>(&'a self, styles: &'a Styles) -> Option<&'a Value> {
        let slot = || self.slot.map(|i| &styles.settings["calloutStyles"][i]);
        self.look.as_deref().or_else(slot)
    }
}
impl Format {
    pub fn lists<'a>(&self, styles: &'a Styles) -> Option<&'a Value> {
        self.dress.slot.map(|i| &styles.settings["calloutStyles"][i]["lists"])
    }

    /// What a group of columns takes from the frame that holds it: the gap,
    /// the settings of its words and those of its lists.
    pub fn columns<'a>(&self, styles: &'a Styles) -> (f64, Option<&'a Value>, Option<&'a Value>) {
        let own = self.dress.slot.map(|i| &styles.settings["calloutStyles"][i]);
        let em = self.body.text.size;
        let gap = own.map(|s| dim(&s["columnGap"], styles.page.dpi, em, 1.5 * em).max(0.));
        (gap.unwrap_or(1.5 * em), own.map(|s| &s["body"]), self.lists(styles))
    }

    pub fn read(styles: &Styles, f: &Value, named: Option<&str>, width: Rect, linked: bool) -> Result<Self> {
        let dress = Dress::new(styles, f, named);
        let look = dress.settings(styles);
        let base = look.filter(|_| dress.slot.is_some());
        let page = &styles.page;
        let mut body = styles.body.clone();
        let direction = match f["direction"].as_str() {
            Some("rtl") => Some(true),
            Some("ltr") => Some(false),
            _ => None,
        };
        let writing = match f["writingMode"].as_str() {
            Some("vertical-rl") => WritingMode::VerticalRl,
            Some("vertical-lr") => WritingMode::VerticalLr,
            Some("horizontal-tb") => WritingMode::Horizontal,
            _ => page.writing,
        };
        if let Some(cfg) = base {
            body = Arc::new(styles.callout_body(&cfg["body"])?);
        } else if let Some(cfg) = look.filter(|v| v["body"].is_object()) {
            let own = Arc::make_mut(&mut body);
            *own = own.overlay(&cfg["body"], page)?;
            own.text.bold_color = Color::read(&cfg["body"]["boldColor"], own.text.bold_color);
            own.text.italic_color = Color::read(&cfg["body"]["italicColor"], own.text.italic_color);
        }
        if let Some(rtl) = direction {
            Arc::make_mut(&mut body).rtl = rtl;
        }
        if writing != body.writing {
            Arc::make_mut(&mut body).writing = writing;
        }
        let px = |v: &Value, default| dim(v, page.dpi, body.text.size, default).max(0.);
        let pad = |key: &str| {
            let fallback = base.map_or(0., |s| px(&s["padding"][key], 0.75 * body.text.size));
            px(&f["padding"][key], fallback)
        };
        let mut padding = Insets { left: pad("left"), right: pad("right"), top: pad("top"), bottom: pad("bottom") };
        if let Some((side, w, _)) = look.and_then(|cfg| super::panels::edge(styles, cfg, &body)) {
            match side {
                "top" => padding.top += w,
                "right" => padding.right += w,
                _ => padding.left += w,
            }
        }
        let em = body.text.size;
        let min_lines = base.and_then(|v| v["splitMinLines"].as_u64()).unwrap_or(2).clamp(1, 1_000_000) as usize;
        let child_min = (styles.settings["layout"]["boxChildSplitMinLines"].as_u64().unwrap_or(2).clamp(1, 1_000_000)
            as usize)
            .min(min_lines);
        let mut format = Self {
            path: crate::paragraph::baseline::Baseline::frame(f)
                .map(|path| if f["pathUnit"] == "pt" { path.in_points(page.dpi) } else { path })
                .map(Arc::new),
            panel: None,
            min_lines,
            child_min,
            keep_heading: styles.settings["headings"]["keepWithNext"] != false,
            deferred: false,
            whole: false,
            begins: false,
            bare: false,
            sends: 0.,
            even: false,
            onward: false,
            full: styles.page.writing.depth(styles.page.content_area(0)),
            split_columns: styles.settings["layout"]["flowColumns"] != false,
            scale: 1.,
            measure: 0.,
            max_depth: None,
            rooms: None,
            padding,
            mirror: page.mirrored_flow && !writing.vertical(),
            count: if linked { 1 } else { (f["columns"].as_f64().unwrap_or(1.) as usize).clamp(1, 6) },
            gap: px(&f["columnGap"], base.map_or(1.5 * em, |s| px(&s["columnGap"], 1.5 * em))),
            direction,
            body,
            dress,
            turned: f["height"] == "auto" && writing.vertical() != page.writing.vertical(),
        };
        let inner = format.column(width, 0);
        format.measure = writing.measure(inner).max(1.);
        if f["height"].is_object() || writing.vertical() != page.writing.vertical() {
            format.max_depth = Some(writing.depth(inner).max(1.));
        }
        Ok(format)
    }
    // The box and its padding keep their physical size. Glyphs and
    // line coordinates live in the larger, unscaled inner rectangle.
    pub fn column(&self, r: Rect, index: usize) -> Rect {
        self.column_at(r, index, self.scale)
    }
    /// This frame at a scale, for a story that comes to it from another one.
    pub(super) fn facing(&self, scale: f64) -> Facing {
        let mode = self.body.writing;
        let room = self.max_depth.filter(|_| mode.vertical());
        Facing { mode, room: room.map(|depth| depth / scale) }
    }
    /// The same frame with lines from side to side, as wide as they are now.
    pub(in crate::layout) fn lying(&self) -> Self {
        let mut out = self.clone();
        Arc::make_mut(&mut out.body).writing = crate::WritingMode::Horizontal;
        out.max_depth = None;
        out
    }
    /// The width of all its columns, for a line that goes across them.
    pub(super) fn whole_measure(&self) -> f64 {
        self.spread(self.measure)
    }
    /// The same when each column is `measure` wide.
    pub(super) fn spread(&self, measure: f64) -> f64 {
        measure * self.count as f64 + self.gap * self.count.saturating_sub(1) as f64
    }
    pub(super) fn column_at(&self, r: Rect, index: usize, scale: f64) -> Rect {
        let mode = self.body.writing;
        let mut padding = self.padding;
        padding.top += self.title_depth() * scale;
        let c = padding.physical(mode, self.mirror).within(r);
        // A group divides the expanded measure. Its column gap is part of
        // the story and is scaled with the lettering, unlike the padding.
        let content =
            Rect::new(r.x + (c.x - r.x) / scale, r.y + (c.y - r.y) / scale, c.width / scale, c.height / scale);
        let full = mode.measure(content);
        let gaps = self.count.saturating_sub(1) as f64;
        // The search of a height can leave less room than the gaps. As in 1.x
        // the columns then keep them, so their letters do not meet.
        let (gap, least) = if self.turned { (self.gap, 1.) } else { (self.gap.min(full / gaps.max(1.)), 0.) };
        let width = ((full - gaps * gap) / self.count as f64).max(least);
        let i = if self.body.rtl && !mode.vertical() { self.count - 1 - index } else { index };
        mode.physical(content, i as f64 * (width + gap), 0., width, mode.depth(content))
    }
}
pub(super) fn nonempty(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}
