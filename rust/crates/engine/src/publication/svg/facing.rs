//! The other half of a frame that crosses the spine, as it shows on its
//! sheet, for the formats that hold the words on the first page only.
use super::*;
use crate::vdt::{ComposedFrame, Image, Object};

/// What to place over the box of the frame, in this order.
pub(in crate::publication) struct Facing<'a> {
    /// Its pictures. A picture is its own copy.
    pub pictures: Vec<(&'a Image, Transform)>,
    /// A drawing of all the rest, and its place.
    pub words: Option<(String, Rect)>,
}

pub(in crate::publication) fn facing<'a>(
    view: &'a Snapshot,
    page: usize,
    frame: &'a ComposedFrame,
    max_bytes: usize,
) -> Result<Facing<'a>> {
    let sheet = view.page(page).ok_or(Error::InvalidPosition)?;
    let (owner, original, by) = view.frame_owner(page, &frame.name).ok_or(Error::InvalidPosition)?;
    let fragments = &owner.fragments[original.fragments.clone()];
    let mut pictures = vec![];
    let mut area: Option<Rect> = None;
    let mut add = |map: Transform, r: Rect| {
        let r = map.bounds(r);
        area = Some(area.map_or(r, |a| a.union(r)));
    };
    if let Some(panel) = &frame.panel {
        for l in panel.label.iter().chain(panel.title.iter()) {
            add(frame.content_transform, l.paint_bounds());
        }
    }
    for f in fragments {
        let map = f.transform.then(by);
        if let Some(Object::Image(image)) = f.object.as_deref()
            && image.video.is_none()
        {
            pictures.push((image, map));
        } else {
            add(map, f.bounds);
        }
        f.positioned_lines().for_each(|l| add(map, l.paint_bounds()));
    }
    original.marks.iter().for_each(|l| add(original.content_transform.then(by), l.paint_bounds()));
    let words = match area.and_then(|r| r.intersection(sheet.bounds)) {
        Some(area) => Some((drawing(view, page, frame, area, &pictures, max_bytes)?, area)),
        None => None,
    };
    Ok(Facing { pictures, words })
}

fn drawing(
    view: &Snapshot,
    page: usize,
    frame: &ComposedFrame,
    area: Rect,
    placed: &[(&Image, Transform)],
    max_bytes: usize,
) -> Result<String> {
    let mut w = Writer {
        view,
        cache: GlyphCache::new(view.fonts(), 0),
        page,
        clips: 0,
        depth: 0,
        link_depth: None,
        standalone: false,
        copy: true,
        medium: None,
        paths: &mut Definitions::default(),
        defs: String::new(),
        body: String::new(),
        max_bytes,
        #[cfg(feature = "pdf")]
        frames: Default::default(),
    };
    let (width, height) = (N(area.width), N(area.height));
    write!(
        w.defs,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{width}" height="{height}" viewBox="{} {} {width} {height}"><defs>"#,
        N(area.x),
        N(area.y)
    )?;
    let is_placed = |image: &Image| {
        placed.iter().any(|(whole, _)| {
            let mut pieces = whole.slices.iter().flat_map(|s| s.pieces.iter());
            std::ptr::eq(*whole, image) || pieces.any(|piece| std::ptr::eq(piece, image))
        })
    };
    view.paint_story(page, frame, |op| match op {
        Command::Image(image) if is_placed(image) => Ok(()),
        op => w.visit(op),
    })?;
    w.defs.push_str("</defs>");
    w.defs.push_str(&w.body);
    w.defs.push_str("</svg>");
    Ok(w.defs)
}
