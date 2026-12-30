//! Verify physical glyphs and their source ranges independently of the
//! exchange projection. The preset faces are subsets of the publication.
use postext_engine::{
    CancellationToken, Error, FontDescriptor, GlyphCache, Point, Result, Typesetter, comics::lettering::*,
};
macro_rules! file {
    ($name:literal) => {
        include_bytes!(concat!("../../../../apps/web/public/presets/pepper-carrot/fonts/", $name, ".woff2")).as_slice()
    };
}

fn style(locale: &str, size: f64) -> Style {
    let mut p = Presets::new(size, locale);
    p.family = Some("Letter");
    p.styles().unwrap()[0].clone()
}

fn first(faces: &mut Typesetter, text: &LetterText, opts: LetterOptions<'_>) -> Result<SetText> {
    let cuts = text.break_points(opts.breaks);
    let mut buf = LetterWorker::default();
    let m = buf.measure(faces, text, opts)?;
    Ok(m.search(&cuts)?.typeset(1.8, None, 1)?.remove(0))
}

#[test]
fn borrow_the_display_primitive_and_retain_positions_after_reuse() -> Result<()> {
    let mut w = Typesetter::default();
    w.register_font("Letter", file!("ComicNeue-Regular"))?;
    let mut text = LetterText::default();
    text.append("AV", &Marks::default(), &[43, 61])?;
    let style = style("en", 16.);
    let opts = LetterOptions::new(&style, "en", false);
    let set = first(&mut w, &text, opts)?;
    let mut painter = LetterPainter::default();
    let first = painter.paint(&mut w, &text, &set)?;
    assert_eq!(first.glyphs().len(), 2);
    assert_eq!(first.glyphs()[0].source(), 43..44);
    assert_eq!(first.glyphs()[1].source(), 61..62);
    assert!(first.letters(w.fonts(), 1).is_none());
    let by = Point::new(204., -27.);
    let shifted = painter.paint(&mut w, &text, &set.translated(by)?)?;
    assert_eq!(first.missing().count(), 0);
    assert!(first.ink_bounds().unwrap().width > 0.);
    let l = first.letters(w.fonts(), 0).unwrap();
    let r = shifted.letters(w.fonts(), 0).unwrap();
    let mut cache = GlyphCache::new(w.fonts(), 2048);
    assert_eq!(l.text, "AV");
    for (a, b) in l.glyphs.iter().zip(r.glyphs) {
        assert_eq!(a.id, b.id);
        assert!(!cache.outline(l.run.font, a.id)?.is_empty());
        assert_eq!(l.placement(a).apply(Point::ZERO), a.origin);
        assert_eq!(r.placement(b).apply(Point::ZERO), b.origin);
        assert!((b.origin.x - a.origin.x - by.x).abs() < 1e-10);
        assert!((b.origin.y - a.origin.y - by.y).abs() < 1e-10);
    }
    Ok(())
}

#[test]
fn isolated_supplementary_input_keeps_hidden_units_out_of_the_cluster() -> Result<()> {
    let mut faces = Typesetter::default();
    faces.register_font("Letter", file!("ComicNeue-Regular"))?;
    let s = style("en", 16.);
    let opts = LetterOptions::new(&s, "en", false);
    let mut text = LetterText::default();
    text.append("A\u{2067}𠮷\u{2069}B", &Marks::default(), &[11, 14, 17, 18, 19, 23])?;
    let set = first(&mut faces, &text, opts)?;
    let mut painter = LetterPainter::default();
    let painted = painter.paint(&mut faces, &text, &set)?;
    let absent = painted.missing().collect::<Vec<_>>();
    assert_eq!(absent.len(), 1);
    let (_, g) = absent[0];
    assert_eq!(g.source(), 17..19);
    assert_eq!(g.cluster_end - g.cluster, 2);
    for draw in painted.commands() {
        let line = &set.block.lines[draw.line];
        let visible = line.text.encode_utf16().collect::<Vec<_>>();
        for g in &painted.glyphs()[draw.run.glyphs.clone()] {
            let original = match g.source_start {
                11 => "A",
                17 => "𠮷",
                23 => "B",
                _ => panic!("unexpected source"),
            };
            assert_eq!(String::from_utf16(&visible[g.cluster as usize..g.cluster_end as usize]).unwrap(), original);
        }
    }
    assert!(matches!(painter.paint(&mut faces, &LetterText::plain("other"), &set), Err(Error::InvalidPosition)));
    Ok(())
}

