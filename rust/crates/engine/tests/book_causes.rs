//! Causes of moved lines found in whole books (#2680).
use postext_engine::{Chapter, Document, Edit, Engine, Snapshot, vdt::Role};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const NASKH: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/fontsource/amiri-arabic.ttf");
const TEXT: &str = "The bees leave the hive early and fly over the wide garden while the gardener counts them.";

fn pt(n: f64) -> Value {
    json!({"unit":"pt","value":n})
}
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", FACE).unwrap();
    e
}
fn config(over: Value) -> Value {
    let base = json!({
        "page":{"dpi":72,"width":pt(300.),"height":pt(300.),
            "margins":{"top":pt(20.),"left":pt(20.),"bottom":pt(20.),"right":pt(20.)}},
        "layout":{"layoutType":"single"},"header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":pt(10.),"lineHeight":pt(12.),"textAlign":"left",
            "firstLineIndent":pt(0.),"hyphenation":{"enabled":false}},
        "headings":{"fontFamily":"EB Garamond","levels":[{"level":2,"fontSize":pt(12.),"lineHeight":pt(14.),
            "lineSpan":3,"indent":{"unit":"em","value":2},"marginTop":pt(0.),"marginBottom":pt(0.)}]},
    });
    postext_engine::merge_config(&base, &over)
}
fn book(source: &str, over: Value) -> Document {
    Document::book("Bees", "en", vec![Chapter::new("x.md", "", source)], config(over)).unwrap()
}
fn title(v: &Snapshot) -> (f64, f64) {
    let page = v.page(0).unwrap();
    let f = page.fragments.iter().find(|f| matches!(f.role, Role::Heading(2))).unwrap();
    (f.bounds.height, f.lines[0].bounds.x)
}

/// The grid of the text is not that of a frame or of a box.
#[test]
fn only_a_title_of_the_text_takes_whole_lines_of_the_grid() {
    let e = engine();
    let text = e.compose(&book(&format!("{TEXT}\n\n## Hive\n\n{TEXT}"), json!({}))).unwrap();
    assert_eq!(title(&text), (36., 40.));

    let frames = json!([{"name":"a","width":pt(200.),"height":pt(200.),"fontSize":pt(15.),"placement":{
        "anchor":{"to":"trim","edge":"top-left"},"offset":{"x":pt(30.),"y":pt(30.)}}}]);
    let over = json!({"pageTemplates":[{"id":"p","area":"trim","frames":frames}]});
    let source = format!("::::page{{template=p}}\n:::frame{{slot=a}}\n{TEXT}\n\n## Hive\n:::\n::::\n");
    let frame = e.compose(&book(&source, over)).unwrap();
    assert_eq!(title(&frame).0, 14.);

    // Its indent counts in the characters of the box.
    let over = json!({"calloutStyles":[{"id":"note","body":{"fontSize":pt(15.),"lineHeight":pt(18.)}}]});
    let source = format!(":::callout{{type=note}}\n{TEXT}\n\n## Hive\n:::\n");
    let v = e.compose(&book(&source, over)).unwrap();
    let (height, x) = title(&v);
    let text = v.page(0).unwrap().fragments.iter().find(|f| f.role == Role::Paragraph && !f.lines.is_empty()).unwrap();
    assert_eq!(height, 14.);
    assert!((x - text.lines[0].bounds.x - 30.).abs() < 0.01, "{x}");
}

