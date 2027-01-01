//! Frames of composed pages that cover each other or run past what holds
//! them, and decoration over their words. The fixture is the one of 1.x.
use postext_engine::{
    CONFIG_VERSION, Chapter, Engine, OpenOptions, Snapshot,
    quality::{FrameEdge, Overlap, OverlapChange, OverlapNotice},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const CONFIG: &str = include_str!("../../../../packages/postext/src/__tests__/composed/fixtures/overlap/config.json");
const PAGE: &str = include_str!("../../../../packages/postext/src/__tests__/composed/fixtures/overlap/overlap.md");

fn config() -> Value {
    let mut c: Value = serde_json::from_str(CONFIG).unwrap();
    c["bodyText"] = json!({"fontFamily":"EB Garamond"});
    c
}
fn frame<'a>(config: &'a mut Value, name: &str) -> &'a mut Value {
    let frames = config["pageTemplates"][0]["frames"].as_array_mut().unwrap();
    frames.iter_mut().find(|f| f["name"] == name).unwrap()
}
fn set(name: &str, key: &str, value: Value) -> Value {
    let mut c = config();
    frame(&mut c, name)[key] = value;
    c
}
fn mm(v: f64) -> Value {
    json!({"value":v,"unit":"mm"})
}
fn compose_with(config: Value, source: &str, contour: Value) -> Snapshot {
    let pictures = [("chart", 1200, 600), ("photo", 900, 600), ("cutout", 720, 720), ("footer", 720, 60)];
    let mut resources = vec![];
    for (id, w, h) in pictures {
        let mut r = json!({"id":id,"typeId":"pic","kind":"bitmap","caption":"",
            "bitmap":{"fileId":format!("{id}.png"),"format":"png","width":w,"height":h,"resolution":300}});
        if id == "cutout" && !contour.is_null() {
            r["contour"] = contour.clone();
        }
        resources.push(r);
    }
    let manifest = json!({"version":1,"id":"o","name":"Overlaps","locale":"en","configVersion":CONFIG_VERSION,
        "markdown":"o.md","config":config,"resources":resources});
    let doc = OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("o.md", "", source)], Default::default())
        .unwrap();
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FACE).unwrap();
    engine.compose(&doc).unwrap()
}
fn compose(config: Value, source: &str) -> Snapshot {
    compose_with(config, source, Value::Null)
}
fn check(config: Value) -> Vec<OverlapNotice> {
    compose(config, PAGE).overlap_notices()
}
fn pairs(all: &[OverlapNotice]) -> BTreeSet<String> {
    let name = |n: &OverlapNotice| match &n.overlap {
        Overlap::Covered { by, .. } => Some(format!("{}<{by}", n.frame.as_deref()?)),
        _ => None,
    };
    all.iter().filter_map(name).collect()
}
fn pair<'a>(all: &'a [OverlapNotice], under: &str, over: &str) -> Option<&'a OverlapNotice> {
    all.iter().find(|n| {
        n.frame.as_deref() == Some(under) && matches!(&n.overlap, Overlap::Covered { by, .. } if &**by == over)
    })
}
fn area(n: &OverlapNotice) -> f64 {
    match n.overlap {
        Overlap::Covered { area, .. } | Overlap::Decoration { area, .. } | Overlap::Elements { area, .. } => area,
        Overlap::Outside { .. } => panic!("no area"),
    }
}
fn outside<'a>(all: &'a [OverlapNotice], name: &str) -> Option<(&'a OverlapNotice, &'a FrameEdge, [Option<f64>; 4])> {
    all.iter().filter(|n| n.frame.as_deref() == Some(name)).find_map(|n| match &n.overlap {
        Overlap::Outside { past, sides, .. } => Some((n, past, *sides)),
        _ => None,
    })
}
/// The settings with a change applied as an editor would.
fn apply(config: &Value, change: &OverlapChange) -> Value {
    let mut out = config.clone();
    let mut put = |path: &str, value: Value| {
        let (object, key) = path.rsplit_once('/').unwrap();
        if out.pointer(object).is_none() {
            let (outer, name) = object.rsplit_once('/').unwrap();
            out.pointer_mut(outer).unwrap()[name] = json!({});
        }
        out.pointer_mut(object).unwrap()[key] = value;
    };
    match change {
        OverlapChange::Layer { path, value } => put(path, json!(value)),
        OverlapChange::Push { path } => put(path, json!("push")),
        OverlapChange::ContinueNextPage { path } => put(path, json!("next-page")),
        OverlapChange::MaxHeight { path, value } | OverlapChange::MinHeight { path, value, .. } => {
            put(path, mm(*value))
        }
        OverlapChange::Move { frame: name, dx, dy } => {
            let offset = &mut frame(&mut out, name)["placement"]["offset"];
            let at = |key: &str| offset[key]["value"].as_f64().unwrap_or(0.);
            let (x, y) = (at("x") + dx, at("y") + dy);
            *offset = json!({"x":mm(x),"y":mm(y)});
        }
    }
    out
}
fn kinds(n: &OverlapNotice) -> Vec<&'static str> {
    let name = |c: &OverlapChange| match c {
        OverlapChange::Layer { .. } => "layer",
        OverlapChange::Push { .. } => "exclude",
        OverlapChange::Move { .. } => "move",
        OverlapChange::MaxHeight { .. } => "maxHeight",
        OverlapChange::ContinueNextPage { .. } => "continueNextPage",
        OverlapChange::MinHeight { .. } => "minHeight",
    };
    n.changes.iter().map(name).collect()
}

