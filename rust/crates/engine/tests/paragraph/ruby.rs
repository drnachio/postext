use super::composer;
use postext_engine::{Composer, Document, Line, Paragraph, RubyPosition, Styles, WritingMode};
use serde_json::json;

fn set(c: &mut Composer, md: &str, mode: WritingMode, width: f64) -> Paragraph {
    let doc = Document::markdown(md.to_owned());
    let parsed = doc.parse(0).unwrap();
    let mut p = (*Styles::resolve(
        &json!({
            "cjk":{"region":"japan","ruby":{"smallKana":"full"}},
            "bodyText":{"textAlign":"left","fontFamily":"Noto","fontSize":{"unit":"px","value":20},
                "firstLineIndent":{"unit":"px","value":0},"hyphenation":{"enabled":false}}
        }),
        "ja",
    )
    .unwrap()
    .body)
        .clone();
    p.writing = mode;
    c.paragraph(parsed.block(0).unwrap(), &p, width).unwrap()
}

const MODES: [WritingMode; 3] = [WritingMode::Horizontal, WritingMode::VerticalRl, WritingMode::VerticalLr];

fn one(p: &Paragraph) -> &Line {
    assert_eq!(p.lines.len(), 1);
    &p.lines[0]
}

#[test]
fn paired_readings_share_a_word_across_style_boundaries_but_adjacent_words_do_not() {
    let mut c = composer();
    for mode in MODES {
        let md = r#"本:ruby[先**生**]{rt="せ せいせ" mode=jukugo}:ruby[名]{rt="な"}"#;
        let p = set(&mut c, md, mode, 420.);
        let line = one(&p);
        assert_eq!(&*line.text, "本先生名");
        assert_eq!(line.plain, 0..4);
        let readings = line.readings();
        assert_eq!(readings.len(), 3);
        assert_eq!(readings.iter().map(|r| (r.id, r.jukugo)).collect::<Vec<_>>(), [(1, true), (1, true), (2, false)]);
        for (i, (r, g)) in readings.iter().zip(["先", "生", "名"]).enumerate() {
            assert_eq!(r.base, i + 1..i + 2);
            let at = md[..md.find(g).unwrap()].encode_utf16().count();
            assert_eq!(r.source, at..at + 1);
            assert!(!r.group);
            assert!(r.ink_bounds().is_some());
            assert!(r.runs.iter().all(|v| v.line.readings().is_empty()));
        }
        assert_eq!(p.missing_glyphs(), 0);
    }
}