/// A composed page sets the text of its frames by trials, and no rule that
/// ties words moves their lines.
#[test]
fn no_rule_ties_the_words_of_a_frame() {
    let e = engine();
    let words = "ul i ogród w dolinie z rzeką i drogą do młyna a potem o świcie w lesie ".repeat(4);
    let framed = format!("::::page{{template=p}}\n:::frame{{slot=a}}\n{words}\n:::\n::::\n");
    let lines = |source: &str, rule: &str, width: f64| {
        let frames = json!([{"name":"a","width":pt(width),"height":pt(250.),"placement":{
            "anchor":{"to":"trim","edge":"top-left"},"offset":{"x":pt(20.),"y":pt(20.)}}}]);
        let over = json!({"bodyText":{"wordTies":rule},"page":{"width":pt(width + 40.)},
            "pageTemplates":[{"id":"p","area":"trim","frames":frames}]});
        let chapters = vec![Chapter::new("x.md", "", source)];
        let v = e.compose(&Document::book("Bees", "pl", chapters, config(over)).unwrap()).unwrap();
        let page = v.page(0).unwrap();
        let lines: Vec<_> =
            page.fragments.iter().flat_map(|f| f.lines.iter()).map(|l| l.line.text.trim().to_owned()).collect();
        lines
    };
    let widths = || (90..130).step_by(4).map(f64::from);
    assert!(widths().any(|w| lines(&words, "avoid", w) != lines(&words, "allow", w)), "the rule moves words");
    for w in widths() {
        assert_eq!(lines(&framed, "avoid", w), lines(&framed, "allow", w), "{w}");
    }
}

/// The parts of an exercise beside vertical text take the place that the
/// page gives them, after an edit too.
#[test]
fn a_matching_exercise_of_vertical_text_stays_in_its_page() {
    let e = engine();
    let source =
        format!("{TEXT}\n\n:::exercise {{type=match #pairs}}\n- bee -> hive\n- fox -> den\n- bird -> nest\n:::\n");
    for mode in ["vertical-rl", "vertical-lr"] {
        let over = json!({"layout":{"writingMode":mode},"page":{"width":pt(400.)}});
        let mut s = e.session(book(&source, over)).unwrap();
        let v = s.compose().unwrap();
        let check = |v: &Snapshot| {
            let page = v.page(0).unwrap();
            let slots = v.exercises().all()[0].slots.len();
            let fields = v.fields(v.exercises().all()[0].start).unwrap();
            assert!(slots > 0 && fields.len() == slots, "{mode}");
            for f in &fields {
                assert!(page.bounds.contains(f.bounds.center()), "{mode} {:?}", f.bounds);
                assert_eq!(v.field_at(f.location.page, f.bounds.center()).unwrap().slot.key, f.slot.key);
            }
            for t in v.pages().flat_map(|p| p.tables()) {
                assert!(t.cells.iter().all(|c| t.bounds.contains(c.bounds.center())), "{mode}");
            }
        };
        check(&v);
        let after = s.edit(Edit::new(&v, 0, 0..3, "All the")).unwrap().snapshot;
        check(&after);
        assert!(after.pages().eq(e.compose(after.document()).unwrap().pages()));
    }
}

/// A figure across the page waits when the side column is already full, and
/// goes before the box that follows the text that names it.
#[test]
fn a_figure_across_the_page_shares_its_foot_with_the_side_column() {
    let e = engine();
    let figure = |id: &str, height: u32, span: &str| {
        json!({"id":id,"typeId":"figure","kind":"bitmap","caption":"The hives.",
            "bitmap":{"fileId":format!("{id}.png"),"width":260,"height":height,"format":"png"},
            "placement":{"span":span}})
    };
    let over = json!({"layout":{"layoutType":"oneAndHalf","sideColumnRole":"floats","sideColumnPercent":32,
        "gutterWidth":pt(10.)},"calloutStyles":[{"id":"term","span":"side"}]});
    let note = format!(":::callout{{type=term}}\n{TEXT}\n:::");
    let source = format!("{TEXT} See :ref{{id=wide}}.\n\n{note}\n\n{TEXT}\n\n{note}\n\n{TEXT} {TEXT}\n\n{TEXT}");
    let manifest = json!({"name":"Bees","version":1,"id":"bees","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"en","markdown":"x.md","config":config(over),"resources":[figure("wide", 90, "page")]});
    let doc = postext_engine::OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("x.md", "", source.as_str())], Default::default())
        .unwrap();
    let mut s = e.session(doc).unwrap();
    let v = s.compose().unwrap();
    let wide = |v: &Snapshot| {
        v.pages()
            .enumerate()
            .find_map(|(n, p)| {
                p.fragments.iter().find(|f| f.anchor.as_deref() == Some("wide")).map(|f| (n, p, f.bounds))
            })
            .map(|(n, p, b)| {
                for f in p.fragments.iter().filter(|f| f.anchor.as_deref() != Some("wide")) {
                    let apart = f.bounds.bottom() <= b.y + 0.01 || f.bounds.y >= b.bottom() - 0.01;
                    assert!(apart || f.bounds.height == 0., "{:?} over {b:?}", f.bounds);
                }
                n
            })
            .unwrap()
    };
    assert_eq!(wide(&v), 0);
    assert!(v.media_notices().is_empty(), "{:?}", v.media_notices());
    let after = s.edit(Edit::new(&v, 0, 0..3, "All the")).unwrap().snapshot;
    wide(&after);
    assert!(after.pages().eq(e.compose(after.document()).unwrap().pages()));
}

