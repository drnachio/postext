use postext_engine::{BlockId, Chapter, Color, Command, Document, Edit, Engine, Reflow, Target, vdt::Role};
use serde_json::{Value, json};
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const BOLD: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-700.ttf");
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", ROMAN).unwrap();
    e.register_font("Open Sans", BOLD).unwrap();
    e
}
fn book(s: &str, config: Value) -> Document {
    let base = json!({"layout":{"layoutType":"single"},"bodyText":{"hyphenation":{"enabled":false}},
        "header":{"elements":[]},"footer":{"elements":[]}});
    Document::book(
        "Boxes",
        "en",
        vec![Chapter::new("x.md", "Chapter", s)],
        postext_engine::merge_config(&base, &config),
    )
    .unwrap()
}
fn id(index: usize) -> BlockId {
    BlockId { chapter: 0, index }
}
const SAMPLE: &str = "It was\n\n:::callout{title=\"Stop\"}\nA remark.\n:::\n\nnever too late.";

#[test]
fn frame_child_geometry_and_paint_are_source_addressable() {
    let v = engine().compose(&book(SAMPLE, json!({}))).unwrap();
    let page = v.page(0).unwrap();
    let f = &page.fragments[1];
    let frame = f.callout.as_ref().unwrap();
    assert_eq!(frame.children, 2..3);
    assert_eq!(f.role, Role::Callout);
    assert_eq!(frame.title.value.as_ref(), "Stop");
    assert_eq!(frame.background, Color::rgb(244, 244, 244));
    assert!((f.bounds.height - 156.666667).abs() < 0.001);
    let p = &page.fragments[2];
    assert_eq!(p.parent, Some(1));
    assert_eq!(p.block, id(2));
    assert!(frame.body.contains(p.bounds.center()));
    let title = frame.header[0].bounds.center();
    let child = p.lines[0].bounds.center();
    assert!(matches!(v.hit_test(0, title).unwrap().target, Target::Auxiliary(_)));
    assert!(matches!(v.hit_test(0, child).unwrap().target, Target::Text(_)));
    let mut labels = Vec::new();
    v.paint(0, None, |cmd| {
        if let Command::Glyphs(g) = cmd {
            labels.push(g.text)
        }
        Ok(())
    })
    .unwrap();
    let text = labels.concat();
    assert!(text.contains("StopA remark."), "{text}");
    let order: Vec<_> = v.reading_order().map(|i| (i.parent, i.text.unwrap().value.as_ref())).collect();
    assert_eq!(order, [(None, "It was"), (None, "Stop"), (Some(id(1)), "A remark."), (None, "never too late.")]);
}

#[test]
fn page_spanning_frame_ends_one_column_band_and_opens_another() {
    let v = engine()
        .compose(&book(
            SAMPLE,
            json!({"layout":{"layoutType":"double"},
        "calloutStyles":[{"id":"note","span":"page"}]}),
        ))
        .unwrap();
    let p = v.page(0).unwrap();
    assert_eq!(p.columns.len(), 5);
    assert!(p.columns[2].spanning);
    assert_eq!(p.columns[3].band, 1);
    assert_eq!(p.fragments[1].column, 2);
    assert_eq!(p.fragments[2].column, 2);
    assert_eq!(p.fragments[3].column, 3);
    for c in p.columns.iter() {
        for &i in c.fragments.iter() {
            let f = &p.fragments[i];
            assert_eq!(f.column, c.index);
            assert!(c.bounds.expand(0.01).contains(f.bounds.center()));
        }
    }
}