#[test]
fn long_group_is_indivisible_even_if_wider_than_the_measure() {
    let mut c = composer();
    for mode in MODES {
        let p = set(&mut c, r#"私:ruby[先生]{rt="せせせせせせせせ" group pos=under}本"#, mode, 25.);
        let row = p.lines.iter().find(|l| !l.readings().is_empty()).unwrap();
        let [r] = row.readings() else { panic!("one grouped label") };
        assert_eq!(&*row.text, "先生");
        assert!(r.group && r.position == RubyPosition::Under);
        assert!(r.width >= r.reading_width - 1e-6 && r.width > r.base_width);
        assert_eq!(r.runs.len(), 1);
        assert!(r.runs[0].dy > 0.);
        let ink = r.ink_bounds().unwrap();
        let base = row.runs.iter().filter_map(|s| s.ink).reduce(postext_engine::Rect::union).unwrap();
        match mode {
            WritingMode::Horizontal => assert!(ink.y > base.y),
            WritingMode::VerticalRl => assert!(ink.x < base.x),
            WritingMode::VerticalLr => assert!(ink.x > base.x),
        }
    }
}

#[test]
fn readbacks_keep_the_base_advance_offsets_and_real_missing_glyphs() {
    let mut c = composer();
    let md = "本\t:ruby[私]{rt=\"ぁ\"}  \n:ruby[生]{rt=\"𠀀\"}本";
    let p = set(&mut c, md, WritingMode::Horizontal, 320.);
    assert_eq!(p.lines.len(), 2);
    let r = &p.lines[0].readings()[0];
    assert_eq!(&*r.text, "ぁ");
    assert_eq!(&*r.runs[0].line.text, "あ");
    assert_eq!(r.base, 2..3);
    assert!(p.lines[0].tabs().is_empty());
    let lower = &p.lines[1].readings()[0];
    assert_eq!(lower.id, 2);
    assert_eq!(lower.base.start, p.lines[1].plain.start);
    assert_eq!(lower.source.start, md[..md.find('生').unwrap()].encode_utf16().count());
    assert_eq!(lower.runs[0].line.missing_glyphs(), 1);
    assert_eq!(p.missing_glyphs(), 1);
}

#[test]
fn changing_widths_and_scripts_does_not_reuse_annotations_or_divisions() {
    let mut c = composer();
    let labelled = r#":ruby[本]{rt="ほん"}supercalifragilisticexpialidocious本"#;
    let narrow = set(&mut c, labelled, WritingMode::Horizontal, 90.);
    assert!(narrow.lines.len() > 2);
    assert!(narrow.lines.iter().any(|l| l.hyphenated));
    assert_eq!(narrow.lines.iter().map(|l| l.readings().len()).sum::<usize>(), 1);
    let plain = set(&mut c, "本先生書", WritingMode::Horizontal, 240.);
    assert!(one(&plain).readings().is_empty());
    let wide = set(&mut c, labelled, WritingMode::Horizontal, 1200.);
    assert!(!one(&wide).hyphenated);
    assert_eq!(one(&wide).readings().len(), 1);
    assert_eq!(narrow, set(&mut c, labelled, WritingMode::Horizontal, 90.));
}

#[test]
fn shaped_readings_share_local_ink_without_sharing_base_positions_or_stale_fonts() {
    use std::sync::Arc;
    let mut c = Composer::new({
        let mut f = postext_engine::FontLibrary::new();
        f.register("EB Garamond", super::LATIN).unwrap();
        f
    });
    let text = r#":ruby[生]{rt="せ"}本:ruby[先]{rt="せ"}"#;
    let shape = |c: &mut Composer| set(c, text, WritingMode::Horizontal, 320.);
    let before = shape(&mut c);
    let [a, b] = one(&before).readings() else { panic!("both bases need readings") };
    assert!(Arc::ptr_eq(&a.runs[0].line, &b.runs[0].line));
    assert_ne!(a.runs[0].origin, b.runs[0].origin);
    assert!(before.missing_glyphs() > 0);
    c.typesetter().register_font("Noto", super::JAPANESE).unwrap();
    let after = shape(&mut c);
    assert_eq!(after.missing_glyphs(), 0);
    assert_eq!(a.runs[0].line.missing_glyphs(), 1);
    let cached = shape(&mut c);
    assert!(Arc::ptr_eq(&one(&after).readings()[0].runs[0].line, &one(&cached).readings()[0].runs[0].line));
    c.clear_cache();
    let clean = shape(&mut c);
    assert_eq!(clean, cached);
    assert!(!Arc::ptr_eq(&one(&after).readings()[0].runs[0].line, &one(&clean).readings()[0].runs[0].line));
}

#[test]
fn inline_objects_and_mixed_direction_do_not_discard_readings() {
    let mut c = composer();
    for md in [
        r#":ruby[先]{rt="せ"} $x^2$ :ruby[生]{rt="い"}"#,
        r#"مرحبا :ruby[先]{rt="せ"} 12 :ruby[生]{rt="い"} العربية"#,
        r#"𠀀[:ruby[先]{rt="せ"}](https://example.org)本:ruby[生]{rt="い"}"#,
    ] {
        let p = set(&mut c, md, WritingMode::Horizontal, 1200.);
        let line = one(&p);
        assert_eq!(line.readings().len(), 2, "{md}");
        assert_eq!(line.runs.iter().any(|r| r.equation.is_some()), md.contains('$'));
        assert_eq!(line.runs.iter().any(|r| r.hyperlink_span().is_some()), md.contains("https"));
        for (r, base) in line.readings().iter().zip(["先", "生"]) {
            let at = md[..md.find(base).unwrap()].encode_utf16().count();
            assert_eq!(r.source, at..at + 1);
            let owner = line.runs.iter().find(|r| line.run_text(r) == Some(base)).unwrap();
            assert!((r.start - owner.start).abs() < 1e-6);
        }
    }
}

#[test]
fn a_half_written_reading_takes_no_room() {
    let mut c = composer();
    for text in ["本{先|ˋ}生", "本{先|eˋ}生", "本:ruby[先]{rt=\"\"}生"] {
        let p = set(&mut c, text, WritingMode::VerticalRl, 320.);
        assert_eq!(p.lines.len(), 1, "{text}");
    }
}