/// The caption of a strip starts at the right on a page read from there.
#[test]
fn the_caption_of_a_strip_stands_under_it_on_a_mirrored_page() {
    let e = engine();
    let strip = format!(":::strip{{split=\"* | *\" type=figure caption=\"{TEXT} {TEXT}\"}}\n::panel\n::panel\n:::");
    for direction in ["ltr", "rtl"] {
        let over = json!({"direction":direction,"resourceTypes":[{"id":"figure","name":"Figure"}]});
        let v = e.compose(&book(&format!("{TEXT}\n\n{strip}\n\n{TEXT}"), over)).unwrap();
        let (f, _) = v.pages().flat_map(|p| p.strips()).next().unwrap();
        assert!(f.lines.len() > 2);
        for line in f.lines.iter() {
            let words = f.transform.bounds(line.advance_bounds());
            assert!(words.x >= 20. - 0.01 && words.right() <= 280.01, "{direction} {words:?}");
            let edge = if direction == "rtl" { (words.right(), 280.) } else { (words.x, 20.) };
            assert!((edge.0 - edge.1).abs() < 0.01, "{direction} {words:?}");
        }
    }
}

/// A change of style inside a word leaves its letters joined.
#[test]
fn a_joined_word_in_two_styles_keeps_the_forms_of_its_letters() {
    let mut e = engine();
    e.register_font("Naskh", NASKH).unwrap();
    let over = json!({"direction":"rtl","bodyText":{"fontFamily":"Naskh","kashida":"off"}});
    let glyphs = |source: &str| {
        let v = e.compose(
            &Document::book("Bees", "ar", vec![Chapter::new("x.md", "", source)], config(over.clone())).unwrap(),
        );
        let v = v.unwrap();
        let line = v.page(0).unwrap().fragments[0].lines[0].line.clone();
        (
            line.glyphs.iter().map(|g| (g.id, g.cluster, (g.advance * 1e6).round())).collect::<Vec<_>>(),
            (line.natural * 1e6).round(),
        )
    };
    for (whole, parts) in [
        ("والملح", &["**وال**ملح", "وال*ملح*", "و**الم**لح"][..]),
        ("مساء", &["**مس**اء", "م**س**اء"]),
        ("المدينة", &["**المد**ينة", "**الم**دينة"]),
        ("بَيت", &["**بَ**يت", "ب**َ**يت"]),
    ] {
        let expected = glyphs(whole);
        for part in parts {
            assert_eq!(glyphs(part), expected, "{part}");
        }
    }
    // One ligature has one style. Its letters part there, and still join.
    let ((apart, _), (alone, _)) = (glyphs("**ل**ا"), glyphs("ل ا"));
    assert_eq!(apart.len(), 2);
    assert!(apart.iter().all(|g| alone.iter().all(|a| a.0 != g.0)), "{apart:?} {alone:?}");
}

