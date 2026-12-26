use std::path::PathBuf;

use super::*;
use crate::paint::{OP_PUSH_CLIP_PATH, OP_SOLID, PATH_CLOSE, PATH_MOVE};

fn fixture(rel: &str) -> Vec<u8> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let base = if env!("CARGO_PKG_NAME") == "postext" { dir } else { dir.join("../../..") };
    std::fs::read(base.join(rel)).unwrap_or_else(|e| panic!("failed to read {rel}: {e}"))
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn tag_u32(b: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*b)
}

#[test]
fn language_keys_normalize_the_locale_before_shaping() {
    let mut reg = ShaperRegistry::new();
    assert_eq!(reg.intern_language("  "), 0);
    let ko = reg.intern_language("ko_kr");
    assert_ne!(ko, 0);
    assert_eq!(reg.intern_language(" ko-KR "), ko);
    assert_ne!(reg.intern_language("ko"), ko);
    let zh = reg.intern_language("zh-Hant-TW");
    assert_eq!(reg.intern_language("ZH_hant_tw"), zh);
    assert_ne!(reg.intern_language("zh-Hans-TW"), zh);
}

#[test]
fn invalid_face_returns_zero() {
    let mut reg = ShaperRegistry::new();
    assert_eq!(reg.create_face(b"not a font".to_vec(), 0), 0);
    assert_eq!(reg.create_font(0), 0);
    assert_eq!(reg.face_upem(0), 0);
}

#[test]
fn latin_kerning_and_ligatures() {
    let mut reg = ShaperRegistry::new();
    let bytes = fixture("packages/postext-cli/fonts/EBGaramond-400.ttf");
    let face_id = reg.create_face(bytes, 0);
    assert_ne!(face_id, 0);
    assert_eq!(reg.face_upem(face_id), 1000);
    let font_id = reg.create_font(face_id);
    assert_ne!(font_id, 0);

    // Kerning reduces "AVATAR" advance.
    let no_kern = reg.intern_features(&[(tag_u32(b"kern"), 0)]);
    let avatar = utf16("AVATAR");
    let kerned = reg.measure_advance_utf16(
        font_id,
        &avatar,
        0,
        avatar.len(),
        Direction::LeftToRight,
        script_from_tag(tag_u32(b"Latn")),
        0,
        0,
    );
    let unkerned = reg.measure_advance_utf16(
        font_id,
        &avatar,
        0,
        avatar.len(),
        Direction::LeftToRight,
        script_from_tag(tag_u32(b"Latn")),
        0,
        no_kern,
    );
    assert!(kerned < unkerned, "expected AVATAR kerning: {kerned} < {unkerned}");

    // Ligature "fi" collapses to 1 glyph when liga is on, 2 when off.
    let fi = utf16("fi");
    let mut out = Vec::new();
    let n_lig = reg.shape_utf16(
        font_id,
        &fi,
        0,
        fi.len(),
        Direction::LeftToRight,
        None,
        0,
        0,
        BufferClusterLevel::MonotoneGraphemes,
        BufferFlags::empty(),
        false,
        &mut out,
    );
    let no_liga = reg.intern_features(&[(tag_u32(b"liga"), 0)]);
    let n_nolig = reg.shape_utf16(
        font_id,
        &fi,
        0,
        fi.len(),
        Direction::LeftToRight,
        None,
        0,
        no_liga,
        BufferClusterLevel::MonotoneGraphemes,
        BufferFlags::empty(),
        false,
        &mut out,
    );
    assert_eq!(n_lig, 1);
    assert_eq!(n_nolig, 2);

    // Batch word measurement matches individual measurements.
    let sentence = utf16("AVATAR officers");
    let ranges = [0u32, 6, 7, 15];
    let mut batch = Vec::new();
    let count = reg.measure_words_batch_utf16(
        font_id,
        &sentence,
        &ranges,
        Direction::LeftToRight,
        script_from_tag(tag_u32(b"Latn")),
        0,
        0,
        &mut batch,
    );
    assert_eq!(count, 2);
    assert_eq!(batch[0], kerned);
    let off = utf16("officers");
    let single_off = reg.measure_advance_utf16(
        font_id,
        &off,
        0,
        off.len(),
        Direction::LeftToRight,
        script_from_tag(tag_u32(b"Latn")),
        0,
        0,
    );
    assert_eq!(batch[1], single_off);

    reg.destroy_font(font_id);
    reg.destroy_face(face_id);
}

