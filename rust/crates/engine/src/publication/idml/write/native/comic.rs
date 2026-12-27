//! A comic: the ground, the picture and the border of each panel, the
//! outlines of the balloons, and the words of each balloon in a text frame
//! of their own.
use super::{shapes, *};
use crate::{
    Fragment,
    paint::{Ink, Shape, parse_path_data},
    publication::comic,
    vdt::Comic,
};

/// A comic of the page, as the engine has it and as the tree tells it.
pub(super) struct Board<'a, 'v> {
    fragment: &'a Fragment,
    comic: &'a Comic,
    tree: &'v Value,
    /// From its place in the tree to the sheet.
    by: Transform,
    /// It stands among the text, and is not the page.
    pub strip: bool,
}

impl Board<'_, '_> {
    /// Its panels hold text, which goes over them.
    pub fn under(&self) -> bool {
        self.tree.list("frames").iter().any(|f| !f.list("blockIds").is_empty())
    }
}

impl<'a> Scene<'a> {
    /// The comic page and the strips.
    pub(super) fn boards<'v>(&self, tree: &'v Value, map: Transform) -> Vec<Board<'a, 'v>> {
        let columns = tree.list("columns").iter().flat_map(|c| c.list("blocks"));
        let strips = columns.chain(tree.list("floats")).filter(|b| !b.yes("hidden"));
        let strips = strips.map(|b| {
            let at = map.bounds(b["bbox"].area().unwrap_or_default()).origin();
            (&b["comic"], Transform::translation(at), true)
        });
        let mut own: Vec<_> = self.fragments().filter_map(|f| Some((f, f.comic()?))).collect();
        let all = std::iter::once((&tree["comic"], Transform::IDENTITY, false)).chain(strips);
        all.filter(|(v, ..)| v.is_object())
            .filter_map(|(tree, by, strip)| {
                let id = |c: &Comic| c.strip().map_or(c.sheet(), |s| &s.local).id();
                let at = own
                    .iter()
                    .position(|(_, c)| tree["id"].as_str() == Some(id(c).as_str()))
                    .or((!own.is_empty()).then_some(0))?;
                let (fragment, comic) = own.remove(at);
                Some(Board { fragment, comic, tree, by, strip })
            })
            .collect()
    }

    pub(super) fn panels(&mut self, out: &mut Vec<Item>, board: &Board<'_, '_>) -> Result<()> {
        let axes = board.fragment.transform;
        let panels = &board.comic.sheet().panels;
        let drawings = board.comic.drawings()?;
        let solid = |color: &str| Color::from_hex(color).unwrap_or(Color::BLACK);
        for (panel, drawing) in panels.iter().zip(drawings) {
            self.cancel.check()?;
            let clip = &drawing.paths.clip;
            if let Some(ground) = panel.background.as_deref() {
                let path = shapes::path(&transformed(clip, axes), Some(ink(solid(ground))), None);
                out.push(Item::Path(path));
            }
            if let (Some(art), Some(image)) = (&panel.art, &drawing.art) {
                let alt = panel.alt.as_deref().map(str::trim).filter(|s| !s.is_empty());
                let picture = if panel.radius <= 0. && !panel.needs_polygon() {
                    self.art(art, image, Some(panel.bounds), axes)?
                } else {
                    // The formats have no frame of this shape for a picture
                    // that goes on under it: it is cut in a drawing.
                    match comic::picture(self.view, art, image, Some((panel, clip)))? {
                        Some(image) => Some(self.image(&image, axes)?),
                        None => None,
                    }
                };
                out.extend(picture.map(|p| {
                    let name = || format!("Panel {}", panel.index + 1);
                    Item::Image(Picture { alt: alt.map_or_else(name, Into::into), alt_is_label: alt.is_none(), ..p })
                }));
            }
            if let Some(border) = &drawing.paths.border {
                let pen = pen(ink(solid(&panel.border_color)), panel.border_width * axes.factor(), vec![]);
                out.push(Item::Path(shapes::path(&transformed(border, axes), None, Some(pen))));
            }
        }
        for (panel, drawing) in panels.iter().zip(drawings) {
            if let (Some(art), Some(image)) = (&panel.overlay, &drawing.overlay) {
                out.extend(self.art(art, image, None, axes)?.map(|p| Item::Image(Picture { alt: String::new(), ..p })));
            }
        }
        Ok(())
    }

    /// The part of a picture that a straight panel shows.
    fn art(
        &mut self,
        art: &crate::comics::PlacedPicture,
        image: &vdt::Image,
        within: Option<Rect>,
        axes: Transform,
    ) -> Result<Option<Picture>> {
        let whole = art.placement.bounds;
        let Some(rect) = within.map_or(Some(whole), |r| whole.intersection(r)) else { return Ok(None) };
        if rect.width <= 0. || rect.height <= 0. {
            return Ok(None);
        }
        let (w, h) = (rect.width / whole.width, rect.height / whole.height);
        let (mut x, y) = ((rect.x - whole.x) / whole.width, (rect.y - whole.y) / whole.height);
        if art.placement.mirrored {
            x = 1. - x - w;
        }
        let cut = x > 1e-6 || y > 1e-6 || w < 1. - 1e-6 || h < 1. - 1e-6;
        let mut out = Picture {
            rect,
            file_id: art.picture.file.to_string(),
            crop: cut.then(|| Rect::new(x, y, w, h)),
            flip_h: art.placement.mirrored,
            ..Default::default()
        };
        self.asset(&mut out, Some(image))?;
        Ok(Some(place::picture(axes, out)))
    }

    /// The balloons, one group after another: all the outlines of a group,
    /// their grounds, and then the words.
    pub(super) fn letters(&mut self, out: &mut Vec<Item>, board: &Board<'_, '_>) -> Result<()> {
        let balloons = board.tree.list("balloons");
        let named = board.tree["id"].as_str().map(str::to_owned);
        let page = self.page.map_or(0, |p| p.index);
        let name = named.unwrap_or_else(|| format!("p{page}:comic{}", board.tree.num("sourceStart")));
        let mut groups: Vec<Vec<&Value>> = vec![];
        let same = |a: &Value, b: &Value| a["panelIndex"] == b["panelIndex"] && a["group"] == b["group"];
        for b in balloons {
            match groups.iter_mut().find(|g| same(g[0], b)) {
                Some(group) => group.push(b),
                None => groups.push(vec![b]),
            }
        }
        for group in groups {
            self.cancel.check()?;
            let shaped = group.iter().filter(|b| b["shape"].is_object()).filter_map(|b| {
                let path = parse_path_data(b["shape"].text("d")).ok().filter(|p| !p.is_empty())?;
                Some((&b["shape"], transformed(&path, effect(b, true).then(board.by))))
            });
            let shaped: Vec<_> = shaped.collect();
            for (shape, path) in &shaped {
                let line = |pen| Item::Path(shapes::path(path, None, Some(pen)));
                out.extend(strokes(shape).into_iter().map(line));
            }
            for (shape, path) in &shaped {
                if let Some(fill) = shape["fill"].as_str().filter(|s| !s.is_empty()) {
                    out.push(Item::Path(shapes::path(path, Some(fill.into()), None)));
                }
            }
            for b in group {
                let from = out.len();
                let id = b["elementId"].as_str().unwrap_or(b.text("id"));
                let map = effect(b, false).then(board.by);
                let slot = Slot { map, role: "balloon", key: format!("{name}:{id}"), ..Default::default() };
                self.slot(out, b.list("text"), &slot)?;
                let halo = &b["halo"];
                if halo.num("width") > 0. {
                    for item in &mut out[from..] {
                        let Item::Text(text) = item else { continue };
                        text.halo = Some(Halo { color: halo.text("color").into(), width_px: halo.num("width") });
                    }
                }
            }
        }
        Ok(())
    }

    /// The panel that sets each block of text, on the sheet.
    pub(super) fn framed<'v>(boards: &[Board<'_, 'v>]) -> HashMap<&'v str, Transform> {
        let mut out = HashMap::new();
        for board in boards {
            for panel in board.tree.list("frames") {
                let ids = panel.list("blockIds").iter().filter_map(Value::as_str);
                let area = panel["rect"].area().unwrap_or_default();
                let scale = panel["scale"].as_f64().filter(|s| *s > 0.).unwrap_or(1.);
                let map = Transform::scale_about(board.by.bounds(area).origin(), scale);
                out.extend(ids.map(|id| (id, map)));
            }
        }
        out
    }
}