#[test]
fn a_caption_and_a_tab_under_pictures() {
    let view = compose(config(), PAGE);
    let all = view.overlap_notices();
    assert_eq!(pairs(&all), BTreeSet::from(["card<cutout".into(), "figure<photo".into()]));
    let figure = pair(&all, "figure", "photo").unwrap();
    assert_eq!((figure.code(), &*figure.template, figure.fence, figure.page), ("frameCovered", "overlaps", 0, 0));
    assert_eq!(figure.path.as_deref(), Some("/pageTemplates/0/frames/0"));
    let Overlap::Covered { by_path, text, picture, .. } = &figure.overlap else { panic!() };
    assert_eq!(&**by_path, "/pageTemplates/0/frames/1");
    assert!(text.as_deref().unwrap().starts_with("Rainfall in the four seasons"));
    assert_eq!(picture.as_deref(), Some("chart"));
    assert!(area(figure) > 10.);
    assert!(PAGE[figure.source.unwrap().bytes()].contains("resource=\"chart\""));
    // The photo would go under the chart, a caption does not go round it,
    // and every way off the caption leads out of the figure.
    assert_eq!(figure.changes, []);
    // Up lies the caption of the figure, so the way out is to the right.
    let card = pair(&all, "card", "cutout").unwrap();
    let Some(OverlapChange::Move { frame, dx, dy }) = card.changes.last() else { panic!("{card:?}") };
    assert!(&**frame == "cutout" && *dx > 8.6 && *dy == 0., "{dx} {dy}");
}

#[test]
fn a_change_clears_its_notice_and_makes_no_other() {
    let all = check(config());
    let names = |all: &[OverlapNotice]| -> BTreeSet<String> {
        all.iter().filter(|n| n.code() == "frameOutsideArea").map(|n| n.frame.as_deref().unwrap().into()).collect()
    };
    let mut tried = 0;
    for n in &all {
        for c in &n.changes {
            let after = check(apply(&config(), c));
            assert!(pairs(&after).is_subset(&pairs(&all)), "{c:?}");
            if let Overlap::Covered { by, .. } = &n.overlap {
                assert!(pair(&after, n.frame.as_deref().unwrap(), by).is_none(), "{c:?}");
            }
            if matches!(c, OverlapChange::Move { .. }) {
                assert!(names(&after).is_subset(&names(&all)), "{c:?}");
                tried += 1;
            }
        }
    }
    assert!(tried >= 2);
}

