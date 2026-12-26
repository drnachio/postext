use super::{Cmyk, D50, IccProfile, Lab, Rgb, Xyz, srgb_to_xyz, unit};
use crate::Result;
use std::sync::Arc;

/// Requested rendering intent. Absent tables fall back to relative,
/// perceptual, then saturation, in the same order as the interchange API.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Intent {
    /// Preserve appearance when mapping into a smaller gamut.
    Perceptual,
    /// Relative to the media white.
    #[default]
    Relative,
    /// Prefer vivid colors.
    Saturation,
    /// Simulate actual paper in the return transform.
    Absolute,
}

/// Color policy shared by preflight, soft proof and ink separation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransformOptions {
    /// Intent used for separation.
    pub intent: Intent,
    /// Remap sRGB black to the output black for relative intent.
    pub black_point_compensation: bool,
    /// Separate neutral sRGB colors with black alone.
    pub preserve_neutrals: bool,
}
impl Default for TransformOptions {
    fn default() -> Self {
        Self { intent: Intent::Relative, black_point_compensation: true, preserve_neutrals: true }
    }
}
/// A reusable output transform with its media black and K-only ramp.
#[derive(Clone, Debug)]
pub struct OutputTransform {
    profile: IccProfile,
    options: TransformOptions,
    black: Lab,
    xyz: Xyz,
    ramp: Arc<[f64; 257]>,
}
impl OutputTransform {
    /// Check both CMYK directions and prepare the neutral ramp once.
    pub fn new(profile: IccProfile, options: TransformOptions) -> Result<Self> {
        let black = profile.cmyk_to_lab(profile.lab_to_cmyk(Lab::default(), Intent::Relative)?, Intent::Relative)?;
        let xyz = Lab { l: black.l, ..Lab::default() }.to_xyz(D50);
        let mut ramp = [0.; 257];
        for (i, lightness) in ramp.iter_mut().enumerate() {
            *lightness = profile.cmyk_to_lab([0., 0., 0., i as f64 / 256.], Intent::Relative)?.l;
        }
        Ok(Self { profile, options, black, xyz, ramp: Arc::new(ramp) })
    }
    /// The same press with another policy.
    #[cfg(all(feature = "pdf", feature = "raster"))]
    pub(crate) fn adjusted(&self, options: TransformOptions) -> Self {
        Self { options, ..self.clone() }
    }
    /// Profile used by this transform.
    pub fn profile(&self) -> &IccProfile {
        &self.profile
    }
    /// Resolved color policy.
    pub fn options(&self) -> TransformOptions {
        self.options
    }
    /// Round trip of L* 0 through the press profile.
    pub fn black_point(&self) -> Lab {
        self.black
    }
    /// Black ink fraction nearest the given L* on the K-only ramp.
    pub fn k_only_for(&self, l: f64) -> f64 {
        if l >= self.ramp[0] {
            return 0.;
        }
        if l <= self.ramp[256] {
            return 1.;
        }
        let mut lo = 0;
        let mut hi = 256;
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if self.ramp[mid] > l { lo = mid } else { hi = mid }
        }
        let (a, b) = (self.ramp[lo], self.ramp[hi]);
        let t = if a == b { 0. } else { (a - l) / (a - b) };
        unit((lo as f64 + t) / 256.)
    }
    /// Separate an sRGB color, applying the neutral policy before the LUT.
    pub fn from_rgb(&self, rgb: Rgb) -> Cmyk {
        let [r, g, b] = rgb;
        if self.options.preserve_neutrals && (r - g).abs() < 1e-6 && (g - b).abs() < 1e-6 {
            let k = if r >= 1. {
                0.
            } else if r <= 0. {
                1.
            } else {
                let dark = self.ramp[256];
                self.k_only_for(dark + Lab::from_rgb(rgb).l / 100. * (100. - dark))
            };
            return [0., 0., 0., k];
        }
        self.from_xyz(srgb_to_xyz(rgb))
    }
    /// Separate D50 XYZ from a picture's source profile.
    pub fn from_xyz(&self, mut v: Xyz) -> Cmyk {
        if self.options.black_point_compensation && self.options.intent == Intent::Relative {
            for i in 0..3 {
                v[i] = self.xyz[i] + v[i] * (1. - self.xyz[i] / D50[i]);
            }
        }
        // Existence of a reverse table is checked on construction.
        self.profile.lab_to_cmyk(Lab::from_xyz(v, D50), self.options.intent).expect("validated CMYK output")
    }
    /// Compute the printed Lab value, optionally simulating the paper.
    pub fn to_lab(&self, cmyk: Cmyk, paper: bool) -> Lab {
        self.profile
            .cmyk_to_lab(cmyk, if paper { Intent::Absolute } else { Intent::Relative })
            .expect("validated CMYK input")
    }
    /// Convert the printed Lab value to clipped sRGB for a soft proof.
    pub fn proof(&self, cmyk: Cmyk, paper: bool) -> Rgb {
        self.to_lab(cmyk, paper).to_rgb()
    }
}