#[test]
fn final_mark_positions_follow_measurement_boundaries_in_the_face() -> Result<()> {
    let mut faces = Typesetter::default();
    faces.register_font(FontDescriptor::new("Letter").style(700, false), file!("NotoSansJP-Bold"))?;
    let mut s = style("ja", 22.424999999999997);
    s.weight = 700;
    let text = LetterText::plain("わたしは白い猫。あの子が来るまで待って！？？");
    let opts = LetterOptions::new(&s, "ja", false);
    let set = first(&mut faces, &text, opts)?;
    let painted = LetterPainter::default().paint(&mut faces, &text, &set)?;
    let line = painted.commands().iter().filter(|d| d.line == 2).collect::<Vec<_>>();
    assert_eq!(line.iter().map(|d| d.paint_text()).collect::<Vec<_>>(), ["待って！", "？", "？"]);
    assert_eq!(line[1].transform.0[4], 112.12499999999999);
    assert_eq!(line[2].transform.0[4], 134.54999999999998);
    Ok(())
}

#[test]
fn compressed_marks_and_readings_retain_their_base_text() -> Result<()> {
    let mut faces = Typesetter::default();
    faces.register_font("Letter", file!("NotoSansJP-Regular"))?;
    let s = style("ja", 16.);
    let opts = LetterOptions::new(&s, "ja", true);
    let mut text = LetterText::default();
    let reading = Reading { id: 1, text: "とうだい".into(), group: true };
    text.append("灯台", &Marks { ruby: Some(reading), ..Default::default() }, &[42, 47])?;
    text.append("！？…", &Marks::default(), &[56, 57, 58])?;
    let set = first(&mut faces, &text, opts)?;
    let painted = LetterPainter::default().paint(&mut faces, &text, &set)?;
    let pair = painted.commands().iter().find(|d| d.run.combined).unwrap();
    assert_eq!(pair.paint_text(), "!?");
    assert_eq!(pair.text(), "！？");
    assert_eq!(pair.run.rotation, 0);
    assert_eq!(pair.units, 2..4);
    let turned = painted.commands().iter().find(|d| d.text() == "…").unwrap();
    assert_eq!(turned.run.rotation, 1);
    let mut readings = 0;
    for d in painted.commands().iter().filter(|d| d.reading == Some(0)) {
        for g in &painted.glyphs()[d.run.glyphs.clone()] {
            assert_eq!(g.source(), 42..48);
            assert_eq!(d.units, 0..2);
            readings += 1;
        }
    }
    assert_eq!(readings, 4);
    Ok(())
}

