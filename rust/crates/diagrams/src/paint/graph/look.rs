//! The paint of nodes, groups and edges: that of the theme, then of their
//! classes, then of the source where the book honours it.
use crate::{
    Context, Notice, Problem,
    model::{Edge, SourceStyle},
    pattern::re,
    style::{BoxPaint, SourceStyles},
    text::number,
};

pub(super) struct NodeLook {
    pub paint: BoxPaint,
    pub weight: u16,
}

pub(super) struct EdgeLook {
    pub color: String,
    pub width: f64,
    pub dash: bool,
    pub text: String,
}

/// A colour that the source gives.
fn given(color: &Option<String>) -> Option<&String> {
    color.as_ref().filter(|c| !c.is_empty())
}

/// Lay a setting over another when it is there.
fn lay<T: Clone>(own: &Option<T>, under: &mut T) {
    if let Some(own) = own {
        under.clone_from(own);
    }
}

impl NodeLook {
    pub fn new(base: &BoxPaint, weight: u16, classes: &[String], own: Option<&SourceStyle>, ctx: &Context<'_>) -> Self {
        let mut out = Self { paint: base.clone(), weight };
        let honour = ctx.style.source_styles;
        for name in classes {
            let class = ctx.style.classes.get(name);
            if let Some(node) = class.and_then(|c| c.node.as_ref()) {
                let paint = &mut out.paint;
                lay(&node.fill, &mut paint.fill);
                lay(&node.stroke, &mut paint.stroke);
                lay(&node.stroke_width, &mut paint.stroke_width);
                lay(&node.text, &mut paint.text);
                lay(&node.dash, &mut paint.dash);
                lay(&node.font_weight, &mut out.weight);
                continue;
            }
            let unknown = match ctx.class_defs.get(name) {
                Some(style) if honour == SourceStyles::Honour => {
                    out.apply(style);
                    false
                }
                Some(_) => honour == SourceStyles::Classes,
                None => class.is_none(),
            };
            if unknown {
                ctx.warn_once(Notice::named(Problem::UnknownClass, name));
            }
        }
        match (own, honour) {
            (Some(own), SourceStyles::Honour) => out.apply(own),
            (Some(_), SourceStyles::Classes) => ctx.warn_once(Notice::new(Problem::StyleIgnored)),
            _ => {}
        }
        out
    }

    fn apply(&mut self, s: &SourceStyle) {
        let paint = &mut self.paint;
        if let Some(fill) = given(&s.fill) {
            paint.fill = (!matches!(fill.as_str(), "none" | "transparent")).then(|| fill.clone());
        }
        if let Some(stroke) = given(&s.stroke) {
            paint.stroke.clone_from(stroke);
        }
        if let Some(width) = s.stroke_width {
            paint.stroke_width = width;
        }
        if let Some(color) = given(&s.color) {
            paint.text.clone_from(color);
        }
        paint.dash |= s.dash;
        if let Some(weight) = given(&s.font_weight) {
            if re!("bold").test(weight) {
                self.weight = 700;
            } else if let Some(n) = number(weight).filter(|n| *n != 0.) {
                self.weight = n as u16;
            }
        }
    }
}

impl EdgeLook {
    pub fn new(e: &Edge, ctx: &Context<'_>) -> Self {
        let edge = &ctx.style.edge;
        let mut out = Self { color: edge.color.clone(), width: edge.width, dash: false, text: edge.text.clone() };
        for class in e.classes.iter().filter_map(|c| ctx.style.classes.get(c)?.edge.as_ref()) {
            if let Some(color) = given(&class.color) {
                out.color.clone_from(color);
            }
            lay(&class.width, &mut out.width);
            lay(&class.dash, &mut out.dash);
        }
        match (&e.style, ctx.style.source_styles) {
            (Some(own), SourceStyles::Honour) => {
                if let Some(color) = given(&own.stroke) {
                    out.color.clone_from(color);
                }
                lay(&own.stroke_width, &mut out.width);
                out.dash |= own.dash;
                if let Some(color) = given(&own.color) {
                    out.text.clone_from(color);
                }
            }
            (Some(_), SourceStyles::Classes) => ctx.warn_once(Notice::new(Problem::StyleIgnored)),
            _ => {}
        }
        out
    }
}
