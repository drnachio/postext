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
    assert_eq!(frame.paint.fill, Color::rgb(244, 244, 244));
    assert!((f.bounds.height - 156.666667).abs() < 0.001);
    let p = &page.fragments[2];
    assert_eq!(p.parent, Some(1));
    assert_eq!(p.block, id(2));
    assert!(frame.body.contains(p.bounds.center()));
    let title = frame.header[0].bounds.center();
    let child = p.lines[0].bounds.center();
    let hit = v.hit_test(0, title).unwrap();
    let Target::Text(at) = hit.target else { panic!("authored title must have a caret") };
    assert_eq!(v.line(at.line).unwrap().text(), "Stop");
    assert_eq!(&SAMPLE[hit.source.start.utf8..hit.source.end.utf8], "Stop");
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

#[test]
fn parent_fields_are_resolved_once_and_the_source_can_still_be_saved() {
    let source = ":::callout{type=pond}\nThe river.\n:::\n\nDownstream.";
    let config = json!({
        "bodyText":{"fontSize":{"value":32,"unit":"px"},"lineHeight":{"value":46,"unit":"px"},
                    "firstLineIndent":{"value":0,"unit":"px"},"textAlign":"left"},
        "calloutStyles":[
            {"id":"pond","extends":"bank","padding":{"right":{"value":32,"unit":"px"}}},
            {"id":"bank","extends":"reed","padding":{"left":{"value":58,"unit":"px"}}},
            {"id":"reed","name":"Reed","keepTogether":true,"body":{"fontSize":{"value":28,"unit":"px"}},
             "background":{"hex":"#113355","model":"hex"},"padding":{"top":{"value":14,"unit":"px"}}}
        ]
    });
    let doc = book(source, config.clone());
    let resolved = doc.resolved_styles().unwrap();
    let effective = &resolved.settings["calloutStyles"][0];
    assert!(effective.get("name").is_none());
    assert!(effective.get("extends").is_none());
    assert_eq!(effective["keepTogether"], true);
    assert_eq!(effective["padding"]["left"]["value"], 58);
    assert_eq!(effective["padding"]["right"]["value"], 32);
    assert_eq!(doc.config()["calloutStyles"], config["calloutStyles"]);
    let mut flat = config;
    flat["calloutStyles"] = resolved.settings["calloutStyles"].clone();
    let e = engine();
    let mut session = e.session(doc).unwrap();
    let first = session.compose().unwrap();
    assert!(first.pages().eq(e.compose(&book(source, flat)).unwrap().pages()));
    let page = first.page(0).unwrap();
    let frame = &page.fragments[0];
    let child = &page.fragments[1];
    let body = frame.callout.as_ref().unwrap();
    assert_eq!(body.paint.fill, Color::rgb(17, 51, 85));
    assert!((body.body.x - frame.bounds.x - 58.).abs() < 1e-8);
    assert!((child.lines[0].bounds.x - body.body.x).abs() < 1e-8);
    assert!((child.lines[0].bounds.height - 46.).abs() < 1e-8);
    let at = source.find("river").unwrap();
    let next = session.edit(Edit::new(&first, 0, at..at + 5, "pond")).unwrap().snapshot;
    assert!(std::ptr::eq(first.styles(), next.styles()));
    assert_eq!(first.page(0).unwrap().fragments[1].lines[0].text(), "The river.");
    assert!(next.pages().eq(e.compose(next.document()).unwrap().pages()));
}

#[test]
fn parents_stop_at_missing_names_and_at_the_first_declaration_of_a_cycle() {
    let config = json!({"calloutStyles":[
        {"id":"front","extends":"a"},{"id":"b","extends":"c","title":"B"},
        {"id":"side","extends":"reeds","title":"Margin"},
        {"id":"a","extends":"b"},{"id":"c","extends":"a"},
        {"id":"note","extends":"side"},{"id":"reed"},{"id":"self","extends":"self"}
    ]});
    let doc = book("River.", config);
    let styles = doc.resolved_styles().unwrap();
    let issues = styles.callout_issues();
    assert_eq!(issues.len(), 3);
    assert_eq!(issues[0].path, "calloutStyles[1].extends");
    assert_eq!(issues[0].value, "b → c → a → b");
    assert_eq!(issues[1].suggestion.as_deref(), Some("reed"));
    assert_eq!(issues[2].value, "self → self");
    let list = &styles.settings["calloutStyles"];
    // They keep their own settings, with the colours of the defaults.
    let title = json!({"color":{"hex":"#295AA3","model":"hex","paletteId":"main-color"}});
    assert_eq!(list[0], json!({"id":"front","titleStyle":title}));
    assert_eq!(list[4], json!({"id":"c","titleStyle":title}));
    assert_eq!(list[5]["title"], "Margin");
    let e = engine();
    let mut session = e.session(doc).unwrap();
    let first = session.compose().unwrap();
    let next = session.edit(Edit::new(&first, 0, 0..5, "Brook")).unwrap().snapshot;
    let codes = |v: &postext_engine::Snapshot| {
        v.diagnostics()
            .iter()
            .filter_map(|d| d.code.starts_with("calloutStyleExtends").then_some(d.code))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        codes(&first),
        vec!["calloutStyleExtendsCycle", "calloutStyleExtendsUnknown", "calloutStyleExtendsCycle"]
    );
    assert_eq!(codes(&first), codes(&next));
}

