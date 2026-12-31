use super::{
    Output,
    file::{File, Num, Ref},
};
use crate::{Error, Rect, Result, publication::media::Asset, vdt::Image};
use std::{collections::BTreeMap, fmt::Write};
use uuid::Uuid;

/// The space of an XObject.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(feature = "raster"), allow(dead_code))]
pub(super) enum Shape {
    /// The unit square of a bitmap, from the bottom left.
    Unit,
    /// A drawing in the units of its SVG, from the top left.
    Down(f64, f64),
    /// A page of another PDF, from the bottom left.
    Up(f64, f64),
}
#[derive(Clone, Copy)]
struct Placement {
    index: usize,
    shape: Shape,
}
struct Embedded {
    id: Ref,
    shape: Shape,
}
#[derive(Default)]
pub(super) struct Images {
    names: BTreeMap<(Uuid, u32, u32), Placement>,
    /// Bitmaps inside vector pictures, by their bytes. A drawing may place
    /// the same one many times.
    #[cfg(feature = "raster")]
    nested: BTreeMap<Uuid, Ref>,
    ids: Vec<Ref>,
    /// The pictures with colours or an original of their own, by file.
    own: Option<BTreeMap<String, OwnColors>>,
    #[cfg(feature = "raster")]
    pub placed: super::placed::Placed,
    /// What the colours of the bitmaps have needed so far.
    #[cfg(feature = "raster")]
    pub colors: super::pictures::Colors,
}
impl Images {
    pub fn write(self, file: &mut File) -> Result<Ref> {
        let mut d = String::from("<<");
        for (i, id) in self.ids.iter().enumerate() {
            write!(d, " /I{i} {id}")?
        }
        d.push_str(" >>");
        file.add(&d)
    }
}
/// How a picture asks to be printed, and the file of its original.
type OwnColors = (serde_json::Value, Option<String>);

