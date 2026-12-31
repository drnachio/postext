//! Tetrahedral 3D RGB LUT interpolation for print CMYK separation and
//! screen soft-proofing (#2350), matching `packages/postext/src/color/transform.ts`
//! (`sampleRgbLut`), `softProof.ts` (`proofPixels`), and
//! `packages/postext-pdf/src/print/images.ts` (`separatePixels`) bit-for-bit.

/// Black coverage for the requested printed area. A gain of g is
/// measured at 50% coverage. Invert k + 4g k(1-k) where it is
/// monotone. Above 25% gain the parabola turns before solid ink.
/// Join its light half at k = 1/2 to a power curve with the same
/// slope (1) there, ending at solid black. At g = 1/4 this is the
/// very same quadratic. At g = 1/2 the halftone already prints solid.
fn coverage(area: f64, g: f64) -> f64 {
    if area >= 1. {
        return 1.;
    }
    if g > 0.25 && area > 0.5 + g {
        return 1. - 0.5 * ((1. - area) / (0.5 - g)).powf(1. - 2. * g);
    }
    let b = 1. + 4. * g;
    // Rationalise the smaller root to keep near-zero gains accurate.
    2. * area / (b + (b * b - 16. * g * area).max(0.).sqrt())
}

/// DeviceGray byte (0 black, 255 paper) for a sample of relative
/// luminance `y`. The press prints solid K at luminance `solid`.
/// `gain` is the dot gain in percentage points at a 50% tone.
pub fn gray_dot_value(y: f64, solid: f64, gain: f64) -> u8 {
    let area = if y >= 1. {
        0.
    } else if y <= solid {
        1.
    } else {
        (1. - y) / (1. - solid)
    };
    let k = coverage(area, gain.clamp(0., 50.) / 100.);
    ((1. - k.clamp(0., 1.)) * 255.).round() as u8
}

/// Precomputed `(grid_index, fraction)` lookup for each 8-bit channel value `0..=255`.
pub struct AxisTable {
    idx: [usize; 256],
    frac: [f64; 256],
}

impl AxisTable {
    /// Builds the 256-entry axis table for a cubic LUT of side `size` (`size >= 2`).
    pub fn build(size: usize) -> Self {
        let mut idx = [0usize; 256];
        let mut frac = [0.0f64; 256];
        let n = size.saturating_sub(1);
        if n > 0 {
            let n_f = n as f64;
            let mut v = 0usize;
            while v < 256 {
                let f = (v as f64 / 255.0) * n_f;
                let mut i = f.floor() as usize;
                if i >= n {
                    i = n - 1;
                }
                idx[v] = i;
                frac[v] = f - i as f64;
                v += 1;
            }
        }
        Self { idx, frac }
    }
}

/// Converts an interpolated channel value (computed in `f64`, narrowed to `f32`
/// as in JS `Float32Array` output, then multiplied by 255 and rounded) into `u8`.
#[inline(always)]
fn round_channel_u8(val_f64: f64) -> u8 {
    let v = f64::from(val_f64 as f32) * 255.0;
    if v <= 0.0 {
        0
    } else if v >= 255.0 {
        255
    } else {
        (v + 0.5).floor() as u8
    }
}

/// Composites an 8-bit channel over white paper (`255`) with alpha fraction `f = a / 255`.
#[inline(always)]
fn flatten_channel(ch: u8, f: f64, inv_f: f64) -> u8 {
    let v = f64::from(ch) * f + 255.0 * inv_f;
    if v <= 0.0 {
        0
    } else if v >= 255.0 {
        255
    } else {
        (v + 0.5).floor() as u8
    }
}

