use super::{Rasterizer, codec::Picture};
use crate::{
    Brush, Color, Command, DieHole, Error, Group, Owner, Path, PathElement, Rect, Result, Transform, Winding,
    paint::Blend,
    publication::{holes, media::Asset},
};
use resvg::tiny_skia as sk;

pub(super) fn mapping(t: Transform) -> sk::Transform {
    let [a, b, c, d, e, f] = t.0.map(|n| n as f32);
    sk::Transform::from_row(a, b, c, d, e, f)
}
fn rect(r: Rect) -> Option<sk::Rect> {
    sk::Rect::from_xywh(r.x as f32, r.y as f32, r.width as f32, r.height as f32)
}
pub(super) fn outline(segments: &[PathElement]) -> Option<sk::Path> {
    let mut b = sk::PathBuilder::with_capacity(segments.len(), segments.len());
    for &segment in segments {
        match segment {
            PathElement::Move(p) => b.move_to(p.x as f32, p.y as f32),
            PathElement::Line(p) => b.line_to(p.x as f32, p.y as f32),
            PathElement::Quad(p, q) => b.quad_to(p.x as f32, p.y as f32, q.x as f32, q.y as f32),
            PathElement::Cubic(p, q, r) => {
                b.cubic_to(p.x as f32, p.y as f32, q.x as f32, q.y as f32, r.x as f32, r.y as f32)
            }
            PathElement::Close => b.close(),
        }
    }
    b.finish()
}
fn paint(c: Color) -> sk::Paint<'static> {
    let mut paint = sk::Paint::default();
    paint.set_color_rgba8(c.r, c.g, c.b, c.a);
    paint
}

