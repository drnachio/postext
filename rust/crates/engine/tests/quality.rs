use postext_engine::{
    CancellationToken, Chapter, Document, Engine, Error, Snapshot,
    quality::{Interruption, ReadingOrderIssue, ReferenceProblem},
};
use serde_json::{Value, json};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn view(markdown: &[&str], config: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let chapters = markdown.iter().enumerate().map(|(i, &s)| Chapter::new(format!("{i}.md"), "Chapter", s)).collect();
    let d = Document::book("Test", "en", chapters, config).unwrap();
    engine.compose(&d).unwrap()
}

#[test]
fn labels_use_their_own_source_not_the_destination_or_physical_page() {
    let first = "---\ntitle: '[Chapter 7](#one)'\n---\n\n# First {#one}\n\n## Method {#method}";
    let second = "😀 [section 1.2](#method), [§ 1–1](#method) and [in 2020](#method).\n\nSee :ref{id=\"method\" text=\"§ 9\"}.\n\n[Chapter 2](#%6Fne) and [Section 1](#missing).\n\nFigure~\\ref{method}.\n\n\x60[Chapter 3](#one)\x60.\n\n~~~\n[Chapter 2](#one)\n~~~";
    let view = view(
        &[first, second],
        json!({"headings":{"levels":[{"level":1,"numberingTemplate":"{1}"},{"level":2,"numberingTemplate":"{1}.{2}"}]}}),
    );
    let issues = view.reference_issues();
    assert_eq!(issues.len(), 4, "{issues:#?}");
    assert_eq!(issues[0].written, "section 1.2");
    assert_eq!(issues[0].expected, "1.1");
    assert_eq!(issues[0].kind, ReferenceProblem::NumberMismatch);
    assert_eq!(issues[0].source.start.utf16, 3);
    assert_eq!(issues[1].written, "§ 9");
    assert_eq!(issues[2].id, "one");
    assert_eq!(issues[3].kind, ReferenceProblem::TypeMismatch);
    assert_eq!(issues[3].written, "Figure");
    for (issue, expected) in issues.iter().zip([
        "[section 1.2](#method)",
        ":ref{id=\"method\" text=\"§ 9\"}",
        "[Chapter 2](#%6Fne)",
        "\\ref{method}",
    ]) {
        assert_eq!(issue.source.chapter, 1);
        assert_eq!(&second[issue.source.bytes()], expected);
    }
}

#[test]
fn reading_order_follows_the_logical_blocks_across_pages_and_resets_at_chapters() {
    let a = "# Book\n\n### Lost level\n\n## Chapter\n\n#### Too deep\n\nIt was\n\n:::callout{title=\"Stop\"}\nA remark.\n:::\n\nnever too late.";
    let b = "###### Another chapter\n\nThe end.\"\n\n:::callout\nA remark.\n:::\n\nnow we can stop.";
    let view = view(&[a, b], json!({}));
    let issues = view.reading_order_issues();
    assert_eq!(issues.len(), 3, "{issues:#?}");
    assert!(matches!(&issues[0],ReadingOrderIssue::HeadingSkip{from:1,to:3,text,..} if text=="Lost level"));
    assert!(matches!(&issues[1], ReadingOrderIssue::HeadingSkip { from: 2, to: 4, .. }));
    assert!(
        matches!(&issues[2],ReadingOrderIssue::InterruptedParagraph{interruption:Interruption::Box,before,after,..} if before=="It was"&&after=="never too late.")
    );
    assert!(a[issues[2].source().bytes()].starts_with(":::callout"));
}

#[test]
fn a_poem_does_not_leave_a_sentence_open() {
    let poem = ":::verse\nA line without a full stop\nand the second\n:::\n\n";
    let text = format!("Words.\n\n{poem}:::callout\nA remark.\n:::\n\nmore words.");
    let view = view(&[&text], json!({}));
    assert!(view.reading_order_issues().is_empty(), "{:#?}", view.reading_order_issues());
}