#[test]
fn footnote_follows_a_citation_inside_a_split_child() {
    let text = "The water beyond the trees reflected the lantern. ".repeat(24);
    let input = format!("Before.\n\n:::callout{{title=\"Look\"}}\n{text}At dusk.[^n]\n:::\n\nAfter.\n\n[^n]: A note.");
    let cfg = json!({"page":{"width":{"value":280,"unit":"pt"},"height":{"value":290,"unit":"pt"}},
        "calloutStyles":[{"id":"note","keepTogether":false,"repeatTitle":true}]});
    let v = engine().compose(&book(&input, cfg)).unwrap();
    let frames = v.locations(id(1));
    let children = v.locations(id(2));
    assert!(frames.len() >= 2);
    assert_eq!(frames.len(), children.len());
    let mut first = 0;
    for (&frame, &child) in frames.iter().zip(children) {
        let f = v.fragment(frame).unwrap();
        let c = v.fragment(child).unwrap();
        assert_eq!(frame.page, child.page);
        assert_eq!(c.first_line, first);
        first += c.lines.len();
        assert_eq!(c.parent, Some(frame.fragment));
        assert!(!f.callout.as_ref().unwrap().header.is_empty());
    }
    assert!(v.fragment(*children.last().unwrap()).unwrap().last);
    assert_eq!(v.page(children.last().unwrap().page).unwrap().notes().count(), 1);
    assert_eq!(v.reading_order().filter(|i| i.id == id(2)).count(), 1);
    assert_eq!(v.reading_order().filter(|i| i.id == id(1)).count(), 1);
}

#[test]
fn incremental_replace_inside_frame_keeps_parent_and_reflows_on_growth() {
    let e = engine();
    let mut session = e.session(book(SAMPLE, json!({}))).unwrap();
    let v = session.compose().unwrap();
    let at = SAMPLE.find("remark").unwrap();
    let changed = session.edit(Edit::new(&v, 0, at..at + 6, "word")).unwrap();
    assert_eq!(changed.reflow, Reflow::Paragraph);
    let v1 = changed.snapshot;
    assert!(v1.pages().eq(e.compose(v1.document()).unwrap().pages()));
    let changed = session.edit(Edit::new(&v1, 0, at..at + 4, &"longer text ".repeat(55))).unwrap();
    let v2 = changed.snapshot;
    assert!(v2.pages().eq(e.compose(v2.document()).unwrap().pages()));
    assert!(v2.page(0).unwrap().fragments[1].bounds.height > v.page(0).unwrap().fragments[1].bounds.height);
    assert_eq!(v.page(0).unwrap().fragments[2].lines[0].text(), "A remark.");
}

#[cfg(feature = "publication")]
#[test]
fn reading_outputs_retain_frame_title_and_group() {
    use postext_engine::Format;
    let v = engine().compose(&book(SAMPLE, json!({}))).unwrap();
    let flow = String::from_utf8(v.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    let visible = &flow[flow.find("<aside role=\"note\"").unwrap()..flow.find("</aside>").unwrap()];
    assert!(visible.contains("Stop") && visible.contains("A remark."));
    assert!(!visible.contains("too late"));
    let fixed = String::from_utf8(v.export(Format::Html).unwrap().bytes).unwrap();
    assert!(fixed[fixed.find("<div class=\"copy\">").unwrap()..].contains("Stop"));
}

#[test]
fn the_box_uses_its_own_leading_and_respects_the_named_container_policy() {
    let source = ":::callout{type=aside}\n:::paragraphs{style=short}\nOne\n:::\n\nTwo\n:::";
    for (spacing, policy, expected) in [
        (json!(true), "collapse", 48.),
        (json!(true), "add", 3.),
        (json!(false), "collapse", 3.),
        (json!({"value":17,"unit":"px"}), "collapse", 17.),
    ] {
        let cfg = json!({"bodyText":{"paragraphSpacing":{"value":15,"unit":"px"}},
            "paragraphStyles":[{"id":"short","name":"Short","containerSpacing":policy,"marginBottom":{"value":3,"unit":"px"}}],
            "calloutStyles":[{"id":"aside","name":"Aside","title":"","body":{"paragraphSpacing":spacing,
                "lineHeight":{"unit":"px","value":48}}}]});
        let v = engine().compose(&book(source, cfg)).unwrap();
        let p = v.page(0).unwrap();
        let inner = &p.fragments[1..3];
        let gap = inner[1].bounds.y - inner[0].bounds.bottom();
        assert!((gap - expected).abs() < 1e-7, "spacing {spacing}, policy {policy}, expected {expected}, found {gap}");
    }
}
