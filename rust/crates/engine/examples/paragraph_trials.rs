//! Measure ordinary setting, rejected candidates and the selected result.
//! Checks every glyph and source range against fully materialized trials.
pub mod support;
#[path = "support/timings.rs"]
mod timings;
#[path = "support/trials.rs"]
mod trials;
use postext_engine::{Composer, Document, Measures, Result, Styles};
use serde_json::json;

fn main() -> Result<()> {
    let mut fonts = support::fonts()?;
    fonts.register(
        "Amiri",
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf").as_slice(),
    )?;
    let mut check = Composer::new(fonts.clone());
    let mut worker = Composer::new(fonts);
    let styles = Styles::resolve(&json!({}), "en")?;
    let width = styles.page.frames(0, false)[0].width;
    let plain =
        "Handwriting typography internationalization biographies necessarily demonstrates publication and monographs. "
            .repeat(8);
    let verse = "When **books** arrive, the last words of each line still keep their own weight and rhythm.";
    let scan = std::env::args().any(|a| a == "--scan");
    let samples = if std::env::args().any(|a| a == "--smoke") { 2 } else { 101 };
    for (key, source, widths) in [
        ("reference", plain.trim().to_owned(), vec![width]),
        ("short", verse.into(), vec![302.]),
        (
            "mixed",
            "سلم On a **quiet** day a\u{ad}bove\u{ad}board\u{3000}red words follow one another.".into(),
            vec![189.],
        ),
        ("variable", format!("{verse} {verse}"), vec![190., 225., 325.]),
        ("forced", format!("{verse}  \n{verse}"), vec![190., 225., 325.]),
        ("triple", format!("A small opening.  \n{verse}  \n{verse}"), vec![221., 181., 250.]),
    ] {
        let parsed = Document::markdown(source.as_str()).parse(0)?;
        let b = parsed.block(0).unwrap();
        assert_eq!(parsed.blocks().count(), 1);
        let style = styles.body.as_ref();
        let selected: &[i32] = match key {
            "reference" => &[-6, 0, 4],
            "short" => &[-12, -7, 0],
            "mixed" => &[0, 14],
            "variable" => &[26, 39],
            "forced" => &[0, 36],
            _ => &[-7],
        };
        for shift in -65..=65 {
            if !scan && !selected.contains(&shift) {
                continue;
            }
            let sizes = widths.iter().map(|n| n + shift as f64).collect::<Vec<_>>();
            let m = Measures { widths: &sizes, indents: &[], avoid_hyphens: &[], looseness: 0, whole_words: false };
            let (expected, attempts) = trials::control(&mut check, b, style, &m)?;
            let build = |c: &mut Composer| c.compose(b, style, &m);
            assert_eq!(build(&mut worker)?, expected, "{key} {shift}");
            if scan {
                println!(
                    "{key} {shift} {} {attempts} {:?} {}",
                    expected.lines.len(),
                    expected.tightened,
                    expected.missing_glyphs()
                );
                continue;
            }
            let mut natural = style.clone();
            natural.tighten = None;
            let bare = worker.compose(b, &natural, &m)?;
            let mut time = timings::Recorder::default();
            for i in 0..samples + 5 {
                if i == 5 {
                    time = timings::Recorder::default();
                }
                let result = time.time("compose", || build(&mut worker))?;
                assert_eq!(result, expected, "{key} {i}");
                let first = time.time("natural", || worker.compose(b, &natural, &m))?;
                assert_eq!(first, bare);
            }
            println!(
                "{}",
                json!({"key":format!("{key}{shift:+}"),"sourceUnits":source.encode_utf16().count(),"lines":expected.lines.len(),
              "naturalLines":bare.lines.len(),"attempts":attempts,"choice":expected.tightened,"widths":sizes,
              "glyphs":expected.lines.iter().map(|l| l.glyphs.len()).sum::<usize>(),
              "missing":expected.missing_glyphs(),"times":time.samples,"requests":time.requests,"bytes":time.bytes})
            );
        }
    }
    Ok(())
}