#[test]
fn arabic_joining_marks_and_kashida() {
    let mut reg = ShaperRegistry::new();
    let bytes = fixture("packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf");
    let face_id = reg.create_face(bytes, 0);
    let font_id = reg.create_font(face_id);

    let basmala = utf16("بِسْمِ ٱللَّهِ");
    let mut out = Vec::new();
    let n = reg.shape_utf16(
        font_id,
        &basmala,
        0,
        basmala.len(),
        Direction::RightToLeft,
        None,
        0,
        0,
        BufferClusterLevel::MonotoneGraphemes,
        BufferFlags::empty(),
        false,
        &mut out,
    );
    assert!(n > 5);

    // RTL clusters must be non-increasing and marks must have non-zero y_offset.
    let mut prev_cluster = i32::MAX;
    let mut has_mark_y_offset = false;
    for i in 0..n {
        let cluster = out[i * 6 + 1];
        let y_offset = out[i * 6 + 5];
        assert!(cluster <= prev_cluster, "RTL clusters should descend: {cluster} > {prev_cluster}");
        prev_cluster = cluster;
        if y_offset != 0 {
            has_mark_y_offset = true;
        }
    }
    assert!(has_mark_y_offset, "expected vocalized Arabic marks to carry y_offset");

    // Kashida (tatweel U+0640) elongates a joined word.
    let plain = utf16("بسم");
    let stretched = utf16("بسـم");
    let w_plain = reg.measure_advance_utf16(
        font_id,
        &plain,
        0,
        plain.len(),
        Direction::RightToLeft,
        script_from_tag(tag_u32(b"Arab")),
        0,
        0,
    );
    let w_stretched = reg.measure_advance_utf16(
        font_id,
        &stretched,
        0,
        stretched.len(),
        Direction::RightToLeft,
        script_from_tag(tag_u32(b"Arab")),
        0,
        0,
    );
    assert!(w_stretched > w_plain);
}

#[test]
fn indic_devanagari_shaping() {
    let mut reg = ShaperRegistry::new();
    let bytes = fixture("packages/postext-pdf/src/__tests__/fixtures/indic/noto-serif-devanagari-subset.ttf");
    let face_id = reg.create_face(bytes, 0);
    let font_id = reg.create_font(face_id);

    // "कि" (ka + i-matra): Indic shaper reorders matra before consonant.
    let ki = utf16("\u{0915}\u{093F}");
    let mut out = Vec::new();
    let n = reg.shape_utf16(
        font_id,
        &ki,
        0,
        ki.len(),
        Direction::LeftToRight,
        script_from_tag(tag_u32(b"Deva")),
        0,
        0,
        BufferClusterLevel::MonotoneGraphemes,
        BufferFlags::empty(),
        false,
        &mut out,
    );
    assert!(n >= 2);
    // Both glyphs share cluster 0 under MonotoneGraphemes.
    assert_eq!(out[1], 0);
    assert_eq!(out[7], 0);
}

#[test]
fn thai_shaping_and_marks() {
    let mut reg = ShaperRegistry::new();
    let bytes = fixture("packages/postext-pdf/src/__tests__/fixtures/thai/noto-serif-thai-subset.ttf");
    let face_id = reg.create_face(bytes, 0);
    let font_id = reg.create_font(face_id);

    let sample = utf16("ที่");
    let mut out = Vec::new();
    let n = reg.shape_utf16(
        font_id,
        &sample,
        0,
        sample.len(),
        Direction::LeftToRight,
        script_from_tag(tag_u32(b"Thai")),
        0,
        0,
        BufferClusterLevel::MonotoneGraphemes,
        BufferFlags::empty(),
        false,
        &mut out,
    );
    assert!(n >= 2);
}

