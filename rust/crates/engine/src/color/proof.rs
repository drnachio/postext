//! How a page looks once the press has printed it.
use super::{OutputTransform, PrintPolicy, ProofLut};
use crate::{CancellationToken, Error, Result};

/// A lookup for the colours of a print, on its paper, and the black that
/// large areas print with.
pub struct PrintProof {
    lut: ProofLut,
    /// The colour, and the least side of an area in page pixels.
    rich: Option<([u8; 3], f64)>,
}
impl PrintProof {
    /// Read the proof of a print setup. With `paper`, white is the white of
    /// the paper.
    pub fn new(
        policy: &PrintPolicy,
        output: &OutputTransform,
        paper: bool,
        cancel: &CancellationToken,
    ) -> Result<Self> {
        let rich = policy.rich_black.map(|ink| {
            let rgb = output.proof(ink, paper).map(|v| (v * 255.).round().clamp(0., 255.) as u8);
            (rgb, policy.rich_black_min)
        });
        Ok(Self { lut: ProofLut::new(output, 17, paper, cancel)?, rich })
    }
    /// Pixels around a region that its proof depends on.
    #[cfg(feature = "raster")]
    pub(crate) fn margin(&self, scale: f64) -> u32 {
        self.rich.map_or(0, |(_, side)| (side * scale).round() as u32)
    }
    /// Proof straight RGBA pixels in place. `scale` is the pixels of the
    /// picture in one of the page.
    pub fn apply(&self, rgba: &mut [u8], width: usize, height: usize, scale: f64) -> Result<()> {
        if width.checked_mul(height).and_then(|n| n.checked_mul(4)) != Some(rgba.len()) {
            return Err(Error::Configuration("inconsistent proof extents".into()));
        }
        // The areas are those of the page as it was painted.
        let large = self.rich.and_then(|(rgb, side)| Some((rgb, black(rgba, width, (side * scale).round() as usize)?)));
        let mut before = vec![0; 1 << 16];
        for part in rgba.chunks_mut(before.len()) {
            let before = &mut before[..part.len()];
            before.copy_from_slice(part);
            self.lut.apply(before, part)?;
        }
        let (rgb, runs) = large.unwrap_or_default();
        for run in runs {
            for pixel in rgba[4 * run.start..4 * run.end].as_chunks_mut::<4>().0 {
                pixel[..3].copy_from_slice(&rgb);
            }
        }
        Ok(())
    }
}

/// The pixels of the black areas that hold a square of side `side`, as
/// runs. Black text has none, so a page with nothing else costs one pass.
fn black(rgba: &[u8], width: usize, side: usize) -> Option<Vec<std::ops::Range<usize>>> {
    let height = rgba.len() / 4 / width.max(1);
    if side < 2 || side > width || side > height {
        return None;
    }
    // For each column, the black pixels that end in this row.
    let mut tall = vec![0u32; width];
    // Where the last corner of a square is.
    let mut corners = vec![false; width * height];
    let mut found = false;
    for (y, row) in rgba.chunks(4 * width).enumerate() {
        let mut wide = 0;
        for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
            let own = pixel[0] <= 2 && pixel[1] <= 2 && pixel[2] <= 2;
            tall[x] = if own { tall[x] + 1 } else { 0 };
            wide = if tall[x] as usize >= side { wide + 1 } else { 0 };
            // A square of the page ends here.
            if wide >= side {
                found = true;
                corners[y * width + x] = true;
            }
        }
    }
    if !found {
        return None;
    }
    // From the last row up, a square covers the `side` columns before its
    // corner and the `side` rows above it.
    // For each column, the rows from this one that a square still covers.
    let mut left = vec![0; width];
    let mut runs: Vec<std::ops::Range<usize>> = vec![];
    for y in (0..height).rev() {
        let mut reach = 0;
        for x in (0..width).rev() {
            if corners[y * width + x] {
                reach = side;
            }
            if reach > 0 {
                left[x] = side;
                reach -= 1;
            }
            if left[x] > 0 {
                left[x] -= 1;
                let at = y * width + x;
                match runs.last_mut() {
                    Some(run) if run.start == at + 1 => run.start = at,
                    _ => runs.push(at..at + 1),
                }
            }
        }
    }
    Some(runs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: usize, height: usize, black: impl Fn(usize, usize) -> bool) -> Vec<u8> {
        (0..width * height).flat_map(|i| if black(i % width, i / width) { [0, 0, 0, 255] } else { [255; 4] }).collect()
    }

    /// Every pixel of every square, by its definition.
    fn plain(rgba: &[u8], width: usize, side: usize) -> Vec<bool> {
        let height = rgba.len() / 4 / width;
        let own = |x: usize, y: usize| rgba[4 * (y * width + x)] == 0;
        let mut out = vec![false; width * height];
        for y in 0..=height - side {
            for x in 0..=width - side {
                if (0..side * side).all(|i| own(x + i % side, y + i / side)) {
                    (0..side * side).for_each(|i| out[(y + i / side) * width + x + i % side] = true);
                }
            }
        }
        out
    }

    #[test]
    fn only_areas_that_hold_the_square_are_large() {
        let shapes: [fn(usize, usize) -> bool; 5] = [
            |_, _| true,
            |x, y| (3..9).contains(&x) && (2..7).contains(&y) || y == 11,
            |x, y| x + y > 14 && x < 17,
            |x, y| (x / 5 + y / 5) % 2 == 0,
            |x, y| (x * 7 + y * 13) % 11 != 0,
        ];
        for shape in shapes {
            let page = picture(23, 17, shape);
            for side in 2..8 {
                let mut own = vec![false; 23 * 17];
                for run in black(&page, 23, side).into_iter().flatten() {
                    own[run].fill(true);
                }
                assert!(own == plain(&page, 23, side), "{side}");
            }
        }
        assert!(black(&picture(8, 8, |_, _| true), 8, 9).is_none());
    }
}
