//! Arithmetic for balloon contours only, following the fdlibm operations
//! in V8 13.6.233.17. Rounding can affect the side of a vertex used by
//! a connector. Keep the explicit fused multiply-add operations and the separate
//! rounding of the residual product in the sine approximation.
//! The contour sampling limit bounds the required argument reduction.
//
// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
// Developed at SunSoft, a Sun Microsystems, Inc. business.
// Permission to use, copy, modify, and distribute this
// software is freely granted, provided that this notice
// is preserved.
//
// The original code was modified by Google Inc.
// Copyright 2016 the V8 project authors. All rights reserved.
// See data/CONTOUR_NOTICES.txt for the original notices and license.

fn high(x: f64) -> u32 {
    (x.to_bits() >> 32) as u32
}
fn word(h: u32) -> f64 {
    f64::from_bits(u64::from(h) << 32)
}

#[inline]
fn poly<const N: usize>(x: f64, coefficients: [f64; N]) -> f64 {
    let mut p = coefficients[N - 1];
    for &c in coefficients[..N - 1].iter().rev() {
        p = x.mul_add(p, c);
    }
    p
}

// Subtract n quarter turns in successively finer parts of pi/2. Keep
// the residual with the reduced argument, even after cancellation.
fn reduce(x: f64) -> (i32, f64, f64) {
    // The highest frequency is one cycle per eight vertices.
    // Even at 2^20 vertices the largest argument is less than 2^18 pi.
    const FIRST: f64 = 1.5707963267341256;
    const SECOND: f64 = 6.077100506303966e-11;
    const THIRD: f64 = 2.0222662487111665e-21;
    const TAIL1: f64 = 6.077100506506192e-11;
    const TAIL2: f64 = 2.0222662487959506e-21;
    const TAIL3: f64 = 8.4784276603689e-32;
    debug_assert!(x.is_finite() && x.abs() <= 824_000.);
    let a = x.abs();
    let h = high(a);
    if h <= 0x3fe921fb {
        return (0, x, 0.);
    }
    let n = if h < 0x4002d97c { 1 } else { (a * std::f64::consts::FRAC_2_PI + 0.5) as i32 };
    let k = f64::from(n);
    let mut r = a - k * FIRST;
    let mut w = k * TAIL1;
    if h < 0x4002d97c {
        if h == 0x3ff921fb {
            r -= SECOND;
            w = TAIL2;
        }
    } else {
        let loss = |d: f64| (h >> 20) as i32 - (high(d.abs()) >> 20) as i32;
        for (threshold, part, tail) in [(16, SECOND, TAIL2), (49, THIRD, TAIL3)] {
            if loss(r - w) <= threshold {
                break;
            }
            let t = r;
            let p = k * part;
            r = t - p;
            w = k * tail - ((t - r) - p);
        }
    }
    let hi = r - w;
    let lo = (r - hi) - w;
    if x < 0. { (-n, -hi, -lo) } else { (n, hi, lo) }
}

fn trig(angle: f64, cosine: bool) -> f64 {
    let (n, x, y) = reduce(angle);
    let quadrant = (n + i32::from(cosine)) & 3;
    let h = high(x.abs());
    let z = x * x;
    // Recover the requested quadrant with just one polynomial.
    let magnitude = if quadrant & 1 == 0 {
        let a = -0.16666666666666632;
        let r = poly(
            z,
            [
                0.00833333333332249,
                -0.0001984126982985795,
                2.7557313707070068e-6,
                -2.5050760253406863e-8,
                1.58969099521155e-10,
            ],
        );
        let v = z * x;
        if h < 0x3e400000 {
            x
        } else if n == 0 {
            v.mul_add(z.mul_add(r, a), x)
        } else {
            x - ((-v).mul_add(a, z.mul_add(0.5 * y - v * r, -y)))
        }
    } else {
        let r = z * poly(
            z,
            [
                0.0416666666666666,
                -0.001388888888887411,
                2.480158728947673e-5,
                -2.7557314351390663e-7,
                2.087572321298175e-9,
                -1.1359647557788195e-11,
            ],
        );
        // Split 1 - z/2 around an exactly representable offset.
        let offset = if h < 0x3fd33333 {
            0.
        } else if h > 0x3fe90000 {
            0.28125
        } else {
            word(h - 0x00200000)
        };
        (1. - offset) - ((z.mul_add(0.5, -offset)) - (z.mul_add(r, -(x * y))))
    };
    if quadrant >= 2 { -magnitude } else { magnitude }
}

pub(super) fn sin(angle: f64) -> f64 {
    trig(angle, false)
}
pub(super) fn cos(angle: f64) -> f64 {
    trig(angle, true)
}

// The skew of a sound effect is limited to ±60 degrees. This keeps
// quarter-turn reduction and the reciprocal correction well conditioned.
pub(super) fn skew_tan(angle: f64) -> f64 {
    debug_assert!(angle.abs() <= 1.048);
    let (n, mut x, mut y) = reduce(angle);
    let h = high(x.abs());
    if h < 0x3e300000 {
        return x;
    }
    let reflected = h >= 0x3fe59428;
    let sign = x.signum();
    if reflected {
        let d = std::f64::consts::FRAC_PI_4 - x.abs();
        x = d + (3.061616997868383e-17 - sign * y);
        y = 0.;
    }
    let z = x * x;
    let w = z * z;
    let a = poly(
        w,
        [
            0.13333333333320124,
            0.021869488294859542,
            0.0035920791075913124,
            0.0005880412408202641,
            0.00007817944429395571,
            -0.000018558637485527546,
        ],
    );
    let b = z * poly(
        w,
        [
            0.05396825397622605,
            0.0088632398235993,
            0.0014562094543252903,
            0.0002464631348184699,
            0.00007140724913826082,
            0.00002590730518636337,
        ],
    );
    let cube = z * x;
    let residual = z.mul_add(cube.mul_add(a + b, y), y);
    let tail = cube.mul_add(0.3333333333333341, residual);
    let t = x + tail;
    if reflected {
        let dir = if n == 0 { 1. } else { -1. };
        return sign * (dir - 2. * (x - (t * t / (t + dir) - tail)));
    }
    if n == 0 {
        return t;
    }
    // Separate the leading words before computing -1 / (x + tail).
    let hi = word(high(t));
    let lo = tail - (hi - x);
    let inv = -1. / t;
    let leading = word(high(inv));
    inv.mul_add(leading.mul_add(lo, leading.mul_add(hi, 1.)), leading)
}
