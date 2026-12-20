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

fn parse_pages(text: &str) -> (postext_engine::ParsedChapter, Vec<postext_engine::composed::PageSource>) {
    let source = postext_engine::Source::new(text);
    let parsed = postext_engine::Parser::new().read(3, &source, &Value::Null).unwrap();
    let pages = parsed.composed_pages(&source).unwrap();
    (parsed, pages)
}

#[test]
fn two_offset_systems_cover_spaced_and_trailing_values() {
    use postext_engine::{Offset, Parser, Source};
    let text = "---\r\ntitle: 世界\r\n---\r\n  ::::page {#myPage template=\"a\" spread=false proof title=\"🖐\"}\r\n# 🦆 {slot=\" first \"}\r\n::::";
    let (chapter, pages) = parse_pages(text);
    let p = &pages[0];
    assert_eq!(p.index, 0);
    assert!(!p.unclosed && !p.spread);
    assert_eq!(p.blocks, 0..3);
    for (name, expected) in [("id", "myPage"), ("title", "🖐"), ("proof", "proof"), ("template", "a")] {
        let r = p.fence.at(name);
        assert_eq!(r.chapter, 3);
        assert_eq!(&text[r.bytes()], expected);
        assert_eq!(Offset::len_of(&text[..r.end.utf8]), r.end);
    }
    let slot = &p.slots["first"];
    assert_eq!(slot.indices, [1]);
    assert!(slot.source.start.utf8 > chapter.range(1).unwrap().end.utf8);
    assert_eq!(&text[slot.source.bytes()], " first ");
    assert_eq!(Offset::len_of(&text[..slot.source.start.utf8]), slot.source.start);
    let source = Source::new(text);
    let raw = Parser::new().fragment(3, &source).unwrap();
    assert_eq!(raw.front.body, Offset::ZERO);
    let plain = raw.composed_pages(&source).unwrap();
    assert_eq!(plain[0].range, p.range);
    assert!(plain[0].blocks.start > p.blocks.start);
}

#[test]
fn first_heading_and_local_order_survive_chain_assignment() {
    let c = catalog(
        json!([{"id":"p","frames":[{"name":"first","next":"second","flow":true},{"name":"second"},{"name":"title","takes":"h1"}]}]),
    );
    let text =
        "::::page{template=p}\n:::frame{slot=second}\nB\n:::\n# Title\n\nA\n\n:::frame{slot=first}\nNext\n:::\n::::";
    let (chapter, pages) = parse_pages(text);
    let p = &pages[0];
    assert_eq!(p.taken("h1"), [4]);
    assert_eq!(p.taken("h2"), &[] as &[usize]);
    assert_eq!(c.check_slots(&pages).unwrap(), []);
    let plan = c.plan(&chapter, p).unwrap().unwrap();
    assert_eq!(plan.template.chain("first"), [0, 1]);
    assert_eq!(plan.stories[0].head, "first");
    assert_eq!(plan.stories[0].indices, [5, 7, 2]);
    assert_eq!(plan.stories[0].cap_heading, Some(4));
    assert_eq!(plan.stories[1].indices, [4]);
    assert!(plan.loose.is_empty());
}

