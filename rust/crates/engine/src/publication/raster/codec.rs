use super::super::{Format, media::Asset};
use super::Bitmap;
use crate::{Error, Result, Snapshot};
use image::{
    ExtendedColorType, ImageEncoder, ImageReader,
    codecs::{jpeg::JpegEncoder, png::PngEncoder, webp::WebPEncoder},
};
use resvg::{tiny_skia as sk, usvg};
use std::io::Cursor;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

fn codec(e: impl std::fmt::Display) -> Error {
    Error::Export(e.to_string())
}
pub(super) fn guard(width: u32, height: u32, limit: u64) -> Result<usize> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > limit || width > 1_048_576 || height > 1_048_576 || pixels > (isize::MAX as u64) / 4 {
        return Err(Error::Limit("raster pixels"));
    }
    Ok((pixels * 4) as usize)
}
pub(crate) fn decode(bytes: &[u8], limit: u64) -> Result<Bitmap> {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1_048_576);
    limits.max_image_height = Some(1_048_576);
    let read = || ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(codec);
    let (width, height) = read()?.into_dimensions().map_err(codec)?;
    guard(width, height, limit)?;
    let mut r = read()?;
    r.limits(limits);
    let data = r.decode().map_err(codec)?.into_rgba8();
    if data.dimensions() != (width, height) {
        return Err(Error::Export("image size changed during decoding".into()));
    }
    Ok(Bitmap { x: 0, y: 0, width, height, rgba: data.into_raw() })
}
impl Bitmap {
    /// Encode straight-alpha pixels without consulting a host codec.
    pub fn encode(&self, format: Format, quality: u8) -> Result<Vec<u8>> {
        if self.rgba.len() != guard(self.width, self.height, u64::MAX)? {
            return Err(Error::Export("invalid RGBA buffer length".into()));
        }
        let mut bytes = Vec::new();
        match format {
            Format::Png => {
                PngEncoder::new(&mut bytes).write_image(&self.rgba, self.width, self.height, ExtendedColorType::Rgba8)
            }
            Format::WebP => WebPEncoder::new_lossless(&mut bytes).write_image(
                &self.rgba,
                self.width,
                self.height,
                ExtendedColorType::Rgba8,
            ),
            Format::Jpeg => {
                if !(1..=100).contains(&quality) {
                    return Err(Error::Configuration("JPEG quality must be in 1..=100".into()));
                }
                let rgb = self.on_white();
                JpegEncoder::new_with_quality(&mut bytes, quality).write_image(
                    &rgb,
                    self.width,
                    self.height,
                    ExtendedColorType::Rgb8,
                )
            }
            _ => return Err(Error::Unsupported("bitmap encoder".into())),
        }
        .map_err(codec)?;
        Ok(bytes)
    }
    pub(crate) fn on_white(&self) -> Vec<u8> {
        let mut rgb = Vec::with_capacity(self.rgba.len() / 4 * 3);
        for &[r, g, b, a] in self.rgba.as_chunks::<4>().0 {
            let alpha = u32::from(a);
            for v in [r, g, b] {
                rgb.push(((u32::from(v) * alpha + 255 * (255 - alpha) + 127) / 255) as u8);
            }
        }
        rgb
    }
    fn pixmap(mut self) -> Result<sk::Pixmap> {
        for [r, g, b, a] in self.rgba.as_chunks_mut::<4>().0 {
            for val in [r, g, b] {
                *val = ((u32::from(*val) * u32::from(*a) + 127) / 255) as u8;
            }
        }
        sk::IntSize::from_wh(self.width, self.height)
            .and_then(|size| sk::Pixmap::from_vec(self.rgba, size))
            .ok_or(Error::Limit("image dimensions"))
    }
}

pub(super) enum Picture {
    Pixels(sk::Pixmap),
    Vector(Box<usvg::Tree>, usize),
}
impl Picture {
    pub fn read(view: &Snapshot, asset: &Asset, limit: u64) -> Result<Self> {
        if asset.mime == "image/svg+xml" {
            let tree = parse_svg(view, &asset.bytes)?;
            Ok(Self::Vector(Box::new(tree), asset.bytes.len()))
        } else {
            Self::bitmap(asset, limit)
        }
    }
    pub(super) fn bitmap(asset: &Asset, limit: u64) -> Result<Self> {
        Ok(Self::Pixels(decode(&asset.bytes, limit)?.pixmap()?))
    }
    pub fn size(&self) -> (f64, f64) {
        match self {
            Self::Pixels(p) => (p.width().into(), p.height().into()),
            Self::Vector(tree, _) => (tree.size().width().into(), tree.size().height().into()),
        }
    }
    pub fn charge(&self) -> usize {
        match self {
            Self::Pixels(b) => b.data().len(),
            Self::Vector(_, size) => size.saturating_mul(16),
        }
    }
}

/// Never let a URI in artwork become a filesystem lookup. Until a nested
/// image provider is supplied, report embedded dependencies to the caller.
pub(crate) fn parse_svg(view: &Snapshot, bytes: &[u8]) -> Result<usvg::Tree> {
    read_svg(Some(view), bytes)
}

