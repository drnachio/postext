//! Comic pages and strips: the grid, its pictures and the lettering, and the
//! frames of the panels that hold text of the manuscript.
mod lettering;
mod strip;
mod text;

pub(super) use strip::{caption, spanned, spans};
pub(super) use text::{Loose, Story, held, room, stories};

use super::{Record, Sheet, rect};
use crate::tree::value::{Value, json};
use crate::{
    Point,
    comics::{Axis, BorderStyle, Direction, Divider, PanelBox, PictureKind, PlacedPicture, Side},
    vdt::{Comic, ComposedFrame, Fragment},
};

fn point(p: Point) -> Value {
    json!({"x":p.x,"y":p.y})
}

fn polygon(points: &[Point]) -> Value {
    points.iter().copied().map(point).collect()
}

/// A comic on the page, or a strip as it stands in its own block.
pub(super) fn write(sheet: Sheet<'_>, f: &Fragment, comic: &Comic) -> Option<Value> {
    let span = sheet.book.source(f.block)?;
    let start = span.start.utf16;
    let strip = comic.strip();
    let board = strip.map_or(comic.sheet(), |s| &s.local);
    let view = if strip.is_some() { comic.text().view(board) } else { comic.lettering() };
    let mut out = Record::default();
    out.set("sourceStart", start).set("sourceEnd", span.end.utf16).set("frame", rect(board.frame));
    out.set("direction", if board.direction == Direction::Rtl { "rtl" } else { "ltr" });
    out.some("spread", board.side.map(|s| if s == Side::Left { "left" } else { "right" }));
    out.some("leaf", board.leaf.as_ref().map(|l| rect(l.bounds)));
    out.set("panels", board.panels.iter().map(|p| panel(p, start)).collect::<Vec<_>>());
    let split = start + board.split.start..start + board.split.end;
    out.set("splitters", board.dividers.iter().map(|d| divider(d, &split)).collect::<Vec<_>>());
    let names = |index: usize| board.panels.iter().find(|p| p.index == index);
    let balloons = view.balloons().map(|b| lettering::balloon(sheet.book, b, start, names(b.panel.index())));
    out.set("balloons", balloons.collect::<Vec<_>>());
    out.set("id", board.id());
    let texts = comic.panel_text().map_or(&[][..], |t| &t.frames);
    let frame = |p: &PanelBox| {
        let own = texts.iter().find(|f| f.id == p.frame_id);
        let blocks = own.map_or(0, |f| text::shown(comic, f).count());
        self::frame(sheet, p, own.map(|f| (f, blocks)), start)
    };
    out.set("frames", board.panels.iter().map(frame).collect::<Vec<_>>());
    Some(out.into())
}

fn panel(p: &PanelBox, start: usize) -> Value {
    let mut out = Record::default();
    out.set("index", p.index).some("id", p.id.as_deref().filter(|s| !s.is_empty()));
    out.set("frameId", p.frame_id.as_ref());
    out.set("sourceStart", start + p.source.start).set("sourceEnd", start + p.source.end);
    out.set("polygon", polygon(&p.polygon)).set("bbox", rect(p.bounds)).set("radius", p.radius);
    let style = match p.border_style {
        BorderStyle::Rough if p.border_width > 0. => "rough",
        BorderStyle::Solid if p.border_width > 0. => "solid",
        _ => "none",
    };
    out.set("border", json!({"width":p.border_width,"color":p.border_color.as_ref(),"style":style}));
    out.some("background", p.background.as_deref());
    out.some("art", p.art.as_ref().map(picture)).some("pop", p.overlay.as_ref().map(picture));
    out.some("altText", p.alt.as_deref().filter(|s| !s.is_empty()));
    out.into()
}

fn picture(p: &PlacedPicture) -> Value {
    let mut out = Record::default();
    out.set("resourceId", p.picture.id.as_ref());
    out.set("kind", if p.picture.kind == PictureKind::Bitmap { "bitmap" } else { "svg" });
    out.set("fileId", p.picture.file.as_ref()).some("format", p.picture.format.as_deref());
    out.some("pdfFileId", p.picture.pdf.as_deref());
    out.set("box", rect(p.placement.bounds)).set("source", rect(p.placement.source));
    out.set("mirrored", p.placement.mirrored).set("letterbox", p.placement.letterbox);
    out.into()
}

fn divider(d: &Divider, split: &std::ops::Range<usize>) -> Value {
    let mut out = Record::default();
    out.set("path", d.path.clone()).set("boundary", d.boundary);
    out.set("axis", if d.axis == Axis::Rows { "rows" } else { "columns" });
    out.set("a", point(d.segment[0])).set("b", point(d.segment[1]));
    out.set("gutter", d.gutter).set("parent", rect(d.parent));
    out.set("startPercent", d.percentages[0]).set("endPercent", d.percentages[1]);
    out.set("min", d.limits[0]).set("max", d.limits[1]);
    out.set("sourceStart", split.start).set("sourceEnd", split.end);
    out.into()
}

/// The frame that a panel is, with what its text did in it.
fn frame(sheet: Sheet<'_>, p: &PanelBox, text: Option<(&ComposedFrame, usize)>, start: usize) -> Value {
    let mut out = Record::default();
    out.set("id", p.frame_id.as_ref()).set("name", p.name.as_ref()).set("rect", rect(p.bounds));
    out.some("polygon", p.needs_polygon().then(|| polygon(&p.polygon)));
    out.set("rotate", 0).set("layer", p.layer());
    let own = text.map(|t| t.0);
    out.set("scale", own.map_or(1., |f| f.scale)).set("overflowPx", own.map_or(0., |f| f.overflow));
    out.some("imageScale", own.and_then(|f| f.picture_scale));
    let id = p.frame_id.as_ref();
    let blocks = text.iter().flat_map(|t| std::iter::once(id.to_owned()).chain((0..t.1).map(|n| format!("{id}-c{n}"))));
    out.set("blockIds", blocks.collect::<Vec<_>>());
    out.set("configPath", "").set("sourceStart", start + p.source.start).set("sourceEnd", start + p.source.end);
    out.set("panel", p.index);
    let known = |id: &&str| {
        let styles = sheet.book.styles().settings["calloutStyles"].as_array();
        styles.is_some_and(|all| all.iter().any(|s| s["id"] == *id))
    };
    out.some("styleId", p.box_style.as_deref().map(str::trim).filter(known));
    out.into()
}
