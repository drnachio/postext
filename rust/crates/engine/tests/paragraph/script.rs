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
        let off = period(&compose(&mut c, "4.0", locale, false)?, 1);
        assert_eq!((off.0, off.1), (None, 90), "{locale}");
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

#[test]
fn disabling_dash_division_preserves_the_compound_until_it_exceeds_an_empty_line() -> Result<()> {
    let mut composer = super::composer();
    let mut style = Styles::resolve(
        &json!({"bodyText":{
            "fontFamily":"EB Garamond","textAlign":"left","optimalLineBreaking":false,
            "fontSize":{"unit":"px","value":25},"firstLineIndent":{"unit":"px","value":0},
            "breakAfterDashes":false,"breakAfterHyphens":false,"hyphenation":{"enabled":false}
        }}),
        "en",
    )?
    .body
    .as_ref()
    .clone();
    for dash in ['–', '—'] {
        let text = format!("CC Book{dash}4.0 BY Novum");
        let p = composer.plain(&text, &style, 124.)?;
        assert_eq!(p.lines[0].text.as_ref(), "CC");
        assert_eq!(p.lines[1].source, 3..11);
        assert_eq!(p.lines[1].text.as_ref(), format!("Book{dash}4.0"));
        let small = composer.plain(&text, &style, 82.)?;
        let head = &small.lines[1];
        assert_eq!(head.text.as_ref(), format!("Book{dash}-"));
        assert_eq!(head.source, 3..8);
        assert_eq!(head.glyphs[4].source(), 7..8);
        assert_eq!(head.glyphs[5].source(), 8..8);
        assert_eq!(small.lines[2].source.start, 8);
    }
    style.dashes = true;
    let enabled = composer.plain("CC Book–4.0 BY Novum", &style, 124.)?;
    assert_eq!(enabled.lines[0].text.as_ref(), "CC Book–");
    Ok(())
}

#[test]
fn host_language_divides_numeric_compounds_in_plain_text_only() -> Result<()> {
    let mut composer = super::composer();
    let mut style = Styles::resolve(
        &json!({"bodyText":{
            "fontFamily":"EB Garamond","textAlign":"left","optimalLineBreaking":false,
            "fontSize":{"unit":"px","value":25},"firstLineIndent":{"unit":"px","value":0},
            "shapingLanguage":"host","hyphenation":{"enabled":false}
        }}),
        "en",
    )?
    .body
    .as_ref()
    .clone();
    for (word, first) in
        [("Book-4.0", "CC Book-"), ("pre-2001", "CC pre-"), ("2025–2026", "CC 2025–"), ("4.0-Book", "CC 4.0-")]
    {
        let text = format!("CC {word} BY Novum");
        let p = composer.plain(&text, &style, 124.)?;
        assert_eq!(p.lines[0].text.as_ref(), first);
        let end = first.encode_utf16().count();
        assert_eq!(p.lines[0].source, 0..end);
        assert_eq!(p.lines[1].source.start, end);
    }
    let exponent = composer.plain("1e-300000", &style, 34.)?;
    assert_eq!(exponent.lines.len(), 1);
    style.text.host_shaping = false;
    let other = composer.plain("CC Book-4.0 BY Novum", &style, 124.)?;
    assert_eq!(other.lines[0].text.as_ref(), "CC");
    Ok(())
}

