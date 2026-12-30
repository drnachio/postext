//! ICC profiles, press separations and soft proofs. Channels are fractions
//! of full scale except for Lab coordinates and percentages explicitly
//! named as such. Profiles and geometry are independent of any output API.
mod catalog;
mod icc;
mod inks;
mod plates;
pub use inks::{PrintPolicy, Separation, Spot, ink_name_problem, printable_ink_name};
pub(crate) use inks::{key as ink_key, separate::separate};
pub use plates::{Mix, Plate, Plates};
mod lookup;
#[cfg(all(feature = "pdf", feature = "raster"))]
pub(crate) mod picture;
mod pixel;
mod proof;
mod transform;
pub use catalog::{PressProfile, press_profiles, srgb_profile_bytes};
pub use icc::{ColorSpace, IccProfile, Pcs, ProfileInfo};
pub use pixel::{ProofLut, SeparationLut};
pub use proof::PrintProof;
pub use transform::{Intent, OutputTransform, TransformOptions};

/// Normalized sRGB channels in red, green, blue order.
pub type Rgb = [f64; 3];
/// Device ink fractions in cyan, magenta, yellow, black order.
pub type Cmyk = [f64; 4];
/// D50-relative tristimulus values in X, Y, Z order.
pub type Xyz = [f64; 3];
/// ICC D50 reference white.
pub const D50: Xyz = [0.9642, 1.0, 0.8249];

/// CIE L*a*b* coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Lab {
    /// Lightness.
    pub l: f64,
    /// Green to red component.
    pub a: f64,
    /// Blue to yellow component.
    pub b: f64,
}
impl Lab {
    /// XYZ relative to the supplied white point.
    pub fn from_xyz([x, y, z]: Xyz, white: Xyz) -> Self {
        fn f(t: f64) -> f64 {
            if t > 216. / 24389. { t.cbrt() } else { (24389. / 27. * t + 16.) / 116. }
        }
        let (x, y, z) = (f(x / white[0]), f(y / white[1]), f(z / white[2]));
        Self { l: 116. * y - 16., a: 500. * (x - y), b: 200. * (y - z) }
    }
    /// XYZ for a given white point.
    pub fn to_xyz(self, white: Xyz) -> Xyz {
        fn inv(t: f64) -> f64 {
            let v = t * t * t;
            if v > 216. / 24389. { v } else { (116. * t - 16.) / (24389. / 27.) }
        }
        let y = (self.l + 16.) / 116.;
        [white[0] * inv(y + self.a / 500.), white[1] * inv(y), white[2] * inv(y - self.b / 200.)]
    }
    /// Convert an sRGB color using D50 adaptation.
    pub fn from_rgb(rgb: Rgb) -> Self {
        Self::from_xyz(srgb_to_xyz(rgb), D50)
    }
    /// Convert to a clipped sRGB display color.
    pub fn to_rgb(self) -> Rgb {
        xyz_to_srgb(self.to_xyz(D50))
    }
    /// CIE76 distance.
    pub fn delta_e(self, other: Self) -> f64 {
        (self.l - other.l).hypot(self.a - other.a).hypot(self.b - other.b)
    }
}

/// Convert one sRGB channel to linear light.
pub fn srgb_to_linear(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}
/// Encode and clip one linear-light channel.
pub fn linear_to_srgb(v: f64) -> f64 {
    unit(if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1. / 2.4) - 0.055 })
}
fn unit(v: f64) -> f64 {
    if v.is_nan() { 0. } else { v.clamp(0., 1.) }
}
fn matrix(m: &[f64; 9], [x, y, z]: Xyz) -> Xyz {
    std::array::from_fn(|i| m[3 * i] * x + m[3 * i + 1] * y + m[3 * i + 2] * z)
}
/// Bradford-adapted sRGB to D50 XYZ.
pub fn srgb_to_xyz(rgb: Rgb) -> Xyz {
    matrix(
        &[0.4360747, 0.3850649, 0.1430804, 0.2225045, 0.7168786, 0.0606169, 0.0139322, 0.0971045, 0.7141733],
        rgb.map(srgb_to_linear),
    )
}
/// Convert D50 XYZ to sRGB, clipping channels outside the gamut.
pub fn xyz_to_srgb(v: Xyz) -> Rgb {
    matrix(&[3.1338561, -1.6168667, -0.4906146, -0.9787684, 1.9161415, 0.033454, 0.0719453, -0.2289914, 1.4052427], v)
        .map(linear_to_srgb)
}
/// Total ink coverage in percent. Full coverage on all four plates is 400.
pub fn coverage(inks: Cmyk) -> f64 {
    inks.iter().sum::<f64>() * 100.
}

fn invalid(reason: &str) -> crate::Error {
    crate::Error::InvalidProfile(reason.to_owned())
}
