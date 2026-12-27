//! Frames of composed pages. A frame is a text frame of the document, and
//! the parts of its story are linked.
use super::{
    super::input::{Frame, Item, Picture},
    Map as _, Scene, place, shapes,
};
use crate::{
    Rect, Result, Transform,
    publication::{sheet_rect, svg},
    tree::value::Value,
    vdt::{self, ComposedFrame, ComposedPage},
};

impl Scene<'_> {
    /// Tell the frames of a composed page. Those of a page that is mirrored
    /// or turned are told as they stand on the sheet.
    pub(super) fn frames(composed: &ComposedPage, list: &[Value], turned: bool) -> Vec<Frame> {
        let one = |(f, v): (&ComposedFrame, &Value)| {
            let text = |key: &str| v[key].as_str().map(str::to_owned);
            let (rect, rotate) = if turned {
                placed(f.rect, f.transform, f.writing.vertical())
            } else {
                (v["rect"].area().unwrap_or_default(), v.num("rotate"))
            };
            Frame {
                id: v.text("id").into(),
                name: v.text("name").into(),
                style_id: text("styleId"),
                rect,
                rotate,
                scale: v["scale"].as_f64().filter(|s| *s != 1.),
                writing_mode: text("writingMode"),
                placed: turned,
                continued_from: text("continuedFrom"),
                continues_to: text("continuesTo"),
            }
        };
        composed.frames.iter().zip(list).filter(|(f, _)| f.facing.is_none()).map(one).collect()
    }

    /// The other half of a frame that crosses the spine, for a page that
    /// does not lie beside the one that owns it. Its words are a picture:
    /// the story of the frame is in the document once.
    pub(super) fn facing(&mut self, out: &mut Vec<Item>, page: usize, frame: &ComposedFrame) -> Result<()> {
        for surface in frame.panel.iter().flat_map(|p| p.surfaces.iter()) {
            shapes::panel(out, surface.bounds, &surface.paint, None, frame.transform);
        }
        let copy = svg::facing::facing(self.view, page, frame, self.limit)?;
        for (image, axes) in copy.pictures {
            for part in image.parts() {
                let mut picture = self.image(&part, axes)?;
                picture.alt_is_label = true;
                out.push(Item::Image(picture));
            }
        }
        if let Some((svg, bounds)) = copy.words {
            let mut picture = Picture { rect: bounds, ..Default::default() };
            self.vector(&mut picture, &svg);
            out.push(Item::Image(picture));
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

impl Scene<'_> {
    /// A picture that is not in the text, such as the art of a comic.
    pub(super) fn image(&mut self, image: &vdt::Image, axes: Transform) -> Result<Picture> {
        let mut out = Picture {
            rect: image.bounds,
            file_id: image.artwork_file(self.view.document()).unwrap_or(&image.id).into(),
            image_kind: "bitmap".into(),
            alt: image.alt.to_string(),
            alt_is_label: image.decorative,
            crop: image.crop,
            ..Default::default()
        };
        self.asset(&mut out, Some(image))?;
        Ok(place::picture(axes, out))
    }
}