/// How a balloon is turned about its centre. Its letters lean with the
/// outline, but no format has that for a text frame.
fn effect(b: &Value, lean: bool) -> Transform {
    let (turn, skew) = (b.num("rotate"), if lean { b.num("skew") } else { 0. });
    if turn == 0. && skew == 0. {
        return Transform::IDENTITY;
    }
    let ((sin, cos), t) = (turn.to_radians().sin_cos(), skew.to_radians().tan());
    let p = b["bbox"].area().unwrap_or_default().center();
    let m = Transform([cos, sin, -t * cos - sin, cos - t * sin, p.x, p.y]);
    Transform::translation(Point::new(-p.x, -p.y)).then(m)
}

fn transformed(path: &[crate::PathElement], map: Transform) -> Vec<crate::PathElement> {
    let shape = Shape::filled(path.to_vec(), Ink::Solid(Color::BLACK), crate::Winding::NonZero);
    shape.transformed(map).path.to_vec()
}

fn pen(color: String, width_px: f64, dash: Vec<f64>) -> Stroke {
    Stroke { color, width_px, dash, join: "round".into(), ..Default::default() }
}

/// The lines of an outline. The ground that goes over them hides their
/// inner half.
fn strokes(shape: &Value) -> Vec<Stroke> {
    let (width, color) = (shape.num("strokeWidth"), shape.text("stroke"));
    if width <= 0. || color.is_empty() {
        return vec![];
    }
    let ground = shape["fill"].as_str().filter(|s| !s.is_empty());
    let dash: Vec<f64> = shape.list("dash").iter().filter_map(|n| Some(n.as_f64()? * 2.)).collect();
    let mut out = vec![];
    if shape["double"].is_object() {
        let gap = shape["double"].num("gap");
        out.push(pen(color.into(), 2. * (2. * width + gap), vec![]));
        out.extend(ground.map(|g| pen(g.into(), 2. * (width + gap), vec![])));
    }
    if !dash.is_empty() {
        out.extend(ground.map(|g| pen(g.into(), 3. * width, vec![])));
    }
    out.push(pen(color.into(), 2. * width, dash));
    out
}
