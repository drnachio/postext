use super::{
    Cmyk, D50, Intent, Lab, Xyz, invalid,
    lookup::{Curve, Data, Pipeline},
    matrix, unit,
};
use crate::{Error, Result};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Device space declared in an ICC header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSpace {
    /// Additive red, green and blue.
    Rgb,
    /// Subtractive cyan, magenta, yellow and black.
    Cmyk,
    /// Single colorant.
    Gray,
    /// CIE L*a*b*.
    Lab,
    /// CIE tristimulus channels.
    Xyz,
}
impl ColorSpace {
    /// Channel count, excluding alpha.
    pub fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::Cmyk => 4,
            _ => 3,
        }
    }
    /// Interchange name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Rgb => "RGB",
            Self::Cmyk => "CMYK",
            Self::Gray => "GRAY",
            Self::Lab => "Lab",
            Self::Xyz => "XYZ",
        }
    }
}
/// Profile connection space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pcs {
    /// CIE L*a*b*.
    Lab,
    /// CIE XYZ.
    Xyz,
}
/// Parsed ICC identification and media data.
#[derive(Clone, Debug)]
pub struct ProfileInfo {
    /// Major and minor revision.
    pub version: (u8, u8),
    /// Four-byte device class signature.
    pub device_class: [u8; 4],
    /// Device color space.
    pub color_space: ColorSpace,
    /// Profile connection space.
    pub pcs: Pcs,
    /// Profile description, preferring English when present.
    pub description: String,
    /// Licensing text embedded in the profile.
    pub copyright: String,
    /// Media white point, D50 relative.
    pub white: Xyz,
    /// Media black point when provided by the author.
    pub black: Option<Xyz>,
    /// Short Postext interchange fingerprint. Use the actual profile
    /// bytes for identity and validation.
    pub fingerprint: u32,
}

type Map = BTreeMap<[u8; 4], Data>;
fn text(tags: &Map, key: &[u8; 4]) -> Result<String> {
    let Some(tag) = tags.get(key) else { return Ok(String::new()) };
    let read = |b: &[u8]| b.iter().map(|&v| char::from(v)).collect::<String>().trim_end_matches('\0').to_owned();
    match &tag.sig(0)? {
        b"desc" => {
            let len = tag.u32(8)?;
            if len > 1 << 20 {
                return Err(Error::Limit("ICC description"));
            }
            Ok(read(tag.get(12, len.saturating_sub(1))?))
        }
        b"text" => {
            let b = tag.rest(8)?;
            if b.len() > 1 << 20 {
                return Err(Error::Limit("ICC description"));
            }
            Ok(read(b))
        }
        b"mluc" => {
            let count = tag.u32(8)?;
            if count == 0 {
                return Ok(String::new());
            }
            if count > 4096 || tag.u32(12)? != 12 {
                return Err(invalid("invalid localized profile names"));
            }
            tag.get(16, count * 12)?;
            let index = (0..count).find(|i| tag.get(16 + 12 * i, 2).ok() == Some(b"en")).unwrap_or(0);
            let len = tag.u32(20 + 12 * index)?;
            let start = tag.u32(24 + 12 * index)?;
            if len > 1 << 20 || !len.is_multiple_of(2) {
                return Err(invalid("invalid UTF-16 profile name"));
            }
            let words = tag.get(start, len)?.as_chunks::<2>().0.iter().map(|b| u16::from_be_bytes(*b));
            Ok(char::decode_utf16(words)
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect::<String>()
                .trim_end_matches('\0')
                .into())
        }
        _ => Ok(String::new()),
    }
}
fn xyz(tags: &Map, key: &[u8; 4]) -> Result<Option<Xyz>> {
    let Some(t) = tags.get(key) else { return Ok(None) };
    if &t.sig(0)? != b"XYZ " {
        return Err(invalid("unexpected tristimulus tag type"));
    }
    Ok(Some([t.fixed(8)?, t.fixed(12)?, t.fixed(16)?]))
}
enum Input {
    Matrix(Box<([f64; 9], [Curve; 3])>),
    Gray(Curve),
    Table,
}
fn source(tags: &Map, space: ColorSpace) -> Result<Input> {
    if space == ColorSpace::Rgb
        && let (Some(r), Some(g), Some(b), Some(tr), Some(tg), Some(tb)) = (
            xyz(tags, b"rXYZ")?,
            xyz(tags, b"gXYZ")?,
            xyz(tags, b"bXYZ")?,
            tags.get(b"rTRC"),
            tags.get(b"gTRC"),
            tags.get(b"bTRC"),
        )
    {
        let m = [r[0], g[0], b[0], r[1], g[1], b[1], r[2], g[2], b[2]];
        return Ok(Input::Matrix(Box::new((m, [Curve::parse(tr)?.0, Curve::parse(tg)?.0, Curve::parse(tb)?.0]))));
    }
    if space == ColorSpace::Gray
        && let Some(t) = tags.get(b"kTRC")
    {
        return Ok(Input::Gray(Curve::parse(t)?.0));
    }
    Ok(Input::Table)
}
struct Profile {
    bytes: Arc<[u8]>,
    info: ProfileInfo,
    forward: [Option<Pipeline>; 3],
    reverse: [Option<Pipeline>; 3],
    input: Input,
}

