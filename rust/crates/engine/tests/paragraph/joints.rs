use postext_engine::{Composer, Document, Paragraph, ParagraphStyle, Result, Styles};
use serde_json::json;

fn style(optimal: bool, dictionary: bool) -> Result<ParagraphStyle> {
    Ok(Styles::resolve(
        &json!({"bodyText":{
            "fontFamily":"EB Garamond","textAlign":"left","optimalLineBreaking":optimal,
            "optimalRagged":optimal,"fontSize":{"unit":"px","value":12},
            "firstLineIndent":{"unit":"px","value":0},
            "hyphenation":{"enabled":dictionary,"locale":"en-us","ragged":true}
        }}),
        "en",
    )?
    .body
    .as_ref()
    .clone())
}

fn set(c: &mut Composer, s: &ParagraphStyle, text: &str, width: f64) -> Result<Paragraph> {
    let source = Document::markdown(text).parse(0)?;
    c.paragraph(source.block(0).unwrap(), s, width)
}

fn words(p: &Paragraph) -> Vec<&str> {
    p.lines.iter().map(|l| l.text.as_ref()).collect()
}

#[test]
fn slash_needs_two_long_sides_and_cannot_split_a_date() -> Result<()> {
    let mut c = super::composer();
    let mut s = style(false, false)?;
    for token in ["PDF/UA", "2020/2021", "CD3/4FE"] {
        let p = set(&mut c, &s, &format!("echo **{token}** end."), 60.)?;
        assert_eq!(p.lines[0].text.as_ref(), "echo");
        assert_eq!(p.lines[1].text.as_ref(), token);
    }
    let text = "echo **abc/xyz** end.";
    let p = set(&mut c, &s, text, 60.)?;
    assert_eq!(words(&p), ["echo abc/", "xyz end."]);
    assert!(p.lines[0].hyphenated && !p.lines[0].hard_hyphen);
    assert_eq!(p.lines[0].source.end, p.lines[1].source.start);
    s.slashes = false;
    assert_eq!(words(&set(&mut c, &s, text, 60.)?), ["echo", "abc/xyz", "end."]);
    Ok(())
}

#[test]
fn overwide_words_prefer_a_single_slash_and_preserve_its_source() -> Result<()> {
    let mut c = super::composer();
    let s = style(false, false)?;
    let p = set(&mut c, &s, "echo **PDF/UA** end.", 40.)?;
    assert_eq!(words(&p), ["echo", "PDF/", "UA end."]);
    assert_eq!(p.lines[1].source, 7..11);
    assert_eq!(p.lines[1].glyphs.last().unwrap().source(), 10..11);
    assert_eq!(p.lines[2].source.start, 11);
    assert!(p.lines[1].hyphenated && !p.lines[1].hard_hyphen);
    Ok(())
}

#[test]
fn kerning_is_kept_until_a_break_is_taken() -> Result<()> {
    let mut c = super::composer();
    let s = style(false, false)?;
    let text = "echo **ACC/AHA/AAPA** end.";
    let p = set(&mut c, &s, text, 84.6)?;
    assert_eq!(words(&p), ["echo ACC/AHA/", "AAPA end."]);
    assert!((p.lines[0].advance - 84.528).abs() < 1e-8);
    assert_eq!(set(&mut c, &s, text, 84.5)?.lines[0].text.as_ref(), "echo ACC/");
    assert_eq!(words(&set(&mut c, &s, "echo **abc/xyz** end.", 38.6)?), ["echo", "abc/xyz", "end."]);
    Ok(())
}

#[test]
fn a_combining_accent_shares_one_tracking_step_during_reduction() -> Result<()> {
    let mut c = super::composer();
    let s = style(true, false)?;
    let text = "echo **ab\u{301}/xyz** end.";
    assert_eq!(words(&set(&mut c, &s, text, 40.)?), ["echo", "ab\u{301}/xyz", "end."]);
    let p = set(&mut c, &s, text, 78.)?;
    assert_eq!(p.lines.len(), 1);
    assert_eq!(p.tightened, Some(10.));
    assert_eq!(
        p.lines[0].segments().map(|s| s.text).collect::<Vec<_>>(),
        ["echo", " ", "ab\u{301}/", "xyz", " ", "end."]
    );
    Ok(())
}

#[test]
fn the_default_ragged_zone_is_three_ems_and_allows_explicit_zero() -> Result<()> {
    let mut c = super::composer();
    let mut s = style(false, true)?;
    assert_eq!(s.zone, Some(36.));
    let text = "echo editorial production end.";
    assert_eq!(words(&set(&mut c, &s, text, 40.)?), ["echo", "editorial", "produc-", "tion", "end."]);
    s.zone = Some(0.);
    assert_eq!(words(&set(&mut c, &s, text, 40.)?), ["echo ed-", "itorial", "produc-", "tion", "end."]);
    let text = "echo internationalization reproducibility characterization publication end.";
    assert_eq!(
        words(&set(&mut c, &s, text, 60.)?),
        ["echo inter-", "nationaliza-", "tion", "repro-", "ducibility", "characteriza-", "tion publica-", "tion end."]
    );
    Ok(())
}

#[test]
fn only_a_printed_mark_consumes_the_discretionary_source() -> Result<()> {
    let mut c = super::composer();
    for optimal in [true, false] {
        let mut s = style(optimal, true)?;
        s.zone = Some(80.);
        for (marker, head, source_end) in [('\u{ad}', "echo edi-", 11), ('\u{200b}', "echo edi", 10)] {
            let text = format!("echo **edi{marker}torial publication** end.");
            let p = set(&mut c, &s, &text, 60.)?;
            assert_eq!(p.lines[0].text.as_ref(), head);
            assert!(p.lines[0].hyphenated && !p.lines[0].hard_hyphen);
            assert_eq!(p.lines[0].source, 0..source_end);
            assert_eq!(p.lines[1].source.start, 11);
        }
    }
    Ok(())
}

#[test]
fn plain_lines_take_the_same_fraction_of_a_pixel_in_the_document_language() -> Result<()> {
    let mut c = super::composer();
    let mut s = style(false, false)?;
    s.text.size = 31.25;
    s.text.weight = 700;
    let title = "Rises in the hills and";
    // The title measures 271.65625 px. Its frame has 46 mm at 150 dpi.
    let width = 46. * 150. / 25.4;
    assert_eq!(words(&set(&mut c, &s, title, width)?), [title]);
    assert_eq!(set(&mut c, &s, title, 271.65)?.lines.len(), 2);
    Ok(())
}

#[test]
fn a_rich_emergency_cut_charges_the_hyphen_separately() -> Result<()> {
    let mut c = super::composer();
    let mut s = style(false, false)?;
    s.text.size = 32.;
    // In this face a kerned T- is 28.288 px. The two separate
    // advances cost 30.208 px, beyond the room of the narrow cell.
    let text = "Two *words* of it";
    let narrow = set(&mut c, &s, text, 29.7037)?;
    assert_eq!(words(&narrow)[0], "Two");
    let wide = set(&mut c, &s, text, 30.209)?;
    assert_eq!(words(&wide)[0], "T-");
    assert_eq!(wide.lines[0].source.end, wide.lines[1].source.start);
    Ok(())
}
