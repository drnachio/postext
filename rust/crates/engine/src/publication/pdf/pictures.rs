//! The colours of the bitmaps. What is print data already goes into the
//! document as its file has it. The rest is separated for the press, set on
//! the plates of the job, or left for the printer with a profile that says
//! what its values mean.
use super::{ColorSpace, Output, carried, file::Ref, inks::luma};
use crate::{
    Color, Diagnostic, Result,
    color::{
        self, IccProfile,
        picture::{GrayGain, ImageColor, PictureInks, plate_tones},
        srgb_profile_bytes,
    },
    media::{ImageInfo, original, original::Original},
    publication::raster::codec,
};
use std::collections::BTreeMap;

/// Tables, profiles and colour spaces that several pictures share.
#[derive(Default)]
pub(super) struct Colors {
    inks: Option<PictureInks>,
    /// Profiles assigned to RGB pictures, by file.
    assigned: BTreeMap<String, Option<IccProfile>>,
    /// Colour spaces of profiles, by their fingerprint.
    spaces: BTreeMap<u32, Ref>,
    srgb: Option<IccProfile>,
}
type Size = (u32, u32);

impl Output<'_> {
    fn picture_inks(&mut self) -> &mut PictureInks {
        let press = self.inks.press.as_ref().expect("press colours");
        self.images.colors.inks.get_or_insert_with(|| PictureInks::new(press))
    }
    fn assigned(&mut self, colors: &ImageColor) -> Option<IccProfile> {
        let (name, file) = colors.assigned.as_ref()?;
        if let Some(p) = self.images.colors.assigned.get(file) {
            return p.clone();
        }
        let read = self.book.view.document().file(file).and_then(IccProfile::parse);
        let read = read.map(|p| Some(p).filter(|p| p.info().color_space == color::ColorSpace::Rgb));
        let reason = match &read {
            Ok(Some(_)) => None,
            Ok(None) => Some("it is not an RGB profile".to_owned()),
            Err(e) => Some(e.to_string()),
        };
        if let Some(reason) = reason {
            self.log.push(Diagnostic::warning(
                "imageProfileUnavailable",
                format!("the pictures are read without the profile {name:?}: {reason}"),
            ));
        }
        let profile = read.ok().flatten();
        self.images.colors.assigned.insert(file.clone(), profile.clone());
        profile
    }
    /// Whether the printer separates the RGB pictures. PDF/X-1a has no place
    /// for them.
    fn keeps(&self) -> bool {
        !self.inks.policy.convert_images && self.inks.policy.standard != "pdfx1a"
    }
    /// A colour space that this profile describes.
    fn profiled(&mut self, profile: &IccProfile) -> Result<String> {
        let id = profile.info().fingerprint;
        if let Some(space) = self.images.colors.spaces.get(&id) {
            return Ok(space.to_string());
        }
        let n = profile.info().color_space.channels();
        let stream = self.file.stream(&format!("/N {n}"), profile.bytes(), true)?;
        let space = self.file.add(&format!("[/ICCBased {stream}]"))?;
        self.images.colors.spaces.insert(id, space);
        Ok(space.to_string())
    }
    pub(super) fn rgb_space(&mut self, source: Option<&IccProfile>) -> Result<String> {
        let profile = match (source, &self.images.colors.srgb) {
            (Some(p), _) | (None, Some(p)) => p.clone(),
            (None, None) => {
                let p = IccProfile::parse(srgb_profile_bytes())?;
                self.images.colors.srgb.insert(p).clone()
            }
        };
        self.profiled(&profile)
    }

    /// A PNG, a JPEG or another file that a screen shows.
    pub(super) fn bitmap(&mut self, bytes: &[u8], colors: &ImageColor) -> Result<Ref> {
        use color::ColorSpace::{Cmyk, Gray, Rgb};
        self.cancel.check()?;
        let max = self.options.max_pixels;
        let decoded = || codec::decode(bytes, max).map(|b| ((b.width, b.height), b.rgba));
        if self.inks.press.is_none() {
            let gray = self.target.space == ColorSpace::Grayscale;
            if let Some(c) = carried::read(bytes, max)?.filter(|c| c.channels == 1 || c.channels == 3 && !gray) {
                return self.file.stream(&c.dictionary(c.device()), &c.data, false);
            }
            let (size, rgba) = decoded()?;
            return self.pixels(size, rgba, None);
        }
        let info = ImageInfo::read(bytes).unwrap_or_default();
        let space = info.space.unwrap_or(Rgb);
        let assigned = self.assigned(colors);
        let source = colors.source(space, info.profile, assigned);
        if self.inks.job().is_some() {
            let (size, rgba) = decoded()?;
            return self.pixels(size, rgba, source.as_ref());
        }
        let keep = self.keeps();
        if space == Gray && !keep && colors.gray != GrayGain::Keep {
            let (size, mut rgba) = decoded()?;
            let alpha = self.opacity(&mut rgba)?;
            let table = self.picture_inks().gray(source.as_ref(), colors.gray);
            let data = rgba.iter().step_by(4).map(|&v| table[usize::from(v)]).collect::<Vec<_>>();
            return self.samples(size, "/DeviceGray", &data, alpha);
        }
        let jpeg = bytes.starts_with(&[0xff, 0xd8]);
        if (keep || jpeg && space != Rgb)
            && let Some(c) = carried::read(bytes, max)?
        {
            let space = match space {
                Gray => c.device().to_owned(),
                Rgb => self.rgb_space(source.as_ref())?,
                // Mixed for another press, and not decoded here: the profile
                // lets the printer convert it.
                _ => match source.filter(|_| colors.convert_cmyk && self.inks.policy.standard != "pdfx1a") {
                    Some(p) if self.picture_inks().foreign(&p) => self.profiled(&p)?,
                    _ => c.device().to_owned(),
                },
            };
            return self.file.stream(&c.dictionary(&space), &c.data, false);
        }
        let (size, mut rgba) = decoded()?;
        // The decoded fallback for a grey PNG has no chromatic
        // channels to separate. Keep its values on black, like a
        // carried JPEG or an original TIFF, including a soft mask.
        if space == Gray {
            let alpha = self.opacity(&mut rgba)?;
            let data = rgba.iter().step_by(4).copied().collect::<Vec<_>>();
            return self.samples(size, "/DeviceGray", &data, alpha);
        }
        self.pixels(size, rgba, source.as_ref().filter(|_| space != Cmyk))
    }

    /// A TIFF or a Photoshop document, from its own values.
    pub(super) fn original(&mut self, file: &str, colors: &ImageColor) -> Result<Ref> {
        use color::ColorSpace::{Cmyk, Gray};
        self.cancel.check()?;
        let bytes = self.book.view.document().file(file)?;
        let picture = original::read(&bytes, self.options.max_pixels)?;
        let size = (picture.width, picture.height);
        if self.inks.press.is_none() {
            if self.target.space == ColorSpace::Grayscale && picture.space == Gray && !self.target.classic() {
                return self.samples(size, "/DeviceGray", &picture.data, picture.alpha);
            }
            return self.pixels(size, picture.to_rgba(), None);
        }
        let assigned = self.assigned(colors);
        let source = colors.source(picture.space, picture.profile.clone(), assigned);
        if self.inks.job().is_some() || picture.space != Cmyk {
            let gray = picture.space == Gray;
            let mut rgba = if picture.space == Cmyk { picture.to_rgba() } else { values(&picture) };
            if !gray || self.inks.job().is_some() {
                return self.pixels(size, rgba, source.as_ref().filter(|_| picture.space != Cmyk));
            }
            let alpha = self.opacity(&mut rgba)?;
            let gain = if self.keeps() { GrayGain::Keep } else { colors.gray };
            let table = self.picture_inks().gray(source.as_ref(), gain);
            let data = rgba.iter().step_by(4).map(|&v| table[usize::from(v)]).collect::<Vec<_>>();
            return self.samples(size, "/DeviceGray", &data, alpha);
        }
        let Original { mut data, mut alpha, .. } = picture;
        let mut space = "/DeviceCMYK".to_owned();
        if let Some(p) = source.filter(|_| colors.convert_cmyk)
            && self.picture_inks().foreign(&p)
        {
            if self.keeps() {
                space = self.profiled(&p)?;
            } else {
                self.picture_inks().convert(&mut data, &p)?;
            }
        }
        if self.target.classic()
            && let Some(alpha) = alpha.take()
        {
            self.inks.flattens(alpha.iter().filter(|a| **a != 255).count())?;
            // Over the paper there is less of each ink.
            for (px, a) in data.as_chunks_mut::<4>().0.iter_mut().zip(alpha) {
                *px = px.map(|v| ((u32::from(v) * u32::from(a) + 127) / 255) as u8);
            }
        }
        self.samples(size, &space, &data, alpha)
    }

    /// RGBA pixels with straight alpha, in the colours of the document.
    pub(super) fn pixels(&mut self, size: Size, mut rgba: Vec<u8>, source: Option<&IccProfile>) -> Result<Ref> {
        self.cancel.check()?;
        let alpha = self.opacity(&mut rgba)?;
        let three = |rgba: &[u8]| rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect::<Vec<_>>();
        if self.inks.press.is_some() {
            if let Some((space, curves)) = self.inks.picture_plates(&mut self.file)? {
                let data = plate_tones(&rgba, &curves, source);
                return self.samples(size, &space.to_string(), &data, alpha);
            }
            if self.keeps() {
                let space = self.rgb_space(source)?;
                return self.samples(size, &space, &three(&rgba), alpha);
            }
            let cancel = self.cancel;
            self.picture_inks().separate(&mut rgba, source, cancel)?;
            let fields = self.sample_fields(size, "/DeviceCMYK", alpha)?;
            return super::predictor::write(&mut self.file, &fields, rgba, size.0, cancel);
        }
        let pixels = rgba.as_chunks::<4>().0;
        if self.target.space == ColorSpace::Grayscale {
            let data = pixels.iter().map(|&[r, g, b, _]| (luma(Color::rgb(r, g, b)) * 255.).round() as u8);
            return self.samples(size, "/DeviceGray", &data.collect::<Vec<_>>(), alpha);
        }
        if pixels.iter().all(|[r, g, b, _]| r == g && g == b) {
            let data = rgba.iter().step_by(4).copied().collect::<Vec<_>>();
            return self.samples(size, "/DeviceGray", &data, alpha);
        }
        self.samples(size, "/DeviceRGB", &three(&rgba), alpha)
    }
    /// The opacity of the pixels, unless all are opaque. A target without
    /// transparency gets them over the paper.
    fn opacity(&mut self, rgba: &mut [u8]) -> Result<Option<Vec<u8>>> {
        let pixels = rgba.as_chunks_mut::<4>().0;
        let clear = pixels.iter().filter(|p| p[3] != 255).count();
        if clear == 0 {
            return Ok(None);
        }
        if !self.target.classic() {
            return Ok(Some(pixels.iter().map(|p| p[3]).collect()));
        }
        self.inks.flattens(clear)?;
        for p in pixels.iter_mut().filter(|p| p[3] != 255) {
            let c = self.inks.over_paper(Color { r: p[0], g: p[1], b: p[2], a: p[3] });
            *p = [c.r, c.g, c.b, 255];
        }
        Ok(None)
    }
    fn samples(&mut self, size: Size, space: &str, data: &[u8], alpha: Option<Vec<u8>>) -> Result<Ref> {
        let fields = self.sample_fields(size, space, alpha)?;
        self.file.stream(&fields, data, true)
    }

    fn sample_fields(&mut self, (w, h): Size, space: &str, alpha: Option<Vec<u8>>) -> Result<String> {
        self.cancel.check()?;
        let fields = format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /BitsPerComponent 8");
        let mask = match alpha {
            Some(alpha) => {
                let id = self.file.stream(&format!("{fields} /ColorSpace /DeviceGray"), &alpha, true)?;
                format!(" /SMask {id}")
            }
            None => String::new(),
        };
        Ok(format!("{fields} /ColorSpace {space}{mask}"))
    }
}

/// Gray or RGB channels as they are, spread over RGBA.
fn values(picture: &Original) -> Vec<u8> {
    let n = picture.space.channels();
    let alpha = |i: usize| picture.alpha.as_ref().map_or(255, |a| a[i]);
    let pixels = picture.data.chunks_exact(n).enumerate();
    pixels.flat_map(|(i, p)| [p[0], p[n / 2], p[n - 1], alpha(i)]).collect()
}
