use postext_engine::{Composer, FontFallback, FontLibrary, Paragraph, Result, Styles};
use serde_json::json;

const NASKH: &[u8] =
    include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/arabic/noto-naskh-subset.ttf");
const PLEX: &[u8] =
    include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf");

fn compose(worker: &mut Composer, text: &str, locale: &str, enable: bool) -> Result<Paragraph> {
    let s = Styles::resolve(
        &json!({"direction":"rtl","bodyText":{
            "fontFamily":"Book","scriptContext":enable,"textAlign":"left",
            "fontSize":{"unit":"px","value":25},"firstLineIndent":{"unit":"px","value":0},
            "optimalLineBreaking":false,"hyphenation":{"enabled":false}
        }}),
        locale,
    )?;
    worker.plain(text, &s.body, 570.)
}

fn worker() -> Result<Composer> {
    let mut fonts = FontLibrary::new();
    fonts.set_fallback(FontFallback::Declared);
    fonts.register("Book", NASKH)?;
    Ok(Composer::new(fonts))
}

fn period(p: &Paragraph, units: usize) -> (Option<[u8; 4]>, u16, f64) {
    let line = &p.lines[0];
    let (index, dot) = line.glyphs.iter().enumerate().find(|(_, g)| g.source() == (units..units + 1)).unwrap();
    let run = line.runs.iter().find(|r| r.glyphs.contains(&index)).unwrap();
    (run.script_context, dot.id, dot.advance)
}

#[test]
fn the_same_period_changes_script_without_changing_its_source() -> Result<()> {
    let mut c = worker()?;
    for text in ["CC BY 4.0. الخرائط", "CC BY 4.0. أ–ب"] {
        let on = compose(&mut c, text, "ar", true)?;
        let off = compose(&mut c, text, "ar", false)?;
        let (tag, id, advance) = period(&on, 7);
        assert_eq!((tag, id), (Some(*b"Latn"), 91));
        let (tag, id, isolated) = period(&off, 7);
        assert_eq!((tag, id), (None, 90));
        assert!(advance > isolated);
        assert_eq!(on.lines[0].source, off.lines[0].source);
        assert_eq!(on.lines[0].text.as_ref(), text);
        assert_eq!(on.lines[0].glyphs.len(), off.lines[0].glyphs.len());
        assert_eq!(on.lines, compose(&mut c, text, "ar", true)?.lines);
        c.clear_cache();
        assert_eq!(off.lines, compose(&mut c, text, "ar", false)?.lines);
    }
    Ok(())
}

#[test]
fn a_new_matching_face_replaces_the_substitute_probe() -> Result<()> {
    let mut fonts = FontLibrary::new();
    fonts.register("Substitute", PLEX)?;
    let mut c = Composer::new(fonts);
    let initial = compose(&mut c, "CC BY 4.0", "ar", true)?;
    assert_eq!(period(&initial, 7).0, None);
    c.typesetter().register_font("Book", NASKH)?;
    let after = compose(&mut c, "CC BY 4.0", "ar", true)?;
    assert_eq!(period(&after, 7).0, Some(*b"Latn"));
    assert_eq!(period(&initial, 7).0, None);
    c.clear_cache();
    assert_eq!(after.lines, compose(&mut c, "CC BY 4.0", "ar", true)?.lines);
    Ok(())
}

#[test]
fn the_fallback_is_local_to_the_publication() -> Result<()> {
    let mut c = worker()?;
    for (locale, expected) in [
        ("ru", Some(*b"Cyrl")),
        ("ks-Aran", Some(*b"Arab")),
        ("he", Some(*b"Hebr")),
        ("ar-Latn", Some(*b"Latn")),
        ("el", Some(*b"Grek")),
        ("hi", None),
        ("zh", None),
        ("ar", Some(*b"Arab")),
    ] {
        let p = compose(&mut c, "4.0", locale, true)?;
        assert_eq!(period(&p, 1).0, expected, "{locale}");
        assert_eq!(period(&compose(&mut c, "4.0", locale, false)?, 1).0, None);
    }
    Ok(())
}

fn subset(width: f64, word: &str, enabled: bool) -> Result<Paragraph> {
    let s = Styles::resolve(
        &json!({"direction":"ltr","bodyText":{
            "fontFamily":"Book","scriptContext":enabled,"textAlign":"left",
            "fontSize":{"unit":"px","value":25},"firstLineIndent":{"unit":"px","value":0},
            "optimalLineBreaking":false,"hyphenation":{"enabled":false}
        }}),
        "en",
    )?;
    worker()?.plain(word, &s.body, width)
}

#[test]
fn a_neutral_suffix_takes_the_word_script_only_after_a_real_break() -> Result<()> {
    for (word, first, whole) in [("Latin-4.0", 70.325, 104.975), ("Latin–4.0", 78.725, 113.375)] {
        for enabled in [false, true] {
            let intact = subset(230., word, enabled)?;
            let l = &intact.lines[0];
            assert_eq!(l.text.as_ref(), word);
            assert!((l.natural - whole).abs() < 1e-8, "{word}, width {}", l.natural);
            assert!(l.runs.iter().all(|r| r.script_context.is_none()));
            let p = subset(90., word, enabled)?;
            assert_eq!(p.lines.len(), 2);
            assert_eq!(p.lines[0].source, 0..6);
            assert!((p.lines[0].natural - first).abs() < 1e-8);
            let tail = &p.lines[1];
            assert_eq!(tail.source, 6..9);
            assert_eq!(tail.text.as_ref(), "4.0");
            assert_eq!(tail.glyphs[1].source(), 7..8);
            let expected = if enabled { 34.65 } else { 33.1 };
            assert_eq!(tail.runs[0].script_context, enabled.then_some(*b"Latn"));
            assert_eq!(tail.glyphs[1].id, if enabled { 91 } else { 90 });
            assert!((tail.natural - expected).abs() < 1e-8);
            assert!((tail.advance - expected).abs() < 1e-8);
        }
    }
    Ok(())
}

#[test]
fn an_overwide_numeric_remainder_inherits_the_last_letter_of_the_original_word() -> Result<()> {
    let p = subset(90., "Latin1234.56789", true)?;
    assert_eq!(p.lines.iter().map(|l| l.text.as_ref()).collect::<Vec<_>>(), ["Lat-", "in-", "1234.56789"]);
    let tail = &p.lines[2];
    assert_eq!(tail.source, 5..15);
    assert_eq!(tail.glyphs[4].source(), 9..10);
    assert_eq!(tail.glyphs[4].id, 91);
    assert_eq!(tail.runs[0].script_context, Some(*b"Latn"));
    assert!((tail.natural - 132.475).abs() < 1e-8);
    let off = subset(90., "Latin1234.56789", false)?;
    assert_eq!(off.lines.iter().map(|l| l.text.as_ref()).collect::<Vec<_>>(), ["Latin1", "234.56", "789"]);
    Ok(())
}