#[test]
fn optimal_breaks_keep_the_context_of_an_unbroken_box_and_remeasure_a_real_tail() -> Result<()> {
    let mut worker = worker()?;
    let mut style = Styles::resolve(
        &json!({"bodyText":{
            "fontFamily":"Book","textAlign":"left","scriptContext":true,
            "fontSize":{"unit":"px","value":25},"firstLineIndent":{"unit":"px","value":0},
            "optimalLineBreaking":true,"optimalRagged":true,"hyphenation":{"enabled":false}
        }}),
        "en",
    )?
    .body
    .as_ref()
    .clone();
    assert!(style.optimal);
    for enabled in [true, false, true] {
        style.script_context = enabled;
        let wide = worker.plain("Latin–4.0", &style, 200.)?;
        assert_eq!(wide.lines.len(), 1);
        let l = &wide.lines[0];
        assert!((l.natural - 113.375).abs() < 1e-8);
        assert_eq!(l.runs.last().unwrap().script_context, enabled.then_some(*b"Latn"));
        let narrow = worker.plain("Latin–4.0", &style, 90.)?;
        assert_eq!(narrow.lines.len(), 2);
        let tail = &narrow.lines[1];
        assert_eq!(tail.source, 6..9);
        assert_eq!(tail.runs[0].script_context, enabled.then_some(*b"Latn"));
        let expected = if enabled { 34.65 } else { 33.1 };
        assert!((tail.natural - expected).abs() < 1e-8);
        assert_eq!(tail.glyphs[1].id, if enabled { 91 } else { 90 });
    }
    Ok(())
}

fn line_width(faces: FontLibrary, locale: &str, word: &str) -> Result<f64> {
    let mut composer = Composer::new(faces);
    let s = Styles::resolve(
        &json!({"bodyText":{
            "fontFamily":"Book","textAlign":"left","fontSize":{"unit":"px","value":20},
            "firstLineIndent":{"unit":"px","value":0},"hyphenation":{"enabled":false}
        }}),
        locale,
    )?;
    let paragraph = composer.plain(word, &s.body, 660.)?;
    assert_eq!(paragraph.lines.len(), 1);
    let line = &paragraph.lines[0];
    Ok(line.natural)
}

#[test]
fn punctuation_in_a_sliced_arabic_word_keeps_the_script_of_its_letters() -> Result<()> {
    use postext_engine::FontDescriptor;
    const LATIN: &[u8] =
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/fontsource/markazi-text-latin.ttf");
    const ARABIC: &[u8] =
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/fontsource/markazi-text-arabic.ttf");
    let mut fonts = FontLibrary::new();
    fonts.register("Book", LATIN)?;
    fonts.register(FontDescriptor::new("Book").unicode_range("U+0600-08FF"), ARABIC)?;
    let text = "«أنا";
    let ar = line_width(fonts.clone(), "ar", text)?;
    let fa = line_width(fonts, "fa", text)?;
    assert!((ar - 18.7890625).abs() < 1e-8, "Arabic {ar}");
    assert!((fa - 20.869140625).abs() < 1e-8, "Persian {fa}");
    Ok(())
}

#[test]
fn a_quote_after_han_kerns_with_the_next_latin_letter() -> Result<()> {
    let mut fonts = FontLibrary::new();
    let jp: &[u8] =
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
    fonts.register("Book", jp)?;
    let mut worker = Composer::new(fonts);
    let style = Styles::resolve(
        &json!({"bodyText":{"textAlign":"right","fontFamily":"Book",
            "fontSize":{"unit":"px","value":26.041666666666664},"firstLineIndent":{"unit":"px","value":0}}}),
        "zh-Hans",
    )?;
    // At 12.5 pt and 150 dpi the 134-unit kerning pair saves 3.49 px.
    // The final A fits only with the quote and A in the same run.
    let p = worker.plain("The “本”AVATAR project", &style.body, 96.)?;
    assert_eq!(&*p.lines[1].text, "“本”AVA");
    assert!((p.lines[1].advance - 94.6875).abs() < 1e-8);
    Ok(())
}

#[test]
fn an_isolated_latin_quote_between_ideographs_takes_the_latin_advance() -> Result<()> {
    const HAN: &[u8] =
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-sc-language.ttf");
    let mut fonts = FontLibrary::new();
    fonts.register("Book", HAN)?;
    let text = "月\"好\"一";
    let width = line_width(fonts, "zh-Hans", text)?;
    assert!((width - (60. + 2. * 7.84)).abs() < 1e-8, "quoted Han {width}");
    Ok(())
}
