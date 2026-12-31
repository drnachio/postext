//! Publish a normalized SVG tree in the same point space as its VDT
//! placement. The page scales a form in SVG coordinates, so its paths can
//! be reused at another size without repeating or resampling the drawing.
mod form;
mod gradient;
mod paths;
mod spots;
mod support;
mod text;

use super::{
    Output,
    file::{Num, Ref},
    path,
};
use crate::{Error, Rect, Result, Transform};
use form::Form;
use resvg::{tiny_skia as sk, usvg};
use std::fmt::Write;
use usvg::{BlendMode, Group, MaskType, Node};

fn rect(r: sk::NonZeroRect) -> Rect {
    Rect::new(r.x().into(), r.y().into(), r.width().into(), r.height().into())
}
fn transform(t: sk::Transform) -> Transform {
    Transform([t.sx, t.ky, t.kx, t.sy, t.tx, t.ty].map(f64::from))
}
fn mode(blend: BlendMode) -> &'static str {
    match blend {
        BlendMode::Normal => "Normal",
        BlendMode::Multiply => "Multiply",
        BlendMode::Screen => "Screen",
        BlendMode::Overlay => "Overlay",
        BlendMode::Darken => "Darken",
        BlendMode::Lighten => "Lighten",
        BlendMode::ColorDodge => "ColorDodge",
        BlendMode::ColorBurn => "ColorBurn",
        BlendMode::HardLight => "HardLight",
        BlendMode::SoftLight => "SoftLight",
        BlendMode::Difference => "Difference",
        BlendMode::Exclusion => "Exclusion",
        BlendMode::Hue => "Hue",
        BlendMode::Saturation => "Saturation",
        BlendMode::Color => "Color",
        BlendMode::Luminosity => "Luminosity",
    }
}

impl Output<'_> {
    pub(super) fn write_vector(&mut self, tree: &usvg::Tree) -> Result<Ref> {
        let mut drawing = Form::default();
        let around = self.inks.sheet();
        self.group(&mut drawing, tree.root(), tree.fontdb())?;
        if self.inks.is_cut() {
            drawing.data.push_str("/Artifact BMC\n");
            self.inks.replay = true;
            let drawn = self.group(&mut drawing, tree.root(), tree.fontdb());
            self.inks.replay = false;
            drawn?;
            drawing.data.push_str("EMC\n");
        }
        self.inks.resume(around);
        let size = tree.size();
        let bounds = Rect::new(0., 0., size.width().into(), size.height().into());
        drawing.finish(&mut self.file, self.inks.spaces, bounds, None)
    }

    fn group(&mut self, form: &mut Form, g: &Group, db: &usvg::fontdb::Database) -> Result<()> {
        self.cancel.check()?;
        form.data.push_str("q\n");
        path::transform(&mut form.data, transform(g.transform()))?;
        if let Some(clip) = g.clip_path() {
            paths::clip(&mut form.data, clip)?;
        }
        let alpha = g.opacity().get();
        let blend = g.blend_mode();
        if alpha != 1. || blend != BlendMode::Normal || g.mask().is_some() || g.isolate() && !self.target.classic() {
            // Applying alpha to individual child shapes would make their
            // intersection darker than the rest of the group.
            let mut keys = String::new();
            if alpha != 1. {
                let a = Num(f64::from(alpha));
                write!(keys, "/ca {a} /CA {a}")?;
            }
            if blend != BlendMode::Normal {
                write!(keys, " /BM /{}", mode(blend))?;
            }
            if let Some(mask) = g.mask() {
                let mut stencil = Form::default();
                // Whites and varnishes show through the same mask again.
                let replay = std::mem::take(&mut self.inks.replay);
                self.group(&mut stencil, mask.root(), db)?;
                self.inks.replay = replay;
                let id =
                    stencil.finish(&mut self.file, self.inks.spaces, rect(mask.rect()), Some(self.target.space))?;
                let channel = match mask.kind() {
                    MaskType::Luminance => "Luminosity",
                    MaskType::Alpha => "Alpha",
                };
                write!(keys, " /SMask << /S /{channel} /G {id} >>")?;
            }
            form.state(keys)?;
            let mut child = Form::default();
            self.children(&mut child, g, db)?;
            let id = child.finish(
                &mut self.file,
                self.inks.spaces,
                rect(g.layer_bounding_box()),
                Some(self.target.space),
            )?;
            form.place(id)?;
        } else {
            self.children(form, g, db)?;
        }
        form.data.push_str("Q\n");
        Ok(())
    }

    fn children(&mut self, form: &mut Form, g: &Group, db: &usvg::fontdb::Database) -> Result<()> {
        for (i, node) in g.children().iter().enumerate() {
            if i % 256 == 0 {
                self.cancel.check()?
            }
            if form.data.len() > self.options.max_bytes.saturating_mul(64).max(1 << 20) {
                return Err(Error::Limit("SVG commands"));
            }
            match node {
                Node::Group(group) => self.group(form, group, db)?,
                Node::Text(text) => {
                    if !self.svg_letters(form, text, db)? {
                        self.log.push(crate::Diagnostic::warning(
                            "pdfOutlinedSvgText",
                            "retained the outlines of an SVG text object",
                        ));
                        self.group(form, text.flattened(), db)?
                    }
                }
                Node::Path(p) => self.svg_path(form, p)?,
                Node::Image(image) => self.svg_image(form, image)?,
            }
        }
        Ok(())
    }

    /// The bitmap at its own resolution. Its space runs from the top left
    /// corner in pixels, and that of a PDF image from the bottom left.
    fn svg_image(&mut self, form: &mut Form, image: &usvg::Image) -> Result<()> {
        use usvg::ImageKind;
        if !image.is_visible() || self.inks.replay {
            return Ok(());
        }
        self.inks.knock();
        let bytes = match image.kind() {
            ImageKind::JPEG(b) | ImageKind::PNG(b) | ImageKind::GIF(b) | ImageKind::WEBP(b) => b,
            ImageKind::SVG(_) => return Err(Error::Unsupported("drawing inside an SVG picture".into())),
        };
        let id = self.nested(bytes)?;
        let (width, height) = (Num(image.size().width().into()), Num(image.size().height().into()));
        writeln!(form.data, "q {width} 0 0 -{height} 0 {height} cm")?;
        form.place(id)?;
        form.data.push_str("Q\n");
        Ok(())
    }
}