impl Output<'_> {
    /// What the resource of this file says for print.
    fn own_colors(&mut self, file: &str) -> Option<OwnColors> {
        let doc = self.book.view.document();
        let table = self.images.own.get_or_insert_with(|| {
            let mut table = BTreeMap::new();
            for r in doc.resources() {
                let (data, Some(file)) = (r.metadata(), r.file()) else { continue };
                let original = data["printFile"].as_str().or(data["bitmap"]["printFileId"].as_str()).map(str::to_owned);
                if original.is_some() || data["printColor"].is_object() {
                    table.entry(file.to_owned()).or_insert_with(|| (data["printColor"].clone(), original));
                }
            }
            table
        });
        table.get(file).cloned()
    }
    pub(super) fn image(&mut self, out: &mut String, img: &Image) -> Result<()> {
        let asset = Asset::read(self.book.view.document(), img, self.book.view.styles().figure_ink());
        #[cfg(feature = "raster")]
        if let Err(Error::Unsupported(_)) = asset
            && let Some(file) = self.document_file(img)
        {
            // A job on a few plates has no way to move the inks of a page.
            if self.inks.job().is_some() {
                self.log.push(crate::Diagnostic::warning(
                    "artworkOffPlates",
                    format!("the placed PDF {file} kept its own inks in a job on a few plates"),
                ));
            }
            return match self.place(&file, None)? {
                Some((id, shape)) => {
                    let placement = self.placement(id, shape);
                    self.set_picture(out, img.destination(), placement, None)
                }
                None => self.picture(out, img.destination(), Asset::blank(img)),
            };
        }
        self.picture(out, img.destination(), asset?)
    }
    /// The file of a figure that is a PDF.
    #[cfg(feature = "raster")]
    fn document_file(&self, img: &Image) -> Option<String> {
        let doc = self.book.view.document();
        let file = img.artwork_file(doc).ok().filter(|_| img.svg.is_none())?;
        doc.file(file).ok().filter(|b| b.starts_with(b"%PDF-")).map(|_| file.to_owned())
    }
    /// The place of an XObject among the resources of the pages.
    #[cfg(feature = "raster")]
    fn placement(&mut self, id: Ref, shape: Shape) -> Placement {
        let index = self.images.ids.iter().position(|known| *known == id).unwrap_or_else(|| {
            self.images.ids.push(id);
            self.images.ids.len() - 1
        });
        Placement { index, shape }
    }
    pub(super) fn vector(&mut self, out: &mut String, r: Rect, svg: &str) -> Result<()> {
        self.picture(out, r, Asset::svg(svg))
    }
    fn picture(&mut self, out: &mut String, r: Rect, asset: Asset) -> Result<()> {
        if r.width <= 0. || r.height <= 0. {
            return Ok(());
        }
        let svg = asset.mime == "image/svg+xml";
        #[cfg(feature = "raster")]
        if let Some(file) = asset.file.as_deref().filter(|_| svg)
            && let Some((id, shape)) = self.master(file)?
        {
            let placement = self.placement(id, shape);
            return self.set_picture(out, r, placement, None);
        }
        let own = asset.file.as_deref().and_then(|f| self.own_colors(f));
        let size = |n: f64| if svg { (n * self.scale * self.options.dpi / 72.).ceil().max(1.) as u32 } else { 0 };
        let mut name = Uuid::new_v5(&Uuid::NAMESPACE_OID, &asset.bytes);
        if let Some((colors, original)) = &own {
            // Two pictures of one file can ask for different inks.
            name = Uuid::new_v5(&name, format!("{colors} {original:?}").as_bytes());
        }
        let key = (name, size(r.width), size(r.height));
        let reusable = (key.0, 0, 0);
        let placement = if let Some(&p) = self.images.names.get(&reusable).or_else(|| self.images.names.get(&key)) {
            p
        } else {
            let Embedded { id, shape } = self.embed(&asset, own, svg, key.1, key.2)?;
            let p = Placement { index: self.images.ids.len(), shape };
            self.images.ids.push(id);
            self.images.names.insert(if matches!(shape, Shape::Unit) { key } else { reusable }, p);
            p
        };
        self.set_picture(out, r, placement, asset.stencil)
    }
    fn set_picture(
        &mut self,
        out: &mut String,
        r: Rect,
        placement: Placement,
        stencil: Option<crate::Color>,
    ) -> Result<()> {
        let r = super::path::points(r, self.scale);
        // A stencil prints in the ink of its color, on its own plate.
        let mut paint = String::new();
        self.inks.knock();
        if let Some(color) = stencil {
            if self.inks.hides(color) {
                return Ok(());
            }
            self.inks.set(&mut paint, color, false, false)?;
        }
        let (w, h, y) = match placement.shape {
            Shape::Unit => (r.width, -r.height, r.bottom()),
            Shape::Down(w, h) => (r.width / w, r.height / h, r.y),
            Shape::Up(w, h) => (r.width / w, -r.height / h, r.bottom()),
        };
        writeln!(out, "q {paint}{} 0 0 {} {} {} cm /I{} Do Q", Num(w), Num(h), Num(r.x), Num(y), placement.index)?;
        Ok(())
    }
    /// One bit for each pixel that is at least half opaque. It needs no
    /// transparency, so every PDF profile takes it.
    #[cfg(feature = "raster")]
    fn stencil(&mut self, bitmap: &crate::publication::raster::Bitmap) -> Result<Embedded> {
        let row = bitmap.width.div_ceil(8) as usize;
        let mut bits = vec![0xffu8; row * bitmap.height as usize];
        for (i, _) in bitmap.rgba.as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| p[3] >= 128) {
            let (x, y) = (i % bitmap.width as usize, i / bitmap.width as usize);
            bits[y * row + x / 8] &= !(0x80 >> (x % 8));
        }
        let (w, h) = (bitmap.width, bitmap.height);
        let fields =
            format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ImageMask true /BitsPerComponent 1");
        Ok(Embedded { id: self.file.stream(&fields, &bits, true)?, shape: Shape::Unit })
    }
    #[cfg(not(feature = "raster"))]
    fn embed(
        &mut self,
        _asset: &Asset,
        _own: Option<OwnColors>,
        _svg: bool,
        _width: u32,
        _height: u32,
    ) -> Result<Embedded> {
        Err(Error::Unsupported("enable raster to include images in PDF".into()))
    }
    #[cfg(feature = "raster")]
    fn embed(&mut self, asset: &Asset, own: Option<OwnColors>, svg: bool, width: u32, height: u32) -> Result<Embedded> {
        use crate::{Diagnostic, color::picture::ImageColor, publication::raster::codec};
        let (w, h, mut pixels) = if svg {
            self.cancel.check()?;
            let tree = codec::parse_svg(self.book.view, &asset.bytes, self.options.max_pixels)?;
            let size = tree.size();
            let Some(reason) = self.vector_fallback(tree.root(), 0)? else {
                self.inks.single = asset.ink.and_then(|c| self.inks.plate(c));
                let id = self.write_painted_vector(&tree, &asset.bytes);
                self.inks.clear_figure();
                return Ok(Embedded { id: id?, shape: Shape::Down(size.width().into(), size.height().into()) });
            };
            if u64::from(width) * u64::from(height) > self.options.max_pixels {
                return Err(Error::Limit("raster pixels"));
            }
            if reason == "opaque profile" {
                self.log
                    .push(Diagnostic::warning("pdfaTransparency", "flattened SVG transparency for an opaque target"));
            }
            let mut canvas = resvg::tiny_skia::Pixmap::new(width, height).ok_or(Error::Limit("raster pixels"))?;
            let transform =
                resvg::tiny_skia::Transform::from_scale(width as f32 / size.width(), height as f32 / size.height());
            resvg::render(&tree, transform, &mut canvas.as_mut());
            self.log.push(Diagnostic::warning(
                "pdfRasterizedSvg",
                format!("rendered SVG at {width} by {height} pixels ({reason})"),
            ));
            (width, height, canvas.take())
        } else {
            if asset.stencil.is_some() {
                let bitmap = codec::decode(&asset.bytes, self.options.max_pixels)?;
                return self.stencil(&bitmap);
            }
            let (own, original) = own.unwrap_or_default();
            let colors = ImageColor::resolve(&self.inks.policy.pictures, &own);
            if let Some(original) = original {
                match self.original(&original, &colors) {
                    Err(Error::Cancelled) => return Err(Error::Cancelled),
                    Ok(id) => return Ok(Embedded { id, shape: Shape::Unit }),
                    Err(e) => self.log.push(Diagnostic::warning(
                        "pictureOriginalUnreadable",
                        format!("printed the preview of {original}, whose original cannot be read: {e}"),
                    )),
                }
            }
            return Ok(Embedded { id: self.bitmap(&asset.bytes, &colors)?, shape: Shape::Unit });
        };
        for px in pixels.as_chunks_mut::<4>().0 {
            let a = u32::from(px[3]);
            if a != 0 && a != 255 {
                px[..3].iter_mut().for_each(|v| *v = ((u32::from(*v) * 255 + a / 2) / a).min(255) as u8);
            }
        }
        Ok(Embedded { id: self.pixels((w, h), pixels, None)?, shape: Shape::Unit })
    }
    /// A bitmap carried inside a vector picture, in the unit square.
    #[cfg(feature = "raster")]
    pub(super) fn nested(&mut self, bytes: &[u8]) -> Result<Ref> {
        let key = Uuid::new_v5(&Uuid::NAMESPACE_OID, bytes);
        if let Some(&id) = self.images.nested.get(&key) {
            return Ok(id);
        }
        let colors = crate::color::picture::ImageColor::resolve(&self.inks.policy.pictures, &serde_json::Value::Null);
        let id = self.bitmap(bytes, &colors)?;
        self.images.nested.insert(key, id);
        Ok(id)
    }
}
