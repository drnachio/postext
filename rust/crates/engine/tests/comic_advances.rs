//! Check complete substring advances independently of the shape search.
use postext_engine::{Error, FontDescriptor, Result, Typesetter, comics::lettering::*};
macro_rules! file {
    ($name:literal) => {
        include_bytes!(concat!("../../../../apps/web/public/presets/pepper-carrot/fonts/", $name, ".woff2")).as_slice()
    };
}

fn speech(family: &str, size: f64, locale: &str) -> Style {
    let mut p = Presets::new(size, locale);
    p.family = Some(family);
    p.styles().unwrap()[0].clone()
}

#[test]
fn no_host_fallback_or_invalid_positions() -> Result<()> {
    let mut w = Typesetter::default();
    let mut buf = LetterWorker::default();
    let s = speech("Test", 16., "en");
    let opts = LetterOptions::new(&s, "en", false);
    let text = LetterText::plain("A𝄞V");
    assert!(matches!(buf.measure(&mut w, &text, opts), Err(Error::MissingFont(_))));
    w.register_font("Test", file!("ComicNeue-Regular"))?;
    let mut m = buf.measure(&mut w, &text, opts)?;
    for range in [0..2, 2..2, 2..3, 2..usize::MAX, std::ops::Range { start: 4, end: 3 }] {
        assert!(matches!(m.width(range), Err(Error::InvalidPosition)));
    }
    assert_eq!(m.width(1..1)?, 0.);
    assert!(m.width(0..4)?.is_finite());
    let mut bad = opts;
    bad.upright_digits = 5;
    assert!(matches!(buf.measure(&mut w, &text, bad), Err(Error::Layout(_))));
    let long = LetterText::plain(&"a".repeat(32769));
    assert!(matches!(buf.measure(&mut w, &long, opts), Err(Error::Limit(_))));
    Ok(())
}

#[test]
fn prepare_and_fit_uses_the_registered_font() -> Result<()> {
    let mut w = Typesetter::default();
    w.register_font("Test", file!("ComicNeue-Regular"))?;
    let mut buf = LetterWorker::default();
    let mut s = speech("Test", 13., "en");
    s.letter_spacing = 0.15;
    let opts = LetterOptions::new(&s, "en", false);
    let t = buf.prepare(&mut w, &LetterText::plain("Oh!"), opts)?;
    assert_eq!(t.text(), "OH!");
    let p = t.break_points(opts.breaks);
    let mut m = buf.measure(&mut w, &t, opts)?;
    assert!(!m.rich() && !m.right_to_left());
    let mut search = LineSearch::new(t.text(), &p, LineSettings::from_style(&s, "en", false), |r| m.width(r))?;
    let fit = &search.rank(1.8, None)?[0];
    assert_eq!(fit.lines[0].width, 21.393);
    assert_eq!(fit.score, 0.0012061670418888255);
    Ok(())
}

#[test]
fn script_shifts_and_joint_bold_italic_face() -> Result<()> {
    let mut w = Typesetter::default();
    w.register_font("Test", file!("ComicNeue-Regular"))?;
    w.register_font(FontDescriptor::new("Test").style(700, true), file!("ComicNeue-BoldItalic"))?;
    let mut s = speech("Test", 13., "en");
    s.letter_spacing = 0.15;
    let opts = LetterOptions::new(&s, "en", false);
    let mut t = LetterText::default();
    for (i, c) in "LOOK AT 2 AND N OR B FOR BRAVE.".char_indices() {
        let m = Marks {
            baseline: match i {
                8 => Some(Baseline::Super),
                14 => Some(Baseline::Sub),
                _ => None,
            },
            bold: i == 19,
            italic: i == 19,
            ..Default::default()
        };
        t.append(c.encode_utf8(&mut [0; 4]), &m, &[i])?;
    }
    let mut buf = LetterWorker::default();
    let mut m = buf.measure(&mut w, &t, opts)?;
    assert!(m.rich());
    assert_eq!(m.width(0..9)?, 57.456817);
    assert_eq!(m.width(0..31)?, 203.010799);
    Ok(())
}

#[test]
fn joining_tracking_is_suppressed_and_neutrals_use_the_whole_line() -> Result<()> {
    let mut w = Typesetter::default();
    w.register_font("Arabic", file!("PlaypenSansArabic-Regular"))?;
    let mut buf = LetterWorker::default();
    for (size, text, width) in [
        (11.96, "سؤال، هنا؟ نعم. الكلمة التالية.", 144.68012000000002),
        (11.96, "هنا؟ نعم. الكلمة التالية.", 112.28048),
        (13., "أناشيد لإستدعاء\nالأرواح الشريرة\nللفوضى\nمجلد ١", 246.181),
        (16., "حلقة ٨ : حفلةُ عيدَ ميلادَ فُلفُل\nالنهاية", 237.696),
    ] {
        let mut s = speech("Arabic", size, "ar");
        let text = LetterText::plain(text);
        for tracking in [0.15, 0., 0.75] {
            s.letter_spacing = tracking;
            let opts = LetterOptions::new(&s, "ar", false);
            let mut m = buf.measure(&mut w, &text, opts)?;
            assert!(m.right_to_left());
            assert_eq!(m.width(0..text.sources().len())?, width);
        }
    }
    Ok(())
}

#[test]
fn vertical_cells_and_sideways_spaces_share_the_paragraph_rules() -> Result<()> {
    let mut w = Typesetter::default();
    w.register_font("JP", file!("NotoSansJP-Regular"))?;
    let mut buf = LetterWorker::default();
    let s = speech("JP", 16., "ja");
    let cfg = LetterOptions::new(&s, "ja", true);
    assert_eq!(cfg.region, CjkRegion::Japan);
    assert_eq!(cfg.breaks.level, CjkLineBreakLevel::JaVeryStrict);
    let text = LetterText::plain("エピソード 8 : ペッパーの誕生パーティー\nおしまい");
    let mut m = buf.measure(&mut w, &text, cfg)?;
    assert_eq!(m.width(0..27)?, 370.784);
    assert_eq!(m.width(6..9)?, 24.032);
    assert_eq!(m.width(4..9)?, 43.616);
    let mut o = LetterOptions::new(&s, "zh-Hant", false);
    assert_eq!(o.region, CjkRegion::Taiwan);
    o.language = Some("zh-TW");
    assert_ne!(buf.measure(&mut w, &text, o)?.width(6..9)?, 24.032);
    assert_eq!(buf.measure(&mut w, &text, cfg)?.width(6..9)?, 24.032);
    Ok(())
}
