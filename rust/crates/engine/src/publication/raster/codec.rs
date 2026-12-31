use super::super::{Format, media::Asset};
use super::Bitmap;
use crate::{Error, FontLibrary, Result, Snapshot};
use image::{
    ExtendedColorType, ImageEncoder, ImageReader,
    codecs::{jpeg::JpegEncoder, png::PngEncoder, webp::WebPEncoder},
};
use resvg::{tiny_skia as sk, usvg};
use std::io::Cursor;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, Ordering},
};

pub(super) fn codec(e: impl std::fmt::Display) -> Error {
    Error::Export(e.to_string())
}
pub(crate) fn guard(width: u32, height: u32, limit: u64) -> Result<usize> {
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
/// The pixels of a picture that has some transparency. The header of an
/// opaque one says so, and its pixels are not read.
pub(crate) fn translucent(bytes: &[u8]) -> Option<Bitmap> {
    if bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let decoder = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?.into_decoder().ok()?;
    if !image::ImageDecoder::color_type(&decoder).has_alpha() {
        return None;
    }
    let picture = decode(bytes, 1 << 28).ok()?;
    picture.rgba.as_chunks::<4>().0.iter().any(|p| p[3] < 255).then_some(picture)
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

/// A bitmap and its halves. Sampling a few pixels of a large picture for
/// each device pixel would break its fine lines, so a strong reduction
/// starts from the smallest half that is still larger than the result.
pub(super) struct Pyramid {
    pub full: sk::Pixmap,
    halves: OnceLock<Vec<sk::Pixmap>>,
}
impl Pyramid {
    fn new(full: sk::Pixmap) -> Self {
        Self { full, halves: OnceLock::new() }
    }
    /// The level for a drawing with this many device pixels per pixel.
    pub fn level(&self, scale: f64) -> &sk::Pixmap {
        if scale.is_nan() || scale > 0.5 || scale <= 0. {
            return &self.full;
        }
        let halves = self.halves.get_or_init(|| {
            let mut all: Vec<sk::Pixmap> = Vec::new();
            while let Some(next) = half(all.last().unwrap_or(&self.full)) {
                all.push(next);
            }
            all
        });
        let depth = (-scale.log2()).floor() as usize;
        halves.get(..depth.min(halves.len())).and_then(<[_]>::last).unwrap_or(&self.full)
    }
}
/// Average each square of four pixels. Alpha is already multiplied in.
fn half(from: &sk::Pixmap) -> Option<sk::Pixmap> {
    let (w, h) = (from.width() as usize, from.height() as usize);
    if w.min(h) < 2 {
        return None;
    }
    let mut to = sk::Pixmap::new(w.div_ceil(2) as u32, h.div_ceil(2) as u32)?;
    let source = from.data().as_chunks::<4>().0;
    for (y, row) in to.data_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w.div_ceil(2)).enumerate() {
        let above = &source[2 * y * w..][..w];
        let below = &source[(2 * y + 1).min(h - 1) * w..][..w];
        for (x, pixel) in row.iter_mut().enumerate() {
            let (left, right) = (2 * x, (2 * x + 1).min(w - 1));
            for (c, value) in pixel.iter_mut().enumerate() {
                let sum = [above[left][c], above[right][c], below[left][c], below[right][c]];
                *value = ((sum.into_iter().map(u32::from).sum::<u32>() + 2) / 4) as u8;
            }
        }
    }
    Some(to)
}

pub(super) enum Picture {
    Pixels(Pyramid),
    Vector(Box<usvg::Tree>, usize),
}
impl Picture {
    pub fn read(view: &Snapshot, asset: &Asset, limit: u64) -> Result<Self> {
        if asset.mime == "image/svg+xml" {
            let tree = parse_svg(view, &asset.bytes, limit)?;
            Ok(Self::Vector(Box::new(tree), asset.bytes.len()))
        } else {
            Self::bitmap(asset, limit)
        }
    }
    pub(super) fn bitmap(asset: &Asset, limit: u64) -> Result<Self> {
        Ok(Self::Pixels(Pyramid::new(decode(&asset.bytes, limit)?.pixmap()?)))
    }
    pub fn size(&self) -> (f64, f64) {
        match self {
            Self::Pixels(p) => (p.full.width().into(), p.full.height().into()),
            Self::Vector(tree, _) => (tree.size().width().into(), tree.size().height().into()),
        }
    }
    pub fn charge(&self) -> usize {
        match self {
            Self::Pixels(b) => b.full.data().len() / 3 * 4,
            Self::Vector(_, size) => size.saturating_mul(16),
        }
    }
}

/// Never let a URI in artwork become a filesystem lookup. Only bitmaps
/// carried inside the drawing itself are read, each within the pixel limit.
pub(crate) fn parse_svg(view: &Snapshot, bytes: &[u8], limit: u64) -> Result<usvg::Tree> {
    read_svg(Some((view.fonts(), &view.styles().body.text.family)), bytes, limit)
}

fn embedded(data: Arc<Vec<u8>>, limit: u64) -> Option<usvg::ImageKind> {
    let (width, height) = crate::media::ImageInfo::read(&data)?.pixels?;
    guard(width, height, limit).ok()?;
    Some(match data.as_slice() {
        [0x89, b'P', ..] => usvg::ImageKind::PNG(data),
        [0xff, 0xd8, ..] => usvg::ImageKind::JPEG(data),
        [b'G', b'I', b'F', ..] => usvg::ImageKind::GIF(data),
        _ => usvg::ImageKind::WEBP(data),
    })
}

/// Letters need the faces of the book and the family of its body.
pub(crate) fn read_svg(faces: Option<(&FontLibrary, &str)>, bytes: &[u8], limit: u64) -> Result<usvg::Tree> {
    let source = crate::media::svg::screen(std::str::from_utf8(bytes).map_err(codec)?);
    let text = source.as_ref();
    let denied = AtomicBool::new(false);
    let mut options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_string: Box::new(|_, _| {
                denied.store(true, Ordering::Relaxed);
                None
            }),
            resolve_data: Box::new(|_, data, _| {
                let image = embedded(data, limit);
                denied.fetch_or(image.is_none(), Ordering::Relaxed);
                image
            }),
        },
        font_family: faces.map_or_else(String::new, |f| f.1.to_owned()),
        ..Default::default()
    };
    if let Some((library, body)) = faces {
        let fonts = options.fontdb_mut();
        super::faces::register(fonts, library);
        super::faces::carried(fonts, library, text);
        let mut names = library.iter().map(|(_, face)| &face.descriptor().family);
        let first = names.next();
        let usual = first.map(|n| {
            if n.eq_ignore_ascii_case(body) { n } else { names.find(|n| n.eq_ignore_ascii_case(body)).unwrap_or(n) }
        });
        let usual = usual.map(|n| n.to_string());
        // A family that the book does not carry would lose its letters.
        if let Some(name) = usual {
            fonts.set_serif_family(&name);
            fonts.set_sans_serif_family(&name);
            fonts.set_monospace_family(&name);
            fonts.set_cursive_family(&name);
            fonts.set_fantasy_family(name);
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
        return Err(Error::Unsupported("image inside an SVG picture".into()));
    }
    Ok(tree)
}

