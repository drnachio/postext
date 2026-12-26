//! The words on a picture, drawn over it, for the formats that let the
//! reader set the text and the size of the pictures.
use super::*;
use crate::vdt::Image;

/// A drawing with the box of the visible picture as its own, or `None` when
/// no label is drawn. `number` sets its definitions apart from those of the
/// other drawings of the document.
pub(in crate::publication) fn labels(
    view: &Snapshot,
    image: &Image,
    number: usize,
    max_bytes: usize,
) -> Result<Option<String>> {
    if image.labels.as_ref().is_none_or(|l| l.items.is_empty()) {
        return Ok(None);
    }
    let mut w = Writer {
        view,
        cache: GlyphCache::new(view.fonts(), 0),
        page: number,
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
    let b = image.bounds;
    write!(
        w.defs,
        r#"<svg class="pt-label-layer" xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="{} {} {} {}" preserveAspectRatio="none" aria-hidden="true" focusable="false"><defs>"#,
        N(b.x),
        N(b.y),
        N(b.width),
        N(b.height)
    )?;
    view.paint_labels(image, |op| w.visit(op))?;
    w.defs.push_str("</defs>");
    w.defs.push_str(&w.body);
    w.defs.push_str("</svg>");
    Ok(Some(w.defs))
}