struct Layer {
    parent: sk::Pixmap,
    clip: Option<Rect>,
    contour: Option<sk::Path>,
    ink: sk::PixmapPaint,
}
pub(super) struct Surface {
    pub pixels: sk::Pixmap,
    map: Transform,
    stack: Vec<(Transform, Option<Layer>)>,
}
impl Surface {
    pub fn new(width: u32, height: u32, map: Transform) -> Result<Self> {
        let pixels = sk::Pixmap::new(width, height).ok_or(Error::Limit("pixel dimensions"))?;
        Ok(Self { pixels, map, stack: Vec::new() })
    }
    fn push(&mut self, group: Group<'_>) -> Result<()> {
        // The root clip is the intersection already used for this tile.
        let clip = if matches!(group.owner, Owner::Page(_)) { None } else { group.clip };
        let contour = group
            .contour_clip()
            .map(|vertices| outline(vertices).ok_or_else(|| Error::Export("empty clip contour".into())))
            .transpose()?;
        let layer = if clip.is_some() || contour.is_some() || group.opacity < 1.0 || group.blend != Blend::Normal {
            let back = sk::Pixmap::new(self.pixels.width(), self.pixels.height()).ok_or(Error::Limit("layer"))?;
            let blend_mode = match group.blend {
                Blend::Normal => sk::BlendMode::SourceOver,
                Blend::Multiply => sk::BlendMode::Multiply,
                Blend::Screen => sk::BlendMode::Screen,
                Blend::DestinationIn => sk::BlendMode::DestinationIn,
            };
            let ink = sk::PixmapPaint { opacity: group.opacity as f32, blend_mode, ..Default::default() };
            Some(Layer { parent: std::mem::replace(&mut self.pixels, back), clip, contour, ink })
        } else {
            None
        };
        self.stack.push((self.map, layer));
        self.map = group.transform.then(self.map);
        Ok(())
    }
    fn pop(&mut self) -> Result<()> {
        let (map, layer) = self.stack.pop().ok_or_else(|| Error::Export("unbalanced drawing group".into()))?;
        if let Some(layer) = layer {
            let child = std::mem::replace(&mut self.pixels, layer.parent);
            let mask = if layer.clip.is_some() || layer.contour.is_some() {
                let mut m = sk::Mask::new(child.width(), child.height()).ok_or(Error::Limit("clip"))?;
                if let Some(r) = layer.clip.and_then(rect) {
                    m.fill_path(&sk::PathBuilder::from_rect(r), sk::FillRule::Winding, true, mapping(self.map));
                }
                if let Some(path) = &layer.contour {
                    if layer.clip.is_some() {
                        m.intersect_path(path, sk::FillRule::Winding, true, mapping(self.map));
                    } else {
                        m.fill_path(path, sk::FillRule::Winding, true, mapping(self.map));
                    }
                }
                Some(m)
            } else {
                None
            };
            self.pixels.draw_pixmap(0, 0, child.as_ref(), &layer.ink, sk::Transform::identity(), mask.as_ref());
        }
        self.map = map;
        Ok(())
    }
    fn shape(&mut self, path: Path<'_>, brush: Brush) {
        let p = match path {
            Path::Rect(r) => rect(r).map(sk::PathBuilder::from_rect),
            Path::Rule(p, q) => {
                let mut b = sk::PathBuilder::new();
                b.move_to(p.x as f32, p.y as f32);
                b.line_to(q.x as f32, q.y as f32);
                b.finish()
            }
            Path::Contours(c) => outline(c),
        };
        let Some(p) = p else { return };
        let t = mapping(self.map);
        match brush {
            Brush::Fill(c, winding) => {
                let fill = match winding {
                    Winding::NonZero => sk::FillRule::Winding,
                    Winding::EvenOdd => sk::FillRule::EvenOdd,
                };
                self.pixels.fill_path(&p, &paint(c), fill, t, None);
            }
            Brush::Stroke(c, width) | Brush::RoundStroke(c, width) => {
                let mut stroke = sk::Stroke { width: width as f32, ..Default::default() };
                if matches!(brush, Brush::RoundStroke(..)) {
                    stroke.line_cap = sk::LineCap::Round;
                    stroke.line_join = sk::LineJoin::Round;
                }
                self.pixels.stroke_path(&p, &paint(c), &stroke, t, None);
            }
        }
    }
    fn picture(&mut self, picture: &Picture, r: Rect) {
        let (w, h) = picture.size();
        let placement = Transform::scale(r.width / w, r.height / h).then(Transform::translation(r.origin()));
        let t = mapping(placement.then(self.map));
        match picture {
            Picture::Pixels(p) => {
                let ink = sk::PixmapPaint { quality: sk::FilterQuality::Bicubic, ..Default::default() };
                self.pixels.draw_pixmap(0, 0, p.as_ref(), &ink, t, None);
            }
            Picture::Vector(tree, _) => resvg::render(tree, t, &mut self.pixels.as_mut()),
        }
    }
    /// Take the holes out, and the paper past the outline of the leaf.
    pub fn punch(&mut self, view: &crate::Snapshot, page: usize) {
        let mut ink = paint(Color::BLACK);
        ink.blend_mode = sk::BlendMode::DestinationOut;
        let t = mapping(self.map);
        for hole in holes::of(view, page) {
            if let Some(path) = outline(&hole.path) {
                self.pixels.fill_path(&path, &ink, sk::FillRule::Winding, t, None);
            }
        }
        let trim = view.page(page).map(|p| p.trim);
        if let (Some(cut), Some(trim)) = (holes::outline(view, page), trim) {
            // The bleed around the trimmed page stays.
            let mut all = crate::paint::outline::rectangle(trim);
            all.extend_from_slice(cut);
            if let Some(path) = outline(&all) {
                self.pixels.fill_path(&path, &ink, sk::FillRule::EvenOdd, t, None);
            }
        }
    }
    /// Where all the pages above have a hole. None when that is nowhere.
    pub fn opening(&self, above: &[Vec<DieHole>]) -> Result<Option<sk::Mask>> {
        let mut all: Option<sk::Mask> = None;
        for holes in above {
            // A union, whichever way each contour turns.
            let mut mask = sk::Mask::new(self.pixels.width(), self.pixels.height()).ok_or(Error::Limit("clip"))?;
            for path in holes.iter().filter_map(|h| outline(&h.path)) {
                mask.fill_path(&path, sk::FillRule::Winding, true, mapping(self.map));
            }
            match &mut all {
                None => all = Some(mask),
                Some(all) => {
                    for (a, b) in all.data_mut().iter_mut().zip(mask.data()) {
                        *a = ((u32::from(*a) * u32::from(*b) + 127) / 255) as u8;
                    }
                }
            }
        }
        Ok(all.filter(|m| m.data().iter().any(|&n| n != 0)))
    }
    /// A page below, or the board, and the edge of the holes over it.
    pub fn show(&mut self, below: Option<&sk::Pixmap>, layer: &holes::Layer, mask: &sk::Mask) -> Result<()> {
        match below {
            Some(page) => self.pixels.draw_pixmap(
                0,
                0,
                page.as_ref(),
                &sk::PixmapPaint::default(),
                sk::Transform::identity(),
                Some(mask),
            ),
            None => {
                if let Some(all) = sk::Rect::from_xywh(0., 0., self.pixels.width() as f32, self.pixels.height() as f32)
                {
                    self.pixels.fill_rect(all, &paint(holes::BOARD), sk::Transform::identity(), Some(mask));
                }
            }
        }
        let t = mapping(self.map);
        for hole in layer.above.last().into_iter().flatten() {
            let Some(path) = outline(&hole.path) else { continue };
            let mut own = mask.clone();
            own.intersect_path(&path, sk::FillRule::Winding, true, t);
            for (color, width) in holes::EDGE {
                let stroke = sk::Stroke { width: width as f32, ..Default::default() };
                self.pixels.stroke_path(&path, &paint(color), &stroke, t, Some(&own));
            }
        }
        Ok(())
    }
    pub fn visit(&mut self, renderer: &mut Rasterizer<'_>, op: Command<'_>, limit: u64) -> Result<()> {
        match op {
            Command::Push(g) => self.push(g)?,
            Command::Pop => self.pop()?,
            Command::Path(p, b) => self.shape(p, b),
            Command::Qr(ink) => ink.paths(|shape, brush| {
                self.shape(shape, brush);
                Ok::<_, crate::Error>(())
            })?,
            Command::Equation(ink) => {
                let saved = self.map;
                self.map = ink.transform.then(saved);
                let result: Result<()> = ink.paths(&mut renderer.raw, |color, contours| {
                    self.shape(Path::Contours(contours), Brush::Fill(color, Winding::NonZero));
                    Ok(())
                });
                self.map = saved;
                result?;
            }
            Command::Dashed(d) => {
                if let Some(path) = outline(d.path) {
                    let pattern = d.lengths().map(|n| n as f32).collect();
                    let dash =
                        sk::StrokeDash::new(pattern, 0.).ok_or_else(|| Error::Export("invalid dash pattern".into()))?;
                    let stroke = sk::Stroke {
                        width: d.width as f32,
                        line_join: sk::LineJoin::Round,
                        dash: Some(dash),
                        ..Default::default()
                    };
                    self.pixels.stroke_path(&path, &paint(d.color), &stroke, mapping(self.map), None);
                }
            }
            Command::Glyphs(l) | Command::Halo(l, _, _) => {
                let (ink, halo) = if let Command::Halo(_, color, width) = op {
                    let stroke = sk::Stroke {
                        width: (width * l.face.metrics().units_per_em as f64 / l.run.size) as f32,
                        line_join: sk::LineJoin::Round,
                        ..Default::default()
                    };
                    (paint(color), Some(stroke))
                } else {
                    (paint(l.color), None)
                };
                for glyph in l.glyphs {
                    if let Some(path) = renderer.path(l.run.font, glyph.id)? {
                        let t = mapping(l.placement(glyph).then(self.map));
                        self.pixels.fill_path(&path, &ink, sk::FillRule::Winding, t, None);
                        if let Some(ref stroke) = halo {
                            self.pixels.stroke_path(&path, &ink, stroke, t, None);
                        }
                    }
                }
            }
            Command::Image(i) => self.picture(renderer.picture(i, limit)?.as_ref(), i.destination()),
            Command::Vector(r, svg, _) => self.picture(&Picture::read(renderer.view, &Asset::svg(svg), limit)?, r),
        }
        Ok(())
    }
}

/// Render a controlled poster in a local viewport. Reading the bitmap
/// directly preserves the pixel limit and the no-URI policy for SVGs.
pub(in crate::publication) fn poster(
    doc: &crate::Document,
    image: &crate::vdt::Image,
    video: &crate::vdt::Video,
    pixels: (u32, u32),
    limit: u64,
) -> Result<sk::Pixmap> {
    let (w, h) = pixels;
    super::codec::guard(w, h, limit)?;
    let b = image.bounds;
    let map = Transform::scale(f64::from(w) / b.width, f64::from(h) / b.height);
    let mut surface = Surface::new(w, h, map)?;
    if image.file.is_some() {
        let source = Asset::read(doc, image, None)?;
        let picture = Picture::bitmap(&source, limit)?;
        let dest = image.destination().translate(crate::Point::new(-b.x, -b.y));
        surface.picture(&picture, dest);
    } else {
        let c = crate::vdt::Video::FALLBACK;
        surface.pixels.fill(sk::Color::from_rgba8(c.r, c.g, c.b, c.a));
    }
    video.paint_controls(|shape, brush| {
        surface.shape(shape, brush);
        Ok(())
    })?;
    Ok(surface.pixels)
}