pub(crate) fn illustration(bytes: &[u8], svg: bool, dimensions: [Option<f64>; 2], limit: u64) -> Result<Bitmap> {
    if !svg {
        return decode(bytes, limit);
    }
    let tree = read_svg(None, bytes, limit)?;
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
    fn letters_and_bitmaps_inside_a_drawing_are_kept() {
        let mut engine = crate::Engine::new();
        let data: &[u8] = include_bytes!("../../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
        engine.register_font("EB Garamond", data).unwrap();
        let view = engine.compose(&crate::Document::markdown("Reader.")).unwrap();
        let dark = |body: &str| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="40" height="20">{body}</svg>"#
            );
            let tree = parse_svg(&view, svg.as_bytes(), 100)?;
            Ok::<_, Error>(render_svg(&tree, 40, 20, 1000)?.data().iter().filter(|&&n| n != 0).count())
        };
        let text = r#"<text y="15" font-size="12" font-family="'No such face', sans-serif">978</text>"#;
        assert!(dark(text).unwrap() > 50);
        let picture = |side: u32| {
            let rgba = [9, 9, 9, 255].repeat((side * side) as usize);
            let png = Bitmap { x: 0, y: 0, width: side, height: side, rgba }.encode(Format::Png, 90).unwrap();
            let uri = {
                use base64::Engine as _;
                base64::engine::general_purpose::STANDARD.encode(&png)
            };
            dark(&format!(r#"<image width="10" height="10" xlink:href="data:image/png;base64,{uri}"/>"#))
        };
        assert_eq!(picture(2).unwrap(), 400);
        // More pixels than the caller allows.
        assert!(matches!(picture(11), Err(Error::Unsupported(_))));
    }
    #[test]
    fn a_strong_reduction_keeps_fine_lines() {
        // One black column in eight, on white.
        let rgba = (0..64 * 64).flat_map(|i| if i % 8 == 3 { [0, 0, 0, 255] } else { [255; 4] }).collect();
        let picture = Pyramid::new(Bitmap { x: 0, y: 0, width: 64, height: 64, rgba }.pixmap().unwrap());
        assert_eq!(picture.level(1.).width(), 64);
        assert_eq!(picture.level(0.3).width(), 32);
        let small = picture.level(0.125);
        assert_eq!(small.width(), 8);
        assert!(small.pixels().iter().all(|p| (221..=225).contains(&p.red())), "{:?}", small.pixels()[0]);
        assert_eq!(picture.level(1e-9).width(), 1);
    }
    #[test]
    fn embedded_media_cannot_implicitly_open_a_path() {
        let mut engine = crate::Engine::new();
        let data: &[u8] = include_bytes!("../../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
        engine.register_font("EB Garamond", data).unwrap();
        let view = engine.compose(&crate::Document::markdown("Reader.")).unwrap();
        let linked=br#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100" height="100"><image xlink:href="../linked.png" width="100" height="100"/></svg>"#;
        assert!(matches!(parse_svg(&view, linked, 100), Err(Error::Unsupported(_))));
        assert!(decode(b"not an image", 100).is_err());
    }
}
