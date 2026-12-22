use postext_engine::{Chapter, Command, Document, Engine, Owner, Position, Selection, Snapshot};
use serde_json::{Value, json};
const FONT: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
fn view(markdown: &str, styles: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FONT).unwrap();
    let doc =
        Document::book("Book", "en-us", vec![Chapter::new("source.md", "", markdown)], json!({"chipStyles":styles}))
            .unwrap();
    engine.compose(&doc).unwrap()
}
fn fields() -> Value {
    json!([{"id":"answer","minWidth":{"value":60,"unit":"pt"},"borderRadius":0,"backgroundEnabled":false}])
}
#[test]
fn the_box_advances_as_one_source_range_and_does_not_require_a_private_glyph() {
    let raw = "Écrire :chip[ ]{style=\"answer\" field=\"answer\"} here.";
    let v = view(raw, fields());
    let l = v.page(0).unwrap().lines().next().unwrap().1;
    let run = l.line.runs.iter().find(|r| r.chip.is_some()).unwrap();
    let chip = run.chip.as_ref().unwrap();
    assert_eq!(chip.field.as_deref(), Some("answer"));
    assert!(chip.label.is_none());
    assert!((chip.width - 250.).abs() < 1e-8);
    assert!((run.advance - chip.width).abs() < 1e-8);
    assert_eq!(l.line.missing_glyphs(), 0);
    assert!(!v.diagnostics().iter().any(|d| d.code == "missing-glyphs"));
    let from = raw.find(":chip").unwrap();
    let to = raw.find('}').unwrap() + 1;
    let rects = v.highlights(&[Selection::new(Position::new(0, from), Position::new(0, to))]).unwrap();
    assert_eq!(rects.len(), 1);
    assert!((rects[0].bounds.width - chip.width).abs() < 1e-7, "{rects:?}");
    assert_eq!(rects[0].source.bytes(), from..to);
}
#[test]
fn labels_replay_as_glyphs_inside_the_rounded_border() {
    let v = view("Text :chip[Hello]{style=\"badge\"} next.", json!([{"id":"badge","minWidth":200,"borderRadius":12}]));
    let mut label = String::new();
    let mut curves = 0;
    let mut chips = 0;
    let mut inside = false;
    v.paint(0, None, |cmd| {
        match cmd {
            Command::Push(g) if matches!(g.owner, Owner::Chip(..)) => {
                chips += 1;
                inside = true
            }
            Command::Path(postext_engine::Path::Contours(p), _) if inside => curves += p.len(),
            Command::Glyphs(r) => {
                assert!(!r.text.contains('\u{e1a0}'));
                if inside && label.len() < 5 {
                    label.push_str(r.text)
                }
            }
            _ => (),
        }
        Ok(())
    })
    .unwrap();
    assert_eq!((label.as_str(), chips), ("Hello", 1));
    assert!(curves >= 8);
}
#[test]
fn empty_catalog_keeps_the_label_without_a_box() {
    let v = view("One :chip[plain] and :chip[one more].", json!([]));
    let chips = v
        .page(0)
        .unwrap()
        .lines()
        .flat_map(|(_, l)| l.line.runs.iter().filter_map(|r| r.chip.as_ref()))
        .collect::<Vec<_>>();
    assert_eq!(chips.len(), 2);
    assert_eq!(chips[1].text(), "one more");
    assert_eq!((chips[0].style.as_ref(), chips[0].border, chips[0].background.a), ("", 0., 0));
}
#[test]
fn a_wrapping_answer_form_preserves_all_fields() {
    let raw = std::iter::repeat_n("Answer :chip[ ]{field=\"q\"}", 27).collect::<Vec<_>>().join(" ");
    let v = view(&raw, fields());
    let lines = v.pages().flat_map(|p| p.lines()).collect::<Vec<_>>();
    assert!(lines.len() > 3);
    assert_eq!(lines.iter().flat_map(|(_, l)| l.line.runs.iter()).filter(|r| r.chip.is_some()).count(), 27);
}

