//! The formats of print work, TIFF and Photoshop, decoded to the values
//! their files hold. A header says how large its picture is. Nothing is
//! allocated or read past what that size needs, nor past the limit of the
//! caller, whatever the header says.
mod psd;
mod tiff;

use crate::color::{ColorSpace, IccProfile, Intent};
use crate::{Error, Result};

/// Samples a pixel may carry: four inks, transparency and some spot channels.
const MAX_CHANNELS: usize = 16;

/// A picture in its own colours, eight bits a channel.
#[derive(Clone, Debug)]
pub(crate) struct Original {
    pub width: u32,
    pub height: u32,
    /// Gray, RGB or CMYK.
    pub space: ColorSpace,
    /// Interleaved channels, rows from the top. Ink is 0 for paper and 255
    /// for solid, whatever the file does.
    pub data: Vec<u8>,
    /// Opacity, when the file has a channel for it.
    pub alpha: Option<Vec<u8>>,
    /// Its own profile, if it is sound and describes these channels.
    pub profile: Option<IccProfile>,
}

pub(crate) fn read(bytes: &[u8], max_pixels: u64) -> Result<Original> {
    if tiff::is(bytes) {
        tiff::read(bytes, max_pixels)
    } else if psd::is(bytes) {
        psd::read(bytes, max_pixels)
    } else {
        Err(bad("neither a TIFF nor a Photoshop document"))
    }
}

fn bad(reason: impl std::fmt::Display) -> Error {
    Error::Export(format!("print picture: {reason}"))
}

fn size(width: usize, height: usize, channels: usize, max_pixels: u64) -> Result<()> {
    if width == 0 || height == 0 {
        return Err(bad("no size"));
    }
    if channels == 0 || channels > MAX_CHANNELS {
        return Err(bad(format!("{channels} channels")));
    }
    let pixels = (width as u64).saturating_mul(height as u64);
    if pixels > max_pixels || pixels.saturating_mul(channels as u64) > isize::MAX as u64 / 4 {
        return Err(Error::Limit("raster pixels"));
    }
    Ok(())
}

fn within(bytes: &[u8], at: usize, length: usize) -> Result<&[u8]> {
    at.checked_add(length).and_then(|end| bytes.get(at..end)).ok_or_else(|| bad("the file is cut short"))
}

fn profile(bytes: &[u8], space: ColorSpace) -> Option<IccProfile> {
    IccProfile::parse(bytes).ok().filter(|p| p.info().color_space == space)
}

/// The run lengths of both formats. A short input gives a short output.
fn pack_bits(raw: &[u8], expected: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(expected);
    let mut rest = raw;
    while let Some((&n, after)) = rest.split_first() {
        if out.len() >= expected {
            break;
        }
        rest = after;
        match n {
            0..=127 => {
                let Some((run, after)) = rest.split_at_checked(usize::from(n) + 1) else { break };
                out.extend_from_slice(run);
                rest = after;
            }
            128 => (),
            _ => {
                let Some((&v, after)) = rest.split_first() else { break };
                out.resize(out.len() + 257 - usize::from(n), v);
                rest = after;
            }
        }
    }
    out.truncate(expected);
    out
}

impl Original {
    /// As a screen shows it, with straight alpha. Its profile decides, and
    /// ink without one takes the plain formula.
    pub fn to_rgba(&self) -> Vec<u8> {
        let channels = self.space.channels();
        let mut out = Vec::with_capacity(self.data.len() / channels * 4);
        let mut memo = std::collections::HashMap::<[u8; 4], [u8; 3]>::new();
        let byte = |v: f64| (v.clamp(0., 1.) * 255.).round() as u8;
        let convert = |key: [u8; 4]| -> [u8; 3] {
            let v = key.map(|n| f64::from(n) / 255.);
            if let Some(p) = &self.profile
                && let Ok(xyz) = p.device_to_xyz(&v[..channels], Intent::Relative)
            {
                return crate::color::xyz_to_srgb(xyz).map(byte);
            }
            match self.space {
                ColorSpace::Cmyk => [0, 1, 2].map(|i| byte((1. - v[i]) * (1. - v[3]))),
                ColorSpace::Gray => [key[0]; 3],
                _ => [key[0], key[1], key[2]],
            }
        };
        for (i, px) in self.data.chunks_exact(channels).enumerate() {
            let mut key = [0; 4];
            key[..channels].copy_from_slice(px);
            if memo.len() > 1 << 16 {
                memo.clear();
            }
            let rgb = memo.entry(key).or_insert_with(|| convert(key));
            out.extend_from_slice(rgb);
            out.push(self.alpha.as_ref().map_or(255, |a| a[i]));
        }
        out
    }
}

#[cfg(test)]
mod tests;
