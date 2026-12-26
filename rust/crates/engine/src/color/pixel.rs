use super::OutputTransform;
use crate::{CancellationToken, Error, Result};
use postext_colorlut::{AxisTable, proof_rgba_with_table, separate_rgba_with_table};

struct Lut {
    size: usize,
    table: AxisTable,
    samples: Vec<f32>,
}
impl Lut {
    fn new<const N: usize>(
        size: usize,
        cancel: &CancellationToken,
        convert: impl Fn([f64; 3]) -> [f64; N],
    ) -> Result<Self> {
        if !(2..=129).contains(&size) {
            return Err(Error::Limit("ICC pixel grid side (2 to 129)"));
        }
        cancel.check()?;
        let mut samples = Vec::with_capacity(size * size * size * N);
        for r in 0..size {
            cancel.check()?;
            for g in 0..size {
                for b in 0..size {
                    let rgb = [r, g, b].map(|x| x as f64 / (size - 1) as f64);
                    samples.extend(convert(rgb).map(|v| v as f32));
                }
            }
        }
        Ok(Self { size, table: AxisTable::build(size), samples })
    }
}
/// Reusable lookup for separating straight RGBA pixels.
pub struct SeparationLut(Lut);
impl SeparationLut {
    /// Build a cubic RGB table for the requested press. Larger grids
    /// trade memory and setup time for more precise interpolation.
    pub fn new(output: &OutputTransform, size: usize, cancel: &CancellationToken) -> Result<Self> {
        Ok(Self(Lut::new(size, cancel, |rgb| output.from_rgb(rgb))?))
    }
    /// The table for pixels that `source` describes.
    #[cfg(all(feature = "pdf", feature = "raster"))]
    pub(crate) fn through(
        output: &OutputTransform,
        source: Option<&super::IccProfile>,
        size: usize,
        cancel: &CancellationToken,
    ) -> Result<Self> {
        let Some(source) = source else { return Self::new(output, size, cancel) };
        source.device_to_xyz(&[0.; 3], output.options().intent)?;
        let intent = output.options().intent;
        Ok(Self(Lut::new(size, cancel, |rgb| {
            output.from_xyz(source.device_to_xyz(&rgb, intent).expect("checked source profile"))
        })?))
    }
    /// Separate into exactly four bytes per pixel. Supply one alpha byte
    /// per pixel to retain transparency. Otherwise flatten onto white.
    /// Returns true if any retained alpha is below 255.
    pub fn apply(&self, rgba: &[u8], cmyk: &mut [u8], alpha: Option<&mut [u8]>) -> Result<bool> {
        if !rgba.len().is_multiple_of(4)
            || rgba.len() != cmyk.len()
            || alpha.as_ref().is_some_and(|a| a.len() != rgba.len() / 4)
        {
            return Err(Error::Configuration("inconsistent RGBA, CMYK or alpha extents".into()));
        }
        let lut = &self.0;
        Ok(separate_rgba_with_table(&lut.samples, lut.size, &lut.table, rgba, alpha.is_none(), cmyk, alpha))
    }
}
/// Reusable soft-proof lookup. RGB colors are separated through the
/// output profile and converted back to screen sRGB.
pub struct ProofLut(Lut);
impl ProofLut {
    /// Build the lookup with optional simulation of the paper color.
    pub fn new(output: &OutputTransform, size: usize, paper: bool, cancel: &CancellationToken) -> Result<Self> {
        Ok(Self(Lut::new(size, cancel, |rgb| output.proof(output.from_rgb(rgb), paper))?))
    }
    /// Apply to a full image or a contiguous region, preserving alpha.
    pub fn apply(&self, rgba: &[u8], proof: &mut [u8]) -> Result<()> {
        if !rgba.len().is_multiple_of(4) || proof.len() != rgba.len() {
            return Err(Error::Configuration("inconsistent proof extents".into()));
        }
        let lut = &self.0;
        proof_rgba_with_table(&lut.samples, lut.size, &lut.table, rgba, proof);
        Ok(())
    }
}
