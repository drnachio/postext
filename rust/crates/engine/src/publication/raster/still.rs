//! A bitmap of the project, reduced and written again to weigh less. The
//! profile of its colours goes with it.
use super::codec::{codec, guard};
use crate::{Error, Result};
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageReader,
    codecs::{png::PngEncoder, webp::WebPEncoder},
    imageops::{self, FilterType},
};
use std::io::Cursor;

pub(in crate::publication) struct Still {
    pixels: DynamicImage,
    profile: Option<Vec<u8>>,
}

/// Components of a JPEG, from its frame header.
fn components(bytes: &[u8]) -> Option<u8> {
    let mut at = 2;
    loop {
        let &[0xff, marker] = bytes.get(at..at + 2)? else { return None };
        // A marker can have bytes of filling before it.
        if marker == 0xff {
            at += 1;
            continue;
        }
        if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
            return bytes.get(at + 9).copied();
        }
        let &[high, low] = bytes.get(at + 2..at + 4)? else { return None };
        at += 2 + usize::from(u16::from_be_bytes([high, low]));
    }
}
/// Whether a picture moves, which one bitmap would lose.
fn moves(bytes: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(4096)];
    let name: &[u8] = if start.starts_with(b"\x89PNG") {
        b"acTL"
    } else if start.starts_with(b"RIFF") {
        b"ANIM"
    } else {
        return false;
    };
    start.windows(4).any(|w| w == name)
}

