//! Font substitutions and the direction of the pen are independent.
use super::{composer, set};
use postext_engine::{
    Paragraph,
    WritingMode::{Horizontal, VerticalLr, VerticalRl},
};

fn ids(p: &Paragraph) -> Vec<u16> {
    let line = &p.lines[0];
    assert_eq!(line.missing_glyphs(), 0, "{}", line.text);
    line.glyphs.iter().map(|g| g.id).collect()
}

#[test]
fn the_family_axis_and_region_choose_the_upright_shape() {
    let mut c = composer();
    let text = "本のぁ「本」";
    let horizontal = ids(&set(&mut c, text, Horizontal, 800.));
    for mode in [VerticalRl, VerticalLr] {
        let v = set(&mut c, text, mode, 800.);
        let jp = ids(&v);
        assert_eq!(jp.len(), 6);
        assert_eq!(&jp[..2], &horizontal[..2]);
        assert_ne!(jp[2], horizontal[2]);
        assert_ne!(jp[3], horizontal[3]);
        assert_ne!(jp[5], horizontal[5]);
        for g in v.lines[0].glyphs.iter() {
            assert!((g.origin.y - g.pen - 17.6).abs() < 1e-8, "{g:?}");
        }
        let mut style = (*postext_engine::Styles::resolve(
            &serde_json::json!({
            "cjk":{"region":"mainland"},"bodyText":{"fontFamily":"Noto"}}),
            "zh",
        )
        .unwrap()
        .body)
            .clone();
        style.writing = mode;
        let other = ids(&c.plain(text, &style, 800.).unwrap());
        assert_eq!(&other[..3], &horizontal[..3]);
        assert_eq!(&other[3..], &jp[3..]);
        let forced = set(&mut c, "本:upright[のぁ「本」]", mode, 800.);
        assert_eq!(ids(&forced), horizontal);
        // Warm alternates and the original horizontal shape cannot alias.
        assert_eq!(ids(&set(&mut c, text, mode, 800.)), jp);
    }
}

#[test]
fn automatic_numbers_and_narrow_mark_pairs_keep_the_authored_text() {
    let mut c = composer();
    let marks = ids(&set(&mut c, "本!?本", Horizontal, 800.));
    for mode in [VerticalRl, VerticalLr] {
        for text in ["本！？本", "本:tcy[！？]本", "本!?本", "本12本", "本:tcy[12]本"] {
            let block = set(&mut c, text, mode, 800.);
            let line = &block.lines[0];
            let run = line.runs.iter().find(|r| r.combined).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(run.rotation, 0);
            let logical = line.run_text(run).unwrap();
            assert!(text.contains(logical));
            assert_eq!(logical.chars().count(), 2);
            if logical == "！？" {
                assert_eq!(ids(&block), marks);
            }
            assert!((run.advance - 20.).abs() < 1e-8);
            let first = text[..text.find(logical).unwrap()].encode_utf16().count();
            for (i, g) in line.run_glyphs(run).unwrap().iter().enumerate() {
                assert_eq!(g.source(), first + i..first + i + 1);
                assert!((g.origin.y - 37.6).abs() < 1e-8, "{text} {g:?}");
            }
        }
        for text in ["本a12b本", "本:sideways[12]本", "本！！！本", "本123本"] {
            let block = set(&mut c, text, mode, 800.);
            assert!(block.lines[0].runs.iter().all(|r| !r.combined), "{text}");
        }
    }
}

#[test]
fn an_upright_ligature_candidate_has_one_cell_per_grapheme() {
    let mut c = composer();
    for mode in [VerticalRl, VerticalLr] {
        let block = set(&mut c, "本:upright[fi]本", mode, 800.);
        let line = &block.lines[0];
        assert_eq!(line.text.as_ref(), "本fi本");
        assert_eq!(line.glyphs.len(), 4);
        for (i, g) in line.glyphs.iter().enumerate() {
            assert!((g.pen - i as f64 * 20.).abs() < 1e-8);
            assert!((g.advance - 20.).abs() < 1e-8);
        }
    }
}
