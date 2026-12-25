use super::{
    Output,
    file::{File, Num, Ref},
};
use crate::{Error, Rect, Result, publication::media::Asset, vdt::Image};
use std::{collections::BTreeMap, fmt::Write};
use uuid::Uuid;

#[derive(Clone, Copy)]
struct Placement {
    index: usize,
    // Raster XObjects have a unit square and a bottom-left origin.
    // Vector forms retain the top-left origin and units of the SVG.
    vector: Option<(f64, f64)>,
}
struct Embedded {
    id: Ref,
    vector: Option<(f64, f64)>,
}
#[derive(Default)]
pub(super) struct Images {
    names: BTreeMap<(Uuid, u32, u32), Placement>,
    /// Bitmaps inside vector pictures, by their bytes. A drawing may place
    /// the same one many times.
    #[cfg(feature = "raster")]
    nested: BTreeMap<Uuid, Ref>,
    ids: Vec<Ref>,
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
impl Output<'_> {
    pub(super) fn image(&mut self, out: &mut String, img: &Image) -> Result<()> {
        let asset = Asset::read(self.book.view.document(), img, self.book.view.styles().figure_ink())?;
        self.picture(out, img.destination(), asset)
    }
    pub(super) fn vector(&mut self, out: &mut String, r: Rect, svg: &str) -> Result<()> {
        self.picture(out, r, Asset::svg(svg))
    }
    fn picture(&mut self, out: &mut String, r: Rect, asset: Asset) -> Result<()> {
        if r.width <= 0. || r.height <= 0. {
            return Ok(());
        }
        let svg = asset.mime == "image/svg+xml";
        let size = |n: f64| if svg { (n * self.scale * self.options.dpi / 72.).ceil().max(1.) as u32 } else { 0 };
        let key = (Uuid::new_v5(&Uuid::NAMESPACE_OID, &asset.bytes), size(r.width), size(r.height));
        let reusable = (key.0, 0, 0);
        let placement = if let Some(&p) = self.images.names.get(&reusable).or_else(|| self.images.names.get(&key)) {
            p
        } else {
            let Embedded { id, vector } = self.embed(&asset, svg, key.1, key.2)?;
            let p = Placement { index: self.images.ids.len(), vector };
            self.images.ids.push(id);
            self.images.names.insert(if vector.is_some() { reusable } else { key }, p);
            p
        };
        let r = super::path::points(r, self.scale);
        // A stencil prints in the ink of its color, on its own plate.
        let mut paint = String::new();
        if let Some(color) = asset.stencil {
            self.inks.set(&mut paint, color, false, false)?;
        }
        let (w, h, y) = if let Some((w, h)) = placement.vector {
            (r.width / w, r.height / h, r.y)
        } else {
            (r.width, -r.height, r.bottom())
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
        Ok(Embedded { id: self.file.stream(&fields, &bits, true)?, vector: None })
    }
    #[cfg(not(feature = "raster"))]
    fn embed(&mut self, _asset: &Asset, _svg: bool, _width: u32, _height: u32) -> Result<Embedded> {
        Err(Error::Unsupported("enable raster to include images in PDF".into()))
    }
    #[cfg(feature = "raster")]
    fn embed(&mut self, asset: &Asset, svg: bool, width: u32, height: u32) -> Result<Embedded> {
        use crate::{Diagnostic, publication::raster::codec};
        let (w, h, pixels) = if svg {
            self.cancel.check()?;
            let tree = codec::parse_svg(self.book.view, &asset.bytes, self.options.max_pixels)?;
            let size = tree.size();
            let Some(reason) = self.vector_fallback(tree.root(), 0)? else {
                self.inks.single = asset.ink.and_then(|c| self.inks.plate(c));
                let id = self.write_vector(&tree);
                self.inks.single = None;
                return Ok(Embedded { id: id?, vector: Some((size.width().into(), size.height().into())) });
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
            if asset.stencil.is_none()
                && let Some(id) = self.carry(&asset.bytes)?
            {
                return Ok(Embedded { id, vector: None });
            }
            let bitmap = codec::decode(&asset.bytes, self.options.max_pixels)?;
            if asset.stencil.is_some() {
                return self.stencil(&bitmap);
            }
            (bitmap.width, bitmap.height, bitmap.rgba)
        };
        Ok(Embedded { id: self.bitmap((w, h), &pixels, svg)?, vector: None })
    }
    /// A bitmap carried inside a vector picture, in the unit square.
    #[cfg(feature = "raster")]
    pub(super) fn nested(&mut self, bytes: &[u8]) -> Result<Ref> {
        let key = Uuid::new_v5(&Uuid::NAMESPACE_OID, bytes);
        if let Some(&id) = self.images.nested.get(&key) {
            return Ok(id);
        }
        let id = if let Some(id) = self.carry(bytes)? {
            id
        } else {
            let image = crate::publication::raster::codec::decode(bytes, self.options.max_pixels)?;
            self.bitmap((image.width, image.height), &image.rgba, false)?
        };
        self.images.nested.insert(key, id);
        Ok(id)
    }
    /// A picture whose file is already what this PDF needs.
    #[cfg(feature = "raster")]
    fn carry(&mut self, bytes: &[u8]) -> Result<Option<Ref>> {
        use super::ColorSpace;
        self.cancel.check()?;
        if self.inks.press.is_some() {
            return Ok(None);
        }
        let found = super::carried::read(bytes, self.options.max_pixels)?.filter(|c| match self.target.space {
            ColorSpace::Rgb => true,
            ColorSpace::Grayscale => c.grey,
            ColorSpace::Cmyk => false,
        });
        let Some(c) = found else { return Ok(None) };
        let fields = format!("/Type /XObject /Subtype /Image /Width {} /Height {} {}", c.width, c.height, c.fields);
        self.file.stream(&fields, &c.data, false).map(Some)
    }
    #[cfg(feature = "raster")]
    fn bitmap(&mut self, (w, h): (u32, u32), pixels: &[u8], premultiplied: bool) -> Result<Ref> {
        let mut data = Vec::with_capacity(pixels.len());
        let mut alpha = Vec::new();
        let mut opaque = true;
        let space = self.target.space;
        let mut grey = self.inks.press.is_none() && space == super::ColorSpace::Rgb;
        for (i, &[r, g, b, a]) in pixels.as_chunks::<4>().0.iter().enumerate() {
            if i % 65536 == 0 {
                self.cancel.check()?
            }
            let straight = |n: u8| {
                if !premultiplied || a == 0 || a == 255 {
                    n
                } else {
                    ((u32::from(n) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                }
            };
            let c = self.inks.flatten(crate::Color { r: straight(r), g: straight(g), b: straight(b), a })?;
            if !self.target.classic() {
                alpha.push(c.a);
                opaque &= c.a == 255
            }
            if let Some(t) = &self.inks.press {
                let process = t.from_rgb(c.channels());
                data.extend_from_slice(&process.map(|v| (v * 255.).round() as u8));
            } else if space == super::ColorSpace::Grayscale {
                data.push((super::inks::luma(c) * 255.).round() as u8);
            } else {
                grey &= c.r == c.g && c.g == c.b;
                data.extend_from_slice(&[c.r, c.g, c.b])
            }
        }
        let fields = format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /BitsPerComponent 8");
        let mask = if opaque {
            String::new()
        } else {
            let id = self.file.stream(&format!("{fields} /ColorSpace /DeviceGray"), &alpha, true)?;
            format!(" /SMask {id}")
        };
        let space = if grey {
            data = data.iter().step_by(3).copied().collect();
            "DeviceGray"
        } else {
            space.device()
        };
        self.file.stream(&format!("{fields} /ColorSpace /{space}{mask}"), &data, true)
    }
}