#[test]
fn diagnosed_names_own_distinct_scoped_blocks_and_source_ranges() {
    use postext_engine::composed::{NameError, SlotProblem};
    let config = json!({"frameLooks":[{"id":"Panel"}],"pageTemplates":[
        {"id":"p","groups":[{"name":"all","modules":true}]},
        {"id":"i","role":"module","frames":[{"name":"body","flow":true},{"name":"side","optional":true}]}
    ]});
    let c = Catalog::new(config.into());
    let text = "::::page{template=p}\n:::module{template=i name=x}\nOne.\n:::\n:::module{template=i name=x}\n:::module{template=i}\n:::frame{slot=side look=Pane}\nTwo.\n:::\n:::\n:::\n::::";
    let (chapter, pages) = parse_pages(text);
    let p = &pages[0];
    assert_eq!(p.nested.len(), 1);
    assert_eq!(p.slots["i[2].side"].indices, [7]);
    let warnings = c.check_slots(&pages).unwrap();
    assert!(matches!(warnings[0].problem, SlotProblem::ModuleNameRejected { reason: NameError::Taken, .. }));
    assert_eq!(&text[warnings[0].range.bytes()], "x");
    assert!(matches!(warnings[1].problem, SlotProblem::ModuleNested { .. }));
    let looks = c.check_looks(&pages);
    assert_eq!(&text[looks[0].range.bytes()], "Pane");
    assert!(
        matches!(&looks[0].problem,SlotProblem::LookUnknown{suggestion:Some(s),frame,..} if s=="Panel" && frame=="i[2].side")
    );
    let plan = c.plan(&chapter, p).unwrap().unwrap();
    assert_eq!(plan.stories[0].head, "x.body");
    assert_eq!(plan.stories[1].head, "i[2].side");
}

#[test]
fn nested_cells_retarget_only_local_anchors_and_fall_back_after_max() {
    let c = catalog(json!([{"id":"p","frames":[
        {"name":"q","next":"answer","growWith":["answer"]},
        {"name":"answer","placement":{"anchor":{"to":"#q"}}},
        {"name":"left","flow":true,"placement":{"anchor":{"to":"#q"}}}],
        "groups":[{"kind":"grid","name":"cards","columns":2,"repeat":{"frames":["q","answer"],"max":1}}]}]));
    let text = "::::page{template=p}\n:::frame{slot=q}\nQ.\n:::frame{slot=answer}\nA.\n:::\nEnd.\n:::\n:::frame{slot=q}\nNext.\n:::\n::::";
    let (chapter, pages) = parse_pages(text);
    let p = &pages[0];
    assert!(matches!(c.plan_with_limit(&chapter, p, 1), Err(Error::Limit("page grid expansion"))));
    let plan = c.plan(&chapter, p).unwrap().unwrap();
    let placed = &plan.template;
    assert_eq!(placed.frame("q[1]").unwrap()["next"], "answer[1]");
    assert_eq!(placed.frame("q[1]").unwrap()["growWith"][0], "answer[1]");
    assert_eq!(placed.frame("answer[1]").unwrap()["placement"]["anchor"]["to"], "#q[1]");
    assert_eq!(placed.frame("left").unwrap()["placement"]["anchor"]["to"], "#cards");
    assert_eq!(plan.stories[0].indices, [2, 6, 4]);
    assert_eq!(plan.stories[1].indices, [9]);
    assert_eq!(c.check_slots(&pages).unwrap()[0].kind(), "repeatOverflow");
    assert!(c.resolve("p", Side::Base).unwrap().frame("q").is_some());
}

#[test]
fn only_later_receiving_frames_are_reserved() {
    let c = catalog(json!([
        {"id":"p","frames":[{"name":"a","flow":true},{"name":"b"}]},
        {"id":"sender","frames":[{"name":"a","flow":true,"overflow":{"continueIn":"page:{attr.destination}#b"}}]}
    ]));
    let text = "::::page{template=p id=target}\nBefore.\n::::\n::::page{template=sender destination=target}\nStory.\n::::\n::::page{template=p id=target}\nAfter.\n::::";
    let (_, pages) = parse_pages(text);
    let w = c.check_slots(&pages).unwrap();
    assert_eq!(w.len(), 1);
    assert_eq!((w[0].index, w[0].kind()), (0, "slotEmpty"));
    assert_eq!(pages[1].jump("page:{attr.destination}#b"), Some(("target".into(), Some("b".into()))));
    assert_eq!(pages[1].jump("page:{attr.missing}#b"), None);
    assert_eq!(pages[1].jump("template:p"), None);
}

