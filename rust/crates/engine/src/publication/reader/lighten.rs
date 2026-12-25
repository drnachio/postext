//! Pictures written again for an EPUB, under `epubGeneration.images`:
//! reduced to a longest side, and WebP as JPEG or PNG for the stores that
//! do not take it.
use super::super::{ExportOptions, media::Asset};
use super::weight::EpubPicture;
use crate::Diagnostic;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// The longest side that a cover keeps: what KDP asks of one.
const COVER: u32 = 2560;

/// What is made of a picture, once.
#[derive(Default)]
struct Made {
    /// Keeps the place of the original in memory, which is its key.
    original: OnceLock<Asset>,
    lighter: OnceLock<Option<Asset>>,
}

pub(in crate::publication) struct Lighter {
    optimize: bool,
    convert: bool,
    /// Zero keeps the size.
    side: u32,
    quality: u8,
    max_pixels: u64,
    made: Mutex<BTreeMap<(usize, usize), Arc<Made>>>,
}
impl Lighter {
    /// Nothing, when the settings leave the pictures as they are.
    pub fn new(config: &Value, options: &ExportOptions, diagnostics: &mut Vec<Diagnostic>) -> Option<Arc<Self>> {
        let settings = &config["epubGeneration"]["images"];
        let flag = |key: &str| settings[key].as_bool().unwrap_or(false);
        let number = |key: &str, or: f64| settings[key].as_f64().unwrap_or(or).round();
        let (optimize, convert) = (flag("optimize"), flag("convertWebp"));
        if !optimize && !convert {
            return None;
        }
        if cfg!(not(feature = "raster")) {
            let text = "pictures were to be made lighter, but there is no picture encoder: they went in as they are";
            diagnostics.push(Diagnostic::warning("epub.imagesNotOptimized", text));
            return None;
        }
        Some(Arc::new(Self {
            optimize,
            convert,
            side: number("maxLongSide", 2048.).max(0.) as u32,
            quality: number("quality", 82.).clamp(1., 100.) as u8,
            max_pixels: options.max_pixels,
            made: Mutex::default(),
        }))
    }
    /// The picture to write instead of this one. Pages written at the same
    /// time wait for the first of them that shows it.
    pub fn picture(&self, asset: &Asset) -> Option<Asset> {
        self.lighten(asset, 0)
    }
    pub fn cover(&self, asset: &Asset) -> Option<Asset> {
        self.lighten(asset, COVER)
    }
    fn lighten(&self, asset: &Asset, least: u32) -> Option<Asset> {
        let convert = asset.mime == "image/webp" && self.convert;
        if !(convert || self.optimize && matches!(asset.mime, "image/jpeg" | "image/png" | "image/webp")) {
            return None;
        }
        let side = if self.optimize && self.side > 0 { self.side.max(least) } else { 0 };
        let write = || {
            let (bytes, mime) = lighter(asset, side, self.quality, convert, self.max_pixels)?;
            // A conversion stands whatever it weighs.
            (convert || bytes.len() < asset.bytes.len()).then(|| Asset { bytes: bytes.into(), mime, ..asset.clone() })
        };
        if least > 0 {
            return write();
        }
        let key = (asset.bytes.as_ptr() as usize, asset.bytes.len());
        let made = self.made.lock().unwrap_or_else(PoisonError::into_inner).entry(key).or_default().clone();
        made.original.get_or_init(|| asset.clone());
        made.lighter.get_or_init(write).clone()
    }
    /// The changes, by the file of the picture.
    pub fn changes(&self) -> Vec<EpubPicture> {
        let made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        let mut list: Vec<_> =
            made.values().filter_map(|m| Some(change(m.original.get()?, m.lighter.get()?.as_ref()?, None))).collect();
        list.sort_by(|a, b| (&a.file, a.before, a.after).cmp(&(&b.file, b.before, b.after)));
        list
    }
}
pub(super) fn change(from: &Asset, to: &Asset, name: Option<&str>) -> EpubPicture {
    EpubPicture {
        file: name.or(from.file.as_deref()).unwrap_or_default().to_owned(),
        before: from.bytes.len(),
        after: to.bytes.len(),
        from: from.mime,
        to: to.mime,
    }
}

#[cfg(not(feature = "raster"))]
fn lighter(_: &Asset, _: u32, _: u8, _: bool, _: u64) -> Option<(Vec<u8>, &'static str)> {
    None
}
/// Encode the picture again, or nothing to keep it: one that moves, has
/// the inks of a press or cannot be read.
#[cfg(feature = "raster")]
fn lighter(asset: &Asset, side: u32, quality: u8, convert: bool, max_pixels: u64) -> Option<(Vec<u8>, &'static str)> {
    use super::super::raster::still::Still;
    let mut still = Still::read(&asset.bytes, max_pixels).ok()??;
    still.fit(side);
    let opaque = still.opaque();
    let jpeg = |still: &Still| still.jpeg(quality).ok().map(|bytes| (bytes, "image/jpeg"));
    let png = |still: &Still| still.png().ok().map(|bytes| (bytes, "image/png"));
    match asset.mime {
        "image/webp" if convert => {
            if opaque {
                jpeg(&still)
            } else {
                png(&still)
            }
        }
        // There is no encoder with loss for WebP. A photograph becomes a
        // JPEG when that is what weighs less.
        "image/webp" => {
            let own = still.webp().ok().map(|bytes| (bytes, "image/webp"));
            let other = if opaque { jpeg(&still) } else { None };
            own.into_iter().chain(other).min_by_key(|(bytes, _)| bytes.len())
        }
        "image/png" => png(&still),
        _ => jpeg(&still),
    }
}
