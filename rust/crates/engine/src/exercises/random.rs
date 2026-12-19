//! Match the edition seed and UTF-16 input used by existing books.
pub(super) struct Random(u32);
impl Random {
    pub fn new(seed: i64, ordinal: usize, kind: &str, sub: Option<usize>) -> Self {
        let mut h = 2_166_136_261u32;
        let mut mix = |s: &str| {
            for c in s.encode_utf16().chain([0x1f]) {
                h = (h ^ u32::from(c)).wrapping_mul(16_777_619);
            }
        };
        mix(&seed.to_string());
        mix(&ordinal.to_string());
        mix(kind);
        if let Some(q) = sub {
            mix(&q.to_string());
        }
        Self(h)
    }
    pub fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }
    pub fn index(&mut self, n: usize) -> usize {
        ((self.next() as u64 * n as u64) >> 32) as usize
    }
    pub fn order(&mut self, n: usize, move_all: bool) -> Vec<usize> {
        let mut order: Vec<_> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, self.index(i + 1));
        }
        if move_all && n > 1 {
            let fixed: Vec<_> = (0..n).filter(|&i| order[i] == i).collect();
            match fixed.as_slice() {
                [] => (),
                [i] => order.swap(*i, (*i + 1) % n),
                indexes => {
                    for (k, &i) in indexes.iter().enumerate() {
                        order[i] = indexes[(k + 1) % indexes.len()];
                    }
                }
            }
        }
        order
    }
}