#[test]
fn tables_can_interrupt_sentences_and_cancelled_checks_never_return_partial_reports() {
    let a = "It was\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\nnever too late.";
    let view = view(&[a], json!({}));
    let issues = view.reading_order_issues();
    assert!(
        matches!(&issues[..], [ReadingOrderIssue::InterruptedParagraph { interruption: Interruption::Table, .. }]),
        "{issues:#?}"
    );
    assert_eq!(issues[0].source().start.utf8, 8);
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(matches!(view.reference_issues_with(&cancel), Err(Error::Cancelled)));
    assert!(matches!(view.reading_order_issues_with(&cancel), Err(Error::Cancelled)));
}

use postext_engine::{
    Color,
    quality::{ContrastLevel, ContrastMedia, ContrastOptions, ContrastProblem, ReviewOptions, screen_contrast},
};

fn swatch(fg: &str, bg: &str, size: f64, weight: u16, contrast: Value) -> Snapshot {
    view(
        &["First line.\n\nLast paragraph."],
        json!({
            "header":{"elements":[]},"footer":{"elements":[]},
            "bodyText":{"color":{"model":"hex","hex":fg},"fontWeight":weight,"fontSize":{"unit":"pt","value":size}},
            "page":{"backgroundColor":{"model":"hex","hex":bg}},
            "contrast":contrast
        }),
    )
}
#[test]
fn contrast_uses_requested_weights_and_full_precision_before_reporting() {
    assert_eq!(screen_contrast(Color::BLACK, Color::WHITE), 21.);
    assert_eq!(ContrastLevel::AA.threshold(14., 600), 4.5);
    assert_eq!(ContrastLevel::AA.threshold(14., 700), 3.);
    assert_eq!(ContrastLevel::AAA.threshold(18., 400), 4.5);
    for (color, size, weight, level, expected) in [
        ("#767676", 10., 400, "AA", false),
        ("#777777", 10., 400, "AA", true),
        ("#b7820f", 18., 400, "AA", false),
        ("#b7820f", 14., 700, "AA", false),
        ("#b7820f", 14., 600, "AA", true),
        ("#b7820f", 18., 400, "AAA", true),
    ] {
        let v = swatch(color, "#ffffff", size, weight, json!({"level":level,"mode":"screen"}));
        let report = v.review().unwrap();
        let c = &report.contrast;
        assert!(report.preflight.is_none());
        assert_eq!(c.media, ContrastMedia::Screen);
        assert_eq!(c.pairs.len(), 1);
        let pair = &c.pairs[0];
        assert_eq!(pair.size_pt, size);
        assert_eq!(pair.weight, weight);
        assert_eq!(pair.count, 2);
        assert_eq!(pair.text, "First line.");
        assert_eq!(pair.color.hex(), color);
        assert_eq!(pair.source.unwrap().start.utf8, 0);
        assert_eq!(c.issues.len(), usize::from(expected));
        if expected {
            assert!(matches!(c.issues[0].problem, ContrastProblem::LowContrast { failing: ContrastMedia::Screen }));
        }
    }
}
#[test]
fn a_heading_design_is_read_on_its_own_box() {
    let color = |hex: &str| json!({"model": "hex", "hex": hex});
    let mm = |value: f64| json!({"value": value, "unit": "mm"});
    let at = |y: f64, height: f64| {
        json!({"anchor": {"to": "page", "edge": "top-left"}, "offset": {"x": mm(0.), "y": mm(y)},
            "size": {"width": "fill", "height": mm(height)}})
    };
    let elements = json!([
        {"kind": "box", "id": "ground", "placement": at(0., 30.), "style": {"backgroundColor": color("#101010")}},
        {"kind": "text", "id": "title", "placement": at(5., 15.), "content": "{titleText}", "color": color("#ffffff"),
            "fontSize": {"value": 20, "unit": "pt"}}
    ]);
    let v = view(
        &["# White title {style=\"night\"}\n\nText."],
        json!({"header": {"elements": []}, "footer": {"elements": []}, "headingStyles": [{"id": "night",
            "advancedDesign": {"enabled": true, "minHeight": mm(30.), "slot": {"elements": elements}}}]}),
    );
    let report = v.contrast().unwrap();
    let title = report.pairs.iter().find(|pair| pair.color.hex() == "#ffffff").unwrap();
    assert_eq!((title.background.hex().as_str(), title.text.as_ref()), ("#101010", "White title"));
    assert!(report.issues.is_empty(), "{:?}", report.issues);
}
#[test]
fn exceptions_accept_matching_pairs_only_and_do_not_hide_the_measurement() {
    let v = swatch(
        "#999999",
        "#ffffff",
        10.,
        400,
        json!({"allow":[
        {"fg":"invalid","reason":"invalid"},
        {"bg":"000","reason":"wrong background"},
        {"style":"other","reason":"wrong style"},
        {"fg":"#999","reason":"Brand"}]}),
    );
    let report = v.contrast().unwrap();
    let issue = &report.issues[0];
    let approved = issue.pair.accepted.as_ref().unwrap();
    assert_eq!(approved.reason, "Brand");
    assert_eq!(approved.fg.unwrap().hex(), "#999999");
    assert_eq!((issue.pair.screen * 100.).floor(), 284.);
    assert!(issue.pair.print.is_none());
    let token = CancellationToken::new();
    token.cancel();
    assert!(matches!(v.review_with(&ReviewOptions::default(), &token), Err(Error::Cancelled)));
    assert!(matches!(v.contrast_with(&ContrastOptions::default(), &token), Err(Error::Cancelled)));
}
#[test]
fn disabled_contrast_does_not_require_a_profile() {
    let v = swatch("#fff", "#222", 7., 400, json!({"enabled":false,"mode":"both"}));
    let report = v.contrast().unwrap();
    assert!(!report.enabled && report.pairs.is_empty());
}
#[cfg(feature = "press-profiles")]
#[test]
fn print_checks_measure_the_profile_and_small_reversed_strokes() {
    let v = swatch("#333333", "#1a1a1a", 10., 400, json!({"level":"AAA","mode":"both"}));
    let c = v.contrast().unwrap();
    let p = &c.issues[0].pair;
    assert_eq!((p.screen * 100.).floor(), 137.);
    assert_eq!((p.print.unwrap() * 100.).floor(), 142.);
    for (color, bg, size, w, threshold) in [("#fff", "#1a1a1a", 7., 400, 8.), ("#eee", "#222", 9., 300, 12.)] {
        let v = swatch(color, bg, size, w, json!({"mode":"print"}));
        let report = v.contrast().unwrap();
        assert_eq!(report.issues.len(), 1);
        let ContrastProblem::ReversedText(warning) = report.issues[0].problem else { panic!("expected a reversal") };
        assert_eq!(warning.minimum_pt, threshold);
        assert_eq!(warning.inks, 1);
        assert_eq!(warning.light, w == 300);
        assert_eq!(warning.small, size < 8.);
    }
}

#[test]
fn the_vdt_reports_the_original_source_of_a_table_and_requested_faces() {
    let source = "One line.\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\nLast paragraph.";
    let v = view(&[source], json!({"bodyText":{"fontWeight":600}}));
    let notices = v.content_notices();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].change, postext_engine::quality::ContentChange::PipeTable);
    assert_eq!(&*notices[0].resource, "gfm-table-8e33cd0921");
    assert_eq!(notices[0].source.start.utf8, 11);
    let used = v.face_substitutions();
    assert_eq!(used.len(), 1);
    assert_eq!(used[0].weight, 600);
    assert_eq!(v.fonts().get(used[0].resolved).unwrap().descriptor().weight, 400);
    assert_eq!(used[0].source.start.utf8, 0);
    assert_eq!(used[0].page, 0);
    let token = CancellationToken::new();
    token.cancel();
    assert!(matches!(v.content_notices_with(&token), Err(Error::Cancelled)));
    assert!(matches!(v.face_substitutions_with(&token), Err(Error::Cancelled)));
}