#[test]
fn cjk_vertical_feature() {
    let mut reg = ShaperRegistry::new();
    let bytes = fixture("packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
    let face_id = reg.create_face(bytes, 0);
    let font_id = reg.create_font(face_id);

    // Opening bracket 「 should map to a different glyph under `vert=1`.
    let bracket = utf16("「");
    let mut horiz = Vec::new();
    let n_h = reg.shape_utf16(
        font_id,
        &bracket,
        0,
        bracket.len(),
        Direction::LeftToRight,
        script_from_tag(tag_u32(b"Hani")),
        0,
        0,
        BufferClusterLevel::MonotoneGraphemes,
        BufferFlags::empty(),
        false,
        &mut horiz,
    );
    let vert_feat = reg.intern_features(&[(tag_u32(b"vert"), 1)]);
    let mut vert = Vec::new();
    let n_v = reg.shape_utf16(
        font_id,
        &bracket,
        0,
        bracket.len(),
        Direction::LeftToRight,
        script_from_tag(tag_u32(b"Hani")),
        0,
        vert_feat,
        BufferClusterLevel::MonotoneGraphemes,
        BufferFlags::empty(),
        false,
        &mut vert,
    );
    assert_eq!(n_h, 1);
    assert_eq!(n_v, 1);
    assert_ne!(horiz[0], vert[0], "expected `vert` feature to substitute CJK bracket");
}

#[test]
fn variable_font_variations_share_face_bytes() {
    let mut reg = ShaperRegistry::new();
    let bytes = fixture("packages/postext-pdf/src/__tests__/fixtures/variable/roboto-flex-subset.ttf");
    let face_id = reg.create_face(bytes, 0);
    let axes = reg.variation_axes(face_id);
    assert!(axes.iter().any(|a| a.tag == tag_u32(b"wght")));

    let light = reg.create_font(face_id);
    let bold = reg.create_font(face_id);
    assert!(reg.set_variations(light, &[Variation { tag: Tag(tag_u32(b"wght")), value: 200.0 }]));
    assert!(reg.set_variations(bold, &[Variation { tag: Tag(tag_u32(b"wght")), value: 900.0 }]));

    let text = utf16("HAMBURGER");
    let w_light = reg.measure_advance_utf16(light, &text, 0, text.len(), Direction::LeftToRight, None, 0, 0);
    let w_bold = reg.measure_advance_utf16(bold, &text, 0, text.len(), Direction::LeftToRight, None, 0, 0);
    assert!(w_bold > w_light, "expected bold ({w_bold}) > light ({w_light})");
}

/// The advances of HarfBuzz at the same place of the axes.
#[test]
fn an_instance_kerns_with_its_own_values() {
    let mut reg = ShaperRegistry::new();
    let bytes = fixture("packages/postext-pdf/src/__tests__/fixtures/variable/roboto-flex-subset.ttf");
    let face = reg.create_face(bytes, 0);
    let font = reg.create_font(face);
    let axes = [(b"wdth", 25.), (b"wght", 1000.), (b"opsz", 128.)];
    assert!(reg.set_variations(font, &axes.map(|(tag, value)| Variation { tag: Tag(tag_u32(tag)), value })));
    let wanted = [("AG", 2053.), ("AU", 2031.), ("Ae", 2022.), ("Av", 1896.), ("BA", 2033.), ("Bv", 1890.)];
    for (pair, advance) in wanted {
        let text = utf16(pair);
        let own = reg.measure_advance_utf16(font, &text, 0, text.len(), Direction::LeftToRight, None, 0, 0);
        assert_eq!(f64::from(own), advance, "{pair}");
    }
}

#[test]
fn glyph_extents_sign_convention_and_outline_and_cmap_batch() {
    let mut reg = ShaperRegistry::new();
    let bytes = fixture("packages/postext-cli/fonts/EBGaramond-400.ttf");
    let face_id = reg.create_face(bytes, 0);
    let font_id = reg.create_font(face_id);

    // Check cmap batch.
    let cps = ['H' as u32, 'g' as u32, '中' as u32];
    let mut cov = [0u8; 3];
    reg.cmap_batch(face_id, &cps, &mut cov);
    assert_eq!(cov, [1, 1, 0]);
    assert!(reg.has_glyph(font_id, 'H' as u32));
    assert!(!reg.has_glyph(font_id, '中' as u32));

    // Shape 'H' and verify HarfBuzz extents sign convention (height < 0, y_bearing > 0).
    let h = utf16("H");
    let mut out = Vec::new();
    assert_eq!(
        reg.shape_utf16(
            font_id,
            &h,
            0,
            h.len(),
            Direction::LeftToRight,
            None,
            0,
            0,
            BufferClusterLevel::MonotoneGraphemes,
            BufferFlags::empty(),
            false,
            &mut out,
        ),
        1
    );
    let gid = out[0] as u16;
    let ext = reg.glyph_extents(font_id, gid).expect("H should have extents");
    assert!(ext[1] > 0, "y_bearing should be positive: {ext:?}");
    assert!(ext[2] > 0, "width should be positive: {ext:?}");
    assert!(ext[3] < 0, "height must be negative (HarfBuzz convention): {ext:?}");

    // Outline commands start with M and end with Z.
    let mut outline = OutlineOutput::default();
    let cmds = reg.glyph_outline(font_id, gid, &mut outline);
    assert!(cmds > 4);
    assert_eq!(outline.cmds[0], PATH_MOVE);
    assert_eq!(*outline.cmds.last().unwrap(), PATH_CLOSE);
}

#[test]
fn colrv1_glyph_painting() {
    let mut reg = ShaperRegistry::new();
    let bytes = fixture("packages/postext-pdf/src/__tests__/fixtures/color/noto-emoji-colrv1-subset.ttf");
    let face_id = reg.create_face(bytes, 0);
    let font_id = reg.create_font(face_id);

    let crown = utf16("\u{1F451}");
    let mut shaped = Vec::new();
    let n = reg.shape_utf16(
        font_id,
        &crown,
        0,
        crown.len(),
        Direction::LeftToRight,
        None,
        0,
        0,
        BufferClusterLevel::MonotoneGraphemes,
        BufferFlags::empty(),
        false,
        &mut shaped,
    );
    assert_eq!(n, 1);
    let gid = shaped[0] as u16;

    let mut painted = PaintOutput::default();
    let op_count = reg.paint_glyph(font_id, gid, 0, 0x0000_00ff, &mut painted);
    assert!(op_count > 10);

    // Walk op stream and confirm >= 10 PushClipPath ops and crown orange (#F195..).
    let mut clip_paths = 0usize;
    let mut found_orange = false;
    let mut i = 0;
    while i < painted.ops.len() {
        match painted.ops[i] {
            OP_PUSH_CLIP_PATH => {
                clip_paths += 1;
                i += 4;
            }
            OP_SOLID => {
                let rgba = painted.ops[i + 1];
                let r = (rgba >> 24) & 0xff;
                let g = (rgba >> 16) & 0xff;
                if r == 0xf1 && g == 0x95 {
                    found_orange = true;
                }
                i += 3;
            }
            paint::OP_PUSH_TRANSFORM | paint::OP_PUSH_CLIP_RECT | paint::OP_POP_GROUP => i += 2,
            paint::OP_POP_TRANSFORM | paint::OP_POP_CLIP | paint::OP_PUSH_GROUP => i += 1,
            paint::OP_LINEAR | paint::OP_RADIAL | paint::OP_SWEEP => i += 5,
            paint::OP_IMAGE => i += 6,
            other => panic!("unexpected paint op {other}"),
        }
    }
    assert!(clip_paths > 10, "expected > 10 clip paths, got {clip_paths}");
    assert!(found_orange, "expected crown orange #F195.. in COLRv1 ops");
}

#[test]
fn nominal_advances_do_not_include_pair_adjustments() {
    let bytes: Arc<[u8]> = fixture("packages/postext-cli/fonts/EBGaramond-400.ttf").into();
    let raw = ttf_parser::Face::parse(&bytes, 0).unwrap();
    let face = PreparedFace::new(bytes.clone(), 0, &[]).unwrap();
    for c in "AV fi".chars() {
        let id = raw.glyph_index(c).unwrap();
        assert_eq!(face.nominal_advance(c), raw.glyph_hor_advance(id));
    }
    assert_eq!(face.nominal_advance('\u{10ffff}'), None);
}

#[test]
fn prepared_tables_are_shared_until_a_handle_changes_its_axes() {
    let bytes: Arc<[u8]> =
        fixture("packages/postext-pdf/src/__tests__/fixtures/variable/roboto-flex-subset.ttf").into();
    let released = Arc::downgrade(&bytes);
    let axis = |value| Variation { tag: Tag(tag_u32(b"wght")), value };
    let face = PreparedFace::new(bytes, 0, &[axis(200.)]).unwrap();
    let mut a = ShaperRegistry::new();
    let mut b = ShaperRegistry::new();
    let first = a.create_prepared_font(face.clone());
    let other = b.create_prepared_font(face);
    let text = utf16("HAMBURGER");
    let measure = |reg: &mut ShaperRegistry, id| {
        reg.measure_advance_utf16(id, &text, 0, text.len(), Direction::LeftToRight, None, 0, 0)
    };
    let small = measure(&mut a, first);
    assert_eq!(small, measure(&mut b, other));
    assert!(Arc::ptr_eq(&a.font(first).unwrap().data.0, &b.font(other).unwrap().data.0));
    assert!(a.set_variations(first, &[axis(900.)]));
    assert!(!Arc::ptr_eq(&a.font(first).unwrap().data.0, &b.font(other).unwrap().data.0));
    assert!(measure(&mut a, first) > small);
    assert_eq!(measure(&mut b, other), small);
    drop(a);
    assert!(released.upgrade().is_some());
    assert_eq!(measure(&mut b, other), small);
    b.destroy_font(other);
    assert!(released.upgrade().is_none());
}

#[test]
fn invalid_prepared_face_does_not_retain_input() {
    let bytes: Arc<[u8]> = b"invalid".as_slice().into();
    let released = Arc::downgrade(&bytes);
    assert!(PreparedFace::new(bytes, 0, &[]).is_none());
    assert!(released.upgrade().is_none());
}