#[test]
fn unresolved_cycles_remain_declared_but_never_place_content() {
    let c = catalog(json!([{"id":"p","extends":"q"},{"id":"q","extends":"p"}]));
    let (chapter, pages) = parse_pages("::::page{template=p}\nOne.\n::::\n::::page{template=missing}\nTwo.\n::::");
    let w = c.check_slots(&pages).unwrap();
    assert_eq!(w.len(), 1);
    assert_eq!((w[0].index, w[0].kind()), (1, "templateUnknown"));
    for p in &pages {
        assert!(c.plan(&chapter, p).unwrap().is_none())
    }
}

#[test]
fn ordered_jumps_are_consumed_once_even_when_a_later_target_has_the_same_name() {
    let c = catalog(json!([
        {"id":"to","frames":[{"name":"a"},{"name":"b"}]},
        {"id":"from","frames":[{"name":"a","flow":true,"overflow":{"continueIn":"page:there#b"}}]}
    ]));
    let input = "::::page{template=from}\nFirst.\n::::\n::::page{template=from}\nSecond.\n::::\n::::page{template=to id=there}\n::::\n::::page{template=to id=there}\n::::";
    let (parsed, pages) = parse_pages(input);
    let source = postext_engine::Source::new(input);
    let mut iter = parsed.page_sources(&source);
    assert_eq!(iter.next().unwrap().unwrap(), pages[0]);
    assert!(iter.map(Result::unwrap).eq(pages.iter().skip(1).cloned()));
    let issues = c.check_slots(&pages).unwrap();
    assert_eq!(issues.len(), 2);
    assert!(issues.iter().all(|d| d.index == 3 && d.kind() == "slotEmpty"));
    let (_, pages) = parse_pages(&input.replacen("template=to", "template=missing", 1));
    let issues = c.check_slots(&pages).unwrap();
    assert_eq!(issues.iter().map(|d| d.kind()).collect::<Vec<_>>(), ["templateUnknown", "slotEmpty", "slotEmpty"]);
}

#[test]
fn empty_repetitions_preserve_ordinals_and_do_not_consume_physical_space() {
    let drafts = "::::page{template=p}\n:::frame{slot=photo}\nTree.\n:::\n:::frame{slot=caption}\n\n:::\n:::frame{slot=photo}\nBay.\n:::\n::::";
    let (chapter, pages) = parse_pages(drafts);
    assert_eq!(pages[0].pieces.len(), 3);
    for (styled, connected, visible) in [(false, false, false), (true, false, true), (true, true, false)] {
        let c = catalog(json!([{"id":"p","frames":[
            {"name":"photo","next":connected.then_some("caption")},
            {"name":"caption","style":styled.then_some("card")}
        ],"groups":[{"kind":"grid","name":"cards","columns":2,"repeat":{"frames":["photo","caption"]}}]}]));
        let plan = c.plan(&chapter, &pages[0]).unwrap().unwrap();
        let other = c.for_page(&pages[0], Side::Recto).unwrap().unwrap();
        for design in [&plan.template, &other] {
            assert_eq!(design.frame("photo[2]").is_some(), visible);
            assert_eq!(design.frame("caption[2]").is_some(), visible);
            assert!(design.frame("photo[1]").is_some());
            assert!(design.frame("caption[3]").is_some());
        }
        let empty = plan.stories.iter().find(|s| s.head == "caption[2]");
        assert_eq!(empty.is_some(), visible);
        if let Some(story) = empty {
            assert!(story.indices.is_empty());
            assert_eq!(story.fence, pages[0].pieces[1].fence);
        }
    }
    let limited = catalog(json!([{"id":"p","frames":[{"name":"photo"},{"name":"caption"}],
        "groups":[{"kind":"grid","name":"cards","columns":2,"repeat":{"frames":["photo","caption"],"max":2}}]}]));
    let plan = limited.plan(&chapter, &pages[0]).unwrap().unwrap();
    assert!(plan.template.frame("photo[3]").is_none());
    assert!(limited.check_slots(&pages).unwrap().iter().any(|w| w.kind() == "repeatOverflow"));
}