pub(crate) fn read_svg(view: Option<&Snapshot>, bytes: &[u8]) -> Result<usvg::Tree> {
    let text = std::str::from_utf8(bytes).map_err(codec)?;
    let denied = AtomicBool::new(false);
    let mut options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_string: Box::new(|_, _| {
                denied.store(true, Ordering::Relaxed);
                None
            }),
            resolve_data: Box::new(|_, _, _| {
                denied.store(true, Ordering::Relaxed);
                None
            }),
        },
        font_family: view.map_or_else(String::new, |v| v.styles().body.text.family.to_string()),
        ..Default::default()
    };
    if let Some(view) = view {
        for (_, face) in view.fonts().iter() {
            options.fontdb_mut().load_font_source(usvg::fontdb::Source::Binary(Arc::new(face.bytes().clone())));
        }
    } else {
        let tree = roxmltree::Document::parse_with_options(
            text,
            roxmltree::ParsingOptions { nodes_limit: 1_000_000, ..Default::default() },
        )
        .map_err(codec)?;
        if tree.descendants().any(|e| e.has_tag_name("text") || e.has_tag_name("foreignObject")) {
            return Err(Error::Unsupported("source-only SVG conversion needs outlined text".into()));
        }
    }
    let tree = usvg::Tree::from_str(text, &options).map_err(codec)?;
    if denied.load(Ordering::Relaxed) {
        return Err(Error::Unsupported("nested SVG image dependency".into()));
    }
    Ok(tree)
}

pub(crate) fn illustration(bytes: &[u8], svg: bool, dimensions: [Option<f64>; 2], limit: u64) -> Result<Bitmap> {
    if !svg {
        return decode(bytes, limit);
    }
    let tree = read_svg(None, bytes)?;
    let size = tree.size();
    // The scholarly CLI renders an SVG at 300 dpi over CSS pixel dimensions.
    let dots = |specified: Option<f64>, intrinsic: f32| {
        (specified.filter(|v| v.is_finite() && *v > 0.).unwrap_or(f64::from(intrinsic)) * 300. / 96.).round().max(1.)
            as u32
    };
    let (width, height) = (dots(dimensions[0], size.width()), dots(dimensions[1], size.height()));
    let mut rgba = render_svg(&tree, width, height, limit)?.take();
    for [r, g, b, a] in rgba.as_chunks_mut::<4>().0 {
        if *a == 0 || *a == 255 {
            continue;
        }
        for val in [r, g, b] {
            *val = ((u32::from(*val) * 255 + u32::from(*a) / 2) / u32::from(*a)).min(255) as u8;
        }
    }
    Ok(Bitmap { x: 0, y: 0, width, height, rgba })
}

pub(crate) fn render_svg(tree: &usvg::Tree, width: u32, height: u32, limit: u64) -> Result<sk::Pixmap> {
    let size = tree.size();
    guard(width, height, limit)?;
    let mut image = sk::Pixmap::new(width, height).ok_or(Error::Limit("raster pixels"))?;
    let scale = sk::Transform::from_row(width as f32 / size.width(), 0., 0., height as f32 / size.height(), 0., 0.);
    resvg::render(tree, scale, &mut image.as_mut());
    Ok(image)
}
impl Bitmap {
    /// Encode a baseline little-endian RGB TIFF with one uncompressed
    /// strip. Flatten translucent pixels onto white at the specified DPI.
    pub fn encode_tiff(&self, dpi: u32) -> Result<Vec<u8>> {
        let expected = guard(self.width, self.height, u64::MAX)?;
        if expected != self.rgba.len() || dpi == 0 {
            return Err(Error::Export("invalid TIFF pixels or resolution".into()));
        }
        let bytes = u32::try_from(expected / 4 * 3).map_err(|_| Error::Limit("TIFF strip"))?;
        let size = bytes.checked_add(180).ok_or(Error::Limit("classic TIFF offsets"))?;
        let mut out = Vec::with_capacity(size as usize);
        out.extend_from_slice(b"II\x2a\0\x08\0\0\0\x0c\0");
        for (tag, kind, count, value) in [
            (256u16, 4u16, 1u32, self.width),
            (257, 4, 1, self.height),
            (258, 3, 3, 158),
            (259, 3, 1, 1),
            (262, 3, 1, 2),
            (273, 4, 1, 180),
            (277, 3, 1, 3),
            (278, 4, 1, self.height),
            (279, 4, 1, bytes),
            (282, 5, 1, 164),
            (283, 5, 1, 172),
            (296, 3, 1, 2),
        ] {
            out.extend(tag.to_le_bytes());
            out.extend(kind.to_le_bytes());
            out.extend(count.to_le_bytes());
            out.extend(value.to_le_bytes());
        }
        out.extend(0u32.to_le_bytes());
        for _ in 0..3 {
            out.extend(8u16.to_le_bytes());
        }
        for _ in 0..2 {
            out.extend(dpi.to_le_bytes());
            out.extend(1u32.to_le_bytes());
        }
        out.extend(self.on_white());
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_media_cannot_implicitly_open_a_path() {
        let mut engine = crate::Engine::new();
        let data: &[u8] = include_bytes!("../../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
        engine.register_font("EB Garamond", data).unwrap();
        let view = engine.compose(&crate::Document::markdown("Reader.")).unwrap();
        let linked=br#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100" height="100"><image xlink:href="../linked.png" width="100" height="100"/></svg>"#;
        assert!(matches!(parse_svg(&view, linked), Err(Error::Unsupported(_))));
        assert!(decode(b"not an image", 100).is_err());
    }
}