#[test]
fn the_default_note_inherits_book_type_and_an_empty_catalog_unwraps_the_contents() {
    let s = ":::callout\necho now beside the trees in the village.\n:::";
    let view = |catalog: Value| {
        let config = json!({"bodyText":{"fontSize":{"unit":"px","value":41},"lineHeight":{"unit":"px","value":56},
            "firstLineIndent":{"unit":"px","value":0},"textAlign":"left"}});
        engine().compose(&book(s, postext_engine::merge_config(&config, &catalog))).unwrap()
    };
    let default = view(json!({}));
    let local = view(json!({"calloutStyles":[{"id":"note","name":"Note"}]}));
    let a = default.page(0).unwrap();
    let b = local.page(0).unwrap();
    assert_eq!(a.fragments, b.fragments);
    assert!(a.fragments[0].callout.is_some());
    let line = &a.fragments[1].lines[0];
    assert_eq!(line.line.height, 56.);
    assert_eq!(line.line.runs[0].size, 41.);
    assert_eq!(line.bounds.x - a.fragments[0].bounds.x, 41. * 0.75);
    let bare = view(json!({"calloutStyles":[]}));
    let page = bare.page(0).unwrap();
    assert_eq!(page.fragments.len(), 1);
    assert!(page.fragments[0].callout.is_none());
    assert_eq!(page.fragments[0].lines[0].bounds.x, a.fragments[0].bounds.x);
}

#[test]
fn unknown_or_absent_type_uses_the_first_public_style() {
    let config = json!({"calloutStyles":[{"id":"__postext-embed"},{"id":"tip","body":{"fontSize":36}},
        {"id":"note","body":{"fontSize":29}}]});
    for (selector, size, warning) in [
        ("", 36., false),
        ("{type=missing}", 36., true),
        ("{style=note}", 36., true),
        ("{type=note}", 29., false),
        ("{type=tip}", 36., false),
    ] {
        let text = format!(":::callout{selector}\nStudy.\n:::");
        let v = engine().compose(&book(&text, config.clone())).unwrap();
        let p = &v.page(0).unwrap().fragments[1];
        assert_eq!(p.lines[0].line.runs[0].size, size, "{selector}");
        let d = v.diagnostics().iter().find(|d| d.code == "unknownCalloutType");
        assert_eq!(d.is_some(), warning, "{selector}");
        if let Some(d) = d {
            assert_eq!(d.source.unwrap().start.utf8, 0)
        }
    }
}

#[test]
fn the_parser_resolves_the_selected_container_property_in_both_source_encodings() {
    use postext_engine::{BlockKind, Parser};
    for line in [
        ":::callout{type=\"aside\" title=\"Red 🦉\" label=\"Red 🦉\"}",
        ":::callout{type=\"aside\" title＝「Red 🦉」 label='Red 🦉'}",
        ":::callout{type=\"aside\" title=\"Old\" title=“Red 🦉” label=“Red 🦉”}",
    ] {
        let md = format!("---\ntitle: 🦉\n---\n\nBefore.\n\n{line}\nInside.\n:::\n\nAfter.");
        let doc = book(&md, Value::Null);
        let source = &doc.chapter(0).unwrap().source;
        let chapter = Parser::new().chapter(&doc, 0).unwrap();
        let k = chapter.blocks().position(|b| matches!(&b.kind,BlockKind::Begin(n) if n.as_ref()=="callout")).unwrap();
        let title = chapter.container_attribute(source, k, "title").unwrap().unwrap();
        let label = chapter.container_attribute(source, k, "label").unwrap().unwrap();
        assert_eq!(&md[title.bytes()], "Red 🦉");
        assert_eq!(&md[label.bytes()], "Red 🦉");
        assert_eq!(title.start.utf8, md.find("Red 🦉").unwrap());
        assert_eq!(label.start.utf8, md.rfind("Red 🦉").unwrap());
        assert_eq!(source.at_utf16(title.start.utf16).unwrap(), title.start);
        assert_eq!(title.utf16().len(), 6);
        assert!(chapter.container_attribute(source, k, "omitted").unwrap().is_none());
        assert!(chapter.container_attribute(source, k + 1, "title").unwrap().is_none());
    }
}

#[path = "callouts/fields.rs"]
mod fields;
#[cfg(feature = "publication")]
#[path = "common/words.rs"]
mod words;

#[path = "callouts/proofs.rs"]
mod proofs;

#[path = "callouts/resources.rs"]
mod resources;

#[path = "callouts/nested.rs"]
mod nested;

#[path = "callouts/columns.rs"]
mod columns;

#[test]
fn quotations_take_the_spacing_of_the_surrounding_text() {
    let source = "A free bird.\n\n> A free bird.";
    for boxed in [false, true] {
        let config = json!({
            "bodyText":{"textAlign":"left","wordSpacing":{"value":7,"unit":"px"},"blockquote":{"italic":false}},
            "calloutStyles":[{"id":"note","name":"Note","body":{
                "letterSpacing":{"value":2,"unit":"px"},"wordSpacing":{"value":13,"unit":"px"}}}]
        });
        let markdown = if boxed { format!(":::callout\n{source}\n:::") } else { source.to_owned() };
        let v = engine().compose(&book(&markdown, config)).unwrap();
        let advances: Vec<_> = v
            .pages()
            .flat_map(|p| p.fragments.iter())
            .filter(|f| matches!(f.role, Role::Paragraph | Role::Quote))
            .map(|f| f.lines[0].line.advance)
            .collect();
        assert_eq!(advances.len(), 2);
        assert_eq!(advances[0], advances[1], "in box: {boxed}");
    }
}