/// A column of text, a note beside it and a photo over the head of both.
fn column() -> (Value, String) {
    let place = |x: f64| json!({"anchor":{"to":"container","edge":"top-left"},"offset":{"x":mm(x)}});
    let mut c = config();
    c["pageTemplates"][0]["frames"] = json!([
        {"name":"column","width":mm(40.),"height":mm(215.),"placement":place(0.)},
        {"name":"note","style":"sticky","width":mm(40.),"height":mm(40.),"placement":place(45.)},
        {"name":"photo","layer":2,"width":mm(30.),"placement":place(5.)}]);
    let text = "The mill keeps a record of each season. ".repeat(60);
    let note = "Ask at the mill for the record of the last ten years. ".repeat(8);
    let source = format!(
        "::::page{{template=\"overlaps\"}}\n:::frame{{slot=\"column\"}}\n{text}\n:::\n\n:::frame{{slot=\"note\"}}\n{note}\n:::\n\n::resource{{id=\"cutout\" slot=\"photo\"}}\n::::\n"
    );
    (c, source)
}

#[test]
fn a_move_goes_on_past_the_next_frame() {
    let (c, source) = column();
    let all = compose(c.clone(), &source).overlap_notices();
    let found = pair(&all, "column", "photo").unwrap();
    assert_eq!(kinds(found), ["layer", "exclude", "move"]);
    let change = found.changes.last().unwrap();
    let OverlapChange::Move { dx, dy, .. } = change else { panic!() };
    // Some 35 mm end on the words of the note.
    assert!((75. ..82.).contains(dx) && *dy == 0., "{dx} {dy}");
    let after = compose(apply(&c, change), &source).overlap_notices();
    assert!(pairs(&after).is_empty() && outside(&after, "photo").is_none());
    // With a note as wide as the page there is no way out.
    let mut wide = c.clone();
    frame(&mut wide, "note")["width"] = mm(115.);
    let all = compose(wide, &source).overlap_notices();
    assert_eq!(kinds(pair(&all, "column", "photo").unwrap()), ["layer", "exclude"]);
    // A frame that hangs from the other moves with it.
    let mut hung = c.clone();
    frame(&mut hung, "column")["placement"] =
        json!({"anchor":{"to":"#photo","edge":"top-left"},"offset":{"x":mm(-5.)}});
    let all = compose(hung, &source).overlap_notices();
    assert!(!kinds(pair(&all, "column", "photo").unwrap()).contains(&"move"));
    // The words go round a frame that pushes, and lie over one below them.
    for change in &found.changes[..2] {
        assert!(pair(&compose(apply(&c, change), &source).overlap_notices(), "column", "photo").is_none());
    }
}

#[test]
fn a_frame_covers_with_its_fill_and_its_words_only() {
    let mut c = config();
    c["pageTemplates"][0]["frames"].as_array_mut().unwrap().push(json!({
        "name":"veil","layer":3,"width":mm(60.),"height":mm(30.),"verticalAlign":"bottom",
        "placement":{"anchor":{"to":"#card","edge":"top-left"},"offset":{"y":mm(8.)}}}));
    let source =
        PAGE.trim_end().strip_suffix("::::").unwrap().to_owned() + "\n:::frame{slot=\"veil\"}\nWet\n:::\n::::\n";
    assert!(pair(&compose(c.clone(), &source).overlap_notices(), "card", "veil").is_none());
    frame(&mut c, "veil")["style"] = "sticky".into();
    let all = compose(c, &source).overlap_notices();
    let Overlap::Covered { text, .. } = &pair(&all, "card", "veil").unwrap().overlap else { panic!() };
    assert!(text.as_deref().unwrap().contains("river"), "{text:?}");
}