impl Still {
    /// Nothing for a picture that has to stay as it is: one that moves or
    /// that has the inks of a press.
    pub fn read(bytes: &[u8], limit: u64) -> Result<Option<Self>> {
        if moves(bytes) || bytes.starts_with(b"\xff\xd8") && !matches!(components(bytes), Some(1 | 3)) {
            return Ok(None);
        }
        let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(codec)?;
        let mut decoder = reader.into_decoder().map_err(codec)?;
        let (width, height) = decoder.dimensions();
        guard(width, height, limit)?;
        let profile = decoder.icc_profile().map_err(codec)?;
        let turn = decoder.orientation().map_err(codec)?;
        let mut pixels = DynamicImage::from_decoder(decoder).map_err(codec)?;
        pixels.apply_orientation(turn);
        let gray = !pixels.color().has_color();
        // Eight bits, and no alpha when nothing is seen through.
        let opaque = !pixels.color().has_alpha() || pixels.to_rgba8().pixels().all(|p| p.0[3] == 255);
        let pixels = match (gray, opaque) {
            (true, true) => DynamicImage::ImageLuma8(pixels.into_luma8()),
            (true, false) => DynamicImage::ImageLumaA8(pixels.into_luma_alpha8()),
            (false, true) => DynamicImage::ImageRgb8(pixels.into_rgb8()),
            (false, false) => DynamicImage::ImageRgba8(pixels.into_rgba8()),
        };
        // A profile that is not for these channels would break the colours.
        let space: &[u8] = if gray { b"GRAY" } else { b"RGB " };
        if profile.as_ref().is_some_and(|p| p.get(16..20) != Some(space)) {
            return Ok(None);
        }
        Ok(Some(Self { pixels, profile }))
    }
    pub fn opaque(&self) -> bool {
        !self.pixels.color().has_alpha()
    }
    /// Reduce the picture to this longest side. Zero keeps its size.
    pub fn fit(&mut self, side: u32) {
        let (width, height) = (self.pixels.width(), self.pixels.height());
        let long = width.max(height);
        if side == 0 || long <= side {
            return;
        }
        let scaled = |n: u32| ((f64::from(n) * f64::from(side) / f64::from(long)).round() as u32).max(1);
        let (width, height, filter) = (scaled(width), scaled(height), FilterType::CatmullRom);
        self.pixels = match &mut self.pixels {
            // The colour of what is not seen must not show at the edges.
            DynamicImage::ImageRgba8(pixels) => {
                pixels.pixels_mut().for_each(|p| (0..3).for_each(|i| p.0[i] = times(p.0[i], p.0[3])));
                let mut out = imageops::resize(pixels, width, height, filter);
                out.pixels_mut().for_each(|p| (0..3).for_each(|i| p.0[i] = over(p.0[i], p.0[3])));
                DynamicImage::ImageRgba8(out)
            }
            DynamicImage::ImageLumaA8(pixels) => {
                pixels.pixels_mut().for_each(|p| p.0[0] = times(p.0[0], p.0[1]));
                let mut out = imageops::resize(pixels, width, height, filter);
                out.pixels_mut().for_each(|p| p.0[0] = over(p.0[0], p.0[1]));
                DynamicImage::ImageLumaA8(out)
            }
            pixels => pixels.resize_exact(width, height, filter),
        };
    }
    fn write(&self, mut encoder: impl ImageEncoder, color: ExtendedColorType, data: &[u8]) -> Result<()> {
        if let Some(profile) = &self.profile {
            encoder.set_icc_profile(profile.clone()).map_err(codec)?;
        }
        encoder.write_image(data, self.pixels.width(), self.pixels.height(), color).map_err(codec)
    }
    pub fn png(&self) -> Result<Vec<u8>> {
        let mut out = vec![];
        self.write(PngEncoder::new(&mut out), self.pixels.color().into(), self.pixels.as_bytes())?;
        Ok(out)
    }
    /// Without loss, the only one there is an encoder for.
    pub fn webp(&self) -> Result<Vec<u8>> {
        let mut out = vec![];
        self.write(WebPEncoder::new_lossless(&mut out), self.pixels.color().into(), self.pixels.as_bytes())?;
        Ok(out)
    }
    /// With half the colour in each direction under a quality of 90, and
    /// tables made for the picture.
    pub fn jpeg(&self, quality: u8) -> Result<Vec<u8>> {
        use jpeg_encoder::{ChromaSubsamplingMethod, ColorType, Encoder};
        let size = |n: u32| u16::try_from(n).map_err(|_| Error::Limit("raster pixels"));
        let (width, height) = (size(self.pixels.width())?, size(self.pixels.height())?);
        let color = match self.pixels {
            DynamicImage::ImageLuma8(_) => ColorType::Luma,
            DynamicImage::ImageRgb8(_) => ColorType::Rgb,
            _ => return Err(Error::Unsupported("a JPEG with transparency".into())),
        };
        let mut out = vec![];
        let mut encoder = Encoder::new(&mut out, quality);
        encoder.set_optimized_huffman_tables(true);
        encoder.set_chroma_subsampling_method(ChromaSubsamplingMethod::Average);
        if let Some(profile) = &self.profile {
            encoder.add_icc_profile(profile).map_err(codec)?;
        }
        encoder.encode(self.pixels.as_bytes(), width, height, color).map_err(codec)?;
        Ok(out)
    }
}
fn times(value: u8, alpha: u8) -> u8 {
    ((u32::from(value) * u32::from(alpha) + 127) / 255) as u8
}
fn over(value: u8, alpha: u8) -> u8 {
    if alpha == 0 { 0 } else { ((u32::from(value) * 255 + u32::from(alpha) / 2) / u32::from(alpha)).min(255) as u8 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn still(profile: Option<&[u8]>) -> Still {
        let pixels = image::RgbImage::from_fn(64, 32, |x, y| image::Rgb([x as u8 * 4, y as u8 * 8, 90]));
        Still { pixels: pixels.into(), profile: profile.map(Into::into) }
    }
    fn profile(space: &[u8; 4]) -> Vec<u8> {
        let mut out = vec![0; 200];
        out[16..20].copy_from_slice(space);
        out
    }

    #[test]
    fn the_profile_of_the_colours_is_kept_when_it_is_for_them() {
        let own = profile(b"RGB ");
        for bytes in [still(Some(&own)).jpeg(80).unwrap(), still(Some(&own)).png().unwrap()] {
            let mut read = Still::read(&bytes, 1 << 20).unwrap().unwrap();
            read.fit(16);
            assert_eq!((read.pixels.width(), read.pixels.height()), (16, 8));
            assert!(read.profile.as_ref() == Some(&own) && read.opaque());
        }
        let press = still(Some(&profile(b"CMYK"))).jpeg(80).unwrap();
        assert!(Still::read(&press, 1 << 20).unwrap().is_none());
    }
    #[test]
    fn a_picture_that_moves_or_is_in_press_inks_stays() {
        let mut png = still(None).png().unwrap();
        // After the header of the image.
        png.splice(33..33, *b"\0\0\0\x08acTL\0\0\0\x02\0\0\0\0\0\0\0\0");
        assert!(Still::read(&png, 1 << 20).unwrap().is_none());
        let mut jpeg = still(None).jpeg(80).unwrap();
        assert_eq!(components(&jpeg), Some(3));
        let frame = jpeg.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
        jpeg[frame + 9] = 4;
        assert!(Still::read(&jpeg, 1 << 20).unwrap().is_none());
    }
    #[test]
    fn hidden_colour_does_not_show_at_the_edges() {
        let pixels = image::RgbaImage::from_fn(64, 64, |x, _| {
            image::Rgba(if x < 31 { [0, 0, 255, 0] } else { [200, 0, 0, 255] })
        });
        let mut own = Still { pixels: pixels.into(), profile: None };
        own.fit(16);
        let out = own.pixels.to_rgba8();
        assert!(!own.opaque() && out.pixels().all(|p| p.0[3] < 8 || p.0[2] == 0 && p.0[0] > 190));
    }
}
