//! Determine whether the whole picture can be written as paths before
//! touching the output file. A fallback must include all of its siblings.
use super::{Output, usvg};
use crate::{Error, Result};
use usvg::{BlendMode, Group, Node, Paint};

impl Output<'_> {
    pub(in super::super) fn vector_fallback(&self, g: &Group, depth: usize) -> Result<Option<&'static str>> {
        self.cancel.check()?;
        if depth > 64 {
            return Err(Error::Limit("SVG group nesting"));
        }
        if !g.filters().is_empty() {
            return Ok(Some("filter"));
        }
        if let Some(clip) = g.clip_path()
            && !simple_clip(clip, depth)
        {
            return Ok(Some("compound clip"));
        }
        if self.target.classic()
            && (g.opacity().get() != 1. || g.blend_mode() != BlendMode::Normal || g.mask().is_some())
        {
            return self.opaque_artwork();
        }
        if let Some(mask) = g.mask() {
            if mask.mask().is_some() {
                return Ok(Some("nested mask"));
            }
            if let Some(reason) = self.vector_fallback(mask.root(), depth + 1)? {
                return Ok(Some(reason));
            }
        }
        for (i, node) in g.children().iter().enumerate() {
            if i % 256 == 0 {
                self.cancel.check()?
            }
            let fallback = match node {
                Node::Group(child) => self.vector_fallback(child, depth + 1)?,
                Node::Text(text) => self.vector_fallback(text.flattened(), depth + 1)?,
                Node::Image(image) => match image.kind() {
                    usvg::ImageKind::SVG(_) => Some("embedded drawing"),
                    usvg::ImageKind::PNG(b) | usvg::ImageKind::GIF(b) | usvg::ImageKind::WEBP(b)
                        if self.target.classic() =>
                    {
                        let bitmap = crate::publication::raster::codec::decode(b, self.options.max_pixels)?;
                        if bitmap.rgba.as_chunks::<4>().0.iter().any(|p| p[3] != 255) {
                            return self.opaque_artwork();
                        }
                        None
                    }
                    _ => None,
                },
                Node::Path(path) => {
                    if !path.is_visible() {
                        continue;
                    }
                    if let Some(stroke) = path.stroke()
                        && stroke.linejoin() == usvg::LineJoin::MiterClip
                    {
                        return Ok(Some("clipped miter"));
                    }
                    for (paint, opacity) in
                        [path.fill().map(|p| (p.paint(), p.opacity())), path.stroke().map(|p| (p.paint(), p.opacity()))]
                            .into_iter()
                            .flatten()
                    {
                        if self.target.classic() && opacity.get() != 1. {
                            return self.opaque_artwork();
                        }
                        let gradient: &usvg::BaseGradient = match paint {
                            Paint::Color(_) => continue,
                            Paint::Pattern(_) => return Ok(Some("tile pattern")),
                            Paint::LinearGradient(g) => g,
                            Paint::RadialGradient(g) => g,
                        };
                        if gradient.spread_method() != usvg::SpreadMethod::Pad {
                            return Ok(Some("gradient spread"));
                        }
                        if self.target.classic() && gradient.stops().iter().any(|s| s.opacity().get() != 1.) {
                            return self.opaque_artwork();
                        }
                        if gradient.stops().len() < 2
                            || gradient.stops().windows(2).any(|w| w[0].offset().get() >= w[1].offset().get())
                        {
                            return Ok(Some("discontinuous gradient"));
                        }
                    }
                    None
                }
            };
            if fallback.is_some() {
                return Ok(fallback);
            }
        }
        Ok(None)
    }
    fn opaque_artwork(&self) -> Result<Option<&'static str>> {
        if self.target.strict {
            Err(Error::Export("transparency in an opaque PDF target".into()))
        } else {
            Ok(Some("opaque profile"))
        }
    }
}

// Multiple sibling silhouettes are a union in SVG. PDF's even-odd or
// nonzero rules for a compound path cannot express every such union.
fn simple_clip(clip: &usvg::ClipPath, depth: usize) -> bool {
    fn path(g: &Group, depth: usize) -> bool {
        if depth > 64 || g.should_isolate() {
            return false;
        }
        match g.children() {
            [Node::Path(p)] => p.is_visible(),
            [Node::Group(child)] => path(child, depth + 1),
            [Node::Text(t)] => path(t.flattened(), depth + 1),
            _ => false,
        }
    }
    depth <= 64 && clip.clip_path().is_none_or(|c| simple_clip(c, depth + 1)) && path(clip.root(), depth + 1)
}