#[test]
fn a_picture_covers_where_it_is_opaque() {
    let traced = |spans: Value| {
        let rows = spans.as_array().unwrap().len() / 2;
        json!({"traced":{"fileId":"cutout.png","threshold":0.5,"rows":rows,"spans":spans}})
    };
    let look = |contour| compose_with(config(), PAGE, contour).overlap_notices();
    let whole = area(pair(&look(Value::Null), "card", "cutout").unwrap());
    // Only its corner above the card is there.
    assert!(pair(&look(traced(json!([0, 0.25, -1, -1, -1, -1, -1, -1]))), "card", "cutout").is_none());
    let corner = json!({"points":[{"x":0,"y":0},{"x":0.25,"y":0},{"x":0,"y":0.25}]});
    assert!(pair(&look(corner), "card", "cutout").is_none());
    let full = look(traced(json!([0, 1, 0, 1, 0, 1, 0, 1])));
    assert_eq!(area(pair(&full, "card", "cutout").unwrap()), whole);
    let half = look(traced(json!([0, 0.5, 0, 0.5, 0, 0.5, 0, 0.5])));
    let half = area(pair(&half, "card", "cutout").unwrap());
    assert!(half > 0. && half < whole);
}

#[test]
fn frame_height_suggestions_clear_the_edge_at_every_page_position() {
    let source =
        "::::page{template=\"overlaps\"}\n:::frame{slot=\"card\"}\nA\n:::\n:::frame{slot=\"note\"}\nB\n:::\n::::";
    // Both frames have a fill. The measured edge is the edge of the frame.
    for (edge, host, y, limit, need) in [
        ("top-right", 52., 8., 44., 64.),
        ("top-right", 30., 9., 21., 65.),
        ("top-right", 52., 8.001, 43., 65.),
        ("top-right", 52., 7.999, 44., 64.),
        ("right", 40., 0., 40., 56.),
        ("right", 40., 2., 36., 60.),
        ("right", 40., -2., 36., 60.),
        ("right", 40., -10., 20., 76.),
    ] {
        for top in [0., 12., 50., 93.25, 117., 135.5] {
            let mut c = config();
            c["pageTemplates"][0]["frames"] = json!([
                {"name":"card","style":"card","width":mm(110.),"minHeight":mm(host),
                 "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"y":mm(top)}}},
                {"name":"note","style":"sticky","width":mm(40.),"height":mm(56.),
                 "placement":{"anchor":{"to":"#card","edge":edge},"offset":{"x":mm(-4.),"y":mm(y)}}}
            ]);
            let notices = |c| compose(c, source).overlap_notices();
            let all = notices(c.clone());
            let (note, _, _) = outside(&all, "note").unwrap();
            let here = format!("{edge} at {top} mm, height {host} mm, offset {y} mm");
            let OverlapChange::MaxHeight { value, .. } = &note.changes[0] else { panic!("{here}") };
            assert_eq!(*value, limit, "{here}");
            let change = note.changes.iter().find(|v| matches!(v, OverlapChange::MinHeight { .. })).unwrap();
            let OverlapChange::MinHeight { value, .. } = change else { unreachable!() };
            assert_eq!(*value, need, "{here}");
            for proposal in [&note.changes[0], change] {
                let after = notices(apply(&c, proposal));
                assert!(outside(&after, "note").is_none(), "{here}, {proposal:?}");
            }
        }
    }
}

#[test]
fn frames_past_what_holds_them() {
    let all = check(config());
    let (note, edge, sides) = outside(&all, "note").unwrap();
    assert_eq!((note.code(), edge), ("frameOutsideArea", &FrameEdge::Frame("card".into())));
    assert!(sides[2].unwrap() > 10. && sides[0].or(sides[1]).or(sides[3]).is_none(), "{sides:?}");
    assert_eq!(kinds(note), ["maxHeight", "continueNextPage", "minHeight"]);
    let OverlapChange::MaxHeight { path, value } = &note.changes[0] else { panic!() };
    assert_eq!(path, "/pageTemplates/0/frames/4/maxHeight");
    assert!(outside(&check(set("note", "height", mm(*value))), "note").is_none());
    let OverlapChange::MinHeight { path, frame, .. } = &note.changes[2] else { panic!() };
    assert_eq!((path.as_str(), &**frame), ("/pageTemplates/0/frames/2/minHeight", "card"));
    assert!(outside(&check(apply(&config(), &note.changes[2])), "note").is_none());
    // Held by its foot, a smaller strap would not come in.
    let (strap, edge, sides) = outside(&all, "strap").unwrap();
    assert_eq!(edge, &FrameEdge::Trim);
    let up = -sides[2].unwrap();
    assert_eq!(strap.changes, [OverlapChange::Move { frame: "strap".into(), dx: 0., dy: up }]);
    for name in ["cutout", "photo", "card", "figure"] {
        assert!(outside(&all, name).is_none(), "{name}");
    }
    // A fill may reach the bleed and no more.
    let mut c = config();
    c["pageTemplates"][0]["frames"] = json!([{"name":"band","style":"sticky","width":mm(240.),"height":mm(30.),
        "placement":{"anchor":{"to":"page","edge":"top-left"},"offset":{"x":mm(-3.)}}}]);
    let source = "::::page{template=\"overlaps\"}\n:::frame{slot=\"band\"}\nBand\n:::\n::::\n";
    let all = compose(c, source).overlap_notices();
    let (_, edge, sides) = outside(&all, "band").unwrap();
    assert_eq!((edge, sides), (&FrameEdge::Bleed, [None, Some(37.), None, Some(3.)]));
}

#[test]
fn a_frame_can_allow_its_overlaps() {
    for name in ["photo", "figure"] {
        let all = check(set(name, "overlap", "allow".into()));
        assert_eq!(pairs(&all), BTreeSet::from(["card<cutout".into()]));
    }
    for name in ["note", "strap"] {
        assert!(outside(&check(set(name, "overlap", "allow".into())), name).is_none());
    }
}

#[test]
fn a_spread_is_read_as_one_sheet() {
    let place =
        |edge: &str, x: f64, y: f64| json!({"anchor":{"to":"container","edge":edge},"offset":{"x":mm(x),"y":mm(y)}});
    let mut c = config();
    c["pageTemplates"] = json!([{"id":"sheet","spread":true,"gutter":mm(10.),"frames":[
        {"name":"left","width":mm(120.),"placement":place("top-left", 0., 0.)},
        {"name":"right","width":mm(120.),"placement":place("top-right", 0., 0.)},
        {"name":"stamp","layer":2,"width":mm(30.),"placement":place("top-right", -20., 2.)}]}]);
    let words = "The right page holds the second half, past the mill and the bridge. ".repeat(6);
    let source = format!(
        "::::page{{template=\"sheet\" spread}}\n:::frame{{slot=\"left\"}}\nThe left page holds the first half.\n:::\n\n:::frame{{slot=\"right\"}}\n{words}\n:::\n\n::resource{{id=\"cutout\" slot=\"stamp\"}}\n::::\n"
    );
    let view = compose(c, &source);
    let all = view.overlap_notices();
    assert_eq!(pairs(&all), BTreeSet::from(["right<stamp".into()]));
    let page = view.page(all[0].page).unwrap();
    let held = page.composed.as_ref().unwrap().frame("right").unwrap();
    assert!(held.facing.is_none() && !held.fragments.is_empty());
}

fn labelled(text: usize, frame: Value, label: Value) -> Vec<OverlapNotice> {
    let pt = |v: f64| json!({"value":v,"unit":"pt"});
    let element = json!({"kind":"text","id":"running","content":"{attr.foot}","fontSize":pt(11.),"lineHeight":1,
        "align":"left","verticalAlign":"top","overflow":"wrap",
        "placement":{"anchor":{"to":"page","edge":"top-left"},"offset":{"x":pt(30.),"y":pt(368.)},"size":{"width":pt(240.)}}});
    let base = json!({"name":"story","flow":true,"width":pt(240.),
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":pt(30.),"y":pt(344.)}}});
    let frame = postext_engine::merge_config(&base, &frame);
    let element = postext_engine::merge_config(&element, &label);
    let config = json!({"locale":"en","page":{"sizePreset":"custom","width":pt(300.),"height":pt(400.)},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":pt(12.),"lineHeight":pt(18.)},
        "calloutStyles":[{"id":"card","backgroundEnabled":true,"background":{"hex":"#e6f3b4","model":"hex"},
            "border":{"enabled":false},"padding":{"top":mm(3.),"right":mm(3.),"bottom":mm(3.),"left":mm(3.)}}],
        "pageTemplates":[{"id":"sheet","area":"trim","header":false,"footer":false,"frames":[frame],
            "decoration":{"elements":[element]}}]});
    let words = ["The first line of the text.", "The second paragraph."][..text].join("\n\n");
    let source = format!("::::page{{template=\"sheet\" foot=\"Running label at the foot\"}}\n\n{words}\n\n::::\n");
    let all = compose(config, &source).overlap_notices();
    all.into_iter().filter(|n| n.code() == "decorationOverlap").collect()
}

#[test]
fn a_label_of_the_decoration_and_the_words_of_a_frame() {
    let none = || json!({});
    assert_eq!(labelled(1, none(), none()), []);
    let found = labelled(2, none(), none());
    assert_eq!(found.len(), 1, "{found:?}");
    let Overlap::Decoration { element, element_path, words, text, area } = &found[0].overlap else { panic!() };
    assert_eq!((&**element, element_path.as_str()), ("running", "/pageTemplates/0/decoration/elements/0"));
    assert_eq!(words, "Running label at the foot");
    assert!(text.as_deref().unwrap().contains("second paragraph") && *area >= 1.);
    assert_eq!(labelled(2, none(), json!({"over":true})).len(), 1);
    assert_eq!(labelled(2, none(), json!({"overlap":"check"})).len(), 1);
    assert_eq!(labelled(2, none(), json!({"overlap":"allow"})), []);
    assert_eq!(labelled(2, json!({"overlap":"allow"}), none()), []);
}

#[test]
fn a_label_of_the_decoration_under_the_fill_of_a_frame() {
    let card = json!({"style":"card","height":{"value":90,"unit":"pt"},
        "placement":{"offset":{"y":{"value":300,"unit":"pt"}}}});
    let found = labelled(1, card.clone(), json!({}));
    assert!(matches!(&found[..], [OverlapNotice { overlap: Overlap::Decoration { text: None, .. }, .. }]), "{found:?}");
    assert_eq!(labelled(1, card.clone(), json!({"over":true})), []);
    let below = postext_engine::merge_config(&card, &json!({"layer":-1}));
    assert_eq!(labelled(1, below, json!({})), []);
}

fn elements(words: usize, photo: Value, footer: Value) -> Vec<OverlapNotice> {
    let pt = |v: f64| json!({"value":v,"unit":"pt"});
    let size = |h: f64| json!({"width":pt(130.),"height":pt(h)});
    let at = |to: &str, edge: &str, x: f64, y: f64, h: f64| json!({"anchor":{"to":to,"edge":edge},"offset":{"x":pt(x),"y":pt(y)},"size":size(h)});
    let a = json!({"id":"photo","kind":"image","resourceId":"photo","placement":at("#story", "below", 0., 3., 44.)});
    let b =
        json!({"id":"footer","kind":"image","resourceId":"footer","placement":at("page", "top-left", 40., 108., 8.)});
    let elements = [postext_engine::merge_config(&a, &photo), postext_engine::merge_config(&b, &footer)];
    let config = json!({"locale":"en","page":{"dpi":72},"resourceTypes":config()["resourceTypes"],
        "bodyText":{"fontFamily":"EB Garamond","fontSize":pt(10.),"lineHeight":pt(12.),"paragraphSpacing":pt(0.)},
        "pageTemplates":[{"id":"sheet","area":"trim","header":false,"footer":false,
            "frames":[{"name":"story","width":pt(130.),
                "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":pt(40.),"y":pt(40.)}}}],
            "decoration":{"elements":elements}}]});
    let text = ["Sample", "Extra"][..words].join("\n\n");
    let source = format!("::::page{{template=\"sheet\"}}\n\n:::frame{{slot=\"story\"}}\n{text}\n:::\n\n::::\n");
    compose(config, &source).overlap_notices()
}

#[test]
fn elements_that_ask_to_be_kept_apart() {
    let avoid = || json!({"avoidOverlapWith":["footer"]});
    assert_eq!(elements(1, avoid(), json!({})), []);
    let found = elements(2, avoid(), json!({}));
    let [n] = &found[..] else { panic!("{found:?}") };
    let Overlap::Elements { element, other, direction, distance, distance_pt, area, .. } = &n.overlap else { panic!() };
    assert_eq!((n.code(), &**element, &**other, *direction), ("decorationPairOverlap", "photo", "footer", "up"));
    assert!(n.frame.is_none() && *area > 0. && *distance > 0. && *distance_pt > *distance);
    // The pair counts once, and only where one of them asks.
    assert_eq!(elements(2, avoid(), json!({"avoidOverlapWith":["photo"]})).len(), 1);
    assert_eq!(elements(2, json!({}), json!({})), []);
    assert_eq!(elements(2, avoid(), json!({"when":"footer"})), []);
    let below = json!({"placement":{"offset":{"y":{"value":40. + 24. + 3. + 44.,"unit":"pt"}}}});
    assert_eq!(elements(2, avoid(), below), []);
}

#[test]
fn the_seal_covers_the_justified_end_of_a_line_only_when_it_reaches_the_text() {
    // #2755. Its third line ends in "comes". The natural measure is just
    // under 56 mm, but its final advance fills the 60 mm column.
    let river = "The river comes down from the hills and turns past the old mill before it reaches the town.";
    let body = format!(
        "::::page{{template=p}}\nThe keeper went up with oil for the long winter night and characteristically \
         straightforward responsibilities came down before the first boats had left. {river} {river}\n\n\
         :::frame{{slot=seal}}\nN\n:::\n::::"
    );
    let edges = |n| json!({"top":mm(n),"right":mm(n),"bottom":mm(n),"left":mm(n)});
    for (offset, expected) in [(57., Some(10.2)), (54.5, Some(18.7)), (60., None)] {
        let c = json!({
            "page":{"sizePreset":"custom","width":mm(120.),"height":mm(120.),"margins":edges(12.)},
            "layout":{"layoutType":"single"},
            "calloutStyles":[{"id":"fill","backgroundEnabled":true}],
            "bodyText":{"textAlign":"justify","hyphenation":{"enabled":false},"firstLineIndent":mm(0.)},
            "pageTemplates":[{"id":"p","frames":[
                {"name":"b","flow":true,"width":mm(60.),"height":mm(60.)},
                {"name":"seal","layer":2,"style":"fill","width":mm(12.),"height":mm(3.4),
                 "padding":edges(0.),"placement":{"anchor":{"to":"container","edge":"top-left"},
                 "offset":{"x":mm(offset),"y":mm(8.9)}}}
            ]}]
        });
        let v = compose(c, &body);
        let lines = &v.page(0).unwrap().frame_content("b").unwrap()[0].lines;
        assert!(lines[2].text().ends_with("comes"));
        assert!(lines[2].advance_bounds().width > lines[2].bounds.width);
        let all = v.overlap_notices();
        assert_eq!(pair(&all, "b", "seal").map(area), expected, "{offset} mm");
        let tree = v.document_tree();
        let notice = tree["contentWarnings"].as_array().unwrap().iter().find(|w| w["kind"] == "frameCovered");
        assert_eq!(notice.and_then(|w| w["overlapMm2"].as_f64()), expected);
    }
}
