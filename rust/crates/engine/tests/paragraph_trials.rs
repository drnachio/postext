//! Keep the old full-render decision as an independent public API caller.
#[path = "../examples/support/mod.rs"]
pub mod support;
#[path = "../examples/support/trials.rs"]
mod trials;
use postext_engine::{Alignment, Composer, Document, Measures, Styles};
use serde_json::json;

const VERSE: &str = "When **books** arrive, the last words of each line still keep their own weight and rhythm.";

#[test]
fn the_same_complete_paragraph_wins_with_and_without_skipping_ink() {
    let mut fonts = support::fonts().unwrap();
    fonts
        .register(
            "Amiri",
            include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf")
                .as_slice(),
        )
        .unwrap();
    let mut worker = Composer::new(fonts.clone());
    let mut oracle = Composer::new(fonts);
    let style = Styles::resolve(&json!({}), "en").unwrap();
    for (markdown, widths, attempts, chosen) in [
        (VERSE.to_string(), vec![302.], 0, None),
        (VERSE.to_string(), vec![290.], 3, None),
        (VERSE.to_string(), vec![295.], 2, Some(5.)),
        (
            "سلم On a **quiet** day a\u{ad}bove\u{ad}board\u{3000}red words follow one another.".into(),
            vec![203.],
            3,
            Some(10.),
        ),
        (format!("{VERSE} {VERSE}"), vec![229., 264., 364.], 2, Some(5.)),
        (format!("{VERSE}  \n{VERSE}"), vec![190., 225., 325.], 3, None),
        (format!("{VERSE}  \n{VERSE}"), vec![226., 261., 361.], 3, Some(10.)),
        (format!("A small opening.  \n{VERSE}  \n{VERSE}"), vec![214., 174., 243.], 3, None),
    ] {
        let parsed = Document::markdown(markdown).parse(0).unwrap();
        let b = parsed.block(0).unwrap();
        let m = Measures { widths: &widths, indents: &[], avoid_hyphens: &[], looseness: 0, whole_words: false };
        let (expected, tried) = trials::control(&mut oracle, b, &style.body, &m).unwrap();
        assert_eq!((tried, expected.tightened), (attempts, chosen));
        assert_eq!(worker.compose(b, &style.body, &m).unwrap(), expected);
        assert_eq!(expected.missing_glyphs(), 0);
    }
}

#[test]
fn forced_retries_keep_the_same_insets_fallback_and_source() {
    let mut worker = Composer::new(support::fonts().unwrap());
    let mut oracle = Composer::new(support::fonts().unwrap());
    let base = Styles::resolve(&json!({}), "en").unwrap();
    let mut style = (*base.body).clone();
    style.tighten = Some(8.);
    let mut tried = 0;
    for prefix in [
        "One *small* example.",
        "See `beta` here.",
        "Column\t34",
        "In\u{2028}other words",
        "a long\u{200b}word",
        "First  \nSecond  \nThird  \nFourth  \nFifth",
        "One\u{2028}\u{2029}two  \nLast",
        "[An example](./chapter)",
    ] {
        let parsed = Document::markdown(format!("{prefix}  \n{VERSE}")).parse(0).unwrap();
        let b = parsed.block(0).unwrap();
        for align in [Alignment::Start, Alignment::Justify] {
            style.align = align;
            for looseness in [-1, 0, 1] {
                for width in [190., 228., 298., 312.] {
                    let widths = [140., 215., width];
                    let m = Measures {
                        widths: &widths,
                        indents: &[14., 26., 0.],
                        avoid_hyphens: &[1, 3],
                        looseness,
                        whole_words: false,
                    };
                    let (expected, attempts) = trials::control(&mut oracle, b, &style, &m).unwrap();
                    if looseness != 0 {
                        assert_eq!(attempts, 0);
                    }
                    tried += attempts;
                    assert_eq!(
                        worker.compose(b, &style, &m).unwrap(),
                        expected,
                        "{prefix} {align:?} {looseness} {width}"
                    );
                }
            }
        }
    }
    assert!(tried > 20);
}

#[test]
fn the_first_tracking_step_can_change_word_boundaries() {
    let pt = |v: usize| json!({"unit":"pt","value":v});
    let config = json!({"page":{"dpi":72},"bodyText":{
        "textAlign":"right","fontFamily":"EB Garamond","fontSize":pt(12),"lineHeight":pt(16),
        "firstLineIndent":pt(0),"snapToGrid":false,"hyphenation":{"enabled":false},"optimalLineBreaking":true
    }});
    let mut style = (*Styles::resolve(&config, "en").unwrap().body).clone();
    let mut worker = Composer::new(support::fonts().unwrap());
    let mut oracle = Composer::new(support::fonts().unwrap());
    for text in ["echo red\u{3000}blue\u{3000}ink now.", "echo red\u{2003}blue ink now.", "echo red/blue/ink now."] {
        let doc = Document::markdown(text).parse(0).unwrap();
        let b = doc.block(0).unwrap();
        for start in [0., 5., 10.] {
            style.text.tracking = start / 1000. * style.text.size;
            for width in [62., 69., 76., 80., 85.] {
                let m = Measures::uniform(&width);
                let (expected, _) = trials::control(&mut oracle, b, &style, &m).unwrap();
                let actual = worker.compose(b, &style, &m).unwrap();
                assert_eq!(actual.tightened, expected.tightened, "{text} {start} {width}");
                assert_eq!(actual, expected, "{text} {start} {width}");
            }
        }
    }
}
