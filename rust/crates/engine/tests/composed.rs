//! Page design resolution is available in the dependency-light engine.
use postext_engine::{
    Error, Rect, Styles,
    composed::{Areas, Catalog, Module, Side},
};
use serde_json::{Value, json};
use std::sync::Arc;

fn catalog(list: Value) -> Catalog {
    Catalog::new(json!({"pageTemplates":list}).into())
}
fn context() -> Areas {
    Areas {
        area: Rect::new(22., 24., 186., 242.),
        page: Rect::new(0., 0., 230., 288.),
        bleed: Rect::new(-3., -3., 236., 294.),
        dpi: 25.4,
        em: 4.2,
    }
}

#[test]
fn separate_variants_preserve_each_field_pointer() {
    let settings = json!({"pageTemplates":[
        {"id":"base","name":"Root","page":{"margins":{"top":{"value":3,"unit":"mm"}}},
        "frames":[{"name":"heading","fit":{"shrinkText":false,"minScale":0.7}},{"name":"remove"}],
        "decoration":{"elements":[{"id":"logo","kind":"image"},{"id":"obsolete"}]},
        "variants":{"recto":{"frames":[{"name":"heading","rotate":-3}]}}},
        {"id":"child","extends":"base","frames":[{"name":"heading","fit":{"minScale":0.75}},{"name":"remove","remove":true}],
        "page":{"margins":{"right":{"value":14,"unit":"mm"}}},
        "decoration":{"elements":[{"id":"logo","alt":"New"},{"id":"obsolete","remove":true}]},
        "variants":{"recto":{"frames":[{"name":"heading","layer":4}]}}}
    ]});
    let styles = Styles::resolve(&settings, "en").unwrap();
    let designs = styles.templates();
    assert_eq!(designs.ids().collect::<Vec<_>>(), ["base", "child"]);
    let recto = designs.resolve("child", Side::Recto).unwrap();
    let verso = designs.resolve("child", Side::Verso).unwrap();
    assert_eq!(recto.frames().len(), 1);
    assert_eq!(recto.origin("heading", "fit/shrinkText"), Some("/pageTemplates/0/frames/0/fit/shrinkText"));
    assert_eq!(recto.origin("heading", "fit/minScale"), Some("/pageTemplates/1/frames/0/fit/minScale"));
    assert_eq!(recto.origin("heading", "layer"), Some("/pageTemplates/1/variants/recto/frames/0/layer"));
    assert_eq!(recto.frames()[0]["rotate"], -3);
    assert_eq!(verso.frames()[0]["rotate"], 0);
    assert_eq!(recto.settings()["page"]["margins"]["top"]["value"], 3);
    assert_eq!(recto.settings()["decoration"]["elements"], json!([{"id":"logo","kind":"image","alt":"New"}]));
    assert!(Arc::ptr_eq(
        designs.shared("child", Side::Recto).unwrap(),
        styles.templates().shared("child", Side::Recto).unwrap()
    ));
    assert_eq!(settings["pageTemplates"][0]["frames"].as_array().unwrap().len(), 2);
}

#[test]
fn invalid_designs_terminate_without_masking_valid_siblings() {
    let c = catalog(json!([{"id":"a","extends":"b"},{"id":"b","extends":"a"},{"id":"blocked","extends":"a"},
        {"id":"a"},{"id":"allowed","extends":"missing","frames":[{"name":"a","next":"b"},{"name":"b","overflow":{"continueIn":"#a"}}]}]));
    for key in ["missing", "a", "b", "blocked"] {
        assert!(c.resolve(key, Side::Base).is_none());
    }
    let ok = c.resolve("allowed", Side::Base).unwrap();
    assert_eq!(ok.frames()[0]["next"], "b");
    assert_eq!(ok.frames()[1]["overflow"], json!({}));
    assert_eq!(ok.issues()[0].value, "a → b → a");
    assert_eq!(c.issues().iter().filter(|w| w.kind == "templateExtendsCycle").count(), 3);
    assert_eq!(c.validate().len(), 6);
}

#[test]
fn geometry_uses_actual_height_before_dependent_anchors() {
    let c = catalog(json!([{"id":"front","frames":[
        {"name":"body","placement":{"anchor":{"to":"#head","edge":"below"},"offset":{"y":{"value":2,"unit":"mm"}}},"height":"fill"},
        {"name":"head","width":{"percent":50}},
        {"name":"other","placement":{"anchor":{"to":"page","edge":"bottom-right"}},"width":{"value":10,"unit":"em"},"height":{"value":30,"unit":"px"}}
    ]}]));
    let t = c.resolve("front", Side::Base).unwrap();
    assert_eq!(t.frame_order(), [1, 0, 2]);
    let rects = t.rectangles_with(context(), |i, width| {
        assert_eq!(i, 1);
        assert_eq!(width, 93.);
        20.
    });
    assert_eq!(rects[0].rect, Rect::new(22., 24., 93., 20.));
    assert_eq!(rects[1].rect, Rect::new(22., 46., 186., 220.));
    assert_eq!(rects[2].rect, Rect::new(188., 258., 42., 30.));
}