#[test]
fn repeated_labels_share_shaping_and_keep_different_field_names() {
    let v = view(
        r#":chip[OK]{style="badge"} :chip[OK]{style="badge"} :chip[OK]{style="badge" field="x"}"#,
        json!([{"id":"badge"}]),
    );
    let chips: Vec<_> =
        v.page(0).unwrap().lines().flat_map(|(_, l)| l.line.runs.iter().filter_map(|r| r.chip.as_ref())).collect();
    assert_eq!(chips.len(), 3);
    assert_eq!(chips[0].text(), chips[1].text());
    assert_eq!(chips[0].field, None);
    assert_eq!(chips[2].field.as_deref(), Some("x"));
    assert!(std::sync::Arc::ptr_eq(&chips[0].label.as_ref().unwrap().line, &chips[1].label.as_ref().unwrap().line));
}

#[test]
fn named_samples_replay_only_vector_ink_and_select_the_unchanged_directive() {
    use postext_engine::{Brush, Color, InlineBoxKind};
    let text = r#"Échantillon :swatch{color="sea" size=9pt radius=24px gap=4px border="2px ink"} bleu"#;
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FONT).unwrap();
    let doc = Document::book(
        "Palette",
        "fr",
        vec![Chapter::new("source.md", "", text)],
        json!({"colorPalette":[{"id":"sea","value":{"hex":"#1582c5"}},{"id":"ink","value":{"hex":"#092132"}}]}),
    )
    .unwrap();
    let v = engine.compose(&doc).unwrap();
    let l = v.page(0).unwrap().lines().next().unwrap().1;
    let r = l.line.runs.iter().find(|r| r.chip.is_some()).unwrap();
    let c = r.chip.as_ref().unwrap();
    assert_eq!(c.kind, InlineBoxKind::Swatch);
    assert_eq!((c.width, c.radius, c.border, c.right), (37.5, 18.75, 2., 4.));
    assert_eq!(r.advance, 41.5);
    assert!(c.field.is_none() && c.label.is_none());
    assert_eq!(l.line.missing_glyphs(), 0);
    let from = text.find(':').unwrap();
    let to = text.find('}').unwrap() + 1;
    let rects = v.highlights(&[Selection::new(Position::new(0, from), Position::new(0, to))]).unwrap();
    assert_eq!(rects.len(), 1);
    assert_eq!(rects[0].source.bytes(), from..to);
    assert!((rects[0].bounds.width - 41.5).abs() < 1e-8);
    let mut colors = vec![];
    v.paint(0, None, |cmd| {
        match cmd {
            Command::Glyphs(g) => assert!(!g.text.contains('\u{2064}')),
            Command::Path(_, Brush::Fill(c, _) | Brush::Stroke(c, _)) => colors.push(c),
            _ => (),
        }
        Ok(())
    })
    .unwrap();
    assert!(colors.windows(2).any(|p| p == [Color::rgb(21, 130, 197), Color::rgb(9, 33, 50)]), "{colors:?}");
}

