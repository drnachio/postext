//! Counters have to agree before painting, during edits and in a new session.
use postext_engine::{
    CONFIG_VERSION, Chapter, Document, Edit, Engine, FontDescriptor, OpenOptions, Snapshot,
    vdt::{Decoration, DecorationSource, LineRole, Role},
};
use serde_json::{Value, json};
use std::sync::Arc;

fn engine() -> Engine {
    let mut engine = Engine::new();
    for (weight, bytes) in [
        (400, &include_bytes!("../../../../apps/web/public/presets/alf-layla/fonts/Amiri-Regular.ttf")[..]),
        (700, &include_bytes!("../../../../apps/web/public/presets/alf-layla/fonts/Amiri-Bold.ttf")[..]),
    ] {
        let data: Arc<[u8]> = bytes.into();
        for name in ["Amiri", "EB Garamond", "Open Sans"] {
            engine.register_font(FontDescriptor::new(name).style(weight, false), data.clone()).unwrap();
        }
    }
    engine
}
fn settings() -> Value {
    json!({"locale":"ar","bodyText":{"fontFamily":"Amiri","hyphenation":{"enabled":false}},
      "layout":{"layoutType":"single"},
      "headings":{"levels":[{"level":1,"numberingTemplate":"Part 42 {1:01}","numberSeparator":"--","breakBefore":{"enabled":false}}]},
      "header":{"elements":[]},"footer":{"elements":[{"kind":"text","id":"n","content":"{pageNumber}/{totalPages} {chapterNumber}"}]}})
}
fn edition(text: &str, config: Value) -> Document {
    Document::book("Test", "en", vec![Chapter::new("x.md", "Chapter", text)], config).unwrap()
}
fn footer(v: &Snapshot, index: usize) -> String {
    let p = v.page(index).unwrap();
    p.decorations
        .iter()
        .zip(p.decoration_sources.iter())
        .filter_map(|(d, s)| match (d, s) {
            (Decoration::Text(l), DecorationSource::Footer(_)) => Some(l.text()),
            _ => None,
        })
        .collect()
}
fn markers(v: &Snapshot) -> Vec<&str> {
    v.pages().flat_map(|p| p.lines()).filter(|(_, l)| l.role == LineRole::Marker).map(|(_, l)| l.text()).collect()
}
fn cold(engine: &Engine, v: &Snapshot) {
    let fresh = engine.compose(v.document()).unwrap();
    assert!(fresh.pages().eq(v.pages()));
    assert_eq!(fresh.diagnostics(), v.diagnostics());
}
#[test]
fn latin_prefix_preserves_the_period_at_a_direction_change() {
    let mut config = settings();
    config["orderedLists"] = json!({"numberFormat":"arabic","prefix":"No. ","separator":"-"});
    let engine = engine();
    let text = "5. First\n\n1. Second";
    let mut session = engine.session(edition(text, config)).unwrap();
    let initial = session.compose().unwrap();
    assert_eq!(markers(&initial), ["No. ٥-", "No. ١-"]);
    let p = initial.page(0).unwrap();
    let first = p.fragments.iter().find(|f| matches!(f.role, Role::ListItem(_))).unwrap();
    let line = &first.lines.iter().find(|l| l.role == LineRole::Marker).unwrap().line;
    // Amiri Bold has a 228-unit Latin period and a 317-unit default one.
    let em = line.runs[0].size;
    assert!((line.natural / em - 2.708).abs() < 1e-8);
    assert!((line.advance - line.natural).abs() < 1e-8);
    assert_eq!(line.glyphs.iter().map(|g| g.advance).sum::<f64>().round(), line.natural.round());
    assert!(line.glyphs.iter().any(|g| g.cluster == 2 && (g.advance / em - 0.228).abs() < 1e-8));
    assert_eq!(footer(&initial, 0), "١/١ ");
    let old_text = first.lines.iter().find(|l| l.role == LineRole::Body).unwrap();
    let src = initial.fragment_source(first).unwrap();
    assert_eq!(&text[src.bytes()], "5. First");
    let changed = session.edit(Edit::new(&initial, 0, 0..1, "105")).unwrap().snapshot;
    cold(&engine, &changed);
    assert_eq!(markers(&changed), ["No. ١٠٥-", "No. ١-"]);
    let new_text = changed.page(0).unwrap().lines().find(|(_, l)| l.role == LineRole::Body).unwrap().1;
    let axes = initial.styles().page.page_to_flow(p.trim);
    let delta = new_text.exchange_bounds(axes).x - old_text.exchange_bounds(axes).x;
    assert!((delta / em - 2. * 0.585).abs() < 1e-8);
    assert!((new_text.origin().x - old_text.origin().x + delta).abs() < 1e-8);
    assert_eq!(markers(&initial)[0], "No. ٥-");
}

#[test]
fn language_switches_own_zero_and_roman_overflow() {
    let e = engine();
    let mut config = settings();
    config["numerals"] = json!("arab");
    let text = "0. Zero\n\n:::paragraphs{lang=en dir=ltr}\n5. First\n:::\n\n:::paragraphs{lang=fa}\n4. Second\n:::\n\n:::paragraphs{lang=ar-MA}\n6. Third\n:::";
    let v = e.compose(&edition(text, config.clone())).unwrap();
    assert_eq!(markers(&v), ["٠.", "5.", "۴.", "٦."]);
    for (style, expected) in [("I", ["٠.", "٤٠٠٠."]), ("persian", ["۰.", "۴۰۰۰."]), ("arabic", ["٠.", "٤٠٠٠."])]
    {
        config["orderedLists"] = json!({"numberFormat":style});
        let v = e.compose(&edition("0. Zero\n4000. Next", config.clone())).unwrap();
        assert_eq!(markers(&v), expected);
    }
}

