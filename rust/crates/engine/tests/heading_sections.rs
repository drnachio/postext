//! Source-owned headings and page-local running designs (#2571).
use postext_engine::{
    Document, Edit, Engine, FontDescriptor, Snapshot,
    paint::Command,
    vdt::{BlankReason, Decoration, DecorationSource, Role, RunningOwner},
};
use serde_json::{Value, json};
use std::sync::Arc;

fn engine() -> Engine {
    let mut e = Engine::new();
    for (weight, bytes) in [
        (400, include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf").as_slice()),
        (700, include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-700.ttf").as_slice()),
    ] {
        e.register_font(FontDescriptor::new("Open Sans").style(weight, false), bytes).unwrap();
    }
    e
}
fn pt(n: usize) -> Value {
    json!({"unit":"pt","value":n})
}
fn slot(content: &str) -> Value {
    json!({"elements":[{"kind":"text","id":"title","content":content,"fontFamily":"Open Sans",
       "fontSize":pt(8),"fontWeight":400,"align":"left","lineHeight":1.5,"overflow":"wrap",
       "placement":{"anchor":{"to":"container","edge":"top-left"}}}]})
}
fn config() -> Value {
    json!({"page":{"dpi":72,"width":pt(300),"height":pt(210),
      "margins":{"top":pt(25),"left":pt(20),"bottom":pt(26),"right":pt(20)}},
      "layout":{"layoutType":"single"},
      "bodyText":{"fontFamily":"Open Sans","fontSize":pt(10),"lineHeight":pt(13),"textAlign":"left"},
      "headings":{"fontFamily":"Open Sans","levels":[{"level":1,"numbered":false,"breakBefore":{"enabled":true,"parity":"any"}},
        {"level":2,"numbered":false,"breakBefore":{"enabled":false}}]},
      "headingStyles":[
        {"id":"blue","numbered":false,"hidden":true,"header":slot("Blue {chapterTitle}")},
        {"id":"gold","numbered":false,"hidden":true,"header":slot("Gold {chapterTitle}"),"footer":{"elements":[]}},
        {"id":"local","hidden":true,"sectionEnd":"heading","header":slot("Short")},
        {"id":"display","numbered":false,"fontWeight":700}
      ],
      "header":slot("Normal {chapterTitle}"),"footer":slot("F{pageNumber}")})
}
fn document(source: &str, c: Value) -> Document {
    Document::markdown(source).with_config(c).unwrap()
}
fn header(v: &Snapshot, p: usize) -> &str {
    let p = v.page(p).unwrap();
    let e = p.running.iter().find(|e| matches!(e.source, DecorationSource::Header(_))).unwrap();
    let Decoration::Text(l) = &p.decorations[e.decorations.start] else { panic!("text header") };
    l.text()
}
fn fresh(e: &Engine, v: &Snapshot) {
    let built = e.compose(v.document()).unwrap();
    assert_eq!(v.diagnostics(), built.diagnostics());
    assert!(v.pages().eq(built.pages()));
}

#[test]
fn a_nonprinting_heading_owns_a_page_and_a_source_but_no_body_ink() {
    let mut e = engine();
    e.options_mut().strict_fonts = true;
    let mut c = config();
    c["headingStyles"][0]["fontFamily"] = json!("Unused");
    c["headingStyles"][0]["header"] = json!({"elements":[]});
    c["footer"] = json!({"elements":[]});
    let source = "# Ríos 🐝 {style=blue id=water}\n\n# Hill {style=blue}";
    let v = e.compose(&document(source, c)).unwrap();
    assert_eq!(v.page_count(), 2);
    assert_eq!(v.reading_order().count(), 2);
    for p in v.pages() {
        assert_eq!(p.fragments.len(), 1);
        let f = &p.fragments[0];
        assert_eq!(f.role, Role::Heading(1));
        assert!(f.hidden && f.lines.is_empty() && f.painted_lines().is_empty());
        assert_eq!(f.bounds.height, 0.);
        assert_eq!(f.bounds.y, p.content.y);
        assert_eq!(p.section.as_ref().unwrap().block, f.block);
        assert_eq!(v.locations(f.block)[0].page, p.index);
        assert!(!v.display_list(p.index).unwrap().commands.iter().any(|c| matches!(c, Command::Glyphs(_))));
    }
    let f = &v.page(0).unwrap().fragments[0];
    assert_eq!(f.anchor.as_deref(), Some("water"));
    assert_eq!(&source[v.fragment_source(f).unwrap().bytes()], "# Ríos 🐝");
    assert_eq!(v.reading_order().next().unwrap().text.unwrap().value.as_ref(), "Ríos 🐝");
}

#[test]
fn explicit_visibility_overrides_the_resolved_style_without_removing_its_slot() {
    for (attr, style, hidden) in [
        ("yes", "display", true),
        ("true", "display", true),
        ("1", "display", true),
        ("no", "gold", false),
        ("false", "gold", false),
        ("0", "gold", false),
        ("other", "gold", true),
    ] {
        let text = format!("# Cape {{style={style} hidden={attr}}}\n\nBeach.");
        let v = engine().compose(&document(&text, config())).unwrap();
        let p = v.page(0).unwrap();
        assert_eq!(p.fragments[0].hidden, hidden, "{text}");
        assert_eq!(p.fragments[0].bounds.height == 0., hidden);
        assert_eq!(p.fragments[1].bounds.y == p.content.y, hidden);
        if style == "gold" {
            assert_eq!(header(&v, 0), "Gold Cape");
            assert_eq!(p.running.len(), 1);
        }
    }
}

#[test]
fn separator_parity_and_nested_sections_preserve_the_right_owner() {
    let mut c = config();
    c["headings"]["levels"][0]["breakBefore"]["parity"] = json!("odd");
    let source = "First.\n\n# Sea {style=blue}\n\n## Cove {style=display}\n\nOne.\n\n:::pagebreak\n\nTwo.\n\n## Sand {style=gold}\n\nThree.";
    let v = engine().compose(&document(source, c.clone())).unwrap();
    assert_eq!(v.page(1).unwrap().blank_reason, Some(BlankReason::Parity));
    assert!(v.page(0).unwrap().section.is_none());
    assert_eq!(header(&v, 1), "Blue Sea");
    assert_eq!(header(&v, 2), "Blue Sea");
    assert_eq!(header(&v, 3), "Gold Sea");
    let s = &v.page(2).unwrap().section;
    assert!(Arc::ptr_eq(s.as_ref().unwrap(), v.page(1).unwrap().section.as_ref().unwrap()));
    assert_eq!(v.page(3).unwrap().section.as_ref().unwrap().level, 2);
    assert_eq!(v.page(2).unwrap().running[0].config_path(), "/headingStyles/0/header/elements/0");
    assert_eq!(v.page(2).unwrap().running[1].owner, RunningOwner::Document);
    c["headings"]["levels"][0]["breakBefore"]["parity"] = json!("always-odd");
    let v = engine().compose(&document(source, c)).unwrap();
    assert_eq!(v.page(1).unwrap().blank_reason, Some(BlankReason::Forced));
    assert_eq!(header(&v, 1), "Normal");
    assert!(v.page(1).unwrap().section.is_none());
}

#[test]
fn changing_an_opener_recomposes_dependent_leaves_and_preserves_old_results() {
    let e = engine();
    let source = "# Ocean {style=blue}\n\nFirst.\n\n:::pagebreak\n\nSecond.\n\n# Shore\n\nThird.";
    let mut session = e.session(document(source, config())).unwrap();
    let old = session.compose().unwrap();
    let edit = Edit::new(&old, 0, 2..7, "Bay");
    let new = session.edit(edit).unwrap().snapshot;
    fresh(&e, &new);
    let at = source.find("blue").unwrap() - 2;
    let latest = session.edit(Edit::new(&new, 0, at..at + 4, "gold")).unwrap().snapshot;
    fresh(&e, &latest);
    for n in 0..2 {
        assert_eq!(header(&old, n), "Blue Ocean");
        assert_eq!(header(&new, n), "Blue Bay");
        assert_eq!(header(&latest, n), "Gold Bay");
        assert_eq!(latest.page(n).unwrap().running.len(), 1);
    }
    assert_eq!(header(&latest, 2), "Normal Shore");
    assert!(latest.page(2).unwrap().section.is_none());
}

#[test]
fn a_fixed_template_can_disable_a_slot_or_override_just_one_side() {
    let mut c = config();
    c["pageTemplates"] = json!([{"id":"p","frames":[{"name":"body","flow":true,"width":pt(230),"height":pt(120)}],
        "header":false,"footer":slot("X{pageNumber}")}]);
    c["header"] = slot("🐝");
    let source = "::::page{template=p}\n:::frame{slot=body}\nStory.\n:::\n::::";
    let mut e = engine();
    e.options_mut().strict_fonts = true;
    let v = e.compose(&document(source, c)).unwrap();
    let p = v.page(0).unwrap();
    assert!(p.composed.is_some());
    assert_eq!(p.running.len(), 1);
    assert_eq!(p.running[0].config_path(), "/pageTemplates/0/footer/elements/0");
    let Decoration::Text(l) = &p.decorations[0] else { panic!("missing template footer") };
    assert_eq!(l.text(), "X1");
    assert!(p.running_font_issues.is_empty());
}