#[test]
fn unresolved_swatches_keep_the_box_and_invalid_directives_remain_literal() {
    use postext_engine::Color;
    let v = view(
        r#":swatch{color=missing size=0.1px border=5px}:swatch{color=#c13a size=8px border=none}:swatch{color="rgba(200, 21, 33, 0.4)"} :swatch{size=2px} :swatch{color=""}"#,
        json!([]),
    );
    let page = v.page(0).unwrap();
    let boxes: Vec<_> = page.lines().flat_map(|(_, l)| l.line.runs.iter().filter_map(|r| r.chip.as_deref())).collect();
    assert_eq!(boxes.len(), 3);
    assert_eq!((boxes[0].width, boxes[0].border, boxes[0].background), (1., 0.5, Color::CLEAR));
    assert_eq!((boxes[1].background, boxes[1].border), (Color { a: 170, ..Color::rgb(204, 17, 51) }, 0.));
    assert_eq!(boxes[2].background, Color { a: 102, ..Color::rgb(200, 21, 33) });
    let text: String = page.lines().map(|(_, l)| l.text()).collect();
    assert!(text.contains(":swatch{size=2px}"), "{text}");
    assert!(text.contains(r#":swatch{color=""}"#), "{text}");
}

#[test]
fn a_styled_swatch_and_label_fill_the_entire_border_box() {
    use postext_engine::{Brush, Path};
    let raw = r#":swatch{color=#fafafa} :swatch{color=#fafafa size=10px border=2px} :chip[One]{style=framed}"#;
    let v = view(raw, json!([{"id":"framed","borderRadius":0,"borderWidth":2,"backgroundEnabled":true}]));
    let mut box_ = None;
    let mut fills = 0;
    v.paint(0, None, |cmd| {
        match cmd {
            Command::Push(g) => {
                if let Owner::Chip(c, _) = g.owner {
                    box_ = Some((c.bounds(), c.border));
                }
            }
            Command::Path(Path::Rect(r), Brush::Fill(..)) if box_.is_some() => {
                let (outer, border) = box_.take().unwrap();
                assert_eq!(r, if fills == 0 { outer.expand(-border / 2.) } else { outer });
                fills += 1;
            }
            _ => (),
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(fills, 3);
}

#[test]
fn labels_normalise_whitespace_inside_their_own_source_range() {
    let source = r"One :chip[  a  \]    b ] and :chip[é  c].";
    let v = view(source, fields());
    let labels: Vec<_> = v
        .pages()
        .flat_map(|p| p.lines())
        .flat_map(|(_, l)| l.line.runs.iter())
        .filter_map(|r| r.chip.as_ref())
        .map(|chip| chip.text())
        .collect();
    assert_eq!(labels, ["a ] b", "é c"]);
}

#[test]
fn atomic_glyph_runs_resolve_their_containing_markdown_link() {
    let v = view("See [:chip[here]](https://example.org/) [:swatch{color=#18ac}](#sea).", fields());
    let mut links = vec![];
    for (fragment, line) in v.pages().flat_map(|p| p.lines()) {
        for run in line.line.runs.iter().filter(|r| r.chip.is_some()) {
            links.push(run.hyperlink(v.line_text(fragment, line.role).unwrap()));
        }
    }
    assert_eq!(links, [Some("https://example.org/"), Some("#sea")]);
}

#[test]
fn svg_names_and_copy_order_use_the_typed_object_without_mutating_the_line() {
    let v = view(
        "Before :swatch{color=#18ac} :chip[**hot** & *cold*] :chip[ ]{field=q tooltip=\"Your name\"} after.",
        fields(),
    );
    let mut name = String::new();
    for (_, line) in v.pages().flat_map(|p| p.lines()) {
        name.push_str(&line.line.accessible_text());
        name.push(' ');
    }
    assert_eq!(name.split_whitespace().collect::<Vec<_>>().join(" "), "Before #1188aacc hot & cold Your name after.");
    let lines = v.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text()).collect::<String>();
    assert_eq!(lines.matches('\u{2064}').count(), 1);
    assert_eq!(lines.matches('\u{e1a0}').count(), 2);
    let sample =
        v.pages().flat_map(|p| p.lines()).flat_map(|(_, l)| l.line.runs.iter()).find_map(|r| r.chip.as_ref()).unwrap();
    assert_eq!(sample.accessible_name(), "#1188aacc");
}

#[test]
fn explicit_transparency_and_an_unresolved_colour_are_distinct() {
    let v = view(":swatch{color=missing} :swatch{color=#0000} :swatch{color=#000}", fields());
    let words = v
        .pages()
        .flat_map(|p| p.lines())
        .flat_map(|(_, l)| l.line.runs.iter())
        .filter_map(|r| r.chip.as_ref())
        .map(|b| b.accessible_name())
        .collect::<Vec<_>>();
    assert_eq!(words, ["?", "#00000000", "#000000"]);
    let v = view("Typed \u{2064} and \u{e1a0} are ordinary text.", fields());
    for (_, l) in v.pages().flat_map(|p| p.lines()) {
        assert!(matches!(l.line.accessible_text(), std::borrow::Cow::Borrowed(_)));
        assert_eq!(l.line.accessible_text(), l.text());
    }
}