#[test]
fn module_and_connector_names_are_local_and_bounded() {
    let c = catalog(
        json!([{"id":"sheet","groups":[{"name":"outer","modules":true},{"name":"row","kind":"row","modules":true,"within":"outer"}]},
        {"id":"unit","role":"module","frames":[{"name":"here","flow":true,"takes":"h2"}],
         "decoration":{"elements":[{"kind":"connector","id":"a","from":{"to":"#outside"},"to":[{"to":"#here[*]"}]}]}}]),
    );
    let one = Module { name: "box", template: "unit" };
    let expanded = c.expand("sheet", Side::Base, &[one, one]).unwrap().unwrap();
    assert_eq!(expanded.frames().len(), 1);
    assert_eq!(expanded.settings()["modules"][0]["takes"]["h2"], "box.here");
    assert_eq!(expanded.settings()["modules"][0]["nested"], "row");
    assert_eq!(expanded.settings()["decoration"]["elements"][0]["to"][0]["to"], "#box.here[*]");
    assert_eq!(expanded.settings()["decoration"]["elements"][0]["from"]["to"], "#outside");
    assert!(matches!(c.expand_with_limit("sheet", Side::Base, &[one], 0), Err(Error::Limit(_))));
    assert!(c.resolve("sheet", Side::Base).unwrap().frames().is_empty());
}

#[test]
fn cyclic_membership_and_disjoint_chains_have_one_step_per_frame() {
    for count in 1..36 {
        let frames=(0..count).map(|i|{
            let next=format!("f{}",(i+1)%count);
            json!({"name":format!("f{i}"),"next":next,"placement":{"anchor":{"to":format!("#{next}"),"edge":"below"}}})
        }).collect::<Vec<_>>();
        let c = catalog(json!([{"id":"all","frames":frames}]));
        let d = c.resolve("all", Side::Base).unwrap();
        assert_eq!(d.issues().len(), 2);
        let mut order = d.order().iter().flat_map(|step| step.frames.iter().copied()).collect::<Vec<_>>();
        order.sort_unstable();
        assert_eq!(order, (0..count).collect::<Vec<_>>());
        assert!(d.rectangles(context()).iter().all(|r| r.rect.is_valid()));
    }
}

#[test]
fn unknown_fields_and_missing_anchor_styles_keep_editor_context() {
    let c = Catalog::new(
        json!({"pageTemplates":[{"id":"p","frames":[{"name":"a","verticalAlign":"midlde","quote~/":true}]}],
        "labelStyles":[{"id":"body","minScale":2}]})
        .into(),
    );
    let issues = c.validate_with(&[json!({"id":"map","anchors":[{"style":"Body"}]})], 96., 16.);
    assert_eq!(issues[0].path, "/pageTemplates/0/frames/0/quote~0~1");
    assert_eq!(issues[1].suggestion.as_deref(), Some("middle"));
    assert_eq!(issues[2].resource_id.as_deref(), Some("map"));
    assert_eq!(issues[2].suggestion.as_deref(), Some("body"));
    assert_eq!(c.label_styles()[0]["minScale"], 1.0);
}

#[test]
fn a_new_page_recovers_unclosed_scopes_without_borrowing_later_text() {
    use postext_engine::{BlockKind, Document};
    let text = "::::page{template=\"a\"}\n:::frame{slot=\"caption\"}\n🪶\n::::page{template=\"b\"}\nA.\n::::\n\nNext.";
    let d = Document::markdown(text);
    let parsed = d.parse(0).unwrap();
    let at = text.rfind("::::page").unwrap();
    assert_eq!(parsed.diagnostics.len(), 2);
    for (i, key) in [(3, "frame"), (4, "composedPage")] {
        assert_eq!(parsed.block(i).unwrap().kind, BlockKind::End(key.into()));
        assert_eq!(parsed.range(i).unwrap().bytes(), at..at);
    }
    assert_eq!(&*parsed.block(6).unwrap().text.value, "A.");
    assert_eq!(&text[parsed.range(7).unwrap().bytes()], "::::");
    assert_eq!(&*parsed.block(8).unwrap().text.value, "Next.");
}
