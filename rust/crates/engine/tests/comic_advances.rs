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

#[test]
fn mirrored_order_does_not_change_logical_offsets() -> Result<()> {
    let mut worker = Typesetter::default();
    let face = worker.register_font("Letter", file!("ComicNeue-Regular"))?;
    let style = speech("Letter", 14.72, "en");
    let mut opts = LetterOptions::new(&style, "en", false);
    opts.mirrored = true;
    let input = LetterText::plain("THAT WAS \u{2067}IT\u{2069}. OFF WE GO!");
    let mut scratch = LetterWorker::default();
    let pts = input.break_points(opts.breaks);
    let mut search = scratch.measure(&mut worker, &input, opts)?.search(&pts)?;
    let result = search.typeset(1.8, None, 3)?;
    let set = &result[0];
    assert_eq!(set.choice.lines[0].width, 86.31808000000001);
    let line = &set.block.lines[0];
    assert_eq!(line.text.as_ref(), "THAT WAS IT.");
    assert_eq!(line.width, 87.67232000000001);
    assert_eq!(line.units, 0..14);
    assert_eq!(&*line.order, &[2, 1, 0]);
    assert!(line.runs.iter().all(|r| r.face.id == face));
    assert_eq!(line.visual().map(|r| &line.text[r.bytes.clone()]).collect::<Vec<_>>(), [".", "IT", "THAT WAS "]);
    assert_eq!(line.runs[2].offset, 0.);
    assert_eq!(line.runs[1].offset, line.runs[2].width);
    assert_eq!(set.choice.score, 0.20310529289803103);
    let cancel = postext_engine::CancellationToken::new();
    cancel.cancel();
    assert!(matches!(search.typeset_with(1., None, 2, &cancel), Err(Error::Cancelled)));
    assert!(search.typeset(1.8, None, 0)?.is_empty());
    assert_eq!(search.typeset(1.8, None, 3)?, result);
    assert!(set.clone().translated(postext_engine::Point::new(f64::NAN, 0.)).is_err());
    Ok(())
}

#[test]
fn keep_empty_isolate_run_and_mixed_arabic_levels() -> Result<()> {
    let mut worker = Typesetter::default();
    worker.register_font("Letter", file!("PlaypenSansArabic-Regular"))?;
    let style = speech("Letter", 23., "ar");
    let mut opts = LetterOptions::new(&style, "ar", false);
    opts.mirrored = true;
    let input = LetterText::plain("\u{2066}ABC\u{2069} مرحباً 21 في بغداد.");
    let mut scratch = LetterWorker::default();
    let pts = input.break_points(opts.breaks);
    let set = scratch.measure(&mut worker, &input, opts)?.search(&pts)?.typeset(1.8, None, 1)?.remove(0);
    let lines = &set.block.lines;
    assert!(!set.block.rtl);
    assert_eq!(lines[0].runs[0].bytes, 0..0);
    assert_eq!(&*lines[0].order, &[3, 2, 1, 0]);
    assert_eq!(&*lines[1].order, &[2, 1, 0]);
    assert_eq!(lines[1].runs[1].level & 1, 1);
    assert_eq!(lines[1].runs[1].width, 72.634);
    assert_eq!(lines[1].text.as_ref(), "21 في بغداد.");
    Ok(())
}