#[inline(always)]
fn eval_tetrahedral<const CH: usize>(
    lut: &[f32],
    s_r: usize,
    s_g: usize,
    table: &AxisTable,
    r: u8,
    g: u8,
    b: u8,
) -> [u8; CH] {
    let ir = table.idx[usize::from(r)];
    let ig = table.idx[usize::from(g)];
    let ib = table.idx[usize::from(b)];
    let rx = table.frac[usize::from(r)];
    let ry = table.frac[usize::from(g)];
    let rz = table.frac[usize::from(b)];
    let base = ir * s_r + ig * s_g + ib * CH;
    let s_b = CH;
    let (c1, c2, c3, w1, w2, w3) = if rx >= ry {
        if ry >= rz {
            (s_r, s_r + s_g, s_r + s_g + s_b, rx - ry, ry - rz, rz)
        } else if rx >= rz {
            (s_r, s_r + s_b, s_r + s_g + s_b, rx - rz, rz - ry, ry)
        } else {
            (s_b, s_r + s_b, s_r + s_g + s_b, rz - rx, rx - ry, ry)
        }
    } else if rz >= ry {
        (s_b, s_g + s_b, s_r + s_g + s_b, rz - ry, ry - rx, rx)
    } else if rz >= rx {
        (s_g, s_g + s_b, s_r + s_g + s_b, ry - rz, rz - rx, rx)
    } else {
        (s_g, s_r + s_g, s_r + s_g + s_b, ry - rx, rx - rz, rz)
    };
    let w0 = 1.0 - w1 - w2 - w3;
    let mut out = [0u8; CH];
    let mut c = 0;
    while c < CH {
        let i = base + c;
        let val = w0 * f64::from(lut[i])
            + w1 * f64::from(lut[i + c1])
            + w2 * f64::from(lut[i + c2])
            + w3 * f64::from(lut[i + c3]);
        out[c] = round_channel_u8(val);
        c += 1;
    }
    out
}

/// Separates 8-bit RGBA pixels into 8-bit CMYK bytes through a 4-channel cubic LUT.
///
/// When `flatten_alpha` is `true`, translucent pixels (`a < 255`) are composited
/// over white paper before lookup and the function returns `false`.
/// When `flatten_alpha` is `false`, `out_alpha` (if provided) receives each pixel's
/// alpha byte and the function returns `true` iff any pixel had `a < 255`.
pub fn separate_rgba(
    lut: &[f32],
    size: usize,
    rgba: &[u8],
    flatten_alpha: bool,
    out_cmyk: &mut [u8],
    out_alpha: Option<&mut [u8]>,
) -> bool {
    if size < 2 {
        return false;
    }
    let table = AxisTable::build(size);
    separate_rgba_with_table(lut, size, &table, rgba, flatten_alpha, out_cmyk, out_alpha)
}

/// Same as [`separate_rgba`], reusing a precomputed [`AxisTable`].
pub fn separate_rgba_with_table(
    lut: &[f32],
    size: usize,
    table: &AxisTable,
    rgba: &[u8],
    flatten_alpha: bool,
    out_cmyk: &mut [u8],
    out_alpha: Option<&mut [u8]>,
) -> bool {
    if size < 2 {
        return false;
    }
    let s_g = size * 4;
    let s_r = size * s_g;
    let required = size * s_r;
    if lut.len() < required {
        return false;
    }
    let lut = &lut[..required];
    let mut pixels = (rgba.len() / 4).min(out_cmyk.len() / 4);
    let mut alpha_slice = if flatten_alpha { None } else { out_alpha };
    if let Some(alpha) = alpha_slice.as_deref() {
        pixels = pixels.min(alpha.len());
    }
    let mut has_prev = false;
    let mut prev_r = 0u8;
    let mut prev_g = 0u8;
    let mut prev_b = 0u8;
    let mut last_out = [0u8; 4];
    let mut has_alpha = false;

    for p in 0..pixels {
        let o = p * 4;
        let mut r = rgba[o];
        let mut g = rgba[o + 1];
        let mut b = rgba[o + 2];
        let a = rgba[o + 3];
        if let Some(alpha) = alpha_slice.as_deref_mut() {
            alpha[p] = a;
        }
        if a < 255 {
            if flatten_alpha {
                let f = f64::from(a) / 255.0;
                let inv = 1.0 - f;
                r = flatten_channel(r, f, inv);
                g = flatten_channel(g, f, inv);
                b = flatten_channel(b, f, inv);
            } else {
                has_alpha = true;
            }
        }
        if has_prev && r == prev_r && g == prev_g && b == prev_b {
            out_cmyk[o..o + 4].copy_from_slice(&last_out);
            continue;
        }
        let cmyk = eval_tetrahedral::<4>(lut, s_r, s_g, table, r, g, b);
        out_cmyk[o..o + 4].copy_from_slice(&cmyk);
        prev_r = r;
        prev_g = g;
        prev_b = b;
        last_out = cmyk;
        has_prev = true;
    }
    has_alpha
}

