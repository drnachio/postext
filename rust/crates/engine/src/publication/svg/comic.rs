//! One part of a page on its own: a comic seen from one of its panels, or a
//! box that its design sets.
use super::{Definitions, GlyphCache, N, Writer, Xml};
use crate::{CancellationToken, Command, Error, Medium, Owner, Rect, Result, Snapshot};
use std::fmt::Write;

/// Draws `area` of the page as large as its box, with one of its fragments
/// and nothing else. The names inside start with `name`.
pub(in crate::publication) fn part(
    view: &Snapshot,
    (page, fragment): (usize, usize),
    area: Rect,
    name: &str,
    max_bytes: usize,
    paths: &mut Definitions,
    cancel: &CancellationToken,
) -> Result<String> {
    // The drawing has its own outlines and all of its letters.
    let glyphs = std::mem::take(&mut paths.glyphs);
    #[cfg(feature = "pdf")]
    let left = paths.left.take();
    let mut w = Writer {
        view,
        cache: GlyphCache::new(view.fonts(), 0),
        page,
        clips: 0,
        depth: 0,
        link_depth: None,
        standalone: false,
        copy: true,
        medium: Some(Medium::Epub),
        paths: &mut *paths,
        defs: String::new(),
        body: String::new(),
        max_bytes,
        #[cfg(feature = "pdf")]
        frames: Default::default(),
    };
    // Open groups inside the fragment.
    let mut inside = 0;
    let drawn = view.paint_for(Medium::Epub, page, Some(area), |op| {
        cancel.check()?;
        match &op {
            Command::Push(group) => {
                let own = matches!(group.owner, Owner::Fragment(_, at) if at.page == page && at.fragment == fragment);
                if inside == 0 && !own {
                    return Ok(());
                }
                inside += 1;
            }
            _ if inside == 0 => return Ok(()),
            Command::Pop => inside -= 1,
            _ => (),
        }
        w.visit(op)
    });
    let (defs, body) = (std::mem::take(&mut w.defs), std::mem::take(&mut w.body));
    drop(w);
    paths.glyphs = glyphs;
    #[cfg(feature = "pdf")]
    {
        paths.left = left;
    }
    drawn?;
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" xml:lang="{}" width="100%" height="100%" viewBox="{} {} {} {}" preserveAspectRatio="xMinYMin meet" focusable="false"><defs>"#,
        Xml(view.document().locale()),
        N(area.x),
        N(area.y),
        N(area.width),
        N(area.height)
    );
    // Every name of the page starts in the same way.
    let own = |text: String| {
        text.replace(&format!("#p{page}"), &format!("#{name}-"))
            .replace(&format!("id=\"p{page}"), &format!("id=\"{name}-"))
    };
    write!(out, "{}</defs>{}</svg>", own(defs), own(body))?;
    if out.len() > max_bytes {
        return Err(Error::Limit("publication bytes"));
    }
    Ok(out)
}