#[test]
fn grouped_and_single_readings_follow_the_body_in_both_flows() -> Result<()> {
    use postext_engine::{Point, Rect};
    let mut worker = Typesetter::default();
    worker.register_font("JP", file!("NotoSansJP-Regular"))?;
    let mut text = LetterText::default();
    let a = Reading { id: 1, text: "とうだい".into(), group: true };
    let b = Reading { id: 2, text: "あらし".into(), group: false };
    text.append("灯台", &Marks { ruby: Some(a), ..Default::default() }, &[30, 31])?;
    text.append("と", &Marks::default(), &[36])?;
    text.append("嵐", &Marks { ruby: Some(b), ..Default::default() }, &[38])?;
    text.append("が近い", &Marks::default(), &[41, 42, 43])?;
    let mut scratch = LetterWorker::default();
    for vertical in [true, false] {
        let em = if vertical { 16. } else { 13. };
        let mut style = speech("JP", em, "ja");
        if !vertical {
            style.letter_spacing = 0.15
        }
        let opts = LetterOptions::new(&style, "ja", vertical);
        let pts = text.break_points(opts.breaks);
        let aspect = LineSettings::from_style(&style, "ja", vertical).default_aspect();
        let m = scratch.measure(&mut worker, &text, opts)?;
        assert!(!m.rich());
        let set = m.search(&pts)?.typeset(aspect, None, 1)?.remove(0);
        assert_eq!(set.readings.len(), 2);
        assert_eq!(set.readings[0].units, 0..2);
        assert_eq!(set.readings[1].units, 3..4);
        assert_eq!(&*set.readings[1].block.lines[0].text, "あらし");
        assert_eq!(set.ink.len(), set.block.lines.len() + 2);
        assert_eq!(set.ink.last(), Some(&set.readings[1].block.bounds));
        if vertical {
            assert_eq!(set.block.bounds, Rect::new(0., 0., 24., 112.));
            assert_eq!(set.readings[0].block.bounds, Rect::new(20.64, 0., 8., 32.));
            assert_eq!(set.ink_box, Rect::new(4.000000000000002, 0., 24.64, 112.));
        } else {
            assert_eq!(set.block.bounds, Rect::new(0., 0., 52.45, 39.));
            assert_eq!(set.ink_box, Rect::new(-3.175, -2.339999999999998, 55.625, 39.));
        }
        let by = Point::new(27., 81.);
        let shifted = set.clone().translated(by)?;
        assert_eq!(shifted.ink_box, set.ink_box.translate(by));
        assert_eq!(shifted.readings[1].block.bounds, set.readings[1].block.bounds.translate(by));
        assert_eq!(shifted.block.lines[0].baseline, set.block.lines[0].baseline + if vertical { 0. } else { by.y });
        let body = Body::build(&set.ink, em, style.outline, "s1")?;
        assert!(body.bounds().width > set.ink_box.width);
    }
    Ok(())
}

#[test]
fn logical_and_visual_ranges_survive_changes_of_script_and_axis() -> Result<()> {
    let mut faces = Typesetter::default();
    faces.register_font("Letter", file!("NotoSansJP-Regular"))?;
    let style = speech("Letter", 16., "ja");
    let mut scratch = LetterWorker::default();
    let mut text = LetterText::default();
    for (s, marks) in [
        ("श्री ", Marks::default()),
        ("𠮷野家", Marks { ruby: Some(Reading { id: 1, text: "よしのや".into(), group: true }), ..Marks::default() }),
        ("A", Marks { bold: true, ..Default::default() }),
        ("2", Marks { baseline: Some(Baseline::Super), ..Default::default() }),
        ("j", Marks { baseline: Some(Baseline::Sub), ..Default::default() }),
        ("\n\u{2067}قمر 21\u{2069} ", Marks::default()),
        ("No.", Marks { orientation: Some(Orientation::Sideways), ..Default::default() }),
        ("34", Marks { orientation: Some(Orientation::Combined(27)), ..Default::default() }),
        ("🌒", Marks { orientation: Some(Orientation::Upright), ..Default::default() }),
    ] {
        let start = text.sources().len() + 12;
        let map = (start..start + s.encode_utf16().count()).collect::<Vec<_>>();
        text.append(s, &marks, &map)?;
    }
    let raw = text.text().encode_utf16().collect::<Vec<_>>();
    for vertical in [true, false] {
        for mirrored in [true, false] {
            let mut opts = LetterOptions::new(&style, "ja", vertical);
            opts.mirrored = mirrored;
            for language in [None, Some("ja")] {
                opts.language = language;
                let cuts = text.break_points(opts.breaks);
                let mut search = scratch.measure(&mut faces, &text, opts)?.search(&cuts)?;
                for aspect in [1.8, 0.6, 2.1] {
                    let choices = search.typeset(aspect, None, 4)?;
                    assert!(!choices.is_empty());
                    for set in choices {
                        for line in &set.block.lines {
                            let expected = String::from_utf16(&raw[line.units.clone()]).unwrap();
                            assert_eq!(&*line.text, expected.replace(['\u{2067}', '\u{2069}'], ""));
                            let mut end = 0;
                            for r in &line.runs {
                                assert_eq!(r.bytes.start, end);
                                let src = String::from_utf16(&raw[r.units.clone()]).unwrap();
                                assert_eq!(&line.text[r.bytes.clone()], src.replace(['\u{2067}', '\u{2069}'], ""));
                                end = r.bytes.end;
                            }
                            assert_eq!(end, line.text.len());
                            let mut offset = 0.;
                            for r in line.visual() {
                                assert_eq!(r.offset, offset);
                                if !r.stacked {
                                    offset += r.width;
                                }
                            }
                            assert!((line.width - offset).abs() < 1e-8, "{} {offset} {}", line.text, line.width);
                            let mut logical = line.runs.iter().map(|r| r.units.start).collect::<Vec<_>>();
                            let mut visual = line.visual().map(|r| r.units.start).collect::<Vec<_>>();
                            logical.sort_unstable();
                            visual.sort_unstable();
                            assert_eq!(logical, visual);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
