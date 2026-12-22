use postext_layout::qr::{Correction, Symbol};

#[test]
fn public_byte_mode_symbol_matches_the_original_matrix() {
    let s = Symbol::encode("2", Correction::L).unwrap();
    assert_eq!((s.size(), s.version(), s.correction()), (21, 1, Correction::H));
    // L-1-1 in the paired video/qr.ts capture. The last seven bits are padding.
    assert_eq!(
        s.bits(),
        &[
            254, 99, 252, 19, 208, 110, 168, 187, 117, 213, 219, 165, 174, 193, 45, 7, 250, 175, 224, 6, 0, 27, 32, 96,
            2, 14, 92, 177, 83, 233, 59, 21, 237, 255, 128, 73, 19, 250, 33, 208, 71, 135, 186, 206, 173, 215, 28, 46,
            147, 119, 4, 62, 191, 224, 26, 0
        ]
    );
    assert!(s.dark(0, 0));
    assert!(!s.dark(21, 0));
    assert!(!s.dark(usize::MAX, usize::MAX));
}

#[test]
fn minimum_level_and_utf8_byte_count_control_capacity() {
    for (level, first, max) in
        [(Correction::L, 17, 2953), (Correction::M, 14, 2331), (Correction::Q, 11, 1663), (Correction::H, 7, 1273)]
    {
        assert_eq!(Correction::parse(level.name()), Some(level));
        let one = Symbol::encode(&"a".repeat(first), level).unwrap();
        assert_eq!(one.version(), 1);
        assert_eq!(one.correction(), level);
        let full = Symbol::encode(&"a".repeat(max), level).unwrap();
        assert_eq!(full.version(), 40);
        assert_eq!(full.correction(), level);
        assert!(Symbol::encode(&"é".repeat(max.div_ceil(2)), level).is_none());
    }
    assert!(Correction::parse("m").is_none());
    assert_eq!(Symbol::encode("🎶🎶", Correction::H).unwrap().version(), 2);
    assert_ne!(Symbol::encode("abc", Correction::M), Symbol::encode("abc\0", Correction::M));
}

#[test]
fn maximal_runs_cover_ink_exactly_once_and_do_not_cross_rows() {
    for count in [0, 1, 4, 30, 51, 84, 119, 221, 305, 660, 935, 1400, 2750] {
        let symbol = Symbol::encode(&"x".repeat(count), Correction::L).unwrap();
        let n = symbol.size();
        let mut next = 0;
        for run in symbol.runs() {
            let start = run.y * n + run.x;
            assert!(next <= start && run.width > 0 && run.x + run.width <= n);
            assert!(run.x == 0 || !symbol.dark(run.x - 1, run.y));
            assert!(!symbol.dark(run.x + run.width, run.y));
            assert!((next..start).all(|i| !symbol.dark(i % n, i / n)));
            next = start + run.width;
            assert!((start..next).all(|i| symbol.dark(i % n, i / n)));
        }
        assert!((next..n * n).all(|i| !symbol.dark(i % n, i / n)));
        assert_eq!(symbol.bits().len(), (n * n).div_ceil(8));
    }
}