fn frame_gap(over: Value, style: Value) -> f64 {
    let mut frame = json!({"name":"a","width":pt(260.),"height":pt(100.),"columns":2,"placement":{
        "anchor":{"to":"trim","edge":"top-left"},"offset":{"x":pt(20.),"y":pt(20.)}}});
    frame.as_object_mut().unwrap().extend(over.as_object().unwrap().clone());
    let mut over = json!({"pageTemplates":[{"id":"p","area":"trim","frames":[frame]}],
        "bodyText":{"textAlign":"justify","lineHeight":pt(17.)}});
    if style.is_object() {
        over["pageTemplates"][0]["frames"][0]["style"] = json!("s");
        over["calloutStyles"] =
            json!([postext_engine::merge_config(&json!({"id":"s","padding":{"left":pt(0.),"right":pt(0.)}}), &style)]);
    }
    let source = format!("::::page{{template=p}}\n:::frame{{slot=a}}\n{TEXT} {TEXT}\n:::\n::::\n");
    let v = engine().compose(&book(&source, over)).unwrap();
    let x: Vec<_> =
        v.pages().flat_map(|p| p.fragments.iter()).flat_map(|f| f.lines.iter()).map(|l| l.bounds.x).collect();
    // Two columns of one width in 260 pt.
    2. * (x[x.len() - 1] - x[0]) - 260.
}

/// The columns of a frame stand 1.5 em apart, whatever its leading, or as
/// far as those of its box style.
#[test]
fn the_columns_of_a_frame_have_the_gap_of_its_style() {
    for (frame, style, gap) in [
        (json!({}), Value::Null, 15.),
        (json!({}), json!({"columnGap":pt(24.)}), 24.),
        (json!({"columnGap":pt(8.)}), json!({"columnGap":pt(24.)}), 8.),
        (json!({}), json!({"body":{"fontSize":pt(8.)}}), 12.),
    ] {
        let found = frame_gap(frame, style.clone());
        assert!((found - gap).abs() < 0.01, "{style} {found}");
    }
}

fn narrow(source: &str, width: f64, body: Value) -> Vec<(String, bool)> {
    let over = json!({"page":{"width":pt(width + 40.)},"bodyText":body});
    let v = engine().compose(&book(source, over)).unwrap();
    let units: Vec<u16> = source.encode_utf16().collect();
    v.pages()
        .flat_map(|p| p.fragments.iter())
        .flat_map(|f| f.lines.iter())
        .map(|l| (String::from_utf16_lossy(&units[l.line.source.clone()]), l.line.hyphenated))
        .collect()
}

/// A sign before or after letters is no place to divide a line.
#[test]
fn greedy_lines_do_not_divide_a_word_at_its_signs() {
    for word in ["a->bee", "-xylem", "pre-(war)", "wait!now", "why?not", "or|and", "so…on"] {
        let source = format!("The bees leave {word} the hive.");
        for width in 20..90 {
            let body = json!({"optimalLineBreaking":false});
            let lines = narrow(&source, f64::from(width) + 20., body);
            assert!(lines.iter().any(|(l, _)| l.contains(word)), "{word} {width} {lines:?}");
        }
    }
}

/// A word with signs that is wider than the line is divided with a hyphen.
#[test]
fn a_long_word_with_signs_shows_the_hyphen_of_its_division() {
    let body = json!({"textAlign":"justify","hyphenation":{"enabled":true}});
    let lines = narrow("very.long.identifier: a word", 50., body);
    assert!(lines.iter().any(|l| l.1), "{lines:?}");
}

/// Settings of the wrong kind are an error or have no effect, never a panic.
#[test]
fn a_scalar_in_the_place_of_a_section_is_no_panic() {
    let e = engine();
    let bad = [json!(5), json!("x"), json!(true), json!([]), json!([1])];
    let plain = e.compose(&book(TEXT, json!({}))).unwrap();
    for key in config(json!({})).as_object().unwrap().keys().map(String::as_str).chain([
        "tableStyle",
        "captionStyle",
        "scoreStyle",
        "footnotes",
        "parts",
        "exercises",
        "orderedLists",
        "calloutStyles",
    ]) {
        for value in &bad {
            let mut over = config(json!({}));
            over[key] = value.clone();
            let read = Document::book("Bees", "en", vec![Chapter::new("x.md", "", TEXT)], over);
            let made = read.and_then(|d| e.compose(&d));
            assert_eq!(made.is_err(), ["page", "bodyText", "headings", "cjk"].contains(&key), "{key} {value}");
        }
    }
    let over = json!({"tableStyle":5,"captionStyle":"x","bodyText":{"hyphenation":3}});
    let v = e.compose(&book(TEXT, over)).unwrap();
    assert_eq!(v.pages().count(), plain.pages().count());
}
