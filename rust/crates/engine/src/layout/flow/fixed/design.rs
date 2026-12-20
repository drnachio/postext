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

pub(super) fn areas(style: &PageStyle, template: &Template, at: usize, em: f64) -> Areas {
    let mut page = style.trim();
    let mut bleed = style.bleed();
    let mut content = style.content_area(at);
    if template.spread() {
        let across = Point::new(style.width, 0.);
        content = content.union(style.content_area(at + 1).translate(across));
        page.width += style.width;
        bleed.width += style.width;
    }
    let area = match template.settings()["area"].as_str() {
        Some("bleed") => bleed,
        Some("trim") => page,
        _ => content,
    };
    Areas { area, page, bleed, dpi: style.dpi, em }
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
    pub scale: f64,
    pub body: Arc<ParagraphStyle>,
    pub measure: f64,
    pub(super) padding: Insets,
    pub count: usize,
    pub gap: f64,
    pub direction: Option<bool>,
}
impl Format {
    pub fn read(styles: &Styles, f: &Value, width: Rect) -> Result<Self> {
        let base = nonempty(&f["style"])
            .and_then(|id| styles.settings["calloutStyles"].as_array()?.iter().find(|s| s["id"] == id));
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
            if v["paragraphSpacing"] != true {
                styled.before = 0.;
                styled.after = 0.;
            }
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
        let mut format = Self {
            panel: None,
            min_lines,
            child_min,
            scale: 1.,
            measure: 0.,
            padding,
            count: (f["columns"].as_f64().unwrap_or(1.) as usize).clamp(1, 64),
            gap: px(&f["columnGap"], styles.body.text.leading),
            direction,
            body,
        };
        format.measure = writing.measure(format.column(width, 0)).max(1.);
        Ok(format)
    }
    // The box and its padding keep their physical size. Glyphs and
    // line coordinates live in the larger, unscaled inner rectangle.
    pub fn column(&self, r: Rect, index: usize) -> Rect {
        let c = self.physical(r, index);
        Rect::new(
            r.x + (c.x - r.x) / self.scale,
            r.y + (c.y - r.y) / self.scale,
            c.width / self.scale,
            c.height / self.scale,
        )
    }
    fn physical(&self, r: Rect, index: usize) -> Rect {
        let mode = self.body.writing;
        let content = self.padding.within(r);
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
