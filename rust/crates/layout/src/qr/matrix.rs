//! Reserve the function patterns before writing the data modules.
use super::{Correction, penalty};

pub(super) fn render(version: usize, level: Correction, words: &[u8]) -> Vec<u8> {
    let n = 17 + 4 * version;
    // Bit 1 initially marks a reserved function module. Bit 0 carries ink.
    let mut grid = vec![0; n * n];
    patterns(&mut grid, n, version);
    format_sites(n, |i, _| grid[i] = 2);
    let mut bit = 0;
    for pair in (1..n).rev().step_by(2) {
        // Skip the vertical timing stripe at x = 6.
        let right = if pair <= 6 { pair - 1 } else { pair };
        for row in 0..n {
            let y = if (right + 1) & 2 == 0 { n - 1 - row } else { row };
            for x in [right, right - 1] {
                let cell = &mut grid[y * n + x];
                if *cell == 0 && bit < words.len() * 8 {
                    *cell = (words[bit / 8] >> (7 - bit % 8)) & 1;
                    bit += 1;
                }
            }
        }
    }
    debug_assert_eq!(bit, words.len() * 8);

    // From here each module stores all eight candidates in one byte.
    // The fixed patterns have the same colour in every candidate.
    for (y, row) in grid.chunks_exact_mut(n).enumerate() {
        for (x, cell) in row.iter_mut().enumerate() {
            let flips = if *cell < 2 { masks(x, y) } else { 0 };
            *cell = (*cell & 1).wrapping_neg() ^ flips;
        }
    }
    let bits = format_bits(level);
    format_sites(n, |i, j| grid[i] = bits[j]);
    // In a tie retain the first mask, as in the original encoder.
    let best = (0..8).min_by_key(|&mask| penalty::score(&grid, n, mask)).unwrap();
    for cell in &mut grid {
        *cell = (*cell >> best) & 1;
    }
    grid
}

fn masks(x: usize, y: usize) -> u8 {
    let p = x * y;
    let r = p % 2 + p % 3;
    u8::from((x + y).is_multiple_of(2))
        | (u8::from(y.is_multiple_of(2)) << 1)
        | (u8::from(x.is_multiple_of(3)) << 2)
        | (u8::from((x + y).is_multiple_of(3)) << 3)
        | (u8::from((x / 3 + y / 2).is_multiple_of(2)) << 4)
        | (u8::from(r == 0) << 5)
        | (u8::from(r.is_multiple_of(2)) << 6)
        | (u8::from((x + y + p % 3).is_multiple_of(2)) << 7)
}

fn patterns(grid: &mut [u8], n: usize, version: usize) {
    let mut set = |x: usize, y: usize, dark: bool| grid[y * n + x] = 2 | u8::from(dark);
    for i in 0..n {
        set(6, i, i % 2 == 0);
        set(i, 6, i % 2 == 0);
    }
    for (cx, cy) in [(3, 3), (n - 4, 3), (3, n - 4)] {
        for y in cy.saturating_sub(4)..=(cy + 4).min(n - 1) {
            for x in cx.saturating_sub(4)..=(cx + 4).min(n - 1) {
                let radius = x.abs_diff(cx).max(y.abs_diff(cy));
                set(x, y, radius != 2 && radius != 4);
            }
        }
    }
    set(8, n - 8, true);
    if version > 1 {
        let last = version / 7 + 1;
        let step = if version == 32 { 26 } else { (4 * version + 4).div_ceil(2 * last) * 2 };
        let center = |i| if i == 0 { 6 } else { n - 7 - (last - i) * step };
        for i in 0..=last {
            for j in 0..=last {
                if (i == 0 && (j == 0 || j == last)) || (i == last && j == 0) {
                    continue;
                }
                let (cx, cy) = (center(j), center(i));
                for y in cy - 2..=cy + 2 {
                    for x in cx - 2..=cx + 2 {
                        set(x, y, x.abs_diff(cx).max(y.abs_diff(cy)) != 1);
                    }
                }
            }
        }
    }
    if version >= 7 {
        let mut rem = version;
        for _ in 0..12 {
            rem = (rem << 1) ^ ((rem >> 11) * 0x1f25);
        }
        let bits = (version << 12) | rem;
        for i in 0..18 {
            let (a, b) = (n - 11 + i % 3, i / 3);
            let ink = (bits >> i) & 1 != 0;
            set(a, b, ink);
            set(b, a, ink);
        }
    }
}

fn format_sites(n: usize, mut put: impl FnMut(usize, usize)) {
    for i in 0..6 {
        put(i * n + 8, i);
    }
    put(7 * n + 8, 6);
    put(8 * n + 8, 7);
    put(8 * n + 7, 8);
    for i in 9..15 {
        put(8 * n + 14 - i, i);
    }
    for i in 0..8 {
        put(8 * n + n - 1 - i, i);
    }
    for i in 8..15 {
        put((n - 15 + i) * n + 8, i);
    }
}

fn format_bits(level: Correction) -> [u8; 15] {
    let high = [1usize, 0, 3, 2][level as usize] << 3;
    let mut out = [0; 15];
    for mask in 0..8 {
        let fmt = high | mask;
        let mut rem = fmt;
        for _ in 0..10 {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        let bits = ((fmt << 10) | rem) ^ 0x5412;
        for (i, dst) in out.iter_mut().enumerate() {
            *dst |= (((bits >> i) & 1) as u8) << mask;
        }
    }
    out
}