/// Soft-proofs 8-bit RGBA pixels through a 3-channel cubic LUT into `out_rgba`,
/// preserving each pixel's alpha channel untouched.
pub fn proof_rgba(lut: &[f32], size: usize, rgba: &[u8], out_rgba: &mut [u8]) {
    if size < 2 {
        return;
    }
    let table = AxisTable::build(size);
    proof_rgba_with_table(lut, size, &table, rgba, out_rgba);
}

/// Same as [`proof_rgba`], reusing a precomputed [`AxisTable`].
pub fn proof_rgba_with_table(lut: &[f32], size: usize, table: &AxisTable, rgba: &[u8], out_rgba: &mut [u8]) {
    if size < 2 {
        return;
    }
    let s_g = size * 3;
    let s_r = size * s_g;
    let required = size * s_r;
    if lut.len() < required {
        return;
    }
    let lut = &lut[..required];
    let pixels = (rgba.len() / 4).min(out_rgba.len() / 4);
    let mut has_prev = false;
    let mut prev_r = 0u8;
    let mut prev_g = 0u8;
    let mut prev_b = 0u8;
    let mut last_out = [0u8; 3];

    for p in 0..pixels {
        let o = p * 4;
        let r = rgba[o];
        let g = rgba[o + 1];
        let b = rgba[o + 2];
        let a = rgba[o + 3];
        if has_prev && r == prev_r && g == prev_g && b == prev_b {
            out_rgba[o] = last_out[0];
            out_rgba[o + 1] = last_out[1];
            out_rgba[o + 2] = last_out[2];
            out_rgba[o + 3] = a;
            continue;
        }
        let rgb = eval_tetrahedral::<3>(lut, s_r, s_g, table, r, g, b);
        out_rgba[o] = rgb[0];
        out_rgba[o + 1] = rgb[1];
        out_rgba[o + 2] = rgb[2];
        out_rgba[o + 3] = a;
        prev_r = r;
        prev_g = g;
        prev_b = b;
        last_out = rgb;
        has_prev = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compensation_keeps_both_endpoints_and_the_measured_halftone() {
        for step in 0..=500 {
            let g = f64::from(step) / 1000.;
            assert_eq!(coverage(0., g), 0.);
            assert_eq!(coverage(1., g), 1.);
            if g < 0.5 {
                assert!((coverage(0.5 + g, g) - 0.5).abs() < 1e-12);
            }
            let mut last = 0.;
            for i in 0..=1024 {
                let area = f64::from(i) / 1024.;
                let k = coverage(area, g);
                assert!((last..=1.).contains(&k), "{g} {area} {k} after {last}");
                last = k;
                if g <= 0.25 || k <= 0.5 {
                    assert!((area - (k + 4. * g * k * (1. - k))).abs() < 1e-12);
                }
            }
        }
        // The inverse passes from the old light half to the new dark
        // half without a step or a change of slope.
        for g in [0.26, 0.30, 0.4, 0.49] {
            let mid = 0.5 + g;
            let step = 1e-7;
            for delta in [-step, step] {
                assert!(((coverage(mid + delta, g) - 0.5) / delta - 1.).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn gray_uses_the_black_point_of_the_press() {
        for gain in [0., 15., 25., 30., 40., 50.] {
            assert_eq!(gray_dot_value(0., 0.05, gain), 0);
            assert_eq!(gray_dot_value(0.05, 0.05, gain), 0);
            assert_eq!(gray_dot_value(1., 0.05, gain), 255);
        }
        assert_eq!(gray_dot_value(0.55, 0.1, 0.), 128);
        assert_eq!(gray_dot_value(1., 1., 25.), 255);
    }

    fn build_lut(size: usize, channels: usize, f: impl Fn(f64, f64, f64) -> Vec<f32>) -> Vec<f32> {
        let mut data = Vec::with_capacity(size * size * size * channels);
        let n = (size - 1) as f64;
        for ri in 0..size {
            for gi in 0..size {
                for bi in 0..size {
                    let v = f(ri as f64 / n, gi as f64 / n, bi as f64 / n);
                    data.extend_from_slice(&v[..channels]);
                }
            }
        }
        data
    }

    fn ref_sample_rgb_lut(lut: &[f32], size: usize, channels: usize, r8: u8, g8: u8, b8: u8) -> Vec<f32> {
        let n = size - 1;
        let fr = (f64::from(r8) / 255.0) * n as f64;
        let fg = (f64::from(g8) / 255.0) * n as f64;
        let fb = (f64::from(b8) / 255.0) * n as f64;
        let ir = (fr.floor() as usize).min(n - 1);
        let ig = (fg.floor() as usize).min(n - 1);
        let ib = (fb.floor() as usize).min(n - 1);
        let rx = fr - ir as f64;
        let ry = fg - ig as f64;
        let rz = fb - ib as f64;
        let s_r = size * size * channels;
        let s_g = size * channels;
        let s_b = channels;
        let base = ir * s_r + ig * s_g + ib * s_b;
        let (c1, c2, c3, w1, w2, w3) = if rx >= ry {
            if ry >= rz {
                (s_r, s_r + s_g, s_r + s_g + s_b, rx - ry, ry - rz, rz)
            } else if rx >= rz {
                (s_r, s_r + s_b, s_r + s_g + s_b, rx - rz, rz - ry, ry)
            } else {
                (s_b, s_r + s_b, s_r + s_g + s_b, rz - rx, rx - ry, ry)
            }
        } else if rz >= ry {
            (s_b, s_g + s_b, s_r + s_g + s_b, rz - ry, ry - rx, rx)
        } else if rz >= rx {
            (s_g, s_g + s_b, s_r + s_g + s_b, ry - rz, rz - rx, rx)
        } else {
            (s_g, s_r + s_g, s_r + s_g + s_b, ry - rx, rx - rz, rz)
        };
        let w0 = 1.0 - w1 - w2 - w3;
        (0..channels)
            .map(|c| {
                let i = base + c;
                (w0 * f64::from(lut[i])
                    + w1 * f64::from(lut[i + c1])
                    + w2 * f64::from(lut[i + c2])
                    + w3 * f64::from(lut[i + c3])) as f32
            })
            .collect()
    }

    fn ref_cmyk_lut(size: usize) -> Vec<f32> {
        build_lut(size, 4, |r, g, b| {
            // Non-linear CMYK-like mapping so all 6 tetrahedra differ.
            let c = (1.0 - r).powf(1.1) * 0.92 + 0.04 * g * (1.0 - b);
            let m = (1.0 - g).powf(0.95) * 0.88 + 0.06 * b * (1.0 - r);
            let y = (1.0 - b).powf(1.05) * 0.90 + 0.05 * r * (1.0 - g);
            let k = (1.0 - r.max(g).max(b)).powf(1.3) * 0.85;
            vec![c as f32, m as f32, y as f32, k as f32]
        })
    }

    fn ref_proof_lut(size: usize) -> Vec<f32> {
        build_lut(size, 3, |r, g, b| {
            let pr = 0.05 + 0.88 * r.powf(0.92) + 0.03 * g;
            let pg = 0.04 + 0.89 * g.powf(1.04) + 0.02 * b;
            let pb = 0.06 + 0.85 * b.powf(0.97) + 0.02 * r;
            vec![pr as f32, pg as f32, pb as f32]
        })
    }

    #[test]
    fn cmyk_matches_reference_all_tetrahedra_and_edges() {
        let size = 17;
        let lut = ref_cmyk_lut(size);
        // Corners, edges, all 6 orderings of (rx, ry, rz) within cells, plus repeated runs.
        let samples: &[(u8, u8, u8, u8)] = &[
            (0, 0, 0, 255),
            (255, 255, 255, 255),
            (255, 0, 0, 255),
            (0, 255, 0, 255),
            (0, 0, 255, 255),
            (255, 255, 0, 255),
            (255, 0, 255, 255),
            (0, 255, 255, 255),
            // 6 distinct simplex orderings inside a cell:
            (44, 38, 33, 255), // rx >= ry >= rz
            (44, 33, 38, 255), // rx >= rz > ry
            (38, 33, 44, 255), // rz > rx >= ry
            (33, 38, 44, 255), // rz >= ry > rx
            (33, 44, 38, 255), // ry > rz >= rx
            (38, 44, 33, 255), // ry > rx > rz
            // Repeated pixel for RLE fast path:
            (38, 44, 33, 255),
            (38, 44, 33, 255),
            // Near upper boundary (254/255):
            (254, 253, 255, 255),
            (127, 128, 129, 255),
        ];
        let mut rgba = Vec::with_capacity(samples.len() * 4);
        for &(r, g, b, a) in samples {
            rgba.extend_from_slice(&[r, g, b, a]);
        }
        let mut out_cmyk = vec![0u8; rgba.len()];
        let mut out_alpha = vec![0u8; samples.len()];
        let has_alpha = separate_rgba(&lut, size, &rgba, false, &mut out_cmyk, Some(&mut out_alpha));
        assert!(!has_alpha);
        assert!(out_alpha.iter().all(|&a| a == 255));

        for (p, &(r, g, b, _)) in samples.iter().enumerate() {
            let rf = ref_sample_rgb_lut(&lut, size, 4, r, g, b);
            for c in 0..4 {
                let expected = (f64::from(rf[c]) * 255.0 + 0.5).floor() as u8;
                assert_eq!(out_cmyk[p * 4 + c], expected, "pixel {p} ({r},{g},{b}) ch {c}");
            }
        }
    }

    #[test]
    fn cmyk_alpha_keep_and_flatten() {
        let size = 9;
        let lut = ref_cmyk_lut(size);
        let samples: &[(u8, u8, u8, u8)] = &[
            (20, 100, 200, 0),
            (20, 100, 200, 128),
            (20, 100, 200, 254),
            (20, 100, 200, 255),
            (20, 100, 200, 128),
            (0, 0, 0, 0),
        ];
        let mut rgba = Vec::with_capacity(samples.len() * 4);
        for &(r, g, b, a) in samples {
            rgba.extend_from_slice(&[r, g, b, a]);
        }

        // Keep alpha
        let mut cmyk_keep = vec![0u8; rgba.len()];
        let mut alpha_keep = vec![0u8; samples.len()];
        let has_alpha = separate_rgba(&lut, size, &rgba, false, &mut cmyk_keep, Some(&mut alpha_keep));
        assert!(has_alpha);
        for (p, &(r, g, b, a)) in samples.iter().enumerate() {
            assert_eq!(alpha_keep[p], a);
            let rf = ref_sample_rgb_lut(&lut, size, 4, r, g, b);
            for c in 0..4 {
                let expected = (f64::from(rf[c]) * 255.0 + 0.5).floor() as u8;
                assert_eq!(cmyk_keep[p * 4 + c], expected);
            }
        }

        // Flatten alpha over white paper
        let mut cmyk_flat = vec![0u8; rgba.len()];
        let has_alpha_flat = separate_rgba(&lut, size, &rgba, true, &mut cmyk_flat, None);
        assert!(!has_alpha_flat);
        for (p, &(r, g, b, a)) in samples.iter().enumerate() {
            let (fr, fg, fb) = if a < 255 {
                let f = f64::from(a) / 255.0;
                (
                    (f64::from(r) * f + 255.0 * (1.0 - f) + 0.5).floor() as u8,
                    (f64::from(g) * f + 255.0 * (1.0 - f) + 0.5).floor() as u8,
                    (f64::from(b) * f + 255.0 * (1.0 - f) + 0.5).floor() as u8,
                )
            } else {
                (r, g, b)
            };
            let rf = ref_sample_rgb_lut(&lut, size, 4, fr, fg, fb);
            for c in 0..4 {
                let expected = (f64::from(rf[c]) * 255.0 + 0.5).floor() as u8;
                assert_eq!(cmyk_flat[p * 4 + c], expected, "flat pixel {p} ch {c}");
            }
        }
    }

    #[test]
    fn proof_matches_reference_and_preserves_alpha() {
        let size = 17;
        let lut = ref_proof_lut(size);
        let mut rgba = Vec::new();
        for r in (0..=255u8).step_by(51) {
            for g in (0..=255u8).step_by(51) {
                for b in (0..=255u8).step_by(51) {
                    let a = r.wrapping_add(g);
                    rgba.extend_from_slice(&[r, g, b, a]);
                    // Repeat once to exercise RLE fast path with a different alpha.
                    rgba.extend_from_slice(&[r, g, b, a ^ 0x55]);
                }
            }
        }
        let mut out = vec![0u8; rgba.len()];
        proof_rgba(&lut, size, &rgba, &mut out);

        for p in 0..(rgba.len() / 4) {
            let o = p * 4;
            let rf = ref_sample_rgb_lut(&lut, size, 3, rgba[o], rgba[o + 1], rgba[o + 2]);
            for c in 0..3 {
                let expected = (f64::from(rf[c]) * 255.0 + 0.5).floor() as u8;
                assert_eq!(out[o + c], expected, "pixel {p} ch {c}");
            }
            assert_eq!(out[o + 3], rgba[o + 3], "alpha preserved at pixel {p}");
        }
    }
}