#[test]
fn can_stop_between_draws_and_reuse_the_worker() -> Result<()> {
    let mut faces = Typesetter::default();
    faces.register_font("Letter", file!("NotoSansJP-Regular"))?;
    let s = style("ja", 14.);
    let text = LetterText::plain("わたしは白い猫。");
    let set = first(&mut faces, &text, LetterOptions::new(&s, "ja", true))?;
    let mut painter = LetterPainter::default();
    let token = CancellationToken::new();
    let mut seen = 0;
    let result = painter.paint_with(&mut faces, &text, &set, Some(&token), |_, _| {
        seen += 1;
        token.cancel();
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(seen, 1);
    assert_eq!(painter.paint(&mut faces, &text, &set)?.commands().len(), text.sources().len());
    Ok(())
}

#[test]
fn reject_changed_source_and_inconsistent_geometry_without_partial_output() -> Result<()> {
    let mut faces = Typesetter::default();
    faces.register_font("Letter", file!("ComicNeue-Regular"))?;
    let s = style("en", 16.);
    let opts = LetterOptions::new(&s, "en", false);
    let mut text = LetterText::default();
    text.append("A", &Marks::default(), &[5])?;
    text.append("v", &Marks { bold: true, ..Default::default() }, &[6])?;
    let set = first(&mut faces, &text, opts)?;
    let mut painter = LetterPainter::default();
    let mut bad = set.clone();
    bad.block.lines[0].order = vec![0, 0].into();
    assert!(matches!(painter.paint(&mut faces, &text, &bad), Err(Error::InvalidPosition)));
    let mut bad = set.clone();
    bad.block.lines[0].runs[0].bytes.end = usize::MAX;
    assert!(matches!(painter.paint(&mut faces, &text, &bad), Err(Error::InvalidPosition)));
    let mut bad = set.clone();
    bad.block.lines[0].runs[0].scale = Some(f64::NAN);
    assert!(matches!(painter.paint(&mut faces, &text, &bad), Err(Error::Layout(_))));
    let mut unmappable = LetterText::default();
    unmappable.append("Av", &Marks::default(), &[usize::MAX, 0])?;
    assert!(matches!(painter.paint(&mut faces, &unmappable, &set), Err(Error::InvalidPosition)));
    let mut empty = Typesetter::default();
    assert!(matches!(painter.paint(&mut empty, &text, &set), Err(Error::InvalidFont(_))));
    assert_eq!(painter.paint(&mut faces, &text, &set)?.commands().len(), 2);
    Ok(())
}

/// Each file has some of the letters of the face, as web fonts have them.
#[test]
fn a_balloon_takes_its_letters_from_every_file_of_the_face() -> Result<()> {
    let painted = |ranges: &[&str], face: &[u8], words: &str, locale: &str| -> Result<_> {
        let mut faces = Typesetter::default();
        for range in ranges {
            faces.register_font(FontDescriptor::new("Letter").unicode_range(range), face)?;
        }
        let s = style(locale, 16.);
        let opts = LetterOptions::new(&s, locale, false);
        let mut text = LetterText::default();
        text.append(words, &Marks::default(), &(0..words.encode_utf16().count()).collect::<Vec<_>>())?;
        let set = first(&mut faces, &text, opts)?;
        let painted = LetterPainter::default().paint(&mut faces, &text, &set)?;
        assert_eq!(painted.missing().count(), 0, "{words}");
        let mut out: Vec<_> = painted.glyphs().iter().map(|g| (g.source(), g.id, g.origin)).collect();
        out.sort_by_key(|g| g.0.start);
        Ok((out, painted.commands().len()))
    };
    let arabic = file!("Lalezar-Regular");
    for (face, words, locale, ranges) in [
        (file!("ComicNeue-Regular"), "nun, un 9", "en", ["U+0-6D", "U+6E-FF"]),
        (arabic, "\u{633}\u{644}\u{627}\u{645}\u{60c}\u{646}\u{639}\u{645}!", "ar", ["U+0-61F", "U+620-6FF"]),
    ] {
        let (whole, one) = painted(&[""], face, words, locale)?;
        let (parts, many) = painted(&ranges, face, words, locale)?;
        assert!(many > one);
        assert_eq!(whole.len(), parts.len());
        for (a, b) in whole.iter().zip(&parts) {
            assert_eq!((&a.0, a.1), (&b.0, b.1));
            // Only the pairs of one file are kerned.
            assert!((a.2.x - b.2.x).abs() < 1.5 && a.2.y == b.2.y, "{a:?} {b:?}");
        }
    }
    Ok(())
}
