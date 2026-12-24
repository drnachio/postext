//! Batch glyph-fallback coverage scanning (#2406).
//!
//! Pre-compiles each registered face's merged Unicode coverage ranges together
//! with the Unicode `SKIPPED` set (`[\p{Z}\p{Cc}\p{Cf}\p{M}\p{Cs}]`) into a
//! single 8 KB L1-resident BMP bitset (`ok_bmp`), so scanning UTF-16 text runs
//! tests one bit per code unit and only leaves the hot loop for surrogate pairs
//! or genuinely missing code points.

/// Whether a unit is a mark, a format character or a space.
pub(crate) fn skipped(c: u16) -> bool {
    let i = SKIPPED_BMP.partition_point(|r| r.1 < c);
    SKIPPED_BMP.get(i).is_some_and(|r| r.0 <= c)
}

/// BMP code points matching `/^[\p{Z}\p{Cc}\p{Cf}\p{M}\p{Cs}]$/u` (excluding
/// surrogates, which are handled explicitly during UTF-16 decoding).
const SKIPPED_BMP: &[(u16, u16)] = &[
    (0x0000, 0x0020),
    (0x007F, 0x00A0),
    (0x00AD, 0x00AD),
    (0x0300, 0x036F),
    (0x0483, 0x0489),
    (0x0591, 0x05BD),
    (0x05BF, 0x05BF),
    (0x05C1, 0x05C2),
    (0x05C4, 0x05C5),
    (0x05C7, 0x05C7),
    (0x0600, 0x0605),
    (0x0610, 0x061A),
    (0x061C, 0x061C),
    (0x064B, 0x065F),
    (0x0670, 0x0670),
    (0x06D6, 0x06DD),
    (0x06DF, 0x06E4),
    (0x06E7, 0x06E8),
    (0x06EA, 0x06ED),
    (0x070F, 0x070F),
    (0x0711, 0x0711),
    (0x0730, 0x074A),
    (0x07A6, 0x07B0),
    (0x07EB, 0x07F3),
    (0x07FD, 0x07FD),
    (0x0816, 0x0819),
    (0x081B, 0x0823),
    (0x0825, 0x0827),
    (0x0829, 0x082D),
    (0x0859, 0x085B),
    (0x0890, 0x0891),
    (0x0897, 0x089F),
    (0x08CA, 0x0903),
    (0x093A, 0x093C),
    (0x093E, 0x094F),
    (0x0951, 0x0957),
    (0x0962, 0x0963),
    (0x0981, 0x0983),
    (0x09BC, 0x09BC),
    (0x09BE, 0x09C4),
    (0x09C7, 0x09C8),
    (0x09CB, 0x09CD),
    (0x09D7, 0x09D7),
    (0x09E2, 0x09E3),
    (0x09FE, 0x09FE),
    (0x0A01, 0x0A03),
    (0x0A3C, 0x0A3C),
    (0x0A3E, 0x0A42),
    (0x0A47, 0x0A48),
    (0x0A4B, 0x0A4D),
    (0x0A51, 0x0A51),
    (0x0A70, 0x0A71),
    (0x0A75, 0x0A75),
    (0x0A81, 0x0A83),
    (0x0ABC, 0x0ABC),
    (0x0ABE, 0x0AC5),
    (0x0AC7, 0x0AC9),
    (0x0ACB, 0x0ACD),
    (0x0AE2, 0x0AE3),
    (0x0AFA, 0x0AFF),
    (0x0B01, 0x0B03),
    (0x0B3C, 0x0B3C),
    (0x0B3E, 0x0B44),
    (0x0B47, 0x0B48),
    (0x0B4B, 0x0B4D),
    (0x0B55, 0x0B57),
    (0x0B62, 0x0B63),
    (0x0B82, 0x0B82),
    (0x0BBE, 0x0BC2),
    (0x0BC6, 0x0BC8),
    (0x0BCA, 0x0BCD),
    (0x0BD7, 0x0BD7),
    (0x0C00, 0x0C04),
    (0x0C3C, 0x0C3C),
    (0x0C3E, 0x0C44),
    (0x0C46, 0x0C48),
    (0x0C4A, 0x0C4D),
    (0x0C55, 0x0C56),
    (0x0C62, 0x0C63),
    (0x0C81, 0x0C83),
    (0x0CBC, 0x0CBC),
    (0x0CBE, 0x0CC4),
    (0x0CC6, 0x0CC8),
    (0x0CCA, 0x0CCD),
    (0x0CD5, 0x0CD6),
    (0x0CE2, 0x0CE3),
    (0x0CF3, 0x0CF3),
    (0x0D00, 0x0D03),
    (0x0D3B, 0x0D3C),
    (0x0D3E, 0x0D44),
    (0x0D46, 0x0D48),
    (0x0D4A, 0x0D4D),
    (0x0D57, 0x0D57),
    (0x0D62, 0x0D63),
    (0x0D81, 0x0D83),
    (0x0DCA, 0x0DCA),
    (0x0DCF, 0x0DD4),
    (0x0DD6, 0x0DD6),
    (0x0DD8, 0x0DDF),
    (0x0DF2, 0x0DF3),
    (0x0E31, 0x0E31),
    (0x0E34, 0x0E3A),
    (0x0E47, 0x0E4E),
    (0x0EB1, 0x0EB1),
    (0x0EB4, 0x0EBC),
    (0x0EC8, 0x0ECE),
    (0x0F18, 0x0F19),
    (0x0F35, 0x0F35),
    (0x0F37, 0x0F37),
    (0x0F39, 0x0F39),
    (0x0F3E, 0x0F3F),
    (0x0F71, 0x0F84),
    (0x0F86, 0x0F87),
    (0x0F8D, 0x0F97),
    (0x0F99, 0x0FBC),
    (0x0FC6, 0x0FC6),
    (0x102B, 0x103E),
    (0x1056, 0x1059),
    (0x105E, 0x1060),
    (0x1062, 0x1064),
    (0x1067, 0x106D),
    (0x1071, 0x1074),
    (0x1082, 0x108D),
    (0x108F, 0x108F),
    (0x109A, 0x109D),
    (0x135D, 0x135F),
    (0x1680, 0x1680),
    (0x1712, 0x1715),
    (0x1732, 0x1734),
    (0x1752, 0x1753),
    (0x1772, 0x1773),
    (0x17B4, 0x17D3),
    (0x17DD, 0x17DD),
    (0x180B, 0x180F),
    (0x1885, 0x1886),
    (0x18A9, 0x18A9),
    (0x1920, 0x192B),
    (0x1930, 0x193B),
    (0x1A17, 0x1A1B),
    (0x1A55, 0x1A5E),
    (0x1A60, 0x1A7C),
    (0x1A7F, 0x1A7F),
    (0x1AB0, 0x1ADD),
    (0x1AE0, 0x1AEB),
    (0x1B00, 0x1B04),
    (0x1B34, 0x1B44),
    (0x1B6B, 0x1B73),
    (0x1B80, 0x1B82),
    (0x1BA1, 0x1BAD),
    (0x1BE6, 0x1BF3),
    (0x1C24, 0x1C37),
    (0x1CD0, 0x1CD2),
    (0x1CD4, 0x1CE8),
    (0x1CED, 0x1CED),
    (0x1CF4, 0x1CF4),
    (0x1CF7, 0x1CF9),
    (0x1DC0, 0x1DFF),
    (0x2000, 0x200F),
    (0x2028, 0x202F),
    (0x205F, 0x2064),
    (0x2066, 0x206F),
    (0x20D0, 0x20F0),
    (0x2CEF, 0x2CF1),
    (0x2D7F, 0x2D7F),
    (0x2DE0, 0x2DFF),
    (0x3000, 0x3000),
    (0x302A, 0x302F),
    (0x3099, 0x309A),
    (0xA66F, 0xA672),
    (0xA674, 0xA67D),
    (0xA69E, 0xA69F),
    (0xA6F0, 0xA6F1),
    (0xA802, 0xA802),
    (0xA806, 0xA806),
    (0xA80B, 0xA80B),
    (0xA823, 0xA827),
    (0xA82C, 0xA82C),
    (0xA880, 0xA881),
    (0xA8B4, 0xA8C5),
    (0xA8E0, 0xA8F1),
    (0xA8FF, 0xA8FF),
    (0xA926, 0xA92D),
    (0xA947, 0xA953),
    (0xA980, 0xA983),
    (0xA9B3, 0xA9C0),
    (0xA9E5, 0xA9E5),
    (0xAA29, 0xAA36),
    (0xAA43, 0xAA43),
    (0xAA4C, 0xAA4D),
    (0xAA7B, 0xAA7D),
    (0xAAB0, 0xAAB0),
    (0xAAB2, 0xAAB4),
    (0xAAB7, 0xAAB8),
    (0xAABE, 0xAABF),
    (0xAAC1, 0xAAC1),
    (0xAAEB, 0xAAEF),
    (0xAAF5, 0xAAF6),
    (0xABE3, 0xABEA),
    (0xABEC, 0xABED),
    (0xFB1E, 0xFB1E),
    (0xFE00, 0xFE0F),
    (0xFE20, 0xFE2F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
];

/// Astral code points matching `/^[\p{Z}\p{Cc}\p{Cf}\p{M}\p{Cs}]$/u`.
const SKIPPED_ASTRAL: &[(u32, u32)] = &[
    (0x101FD, 0x101FD),
    (0x102E0, 0x102E0),
    (0x10376, 0x1037A),
    (0x10A01, 0x10A03),
    (0x10A05, 0x10A06),
    (0x10A0C, 0x10A0F),
    (0x10A38, 0x10A3A),
    (0x10A3F, 0x10A3F),
    (0x10AE5, 0x10AE6),
    (0x10D24, 0x10D27),
    (0x10D69, 0x10D6D),
    (0x10EAB, 0x10EAC),
    (0x10EFA, 0x10EFF),
    (0x10F46, 0x10F50),
    (0x10F82, 0x10F85),
    (0x11000, 0x11002),
    (0x11038, 0x11046),
    (0x11070, 0x11070),
    (0x11073, 0x11074),
    (0x1107F, 0x11082),
    (0x110B0, 0x110BA),
    (0x110BD, 0x110BD),
    (0x110C2, 0x110C2),
    (0x110CD, 0x110CD),
    (0x11100, 0x11102),
    (0x11127, 0x11134),
    (0x11145, 0x11146),
    (0x11173, 0x11173),
    (0x11180, 0x11182),
    (0x111B3, 0x111C0),
    (0x111C9, 0x111CC),
    (0x111CE, 0x111CF),
    (0x1122C, 0x11237),
    (0x1123E, 0x1123E),
    (0x11241, 0x11241),
    (0x112DF, 0x112EA),
    (0x11300, 0x11303),
    (0x1133B, 0x1133C),
    (0x1133E, 0x11344),
    (0x11347, 0x11348),
    (0x1134B, 0x1134D),
    (0x11357, 0x11357),
    (0x11362, 0x11363),
    (0x11366, 0x1136C),
    (0x11370, 0x11374),
    (0x113B8, 0x113C0),
    (0x113C2, 0x113C2),
    (0x113C5, 0x113C5),
    (0x113C7, 0x113CA),
    (0x113CC, 0x113D0),
    (0x113D2, 0x113D2),
    (0x113E1, 0x113E2),
    (0x11435, 0x11446),
    (0x1145E, 0x1145E),
    (0x114B0, 0x114C3),
    (0x115AF, 0x115B5),
    (0x115B8, 0x115C0),
    (0x115DC, 0x115DD),
    (0x11630, 0x11640),
    (0x116AB, 0x116B7),
    (0x1171D, 0x1172B),
    (0x1182C, 0x1183A),
    (0x11930, 0x11935),
    (0x11937, 0x11938),
    (0x1193B, 0x1193E),
    (0x11940, 0x11940),
    (0x11942, 0x11943),
    (0x119D1, 0x119D7),
    (0x119DA, 0x119E0),
    (0x119E4, 0x119E4),
    (0x11A01, 0x11A0A),
    (0x11A33, 0x11A39),
    (0x11A3B, 0x11A3E),
    (0x11A47, 0x11A47),
    (0x11A51, 0x11A5B),
    (0x11A8A, 0x11A99),
    (0x11B60, 0x11B67),
    (0x11C2F, 0x11C36),
    (0x11C38, 0x11C3F),
    (0x11C92, 0x11CA7),
    (0x11CA9, 0x11CB6),
    (0x11D31, 0x11D36),
    (0x11D3A, 0x11D3A),
    (0x11D3C, 0x11D3D),
    (0x11D3F, 0x11D45),
    (0x11D47, 0x11D47),
    (0x11D8A, 0x11D8E),
    (0x11D90, 0x11D91),
    (0x11D93, 0x11D97),
    (0x11EF3, 0x11EF6),
    (0x11F00, 0x11F01),
    (0x11F03, 0x11F03),
    (0x11F34, 0x11F3A),
    (0x11F3E, 0x11F42),
    (0x11F5A, 0x11F5A),
    (0x13430, 0x13440),
    (0x13447, 0x13455),
    (0x1611E, 0x1612F),
    (0x16AF0, 0x16AF4),
    (0x16B30, 0x16B36),
    (0x16F4F, 0x16F4F),
    (0x16F51, 0x16F87),
    (0x16F8F, 0x16F92),
    (0x16FE4, 0x16FE4),
    (0x16FF0, 0x16FF1),
    (0x1BC9D, 0x1BC9E),
    (0x1BCA0, 0x1BCA3),
    (0x1CF00, 0x1CF2D),
    (0x1CF30, 0x1CF46),
    (0x1D165, 0x1D169),
    (0x1D16D, 0x1D182),
    (0x1D185, 0x1D18B),
    (0x1D1AA, 0x1D1AD),
    (0x1D242, 0x1D244),
    (0x1DA00, 0x1DA36),
    (0x1DA3B, 0x1DA6C),
    (0x1DA75, 0x1DA75),
    (0x1DA84, 0x1DA84),
    (0x1DA9B, 0x1DA9F),
    (0x1DAA1, 0x1DAAF),
    (0x1E000, 0x1E006),
    (0x1E008, 0x1E018),
    (0x1E01B, 0x1E021),
    (0x1E023, 0x1E024),
    (0x1E026, 0x1E02A),
    (0x1E08F, 0x1E08F),
    (0x1E130, 0x1E136),
    (0x1E2AE, 0x1E2AE),
    (0x1E2EC, 0x1E2EF),
    (0x1E4EC, 0x1E4EF),
    (0x1E5EE, 0x1E5EF),
    (0x1E6E3, 0x1E6E3),
    (0x1E6E6, 0x1E6E6),
    (0x1E6EE, 0x1E6EF),
    (0x1E6F5, 0x1E6F5),
    (0x1E8D0, 0x1E8D6),
    (0x1E944, 0x1E94A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
    (0xE0100, 0xE01EF),
];

#[inline]
fn set_bmp_range(bmp: &mut [u32; 2048], lo: u16, hi: u16) {
    let mut c = usize::from(lo);
    let end = usize::from(hi);
    // Align to word boundary.
    while c <= end && (c & 31) != 0 {
        bmp[c >> 5] |= 1u32 << (c & 31);
        c += 1;
    }
    // Fill whole 32-bit words.
    while c + 31 <= end {
        bmp[c >> 5] = u32::MAX;
        c += 32;
    }
    // Remainder bits.
    while c <= end {
        bmp[c >> 5] |= 1u32 << (c & 31);
        c += 1;
    }
}

#[inline]
fn clear_bmp_range(bmp: &mut [u32; 2048], lo: u16, hi: u16) {
    let mut c = usize::from(lo);
    let end = usize::from(hi);
    while c <= end {
        bmp[c >> 5] &= !(1u32 << (c & 31));
        c += 1;
    }
}

#[inline]
fn in_sorted_ranges(ranges: &[(u32, u32)], cp: u32) -> bool {
    let mut lo = 0usize;
    let mut hi = ranges.len();
    while lo < hi {
        let mid = lo + ((hi - lo) >> 1);
        let (a, b) = ranges[mid];
        if cp < a {
            hi = mid;
        } else if cp > b {
            lo = mid + 1;
        } else {
            return true;
        }
    }
    false
}

/// Pre-compiled coverage bitset for one font face (union of face coverage + skipped).
pub struct CoverageSet {
    /// Bit `c` is `1` iff BMP code unit `c` is covered by the face OR skipped.
    /// High surrogates (`0xD800..=0xDBFF`) are forced to `0` so the hot loop
    /// always decodes surrogate pairs; lone low surrogates (`0xDC00..=0xDFFF`)
    /// are forced to `1` (skipped).
    ok_bmp: Box<[u32; 2048]>,
    astral: Vec<(u32, u32)>,
}

impl CoverageSet {
    /// Builds a [`CoverageSet`] from flat `[lo_0, hi_0, lo_1, hi_1, ...]` intervals.
    pub fn from_flat_ranges(flat: &[u32]) -> Self {
        let mut ok_bmp = Box::new([0u32; 2048]);
        for &(lo, hi) in SKIPPED_BMP {
            set_bmp_range(&mut ok_bmp, lo, hi);
        }
        let mut astral = Vec::new();
        for &[lo, hi] in flat.as_chunks::<2>().0 {
            if lo > hi {
                continue;
            }
            if lo <= 0xFFFF {
                set_bmp_range(&mut ok_bmp, lo as u16, hi.min(0xFFFF) as u16);
            }
            if hi > 0xFFFF {
                astral.push((lo.max(0x10000), hi));
            }
        }
        // High surrogates must trap to slow path; lone low surrogates are skipped.
        clear_bmp_range(&mut ok_bmp, 0xD800, 0xDBFF);
        set_bmp_range(&mut ok_bmp, 0xDC00, 0xDFFF);
        astral.sort_unstable_by_key(|&(a, _)| a);
        Self { ok_bmp, astral }
    }

    #[inline]
    fn has_astral_or_skipped(&self, cp: u32) -> bool {
        in_sorted_ranges(SKIPPED_ASTRAL, cp) || in_sorted_ranges(&self.astral, cp)
    }
}

/// Per-font scan accumulator within a document scan session.
struct ScanSlot {
    cov_idx: usize,
    missing: Vec<u32>,
    seen_bmp: Option<Box<[u32; 2048]>>,
    seen_astral: Vec<u32>,
}

/// Persistent coverage registry + reusable per-document scan session.
#[derive(Default)]
pub struct GlyphFallbackScanner {
    coverages: Vec<CoverageSet>,
    slots: Vec<ScanSlot>,
}

impl GlyphFallbackScanner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops all registered coverage sets (called when `coverageEpoch` changes).
    pub fn clear_coverages(&mut self) {
        self.coverages.clear();
        self.slots.clear();
    }

    /// Registers a face's merged `[lo, hi]` ranges and returns its `cov_id` (`>= 1`).
    pub fn register_coverage(&mut self, flat_ranges: &[u32]) -> u32 {
        self.coverages.push(CoverageSet::from_flat_ranges(flat_ranges));
        self.coverages.len() as u32
    }

    /// Starts a new document scan session, resetting all per-font slots.
    pub fn reset_session(&mut self) {
        self.slots.clear();
    }

    /// Allocates a scan slot for `cov_id` (`>= 1`). Returns `slot_id` (`0..N`)
    /// or `u32::MAX` if `cov_id` is invalid.
    pub fn add_slot(&mut self, cov_id: u32) -> u32 {
        let Some(cov_idx) = cov_id.checked_sub(1).map(|i| i as usize) else {
            return u32::MAX;
        };
        if cov_idx >= self.coverages.len() {
            return u32::MAX;
        }
        let id = self.slots.len() as u32;
        self.slots.push(ScanSlot { cov_idx, missing: Vec::new(), seen_bmp: None, seen_astral: Vec::new() });
        id
    }

    /// Scans a UTF-16 text chunk against `slot_id`'s face coverage, recording
    /// any uncovered non-skipped code points in exact first-appearance order.
    pub fn feed_utf16(&mut self, slot_id: u32, text: &[u16]) {
        let Some(slot) = self.slots.get_mut(slot_id as usize) else {
            return;
        };
        let cov = &self.coverages[slot.cov_idx];
        let ok_bmp = &*cov.ok_bmp;
        let n = text.len();
        let mut i = 0;
        while i < n {
            let c = text[i];
            i += 1;
            if (ok_bmp[(c >> 5) as usize] & (1u32 << (c & 31))) != 0 {
                continue;
            }
            if (0xD800..=0xDBFF).contains(&c) {
                if i < n {
                    let lo = text[i];
                    if (0xDC00..=0xDFFF).contains(&lo) {
                        i += 1;
                        let cp = 0x10000 + (((u32::from(c) - 0xD800) << 10) | (u32::from(lo) - 0xDC00));
                        if !cov.has_astral_or_skipped(cp) && !slot.seen_astral.contains(&cp) {
                            slot.seen_astral.push(cp);
                            slot.missing.push(cp);
                        }
                    }
                }
                continue;
            }
            let seen = slot.seen_bmp.get_or_insert_with(|| Box::new([0u32; 2048]));
            let w = (c >> 5) as usize;
            let bit = 1u32 << (c & 31);
            if (seen[w] & bit) == 0 {
                seen[w] |= bit;
                slot.missing.push(u32::from(c));
            }
        }
    }

    /// Returns the deduplicated missing code points for `slot_id` in
    /// first-appearance order.
    pub fn missing(&self, slot_id: u32) -> &[u32] {
        self.slots.get(slot_id as usize).map_or(&[], |s| s.missing.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_bmp_astral_and_skipped() {
        let mut scanner = GlyphFallbackScanner::new();
        // Covers ASCII 'A'-'Z', 'a'-'z', and astral U+1F600.
        let cov = scanner.register_coverage(&[0x41, 0x5A, 0x61, 0x7A, 0x1F600, 0x1F600]);
        let slot = scanner.add_slot(cov);

        // "Hello \u0301α 😀🚀α"
        let s = "Hello \u{0301}α 😀🚀α";
        let u16s: Vec<u16> = s.encode_utf16().collect();
        scanner.feed_utf16(slot, &u16s);

        // ' ' and U+0301 are skipped; 'α' (0x03B1) and '🚀' (0x1F680) are missing, once each.
        assert_eq!(scanner.missing(slot), &[0x03B1, 0x1F680]);
    }
}
