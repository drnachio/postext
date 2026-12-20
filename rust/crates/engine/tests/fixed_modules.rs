//! Public sheet geometry and Unicode source locations for reusable modules.
use postext_engine::{Chapter, ContinuationPolicy, Document, Edit, Engine, Rect, Session, Snapshot, merge_config};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const LEAD: &str = "The valley follows the river to the sea.";
fn px(v: i32) -> Value {
    json!({"unit":"px","value":v})
}

fn module(id: &str, options: Value) -> Value {
    merge_config(&json!({"id":id,"role":"module","frames":[{"name":"body"}]}), &options)
}

fn source(items: &[(&str, &str)]) -> String {
    let mut text = "::::page{template=p}\n".to_owned();
    for (i, (id, words)) in items.iter().enumerate() {
        text.push_str(&format!(
            ":::module{{template=\"{id}\" tab=\"Tree 🌲 {i}\"}}\n:::frame{{slot=body}}\n{words}\n:::\n:::\n\n"
        ));
    }
    text.push_str("::::");
    text
}

fn session(text: &str, track: Value, nested: Vec<Value>, defs: Vec<Value>) -> Session {
    configured(text, track, nested, defs, ContinuationPolicy::Publication)
}
fn configured(text: &str, track: Value, nested: Vec<Value>, defs: Vec<Value>, policy: ContinuationPolicy) -> Session {
    let mut e = Engine::new();
    e.set_continuation_policy(policy);
    e.register_font("EB Garamond", FACE).unwrap();
    let mut groups = vec![merge_config(
        &json!({"name":"track","modules":true,"gap":px(18),
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(72),"y":px(88)},
         "size":{"width":px(683),"height":px(935)}}}),
        &track,
    )];
    groups.extend(nested);
    let mut templates = vec![json!({"id":"p","area":"trim","groups":groups})];
    templates.extend(defs);
    let config = json!({
        "page":{"width":px(1200),"height":px(1440)},"header":{"elements":[]},"footer":{"elements":[]},
        "layout":{"layoutType":"single"},
        "bodyText":{"textAlign":"left","fontFamily":"EB Garamond","fontSize":px(26),"lineHeight":px(32),
            "firstLineIndent":px(0),"hyphenation":{"enabled":false}},
        "pageTemplates":templates
    });
    e.session(Document::book("Atlas", "en", vec![Chapter::new("x.md", "", text)], config).unwrap()).unwrap()
}
fn bounds(doc: &Snapshot, instance: &str) -> Rect {
    doc.page(0).unwrap().composed.as_ref().unwrap().module(instance).unwrap().rect.unwrap()
}

#[test]
fn an_edit_moves_the_next_instance_and_remaps_its_utf16_attribute() {
    let make = |text: &str| {
        session(text, json!({"placement":{"size":{"width":px(235)}}}), vec![], vec![module("a", json!({}))])
    };
    let input = source(&[("a", LEAD), ("a", "Birch.")]);
    let mut work = make(&input);
    let before = work.compose().unwrap();
    let first = bounds(&before, "a[1]");
    let next = bounds(&before, "a[2]");
    assert_eq!((first.x, first.y, first.width), (72., 88., 235.));
    assert!(first.height > 32.);
    assert_eq!(next.y, first.bottom() + 18.);
    let at = input.find(LEAD).unwrap();
    let update = work.edit(Edit::new(&before, 0, at..at + LEAD.len(), "Ash.")).unwrap();
    let after = &update.snapshot;
    assert_eq!(bounds(after, "a[2]").y, 138.);
    assert_eq!(bounds(&before, "a[2]"), next);
    let edited = input.replace(LEAD, "Ash.");
    assert!(after.pages().eq(make(&edited).compose().unwrap().pages()));
    for (view, text) in [(&before, &input), (after, &edited)] {
        let sheet = view.page(0).unwrap().composed.as_ref().unwrap();
        let card = sheet.module("a[2]").unwrap();
        assert_eq!(card.attrs["tab"], "Tree 🌲 1");
        assert!(!card.attrs.contains_key("template"));
        assert_eq!(sheet.frame("a[2].body").unwrap().rect, card.rect.unwrap());
        let src = view.module_source(0, "a[2]").unwrap();
        assert!(text[src.start.utf8..src.end.utf8].starts_with(":::module"));
        let attr = view.module_attribute(0, "a[2]", "tab").unwrap();
        assert_eq!(&text[attr.start.utf8..attr.end.utf8], "Tree 🌲 1");
        assert_eq!(attr.start.utf16, text[..attr.start.utf8].encode_utf16().count());
        assert_eq!(attr.end.utf16 - attr.start.utf16, 9);
        assert!(view.module_attribute(0, "a[2]", "missing").is_none());
    }
}

