use super::LATIN;
use postext_engine::{Composer, FontLibrary, Result, Styles};
use serde_json::{Value, json};

const TEXT: &str = "فارينيا بلدٌ في جنوب القارة، تحدّها أوستيليا من الشمال وبرونافيا من الشرق. يطلّ";

fn settings(locale: &str, override_body: Value) -> Result<Styles> {
    let body = postext_engine::merge_config(
        &json!({"fontFamily":"Atlas","textAlign":"justify",
        "fontSize":{"unit":"px","value":25},"firstLineIndent":{"unit":"px","value":0},
        "optimalLineBreaking":false,"hyphenation":{"enabled":false}}),
        &override_body,
    );
    Styles::resolve(
        &json!({"direction":"rtl","bodyText":body,
        "paragraphStyles":[{"name":"sidebar","fontFamily":"Aref Ruqaa"},{"name":"note","fontFamily":"Nastaʿlīq","fontSize":{"unit":"px","value":20}}]}),
        locale,
    )
}

#[test]
fn automatic_elongation_follows_the_document_script_and_local_face() -> Result<()> {
    for locale in ["ar", "az-Arab", "ks-Aran", "fa", "pa-PK", "ur"] {
        let s = settings(locale, json!({"language":"en"}))?;
        assert_eq!(s.body.kashida, Some((0, 1, 15.)), "{locale}");
        assert_eq!(s.named["sidebar"].kashida, None);
        assert_eq!(s.named["note"].kashida, Some((2, 1, 12.)));
    }
    for locale in ["en", "ar-Latn", "he", "az"] {
        let s = settings(locale, json!({"language":"ar"}))?;
        assert_eq!(s.body.kashida, None);
        assert_eq!(s.named["note"].kashida, None);
        let s = settings(locale, json!({"kashida":"auto","kashidaPatterns":"simple","kashidaPerWord":2.9}))?;
        assert_eq!(s.named["sidebar"].kashida, Some((1, 2, 15.)));
        assert_eq!(s.named["note"].kashida, Some((1, 2, 12.)));
    }
    for name in ["Diwani", "DĪWĀNĪ", "RUQ'A", "Ruqʿa"] {
        let s = settings("ar", json!({"fontFamily":name}))?;
        assert_eq!(s.body.kashida, None);
        let s = settings("ar", json!({"fontFamily":name,"kashidaPatterns":"naskh"}))?;
        assert_eq!(s.body.kashida, Some((0, 1, 15.)));
    }
    Ok(())
}

#[test]
fn whole_insertions_extend_the_ink_but_not_the_source() -> Result<()> {
    let mut fonts = FontLibrary::new();
    fonts.register("Atlas", LATIN)?;
    let mut composer = Composer::new(fonts);
    for (body, width, inserted) in [
        (json!({}), 450., 4),
        (json!({"kashidaMaxLength":1}), 462.5, 5),
        (json!({"kashida":"none"}), 400., 0),
        (json!({"kashidaMaxLength":0}), 400., 0),
        (json!({"kashidaMaxLength":0.4999}), 400., 0),
        (json!({"kashidaMaxLength":-1,"kashidaPerWord":0}), 450., 4),
        (json!({"kashidaMaxLength":0.5}), 450., 4),
    ] {
        let s = settings("ar", body)?;
        let p = composer.plain(TEXT, &s.body, 476.96850393700794)?;
        let first = &p.lines[0];
        assert_eq!(first.source, 0..35);
        assert_eq!(&*first.text, "فارينيا بلدٌ في جنوب القارة، تحدّها");
        assert!((first.natural - width).abs() < 1e-8, "{}", first.natural);
        let extra = first.glyphs.iter().filter(|g| g.source().is_empty()).count();
        assert_eq!(extra, inserted);
        assert!(first.glyphs.iter().all(|g| g.source_end <= 35));
    }
    Ok(())
}

// Columns and opening indent of the Arabic relief sheet, in CSS px.
const RIVERS: &str = "تنبع الأنهار من الجبال وتنحدر إلى البحر. يجري نهر سيلا نحو الغرب ويصبّ عند كالفيرا، وينحدر نهر دونا القصير السريع نحو الجنوب، أمّا نهر ميريل، وهو أطولها، فيعبر بحيرة أورمو ويصبّ في خليج سورا. ويدلّ الخط أ–ب على المقطع المرسوم في اللوحة ٣.";
const JOINT: &str = "فيعبر بحيرة أورمو ويصبّ في خليج سورا. ويدلّ الخط أ–ب على المقطع المرسوم في اللوحة ٣.";
const COLUMN: f64 = 502.14566929133866;

fn plex() -> Result<Composer> {
    let mut fonts = FontLibrary::new();
    fonts.register(
        "Atlas",
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf")
            .as_slice(),
    )?;
    Ok(Composer::new(fonts))
}

