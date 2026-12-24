//! What the charts, plans and trees share: colours by place, the title over
//! the drawing and the faces of its words.
use super::graph::draw_lines;
use crate::{
    Context, Face,
    drawing::{Anchor, Drawing},
    style::{Style, rgb},
    text::set,
};

/// Black or white, whichever reads on `hex`.
pub(super) fn on_color(hex: &str) -> &'static str {
    let Some([r, g, b]) = rgb(hex) else { return "#000000" };
    let light = (0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b)) / 255.;
    if light > 0.55 { "#1a1a1a" } else { "#ffffff" }
}

/// Colour `i` of the palette, which starts again at its end.
pub(super) fn color_at<'a>(ctx: &'a Context<'_>, i: usize) -> &'a str {
    let palette = &ctx.style.palette;
    if palette.is_empty() { &ctx.style.text } else { &palette[i % palette.len()] }
}

/// The font of the drawing at a size and a weight.
pub(super) fn face(style: &Style, size: f64, weight: u16) -> Face {
    Face { family: style.font.family.clone(), size, weight, italic: false }
}

/// Draw the title over a drawing `w` wide and return where the rest starts.
pub(super) fn head(ctx: &Context<'_>, dr: &mut Drawing, title: Option<&str>, w: f64, top: f64) -> f64 {
    let Some(title) = title.filter(|t| !t.is_empty()) else { return top };
    let font = &ctx.style.font;
    let face = face(&ctx.style, font.title_size, font.title_weight);
    let t = set(title, &face, w, ctx.measure);
    draw_lines(dr, &t, w / 2., top, Anchor::Middle, &ctx.style.text, &face);
    top + t.height + font.size * 0.6
}

/// Room kept for a title whose lines are broken in this weight.
pub(super) fn title_room(ctx: &Context<'_>, title: Option<&str>, w: f64, weight: u16) -> f64 {
    let font = &ctx.style.font;
    title
        .filter(|t| !t.is_empty())
        .map_or(0., |t| set(t, &face(&ctx.style, font.title_size, weight), w, ctx.measure).height + font.size * 0.6)
}