#[test]
fn nested_runs_return_to_the_outer_cursor() {
    let text = source(&[("a", "Fir."), ("b", LEAD), ("b", "Pine."), ("c", "Ash."), ("b", LEAD), ("a", "Birch.")]);
    let groups = vec![
        json!({"name":"band","within":"track","kind":"row","templates":["a"],"modules":true,"gap":px(11)}),
        json!({"name":"col","within":"band","kind":"stack","templates":["b"],"modules":true,"gap":px(7)}),
    ];
    let mut work = session(&text, json!({}), groups, ["a", "b", "c"].map(|id| module(id, json!({}))).into());
    let doc = work.compose().unwrap();
    let a = bounds(&doc, "a[1]");
    let b = bounds(&doc, "b[1]");
    let low = bounds(&doc, "b[2]");
    assert_eq!((a.x, b.x, a.width, b.width), (72., 419., 336., 336.));
    assert_eq!(a.y, b.y);
    assert_eq!(low.y, b.bottom() + 7.);
    assert_eq!(a.bottom(), low.bottom());
    assert_eq!(bounds(&doc, "c[1]").y, low.bottom() + 18.);
    assert_eq!(bounds(&doc, "a[2]").x, b.x);
    assert_eq!(bounds(&doc, "b[3]").x, a.x);
    let sheet = doc.page(0).unwrap().composed.as_ref().unwrap();
    assert_eq!(sheet.frame("a[1].body").unwrap().rect, a);
}

#[test]
fn weighted_rows_use_each_declared_width_exactly_once() {
    let text = source(&[("a", "Apple."), ("b", "Orange.")]);
    for (wa, wb, ga, gb, sa, sb, weight) in
        [(225, 105, 2., 1., 0., 0., 2. / 3.), (535, 308, 0., 0., 1., 0.25, 535. / 612.), (440, 225, 0., 0., 0., 0., 0.)]
    {
        let def = |id, width, grow, shrink| module(id, json!({"width":px(width),"grow":grow,"shrink":shrink}));
        let mut work = session(&text, json!({"kind":"row"}), vec![], vec![def("a", wa, ga, sa), def("b", wb, gb, sb)]);
        let doc = work.compose().unwrap();
        let a = bounds(&doc, "a[1]");
        let b = bounds(&doc, "b[1]");
        assert!((a.width - (wa as f64 + (665 - wa - wb) as f64 * weight)).abs() < 1e-8);
        assert!((b.x - a.right() - 18.).abs() < 1e-8);
        assert!((b.right() - 755.).abs() < 1e-8);
    }
}