#[test]
fn the_dash_on_line_four_keeps_the_elongation_on_line_one() -> Result<()> {
    let mut composer = plex()?;
    for (mode, first, second) in [("auto", 464.525, 488.), ("none", 435.1, 454.55), ("auto", 464.525, 488.)] {
        let s = settings("ar", json!({"kashida":mode,"firstLineIndent":{"value":25,"unit":"px"}}))?;
        let p = composer.plain(RIVERS, &s.body, COLUMN)?;
        assert_eq!(p.lines.len(), 5);
        for (l, width) in p.lines.iter().zip([first, second, 491.15, 487.45, 338.425]) {
            assert!((l.natural - width).abs() < 1e-8, "{mode}: {} vs {width}", l.natural);
            assert!(!l.text.contains('ـ'));
            assert!(l.glyphs.iter().all(|g| g.source().end <= l.source.end));
        }
        let inserted = p.lines[0].glyphs.iter().filter(|g| g.source().is_empty()).count();
        assert_eq!(inserted > 0, mode == "auto");
        assert!(p.lines.last().unwrap().glyphs.iter().all(|g| !g.source().is_empty()));
    }
    Ok(())
}

#[test]
fn a_closed_dash_and_an_authored_hyphen_keep_distinct_flags() -> Result<()> {
    let mut composer = plex()?;
    let s = settings("ar", json!({}))?;
    for (word, hard) in [("أ–ب", false), ("أ-ب", true)] {
        let source = JOINT.replace("أ–ب", word);
        let p = composer.plain(&source, &s.body, 497.)?;
        let first = &p.lines[0];
        let head = source.split_once("ب على").unwrap().0;
        assert_eq!(&*first.text, head);
        assert_eq!(first.source, 0..head.encode_utf16().count());
        assert_eq!((first.hyphenated, first.hard_hyphen), (true, hard));
        assert_eq!((p.lines[1].hyphenated, p.lines[1].hard_hyphen), (false, false));
    }
    Ok(())
}

#[test]
fn a_range_of_arabic_digits_stays_together() -> Result<()> {
    let mut composer = plex()?;
    let s = settings("ar", json!({}))?;
    let p = composer.plain(&JOINT.replace("أ–ب", "١–٢"), &s.body, 497.)?;
    assert!(p.lines[0].text.ends_with("الخط"));
    assert!(p.lines[1].text.starts_with("١–٢"));
    assert!(!p.lines[0].hyphenated);
    Ok(())
}

#[test]
fn the_optimal_break_at_a_dash_does_not_pay_a_syllable_penalty() -> Result<()> {
    let mut composer = plex()?;
    let s = settings("ar", json!({"optimalLineBreaking":true}))?;
    for (width, word, suffix) in [(COLUMN, "أ–ب", "الخط أ–"), (255., "ب–ت", "الخط ب–")] {
        let p = composer.plain(&JOINT.replace("أ–ب", word), &s.body, width)?;
        let line = p.lines.iter().find(|line| line.text.contains("الخط")).unwrap();
        assert!(line.text.ends_with(suffix), "{}", line.text);
        assert!(line.hyphenated && !line.hard_hyphen);
        assert!(p.lines.iter().all(|l| !l.text.ends_with('-')));
    }
    Ok(())
}
#[test]
fn the_percent_sign_follows_the_publication_script_even_with_a_language_override() -> Result<()> {
    let mut composer = plex()?;
    for (locale, arabic) in [
        ("ar", true),
        ("fa", true),
        ("az-Arab", true),
        ("ks-Aran", true),
        ("ar-Latn", false),
        ("arc-Syrc", false),
        ("az", false),
        ("he", false),
        ("en", false),
    ] {
        for language in ["en", "ar"] {
            for context in [false, true] {
                let s = settings(locale, json!({"language":language,"scriptContext":context}))?;
                for text in ["4.0. 2026 10%", "4.0. 2026 10% أ–ب"] {
                    let p = composer.plain(text, &s.body, 380.)?;
                    let first = &p.lines[0];
                    let sign = first.runs.iter().find(|r| first.run_text(r).unwrap().contains('%')).unwrap();
                    assert_eq!(
                        (sign.level, sign.text.start),
                        if arabic { (1, 12) } else { (2, 10) },
                        "{locale}, {language}, {context}, {text}"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn the_number_policy_does_not_change_with_a_local_base_level() -> Result<()> {
    for direction in ["ltr", "rtl"] {
        let local = if direction == "ltr" { "rtl" } else { "ltr" };
        let paragraph = Styles::resolve(
            &json!({"direction":direction, "bodyText":{"direction":local},
          "paragraphStyles":[{"name":"inset","direction":direction}]}),
            "az-Arab",
        )?;
        assert_eq!(paragraph.body.rtl, local == "rtl");
        assert_eq!(paragraph.body.arabic_numbers, direction == "rtl");
        assert_eq!(paragraph.named["inset"].arabic_numbers, direction == "rtl");
    }
    Ok(())
}
