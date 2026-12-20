//! Resolve one placement in physical units. Presentation and page
//! furniture use the same style, even for an occasional foldout.
use crate::{
    PageStyle, ParagraphStyle, Point, Rect, Result, Styles, WritingMode,
    composed::{Areas, Template},
    style::dim,
};
use serde_json::Value;
use std::sync::Arc;

pub(super) fn page_style(styles: &Styles, template: &Template) -> PageStyle {
    let mut result = styles.page.clone();
    let cfg = &template.settings()["page"];
    if !cfg.is_object() {
        return result;
    }
    let px = |v: &Value, default: f64| dim(v, styles.page.dpi, styles.body.text.size, default);
    let p = &mut result;
    p.width = px(&cfg["width"], p.width);
    p.height = px(&cfg["height"], p.height);
    let m = &cfg["margins"];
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

// Template widths, heights, offsets and anchors all use page flow.
pub(super) fn boxes(
    style: &PageStyle,
    template: &Template,
    at: usize,
    em: f64,
    sizing: &super::groups::Sizing,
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
            if style.writing.vertical() {
                keep_off(&mut rect.y, &mut rect.height, trim.bottom(), gutter)
            } else {
                keep_off(&mut rect.x, &mut rect.width, trim.right(), gutter)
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
    pub fn within(self, r: Rect) -> Rect {
        Rect::new(
            r.x + self.left,
            r.y + self.top,
            (r.width - self.left - self.right).max(0.),
            (r.height - self.top - self.bottom).max(0.),
        )
    }
}

pub(in crate::layout) struct Format {
    pub(super) panel: Option<super::panels::Panel>,
    pub(super) min_lines: usize,
    pub(super) child_min: usize,
    pub(super) keep_heading: bool,
    pub(super) split_columns: bool,
    // Nothing fits on the first attempt. Move once, then allow shrink or
    // visible overflow on the receiving copy instead of forwarding forever.
    pub(super) deferred: bool,
    pub scale: f64,
    pub body: Arc<ParagraphStyle>,
    // Preserve the difference between a bare frame and an authored
    // style whose list overrides are all inherited.
    pub(super) style_slot: Option<usize>,
    pub measure: f64,
    pub max_depth: Option<f64>,
    pub(super) padding: Insets,
    pub count: usize,
    pub gap: f64,
    pub direction: Option<bool>,
}
impl Format {
    pub fn lists<'a>(&self, styles: &'a Styles) -> Option<&'a Value> {
        self.style_slot.map(|i| &styles.settings["calloutStyles"][i]["lists"])
    }

    pub fn read(styles: &Styles, f: &Value, width: Rect, linked: bool) -> Result<Self> {
        let style_slot = nonempty(&f["style"])
            .and_then(|id| styles.settings["calloutStyles"].as_array()?.iter().position(|s| s["id"] == id));
        let base = style_slot.map(|i| &styles.settings["calloutStyles"][i]);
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
            let v = &cfg["body"];
            let mut styled = body.overlay(v, page)?;
            styled.hyphenate &= v["hyphenation"] != false;
            styled.first_indent = dim(
                v.get("firstLineIndent").unwrap_or(&styles.settings["bodyText"]["firstLineIndent"]),
                page.dpi,
                styled.text.size,
                styled.first_indent,
            );
            styled.text.bold_color = crate::Color::read(&v["boldColor"], styled.text.color);
            styled.text.italic_color = styled.text.color;
            styled.box_spacing(&v["paragraphSpacing"], &styles.settings["bodyText"]["paragraphSpacing"]);
            styled.snap = false;
            body = Arc::new(styled);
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
        if let Some((side, w, _)) = super::panels::edge(styles, f, &body) {
            match side {
                "top" => padding.top += w,
                "right" => padding.right += w,
                _ => padding.left += w,
            }
        }
        let min_lines = base.and_then(|v| v["splitMinLines"].as_u64()).unwrap_or(2).clamp(1, 1_000_000) as usize;
        let child_min = (styles.settings["layout"]["boxChildSplitMinLines"].as_u64().unwrap_or(2).clamp(1, 1_000_000)
            as usize)
            .min(min_lines);
        // Insets are expressed in the frame's own inline and stacking axes.
        let Insets { left, right, top, bottom } = padding;
        let padding = match writing {
            WritingMode::VerticalRl => Insets { left: bottom, right: top, top: left, bottom: right },
            WritingMode::VerticalLr => Insets { left: top, right: bottom, top: left, bottom: right },
            WritingMode::Horizontal if page.mirrored_flow => Insets { left: right, right: left, top, bottom },
            _ => padding,
        };
        let mut format = Self {
            panel: None,
            style_slot,
            min_lines,
            child_min,
            keep_heading: styles.settings["headings"]["keepWithNext"] != false,
            deferred: false,
            split_columns: styles.settings["layout"]["flowColumns"] != false,
            scale: 1.,
            measure: 0.,
            max_depth: None,
            padding,
            count: if linked { 1 } else { (f["columns"].as_f64().unwrap_or(1.) as usize).clamp(1, 6) },
            gap: px(&f["columnGap"], styles.body.text.leading),
            direction,
            body,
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
    pub(super) fn column_at(&self, r: Rect, index: usize, scale: f64) -> Rect {
        let c = self.padding.within(r);
        let mode = self.body.writing;
        // A group divides the expanded measure. Its column gap is part of
        // the story and is scaled with the lettering, unlike the padding.
        let content =
            Rect::new(r.x + (c.x - r.x) / scale, r.y + (c.y - r.y) / scale, c.width / scale, c.height / scale);
        let full = mode.measure(content);
        let gap = if self.count > 1 { self.gap.min(full / (self.count - 1) as f64) } else { 0. };
        let width = (full - (self.count - 1) as f64 * gap) / self.count as f64;
        let i = if self.body.rtl && !mode.vertical() { self.count - 1 - index } else { index };
        mode.physical(content, i as f64 * (width + gap), 0., width, mode.depth(content))
    }
}
pub(super) fn nonempty(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}
