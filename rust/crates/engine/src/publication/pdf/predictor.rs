//! Lossless Flate encoding for photos converted to four press inks.
//! Keep the usual stream for artwork that compresses better as it is.

use super::file::{File, Ref};
use crate::{CancellationToken, Error, Result};
use postext_compress::ZlibEncoder;

const INKS: usize = 4;
const PAETH: u8 = 4;

/// PNG filter 4. In a tie the left sample comes first, then the one above.
#[inline]
pub(super) fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let a = i16::from(up) - i16::from(corner);
    let b = i16::from(left) - i16::from(corner);
    let c = (a + b).abs();
    if a.abs() <= b.abs() && a.abs() <= c {
        left
    } else if b.abs() <= c {
        up
    } else {
        corner
    }
}

pub(super) fn write(
    file: &mut File,
    fields: &str,
    mut samples: Vec<u8>,
    columns: u32,
    cancel: &CancellationToken,
) -> Result<Ref> {
    let stride = (columns as usize)
        .checked_mul(INKS)
        .filter(|&s| s > 0 && samples.len().is_multiple_of(s))
        .ok_or_else(|| Error::Configuration("inconsistent CMYK rows".into()))?;
    if !saves_space(&samples, stride, cancel)? {
        return file.stream(fields, &samples, true);
    }
    predict(&mut samples, stride, cancel)?;
    let fields = format!("{fields} /DecodeParms << /Predictor 15 /Columns {columns} /Colors 4 /BitsPerComponent 8 >>");
    file.predicted(&fields, samples)
}

/// Sample three strips of about one DEFLATE window each. The savings
/// must clear a margin since a strip may be smoother than the whole.
fn saves_space(samples: &[u8], stride: usize, cancel: &CancellationToken) -> Result<bool> {
    let height = samples.len() / stride;
    let rows = (32 * 1024usize).div_ceil(stride).max(2);
    if samples.len() < 1024 * 1024 || height < 12 * rows {
        return Ok(false);
    }
    let size = rows * stride;
    let mut strip = Vec::with_capacity(size + rows);
    let mut encoder = ZlibEncoder::default();
    let (mut plain, mut predicted) = (0, 0);
    for part in [1, 3, 5] {
        let start = (height - rows) * part / 6 * stride;
        strip.clear();
        strip.extend_from_slice(&samples[start..start + size]);
        plain += encoder.compress(&strip, 6).len();
        predict(&mut strip, stride, cancel)?;
        predicted += encoder.compress_runs(&strip).len();
    }
    Ok(predicted < plain - plain / 12)
}

/// Insert a filter byte on every row. Writing from the end leaves the
/// original left and upper neighbours intact until their last use.
fn predict(data: &mut Vec<u8>, stride: usize, cancel: &CancellationToken) -> Result<()> {
    let height = data.len() / stride;
    data.try_reserve_exact(height).map_err(|_| Error::Limit("filtered CMYK image"))?;
    data.resize(data.len() + height, 0);
    for row in (0..height).rev() {
        if row.is_multiple_of(32) {
            cancel.check()?;
        }
        let source = row * stride;
        let dest = source + row;
        for i in (0..stride).rev() {
            let at = source + i;
            let left = if i >= INKS { data[at - INKS] } else { 0 };
            let up = if row > 0 { data[at - stride] } else { 0 };
            let corner = if row > 0 && i >= INKS { data[at - stride - INKS] } else { 0 };
            data[dest + 1 + i] = data[at].wrapping_sub(paeth(left, up, corner));
        }
        data[dest] = PAETH;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_uses_original_samples_across_rows_and_wraps_each_ink() {
        let mut data = vec![1, 10, 250, 40, 4, 8, 1, 40, 3, 15, 250, 36, 7, 11, 0, 30];
        predict(&mut data, 8, &CancellationToken::new()).unwrap();
        assert_eq!(data, [4, 1, 10, 250, 40, 3, 254, 7, 0, 4, 2, 5, 0, 252, 3, 252, 255, 250]);
    }

    #[test]
    fn do_not_filter_icons_or_the_repeated_pattern_of_a_flat_fill() {
        let cancel = CancellationToken::new();
        assert!(!saves_space(&[4; 32], 16, &cancel).unwrap());
        assert!(!saves_space(&[100, 30, 0, 17].repeat(1024 * 512), 4096, &cancel).unwrap());
    }
}
