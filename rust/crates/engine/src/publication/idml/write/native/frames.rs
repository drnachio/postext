//! Frames of composed pages. A frame is a text frame of the document, or
//! one for each of its columns, and the parts of its story are linked.
use super::*;
use crate::publication::svg;

impl Projection<'_> {
    /// Tell the frames of a composed page. Returns the text frame of every
    /// fragment that runs in one. Boxes, objects and what they hold have
    /// frames of their own.
    pub(super) fn stories(&self, p: &Page, s: &mut Sheet) -> HashMap<usize, String> {
        let mut of = HashMap::new();
        let Some(sheet) = &p.composed else { return of };
        let id = |f: &ComposedFrame, k: usize| if k == 0 { f.id.to_string() } else { format!("{}/{}", f.id, k + 1) };
        let mut frames = vec![];
        for f in sheet.frames.iter().filter(|f| f.facing.is_none()) {
            let last = f.columns.len().max(1) - 1;
            for (k, column) in p.columns[f.columns.clone()].iter().enumerate() {
                let (area, map) =
                    if last == 0 { (f.rect, f.transform) } else { (column.flow_bounds, f.content_transform) };
                let (rect, rotate) = placed(area, map, f.writing.vertical());
                let text = |i: &&usize| {
                    p.fragments.get(**i).is_some_and(|x| {
                        x.parent.is_none()
                            && x.callout.is_none()
                            && x.object.is_none()
                            && !x.floating
                            && x.transform == f.content_transform
                            && p.heading_band(**i).is_none_or(|b| !b.advanced)
                    })
                };
                of.extend(column.fragments.iter().filter(text).map(|&i| (i, id(f, k))));
                let before = || {
                    let previous = f.continued_from.as_deref()?;
                    let from = sheet.frames.iter().find(|p| *p.id == *previous && p.facing.is_none())?;
                    Some(id(from, from.columns.len().max(1) - 1))
                };
                frames.push(Frame {
                    id: id(f, k),
                    name: f.id.to_string(),
                    style_id: f.style.as_deref().map(str::to_string),
                    rect,
                    rotate,
                    scale: (f.scale != 1.).then_some(f.scale),
                    writing_mode: Some(if f.writing.vertical() { "vertical-rl" } else { "horizontal-tb" }.into()),
                    placed: true,
                    continued_from: if k > 0 { Some(id(f, k - 1)) } else { before() },
                    continues_to: if k < last {
                        Some(id(f, k + 1))
                    } else {
                        f.continues_to.as_deref().map(str::to_string)
                    },
                });
            }
        }
        s.frames = Some(frames);
        of
    }

    /// The other half of a frame that crosses the spine, for a page that
    /// does not lie beside the one that owns it. Its words are a picture:
    /// the story of the frame is in the document once.
    pub(super) fn facing(&mut self, out: &mut Vec<Item>, page: usize, frame: &ComposedFrame) -> Result<()> {
        for surface in frame.panel.iter().flat_map(|p| p.surfaces.iter()) {
            heading::panel(out, surface.bounds, &surface.paint, None, frame.transform);
        }
        let copy = svg::facing::facing(self.view, page, frame, self.limit)?;
        for (image, axes) in copy.pictures {
            let from = out.len();
            for part in image.parts() {
                let mut picture = self.image(&part, axes)?;
                picture.alt_is_label = true;
                out.push(Item::Image(picture));
            }
            shrink(&mut out[from..], axes);
        }
        if let Some((svg, bounds)) = copy.words {
            out.push(Item::Image(self.vector(&svg, "", bounds, Transform::IDENTITY)));
        }
        Ok(())
    }
}

/// A box on the axes of the lines in it, with its turn. The writer turns
/// the lines of vertical text a quarter about the centre.
fn placed(r: Rect, map: Transform, vertical: bool) -> (Rect, f64) {
    let (r, turn) = sheet_rect(r, map);
    let k = map.factor();
    let (w, h, c) = (r.width * k, r.height * k, r.center());
    if vertical {
        (Rect::new(c.x - h / 2., c.y - w / 2., h, w), turn + 90.)
    } else {
        (Rect::new(c.x - w / 2., c.y - h / 2., w, h), turn)
    }
}

/// A map that makes things smaller puts their centres in place. Give them
/// their size. The text of a frame keeps its own until it is written, for
/// the writer also needs the scale for the measures of its styles. The
/// points of paths and rules are in place already.
pub(super) fn shrink(items: &mut [Item], map: Transform) {
    let k = map.factor();
    if k == 1. {
        return;
    }
    use super::super::frame::scale;
    let about_centre = |r: Rect| {
        let c = r.center();
        Rect::new(c.x - r.width * k / 2., c.y - r.height * k / 2., r.width * k, r.height * k)
    };
    for item in items {
        match item {
            Item::Text(t) if t.frame.is_none() => scale(t, t.bbox.center(), k),
            Item::Image(p) => p.rect = about_centre(p.rect),
            Item::Rect(r) => {
                r.rect = about_centre(r.rect);
                r.stroke_width_px *= k;
                r.radius *= k;
            }
            Item::Path(p) => {
                if let Some(pen) = &mut p.stroke {
                    pen.width_px *= k;
                    pen.dash.iter_mut().for_each(|n| *n *= k);
                }
            }
            // Only text is made smaller. A frame with a table keeps its size.
            Item::Text(_) | Item::Rule(_) | Item::Table(_) => {}
        }
    }
}