#[test]
fn headers_use_the_prefix_without_separator_and_only_running_chapters() {
    let e = engine();
    let mut config = settings();
    config["headingStyles"] = json!([
        {"id":"plate","name":"Plate","level":1,"runningChapter":false},
        {"id":"quiet","name":"Quiet","level":1,"numberingTemplate":""},
        {"id":"mute","name":"Mute","level":1,"numbered":false}]);
    let text = "# A {startAt=٥}\n\n:::pagebreak\n\n# B {style=plate}\n\n:::pagebreak\n\n# C {style=quiet}\n\n:::pagebreak\n\n# D {style=mute}\n\n:::pagebreak\n\n# E";
    let mut session = e.session(edition(text, config)).unwrap();
    let v = session.compose().unwrap();
    let footers = |s: &Snapshot| (0..s.page_count()).map(|i| footer(s, i)).collect::<Vec<_>>();
    assert_eq!(footers(&v), ["١/٥ Part 42 ٠٥", "٢/٥ Part 42 ٠٥", "٣/٥ ", "٤/٥ ", "٥/٥ Part 42 ٠٨"]);
    let at = text.find('٥').unwrap();
    let new = session.edit(Edit::new(&v, 0, at..at + 2, "۹")).unwrap().snapshot;
    assert_eq!(footers(&new), ["١/٥ Part 42 ٠٩", "٢/٥ Part 42 ٠٩", "٣/٥ ", "٤/٥ ", "٥/٥ Part 42 ١٢"]);
    cold(&e, &new);
    let mut config = settings();
    config["headings"]["levels"][0]["numberingTemplate"] = json!("");
    assert_eq!(footer(&e.compose(&edition("# Intro {startAt=۶}", config)).unwrap(), 0), "١/١ ٦");
    // `{n}` counts notes, figures and boxes. In a heading it is text.
    let mut config = settings();
    config["headings"]["levels"][0]["numberingTemplate"] = json!("{n}.{1}");
    assert_eq!(footer(&e.compose(&edition("# Intro", config)).unwrap(), 0), "١/١ {n}.١");
}

#[test]
fn an_edit_updates_a_plate_its_reference_and_all_citations_of_a_note() {
    let e = engine();
    let text =
        "# A {startAt=۵}\n\nHere[^n] see :ref{id=\"plate\"} and again[^n].\n\n::resource{id=\"plate\"}\n\n[^n]: Body.";
    let mut cfg = settings();
    cfg["footnotes"] = json!({"markerTemplate":"1/{n}","numbering":"page"});
    cfg["resourceTypes"] = json!([{"id":"figure","name":"Figure","shortLabel":"Fig.","captionPrefix":"Figure",
        "counterFormat":"roman-upper","numberingTemplate":"{h1}.{n}","resetOn":"h1","placement":"auto"}]);
    let parts = json!({"id":"paper","name":"Paper","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"sample.md","title":"Sample"}],"config":cfg,
        "resources":[{"id":"plate","typeId":"figure","kind":"bitmap","caption":"Plate","createdAt":0,"updatedAt":0,
        "bitmap":{"fileId":"p.png","format":"png","width":120,"height":60}}]});
    let doc = OpenOptions::default()
        .from_parts(parts, vec![Chapter::new("sample.md", "Sample", text)], Default::default())
        .unwrap();
    let mut session = e.session(doc).unwrap();
    let old = session.compose().unwrap();
    let check = |v: &Snapshot, digit: char| {
        let texts = v.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text()).collect::<Vec<_>>();
        let whole = texts.join("");
        assert!(whole.contains(&format!("Part 42 ٠{digit}--A")), "{whole}");
        assert!(whole.contains(&format!("Here1/١ see Fig.\u{a0}{digit}.I and again1/١.")), "{whole}");
        assert!(whole.contains(&format!("Figure\u{a0}{digit}.I. Plate")), "{whole}");
        assert!(whole.contains("1/١\u{2002}Body."), "{whole}");
    };
    check(&old, '٥');
    let at = text.find('۵').unwrap();
    let changed = session.edit(Edit::new(&old, 0, at..at + 2, "7")).unwrap().snapshot;
    check(&changed, '٧');
    cold(&e, &changed);
    check(&old, '٥');
}
#[test]
fn label_never_inherits_a_chip_advance_from_the_previous_body() {
    let source = "- :chip[Families.]{style=box} First.\n- Next.";
    let e = engine();
    let mut config = settings();
    config["chipStyles"] = json!([{"id":"box","minWidth":200}]);
    let v = e.compose(&edition(source, config)).unwrap();
    let p = v.page(0).unwrap();
    assert!(p.lines().any(|(_, l)| l.line.runs.iter().any(|r| r.chip.is_some())));
    let marks: Vec<_> = p.lines().filter(|(_, l)| l.role == LineRole::Marker).map(|(_, l)| &l.line).collect();
    assert_eq!(marks.len(), 2);
    assert_eq!(marks[0], marks[1]);
    assert!(marks[1].runs.iter().all(|r| r.chip.is_none() && r.equation.is_none()));
}
