use super::{
    Output,
    file::{File, Num, Ref},
};
use crate::{Error, Rect, Result, publication::media::Asset, vdt::Image};
use std::{collections::BTreeMap, fmt::Write};
use uuid::Uuid;

#[derive(Default)]
pub(super) struct Images {
    names: BTreeMap<(Uuid, u32, u32), usize>,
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
        let asset = Asset::read(self.book.view.document(), img)?;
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
        let index = if let Some(&id) = self.images.names.get(&key) {
            id
        } else {
            let id = self.embed(&asset, svg, key.1, key.2)?;
            let index = self.images.ids.len();
            self.images.ids.push(id);
            self.images.names.insert(key, index);
            index
        };
        writeln!(out, "q {} 0 0 {} {} {} cm /I{index} Do Q", Num(r.width), Num(-r.height), Num(r.x), Num(r.bottom()))?;
        Ok(())
    }
    #[cfg(not(feature = "raster"))]
    fn embed(&mut self, _asset: &Asset, _svg: bool, _width: u32, _height: u32) -> Result<Ref> {
        Err(Error::Unsupported("enable raster to include images in PDF".into()))
    }
    #[cfg(feature = "raster")]
    fn embed(&mut self, asset: &Asset, svg: bool, width: u32, height: u32) -> Result<Ref> {
        use crate::{Color, Diagnostic, publication::raster::codec};
        let original;
        let (w, h, pixels) = if svg {
            if u64::from(width) * u64::from(height) > self.options.max_pixels {
                return Err(Error::Limit("raster pixels"));
            }
            let tree = codec::parse_svg(self.book.view, &asset.bytes)?;
            let size = tree.size();
            let mut canvas = resvg::tiny_skia::Pixmap::new(width, height).ok_or(Error::Limit("raster pixels"))?;
            let transform =
                resvg::tiny_skia::Transform::from_scale(width as f32 / size.width(), height as f32 / size.height());
            resvg::render(&tree, transform, &mut canvas.as_mut());
            original = canvas.take();
            self.log
                .push(Diagnostic::warning("pdfRasterizedSvg", format!("rendered SVG at {width} by {height} pixels")));
            (width, height, original)
        } else {
            let bitmap = codec::decode(&asset.bytes, self.options.max_pixels)?;
            (bitmap.width, bitmap.height, bitmap.rgba)
        };
        let mut data = Vec::with_capacity(pixels.len());
        let mut alpha = Vec::new();
        let mut opaque = true;
        let space = self.target.space;
        for (i, &[r, g, b, a]) in pixels.as_chunks::<4>().0.iter().enumerate() {
            if i % 65536 == 0 {
                self.cancel.check()?
            }
            let straight = |n: u8| {
                if !svg || a == 0 || a == 255 {
                    n
                } else {
                    ((u32::from(n) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                }
            };
            let c = self.inks.flatten(Color { r: straight(r), g: straight(g), b: straight(b), a })?;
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
        let space = space.device();
        self.file.stream(&format!("{fields} /ColorSpace /{space}{mask}"), &data, true)
    }
}
