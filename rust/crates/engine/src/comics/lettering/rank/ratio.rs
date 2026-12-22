//! Logarithm of a positive finite aspect ratio. Follow the operations
//! in V8 13.6.233.17's fdlibm implementation. A final multiply followed
//! by a subtraction rounds once on the reference host. Use the same
//! explicit rounding on every target, including bare WebAssembly.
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

pub(super) fn log(mut x: f64) -> f64 {
    if x <= 0. || !x.is_finite() {
        // The caller rejects non-finite scores, including ratios that
        // overflowed or underflowed during division.
        return f64::NAN;
    }
    let mut k = 0;
    if x.is_subnormal() {
        x *= (1u64 << 54) as f64;
        k -= 54;
    }
    // Reduce x to 2^k * (1+f), with 1+f near one.
    let h = (x.to_bits() >> 32) as i32;
    let m = h & 0xfffff;
    let normalize = (m + 0x95f64) & 0x100000;
    k += (h >> 20) - 1023 + (normalize >> 20);
    let normalized = (x.to_bits() & ((1u64 << 52) - 1)) | (((normalize ^ 0x3ff00000) as u64) << 32);
    let f = f64::from_bits(normalized) - 1.;
    let hi = k as f64 * f64::from_bits(0x3fe62e42_fee00000);
    let lo = k as f64 * f64::from_bits(0x3dea39ef_35793c76);
    if (2 + m) & 0xfffff < 3 {
        if f == 0. {
            return hi + lo;
        }
        let r = f * f * (-1.0_f64 / 3.).mul_add(f, 0.5);
        return if k == 0 { f - r } else { hi - ((r - lo) - f) };
    }
    let s = f / (2. + f);
    let z = s * s;
    let w = z * z;
    let even = w.mul_add(w.mul_add(0.15313837699209373, 0.22222198432149784), 0.3999999999940942);
    let odd = w
        .mul_add(w.mul_add(w.mul_add(0.14798198605116586, 0.1818357216161805), 0.2857142874366239), 0.6666666666666735);
    let r = z * odd + w * even;
    if (0x6147a..=0x6b851).contains(&m) {
        let half = 0.5 * f * f;
        if k == 0 { f - (-s).mul_add(half + r, half) } else { hi - ((half - s.mul_add(half + r, lo)) - f) }
    } else if k == 0 {
        (-s).mul_add(f - r, f)
    } else {
        hi - (s.mul_add(f - r, -lo) - f)
    }
}