#[test]
fn an_unplaced_row_shares_its_source_until_the_turn_that_places_it() {
    let items = vec![("a", "One."); 32];
    let input = source(&items);
    let make = |policy| {
        configured(
            &input,
            json!({
                "placement":{"size":{"width":px(410),"height":px(21)}},
                "overflow":{"continueIn":"next-page"}
            }),
            vec![],
            vec![module("a", json!({}))],
            policy,
        )
    };
    let limited = make(ContinuationPolicy::Publication).compose().unwrap();
    assert_eq!(limited.page_count(), 17);
    let end = limited.page(16).unwrap().composed.as_ref().unwrap();
    assert_eq!(end.pending_module_count(), 0);
    assert_eq!(end.placed_modules().len(), 16);
    assert_eq!(end.frames.len(), 16);
    assert_eq!(end.overflowing_frames().map(|f| f.name.as_ref()).collect::<Vec<_>>(), ["a[17].body", "a[32].body"]);
    let findings = limited.diagnostics();
    assert_eq!(findings.len(), 18);
    for (i, d) in findings.iter().enumerate() {
        let page = i.min(16);
        let key = format!("a[{}].body", if i == 17 { 32 } else { i + 1 });
        assert_eq!(d.page, Some(page));
        assert_eq!(d.code, if i < 16 { "frame-overflow" } else { "frameContinuationLimit" });
        assert_eq!(d.source, limited.frame_source(page, &key));
        assert_eq!(&input[d.source.unwrap().bytes()], "One.");
    }
    let v = make(ContinuationPolicy::UntilPageLimit).compose().unwrap();
    assert_eq!(v.page_count(), items.len());
    let last = "a[32]";
    let pending = v.page(0).unwrap().composed.as_ref().unwrap().module(last).unwrap();
    assert!(pending.rect.is_none());
    let src = v.module_attribute(0, last, "tab").unwrap();
    assert_eq!(&input[src.start.utf8..src.end.utf8], "Tree 🌲 31");
    for (k, page) in v.pages().enumerate() {
        let sheet = page.composed.as_ref().unwrap();
        assert_eq!(sheet.continuation, k);
        assert_eq!(sheet.modules().count(), items.len() - k);
        assert_eq!(sheet.pending_module_count(), items.len() - k - 1);
        assert_eq!(sheet.placed_modules().len(), 1);
        assert!(std::ptr::eq(sheet.modules().next().unwrap(), &sheet.placed_modules()[0]));
        assert_eq!(sheet.frames.len(), 1);
        assert_eq!(sheet.frames[0].name.as_ref(), format!("a[{}].body", k + 1));
        assert_eq!(sheet.modules().next().unwrap().rect, Some(Rect::new(72., 88., 410., 21.)));
        assert_eq!(v.module_attribute(k, last, "tab"), Some(src));
        if k > 0 {
            assert!(sheet.module("a[1]").is_none());
        }
        if k + 1 < items.len() {
            assert!(std::ptr::eq(sheet.module(last).unwrap(), pending));
        } else {
            assert!(sheet.module(last).unwrap().rect.is_some());
        }
    }
}

#[test]
fn a_grid_row_moves_whole_and_retains_its_index_on_a_continuation() {
    let items = [("a", "Ash."), ("a", LEAD), ("a", "Fir."), ("a", "Reeds."), ("a", LEAD), ("a", "Maple.")];
    let text = source(&items);
    let mut work = session(
        &text,
        json!({
            "kind":"grid","columns":2,"columnGap":px(14),"rowGap":px(27),
            "placement":{"size":{"width":px(550),"height":px(130)}},
            "overflow":{"continueIn":"next-page"}
        }),
        vec![],
        vec![module("a", json!({}))],
    );
    let doc = work.compose().unwrap();
    assert_eq!(doc.page_count(), 2);
    let first = doc.page(0).unwrap().composed.as_ref().unwrap();
    let next = doc.page(1).unwrap().composed.as_ref().unwrap();
    assert_eq!(first.frames.len(), 4);
    assert_eq!(next.frames.len(), 2);
    assert!(first.module("a[5]").unwrap().rect.is_none());
    assert_eq!(next.frame("a[5].body").unwrap().id.as_ref(), "cp0:a[5].body~1");
    assert_eq!(next.module("a[5]").unwrap().rect.unwrap().y, 88.);
    assert_eq!(next.module("a[6]").unwrap().rect.unwrap().x, 354.);
    assert_eq!(doc.module_source(0, "a[5]"), doc.module_source(1, "a[5]"));
}
