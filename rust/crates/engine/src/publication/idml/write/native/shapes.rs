//! The boxes and the drawings that the engine keeps as shapes.
use super::{
    super::{
        input::{Command, Item, Path, Rectangle, Stroke},
        sections::Target,
    },
    ink,
};
use crate::{
    PathElement, Rect, Transform,
    paint::{Cap, Join, Shape, outline},
    publication::sheet_rect,
    vdt::BoxPaint,
};

/// The surface of a box, with the map from its place to the sheet.
pub(super) fn panel(out: &mut Vec<Item>, bounds: Rect, style: &BoxPaint, link: Option<Target>, axes: Transform) {
    if let Some(shapes) = style.outline() {
        out.extend(shapes.iter().map(|s| drawn(&s.transformed(axes), link.clone())));
        return;
    }
    let (rect, rotate) = sheet_rect(bounds, axes);
    let line = style.line();
    out.push(Item::Rect(Rectangle {
        rect,
        rotate,
        fill: (style.fill.a != 0).then(|| ink(style.fill)),
        stroke: line.map(|(color, _)| ink(color)),
        stroke_width_px: line.map_or(0., |(_, width)| width),
        radius: style.radius,
        link,
        ..Default::default()
    }));
}

/// A path on the sheet, in the box of its points.
pub(super) fn path(path: &[PathElement], fill: Option<String>, stroke: Option<Stroke>) -> Path {
    let mut subpaths: Vec<Vec<Command>> = vec![];
    let mut bbox: Option<Rect> = None;
    for e in path {
        if matches!(e, PathElement::Move(_)) || subpaths.is_empty() {
            subpaths.push(vec![]);
        }
        let own = Command::from(*e);
        if !matches!(e, PathElement::Close) {
            let at = Rect::new(own.x, own.y, 0., 0.);
            bbox = Some(bbox.map_or(at, |b| b.union(at)));
        }
        subpaths.last_mut().unwrap().push(own);
    }
    Path { bbox: bbox.unwrap_or_default(), fill, stroke, subpaths, link: None }
}

/// A path of a drawing. A gradient becomes its first colour.
pub(super) fn drawn(shape: &Shape, link: Option<Target>) -> Item {
    let own = path(&shape.path, None, None);
    Item::Path(Path {
        bbox: outline::hull(&shape.path).unwrap_or_default(),
        fill: shape.fill.as_ref().filter(|i| !i.is_clear()).map(|i| ink(i.color())),
        stroke: shape.line().map(|pen| Stroke {
            width_px: pen.width,
            color: ink(pen.color),
            dash: pen.dash.to_vec(),
            cap: match pen.cap {
                Cap::Butt => "",
                Cap::Round => "round",
                Cap::Square => "square",
            }
            .into(),
            join: match pen.join {
                Join::Miter => "",
                Join::Round => "round",
                Join::Bevel => "bevel",
            }
            .into(),
        }),
        subpaths: own.subpaths,
        link,
    })
}