/// Validated, immutable profile. Clones share both the original bytes and
/// precomputed transform stages. Shallow input references never outlive them.
#[derive(Clone)]
pub struct IccProfile(Arc<Profile>);
impl std::fmt::Debug for IccProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.info().fmt(f)
    }
}
impl IccProfile {
    /// Parse matrix/TRC, Gray, LUT8, LUT16 or multi-stage ICC data.
    /// Input is limited to 64 MiB with at most 4,096 tags.
    pub fn parse(bytes: impl Into<Arc<[u8]>>) -> Result<Self> {
        let bytes = bytes.into();
        if bytes.len() > 64 << 20 {
            return Err(Error::Limit("ICC profile size"));
        }
        let input = Data::new(bytes.clone());
        let size = input.u32(0)?;
        if size < 132 || size > bytes.len() || &input.sig(36)? != b"acsp" {
            return Err(invalid("missing header or invalid declared length"));
        }
        let data = input.part(0, size)?;
        let version = (data.u8(8)?, data.u8(9)? >> 4);
        let device_class = data.sig(12)?;
        let color_space = match &data.sig(16)? {
            b"RGB " => ColorSpace::Rgb,
            b"CMYK" => ColorSpace::Cmyk,
            b"GRAY" => ColorSpace::Gray,
            b"Lab " => ColorSpace::Lab,
            b"XYZ " => ColorSpace::Xyz,
            _ => return Err(invalid("unsupported device color space")),
        };
        let pcs = match &data.sig(20)? {
            b"XYZ " => Pcs::Xyz,
            b"Lab " => Pcs::Lab,
            _ => return Err(invalid("invalid connection space")),
        };
        let count = data.u32(128)?;
        if count > 4096 {
            return Err(Error::Limit("ICC tag count"));
        }
        data.get(132, 12 * count)?;
        let mut tags = Map::new();
        for i in 0..count {
            let at = 132 + 12 * i;
            let name = data.sig(at)?;
            let start = data.u32(at + 4)?;
            let len = data.u32(at + 8)?;
            if start < 132 + count * 12 || len < 4 {
                return Err(invalid("invalid tag extent"));
            }
            if tags.insert(name, data.part(start, len)?).is_some() {
                return Err(invalid("duplicate tag name"));
            }
        }
        let mut id = 0x811c9dc5_u32;
        for &v in bytes.iter().step_by(7) {
            id = (id ^ u32::from(v)).wrapping_mul(0x01000193);
        }
        let fingerprint = (id ^ bytes.len() as u32).wrapping_mul(0x01000193);
        let info = ProfileInfo {
            version,
            device_class,
            color_space,
            pcs,
            description: text(&tags, b"desc")?,
            copyright: text(&tags, b"cprt")?,
            white: xyz(&tags, b"wtpt")?.unwrap_or(D50),
            black: xyz(&tags, b"bkpt")?,
            fingerprint,
        };
        let group = |mut key: [u8; 4], forward: bool| -> Result<[Option<Pipeline>; 3]> {
            let mut out = [None, None, None];
            for (i, p) in out.iter_mut().enumerate() {
                key[3] = b'0' + i as u8;
                if let Some(tag) = tags.get(&key) {
                    *p = Some(Pipeline::parse(tag, forward, pcs, color_space.channels())?);
                }
            }
            Ok(out)
        };
        let forward = group(*b"A2B0", true)?;
        let reverse = group(*b"B2A0", false)?;
        let input = source(&tags, color_space)?;
        if matches!(input, Input::Table) && forward.iter().all(Option::is_none) {
            return Err(invalid("no device input transform"));
        }
        Ok(Self(Arc::new(Profile { bytes, info, forward, reverse, input })))
    }
    /// Descriptive profile data.
    pub fn info(&self) -> &ProfileInfo {
        &self.0.info
    }
    /// Original profile stream for an output intent or an embedded picture.
    pub fn bytes(&self) -> &Arc<[u8]> {
        &self.0.bytes
    }
    pub(super) fn pipeline(&self, intent: Intent, forward: bool) -> Result<&Pipeline> {
        let group = if forward { &self.0.forward } else { &self.0.reverse };
        let i = match intent {
            Intent::Perceptual => 0,
            Intent::Saturation => 2,
            _ => 1,
        };
        [i, 1, 0, 2]
            .into_iter()
            .find_map(|j| group[j].as_ref())
            .ok_or_else(|| invalid(if forward { "missing A2B transform" } else { "missing B2A transform" }))
    }
    /// Convert a picture color to D50 XYZ with its own source profile.
    pub fn device_to_xyz(&self, input: &[f64], intent: Intent) -> Result<Xyz> {
        if input.len() != self.info().color_space.channels() || input.iter().any(|v| !v.is_finite()) {
            return Err(invalid("invalid device color"));
        }
        Ok(match &self.0.input {
            Input::Matrix(model) => matrix(&model.0, std::array::from_fn(|i| model.1[i].eval(input[i]))),
            Input::Gray(c) => {
                let y = c.eval(input[0]);
                D50.map(|v| v * y)
            }
            Input::Table => {
                let mut v = [0.; 4];
                for (d, x) in v.iter_mut().zip(input) {
                    *d = unit(*x)
                }
                self.pipeline(intent, true)?.decode(v).to_xyz(D50)
            }
        })
    }
    /// Convert device ink to Lab. Absolute intent simulates the paper color.
    pub fn cmyk_to_lab(&self, cmyk: Cmyk, intent: Intent) -> Result<Lab> {
        if self.info().color_space != ColorSpace::Cmyk {
            return Err(invalid("expected a CMYK profile"));
        }
        let lab = self.pipeline(intent, true)?.decode(cmyk);
        if intent != Intent::Absolute {
            return Ok(lab);
        }
        let v = lab.to_xyz(D50);
        let absolute = std::array::from_fn(|i| v[i] * self.info().white[i] / D50[i]);
        Ok(Lab::from_xyz(absolute, D50))
    }
    /// Convert a Lab value to the device's four process plates.
    pub fn lab_to_cmyk(&self, lab: Lab, intent: Intent) -> Result<Cmyk> {
        if self.info().color_space != ColorSpace::Cmyk {
            return Err(invalid("expected a CMYK profile"));
        }
        Ok(self.pipeline(intent, false)?.encode(lab))
    }
}
