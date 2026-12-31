//! What a story finds in the frame where it goes on: the room of a vertical
//! frame for what stands upright, the mark of its page, the lines of a title,
//! and what is done with text that fits nowhere. Also edits of the text before
//! what stands upright.
use postext_engine::{CONFIG_VERSION, Chapter, Document, Edit, Engine, OpenOptions};
use serde_json::{Value, json};

const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/");
const LONG: &str = "Hills and runs for many miles through a dry valley before it meets the sea at a wide mouth where \
    boats wait for the evening tide the river rises in the hills.";
const LINE: f64 = 40.;

fn px(n: f64) -> Value {
    json!({"value":n,"unit":"px"})
}
/// A frame at `y`, `width` wide and `height` deep, with more settings.
fn slot(name: &str, y: f64, (width, height): (f64, f64), more: Value) -> Value {
    let place = json!({"anchor":{"to":"trim","edge":"top-left"},"offset":{"x":px(50.),"y":px(y)}});
    let mut frame = json!({"name":name,"placement":place,"width":px(width),"height":px(height)});
    frame.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    frame
}
/// A story in the frame `a` of a page, and a page `late` that can take the
/// rest. A body can begin with a line of attributes.
fn text(body: &str) -> String {
    let (attrs, body) = body.split_once('\n').filter(|(line, _)| line.starts_with("title=")).unwrap_or(("", body));
    format!(
        "::::page{{template=p}}\n:::frame{{slot=a {attrs}}}\n{body}\n:::\n::::\n\nBetween.\n\n\
         ::::page{{template=q id=late}}\n::::\n"
    )
}
fn compose(source: &str, first: Value, last: Value) -> Value {
    set("horizontal-tb", source, first, last)
}
/// The same on pages whose text goes in the direction of `mode`.
fn set(mode: &str, source: &str, first: Value, last: Value) -> Value {
    let (engine, document) = book(mode, source, first, last);
    engine.compose(&document).unwrap().document_tree()
}
fn book(mode: &str, source: &str, first: Value, last: Value) -> (Engine, Document) {
    let mut engine = Engine::new();
    for (family, file) in [("EB Garamond", "EBGaramond-400.ttf"), ("Open Sans", "OpenSans-400.ttf")] {
        engine.register_font(family, std::fs::read(format!("{FONTS}{file}")).unwrap()).unwrap();
    }
    let edge = || json!({"top":px(10.),"bottom":px(10.),"left":px(10.),"right":px(10.)});
    let body = || json!({"fontSize":px(32.),"lineHeight":px(LINE)});
    let config = json!({
        "page":{"sizePreset":"custom","width":px(1200.),"height":px(1700.),"dpi":96},
        "pageTemplates":[{"id":"p","frames":first},{"id":"q","frames":last}],"layout":{"layoutType":"single","writingMode":mode},
        "calloutStyles":[{"id":"plain","padding":edge(),"body":body()},
            {"id":"open","padding":edge(),"body":body(),"keepTogether":false},
            {"id":"again","padding":edge(),"body":body(),"title":"Speech","repeatTitle":true,
             "titleStyle":{"fontFamily":"EB Garamond","fontWeight":400,"fontSize":px(32.),"lineHeight":px(LINE)}},
            {"id":"marked","padding":edge(),"body":body(),"title":"Speech","repeatTitle":true,
             "continuesMarkerEnabled":true}],
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32.),"lineHeight":px(LINE),
        "hyphenation":{"enabled":false},"firstLineIndent":px(0.),"textAlign":"left"}
    });
    let art = json!({"fileId":"1.svg","width":2000,"height":2000,"viewBox":"0 0 2000 2000"});
    let cells = json!([[{"text":"One"},{"text":"Two"}],[{"text":"Three"},{"text":"Four"}]]);
    let rows = json!([[{"content":"One"},{"content":"Two"}],[{"content":"Three words of it"},{"content":"Four"}]]);
    let manifest = json!({"id":"upright","name":"Upright","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "config":config,"chapters":[{"file":"one.md","title":"One"}],
        "resources":[{"id":"art","kind":"svg","typeId":"figure","altText":"Art","svg":art},
            {"id":"grid","kind":"table","typeId":"table","table":{"headerRows":1,"rows":cells}},
            {"id":"table","kind":"table","typeId":"table","table":{"model":{"rows":rows}}}]});
    let files =
        [("1.svg".into(), b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 2000 2000'/>".to_vec().into())];
    let chapters = vec![Chapter::new("one.md", "One", source)];
    let document = OpenOptions::default().from_parts(manifest, chapters, files.into_iter().collect()).unwrap();
    (engine, document)
}
fn frame<'a>(tree: &'a Value, page: usize, name: &str) -> &'a Value {
    let frames = tree["pages"][page]["composed"]["frames"].as_array().unwrap();
    frames.iter().find(|f| f["name"] == name).unwrap()
}
fn held<'a>(tree: &'a Value, page: usize, name: &str) -> Vec<&'a Value> {
    let ids = frame(tree, page, name)["blockIds"].as_array().unwrap();
    let blocks = tree["pages"][page]["floats"].as_array();
    ids.iter().map(|id| blocks.unwrap().iter().find(|b| b["id"] == *id).unwrap()).collect()
}
/// The lines that the box of a frame prints: its title and its marks.
fn printed(tree: &Value, page: usize, name: &str) -> Vec<String> {
    let blocks = held(tree, page, name);
    let Some(own) = blocks.first() else { return vec![] };
    let words = own["designOverlay"]["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "text");
    let lines = words.flat_map(|b| b["lines"].as_array().unwrap());
    lines.map(|l| l["text"].as_str().unwrap().trim().to_string()).collect()
}
fn number(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
/// How far the first picture or table of a vertical frame goes across its
/// lines, which the tree tells as a height.
fn across(tree: &Value, page: usize, name: &str) -> f64 {
    let blocks = held(tree, page, name);
    let piece = blocks.iter().find(|b| b["type"] == "resource").unwrap_or_else(|| panic!("page {page} {blocks:?}"));
    number(&piece["bbox"]["height"])
}

#[test]
fn what_stands_upright_takes_the_room_of_the_frame_that_receives_it() {
    let down = json!({"writingMode":"vertical-rl","style":"again"});
    let deep = (400., 900.);
    for (kind, body) in [("art", ""), ("grid", "End.")] {
        let body = format!("::resource{{id=\"{kind}\"}}\n\n{body}");
        let last = |more: Value| json!([slot("z", 50., (500., 1500.), more)]);
        // The story begins in the vertical frame, with nothing before it.
        let alone = compose(&text(&body), json!([slot("a", 50., deep, down.clone())]), last(json!({})));
        let whole = across(&alone, 0, "a");
        assert!(whole > LINE, "{kind} {whole}");
        for (way, page) in [("page:late", 2), ("page:late#z", 2), ("template:q", 1)] {
            for (mark, less) in [(None, 0.), (Some("From before"), LINE)] {
                // A horizontal frame with words, or too low for anything.
                for (before, height) in [("Words.\n\n:::columnbreak\n\n", 300.), ("", 10.)] {
                    let sent = json!({"style":"again","overflow":{"continueIn":way,"fromMark":mark}});
                    let first = json!([slot("a", 50., (500., height), sent)]);
                    let tree =
                        compose(&text(&format!("{before}{body}")), first, json!([slot("z", 50., deep, down.clone())]));
                    let less = if before.is_empty() { 0. } else { less };
                    let got = across(&tree, page, "z");
                    assert!((got - (whole - less)).abs() < 0.01, "{kind} {way} {mark:?} {height}: {got} {whole}");
                }
            }
        }
    }
}

#[test]
fn a_box_is_not_squeezed_in_a_vertical_frame() {
    let down = |more: Value| {
        let mut all = json!({"writingMode":"vertical-rl"});
        all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        all
    };
    let last = || json!([slot("z", 50., (400., 900.), down(json!({})))]);
    for words in 1..10 {
        let before = vec!["Word."; words].join("\n\n");
        let body = format!("{before}\n\n:::callout{{type=\"plain\"}}\n::resource{{id=\"grid\"}}\n:::\n\nEnd.");
        // The box goes on to the next frame, or has at least a line here.
        for (more, page, name) in [(json!({"overflow":{"continueIn":"page:late"}}), 2, "z"), (json!({}), 0, "a")] {
            let tree = compose(&text(&body), json!([slot("a", 50., (400., 900.), down(more))]), last());
            let here = held(&tree, 0, "a").iter().any(|b| b["type"] == "resource");
            let (page, name) = if here { (0, "a") } else { (page, name) };
            assert!(across(&tree, page, name) >= LINE - 0.01, "{words} {page}");
        }
    }
}

#[test]
fn the_mark_of_the_sender_stands_in_the_first_frame_that_takes_something() {
    let late = |height: f64| {
        json!([slot("z", 50., (500., height), json!({"next":"y"})), slot("y", 700., (500., 700.), json!({}))])
    };
    let sent = json!({"overflow":{"continueIn":"page:late","fromMark":"From {page}"}});
    let body = "Words.\n\n:::columnbreak\n\n::resource{id=\"art\"}";
    // The number is the label of the page, and the sender is not on the page
    // before this one.
    for (before, mark) in [("", "From 1"), (":::numbering{format=\"lower-roman\"}\n\n", "From i")] {
        for (height, name) in [(100., "y"), (640., "z")] {
            let source = format!("{before}{}", text(body));
            let tree = compose(&source, json!([slot("a", 50., (500., 300.), sent.clone())]), late(height));
            assert_eq!(printed(&tree, 2, name), [mark], "{height}");
            assert!(held(&tree, 2, name).iter().any(|b| b["type"] == "resource"));
        }
    }
}

#[test]
fn the_title_of_a_linked_frame_is_set_again_when_its_text_gets_smaller() {
    let title = "A title of several words that needs more than one line in this frame";
    let body = |n: usize| format!("title=\"{title}\"\n{}", LONG.repeat(n));
    let look = json!({"style":"again"});
    let one = json!([slot("a", 50., (500., 400.), look.clone())]);
    let alone = compose(&text(&body(3)), one, json!([]));
    let mut first = look;
    first["next"] = json!("b");
    let pair = json!([slot("a", 50., (500., 400.), first), slot("b", 700., (500., 200.), json!({}))]);
    let linked = compose(&text(&body(5)), pair, json!([]));
    let scale = |tree: &Value| number(&frame(tree, 0, "a")["scale"]);
    assert_eq!((scale(&alone), scale(&linked)), (0.9, 0.9));
    assert_eq!(printed(&linked, 0, "a"), printed(&alone, 0, "a"));
}

#[test]
fn a_column_break_ends_a_frame_whose_text_goes_past_its_foot() {
    // The title and the mark leave no line on the next page.
    let first = json!({"style":"again","overflow":{"continueIn":"next-page","fromMark":"From {page}"}});
    let body = format!("{LONG}\n\n:::columnbreak\n\nSecond words.");
    let tree = compose(&text(&body), json!([slot("a", 50., (500., 120.), first)]), json!([]));
    let pages = tree["pages"].as_array().unwrap();
    let ends: Vec<_> = (0..pages.len())
        .filter(|&page| pages[page]["composed"]["frames"][0]["name"] == "a")
        .map(|page| {
            let words = held(&tree, page, "a").iter().any(|b| b["lines"][0]["text"] == "Second words.");
            (number(&frame(&tree, page, "a")["overflowPx"]) > 0., words)
        })
        .collect();
    let (last, before) = ends.split_last().unwrap();
    assert!(last.1 && before.iter().any(|end| end.0), "{ends:?}");
    assert!(before.iter().all(|end| !end.1), "{ends:?}");
}

#[test]
fn room_at_the_head_of_a_frame_stays_over_a_box_without_text() {
    let empty = ":::callout{type=\"plain\"}\n\n:::";
    let top = |body: &str, height: Value| {
        let mut one = slot("a", 50., (500., 300.), json!({}));
        one["height"] = height;
        let tree = compose(&text(body), json!([one]), json!([]));
        let own = frame(&tree, 0, "a")["rect"]["height"].clone();
        (number(&held(&tree, 0, "a")[1]["bbox"]["y"]), number(&own))
    };
    for room in ["* * *", ":::space{lines=1}"] {
        for (height, more) in [(px(300.), 0.), (json!("auto"), LINE)] {
            let (alone, under) = (top(empty, height.clone()), top(&format!("{room}\n\n{empty}"), height.clone()));
            assert!((under.0 - alone.0 - LINE).abs() < 0.01 && (under.1 - alone.1 - more).abs() < 0.01, "{room}");
            // Under text or over it, it is dropped as at the head of any frame.
            let words = |before: &str| top(&format!("{before}{empty}\n\nWords."), height.clone()).0;
            assert_eq!(words(&format!("{room}\n\n")), words(""), "{room}");
        }
    }
}

fn vertical(more: Value) -> Value {
    let mut all = json!({"writingMode":"vertical-rl"});
    all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    all
}
fn spills(tree: &Value) -> f64 {
    let frames = tree["pages"].as_array().unwrap().iter().filter_map(|p| p["composed"]["frames"].as_array());
    frames.flatten().map(|f| number(&f["overflowPx"])).sum()
}

#[test]
fn an_object_in_a_box_has_the_depth_that_it_has_lying() {
    let boxed = ":::callout{type=\"plain\"}\n::resource{id=\"grid\"}\n:::";
    for columns in [1., 2., 3.] {
        let more = json!({"columns":columns,"columnGap":px(20.)});
        let lying = compose(&text(boxed), json!([slot("a", 50., (900., 900.), more.clone())]), json!([]));
        let lying = across(&lying, 0, "a");
        // The words around the box take nothing from it.
        for words in [0, 2, 5] {
            let body = format!("{}{boxed}\n\nEnd.", "Word.\n\n".repeat(words));
            let deep = (1100., 900.);
            let here = || json!([slot("a", 50., deep, vertical(more.clone()))]);
            let sent = |to: &str| {
                let mut first = vertical(json!({"overflow":{"continueIn":to}}));
                first.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
                json!([slot("a", 50., (90., 900.), first)])
            };
            let late = || json!([slot("z", 50., deep, vertical(more.clone()))]);
            let got = across(&compose(&text(&body), here(), json!([])), 0, "a");
            assert!((got - lying).abs() < 0.01, "{columns} {words}: {got} {lying}");
            let tree = compose(&text(&body), sent("page:late"), late());
            let got = across(&tree, 2, "z");
            assert!((got - lying).abs() < 0.01, "late {columns} {words}: {got} {lying}");
        }
    }
    let pair = json!([
        slot("a", 50., (90., 900.), vertical(json!({"next":"b"}))),
        slot("b", 150., (900., 900.), vertical(json!({})))
    ]);
    let lying = compose(&text(boxed), json!([slot("a", 50., (900., 900.), json!({}))]), json!([]));
    let linked = compose(&text(&format!("Word.\n\n{boxed}\n\nEnd.")), pair, json!([]));
    assert!((across(&linked, 0, "b") - across(&lying, 0, "a")).abs() < 0.01);
}

#[test]
fn an_object_in_a_box_is_no_deeper_than_an_empty_frame() {
    let boxed = ":::callout{type=\"plain\"}\n::resource{id=\"art\"}\n:::";
    let tree = compose(&text(boxed), json!([slot("a", 50., (400., 900.), vertical(json!({})))]), json!([]));
    assert!((across(&tree, 0, "a") - 380.).abs() < 0.01 && spills(&tree) == 0.);
}

#[test]
fn a_box_too_deep_for_a_frame_goes_on_to_a_deeper_one() {
    let boxed = ":::callout{type=\"plain\"}\n::resource{id=\"art\"}\n:::";
    for (way, page) in [("page:late", 2), ("template:q", 1)] {
        for (deep, late, own) in [(300., 1000., false), (300., 200., true), (300., 300., true)] {
            let first = vertical(json!({"overflow":{"continueIn":way}}));
            let first = json!([slot("a", 50., (deep, 900.), first)]);
            let tree = compose(&text(boxed), first, json!([slot("z", 50., (late, 900.), vertical(json!({})))]));
            let (page, name, room) = if own { (0, "a", deep) } else { (page, "z", late) };
            let got = across(&tree, page, name);
            assert!(got <= room - 20. + 0.01 && got > room - 200. && spills(&tree) == 0., "{way} {late}: {got}");
        }
    }
}

#[test]
fn an_object_has_the_room_of_its_own_column() {
    let more = vertical(json!({"columns":2,"columnGap":px(20.),"fit":{"shrinkText":false}}));
    let one = || json!([slot("a", 50., (400., 900.), more.clone())]);
    let art = "::resource{id=\"art\"}";
    // The first has the frame less the gap under it, as in 1.x.
    let tree = compose(&text(&format!("{art}\n\nWord.")), one(), json!([]));
    assert!((across(&tree, 0, "a") - (400. - LINE)).abs() < 0.01);
    // 1.x makes the second one 1 px wide.
    let tree = compose(&text(&format!("{art}\n\n{LONG}\n\n{art}\n\nEnd.")), one(), json!([]));
    let blocks = held(&tree, 0, "a");
    let deep: Vec<_> =
        blocks.iter().filter(|b| b["type"] == "resource").map(|b| number(&b["bbox"]["height"])).collect();
    assert!(deep.len() == 2 && deep[1] >= LINE && spills(&tree) == 0., "{deep:?} {}", spills(&tree));
}

#[test]
fn an_object_in_a_group_of_columns_leaves_the_gap_under_it() {
    let body = format!(":::columns{{count=2}}\n::resource{{id=\"art\"}}\n\n{LONG}\n:::");
    let tree = compose(&text(&body), json!([slot("a", 50., (400., 900.), vertical(json!({})))]), json!([]));
    assert!((across(&tree, 0, "a") - (400. - LINE)).abs() < 0.01 && spills(&tree) == 0.);
}

#[test]
fn a_title_goes_across_the_columns_of_its_frame() {
    let body = "title=\"Several words of a title\"\nWords.";
    for mode in ["horizontal-tb", "vertical-rl"] {
        let more = json!({"style":"again","writingMode":mode,"columns":3,"columnGap":px(20.)});
        let tree = compose(&text(body), json!([slot("a", 50., (600., 600.), more)]), json!([]));
        assert_eq!(printed(&tree, 0, "a"), ["Several words of a title"], "{mode}");
        // A consumer selects the title across all three columns, with 10 px
        // of padding on either side of the frame.
        let title = held(&tree, 0, "a")[0]["designOverlay"]["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["attr"] == "title")
            .unwrap();
        let width = number(&title["bbox"]["width"]);
        assert!((width - 580.).abs() < 0.01, "{mode}: {width}");
    }
}

#[test]
fn an_automatic_frame_of_a_received_chain_takes_the_height_of_its_text() {
    let sent = json!([slot("a", 50., (700., 20.), json!({"overflow":{"continueIn":"page:late"}}))]);
    let mut middle = slot("y", 300., (700., 0.), json!({"next":"x"}));
    middle["height"] = json!("auto");
    let last =
        json!([slot("z", 50., (400., 80.), json!({"next":"y"})), middle, slot("x", 1200., (700., 300.), json!({}))]);
    let body = format!("Words.\n\n:::columnbreak\n\n{LONG}\n\n::resource{{id=\"grid\"}}");
    let tree = compose(&text(&body), sent, last);
    let blocks = held(&tree, 2, "y");
    let foot = blocks[1..].iter().map(|b| number(&b["bbox"]["y"]) + number(&b["bbox"]["height"])).fold(0., f64::max);
    let own = &frame(&tree, 2, "y")["rect"];
    assert!((number(&own["y"]) + number(&own["height"]) - foot).abs() < 0.01, "{own} {foot}");
    assert!(blocks.iter().any(|b| b["type"] == "resource") && spills(&tree) == 0.);
    assert_eq!(held(&tree, 2, "x").len(), 0);
}

#[test]
fn a_turned_frame_is_as_high_as_its_lines_need() {
    let mut one = slot("a", 50., (200., 0.), vertical(json!({})));
    one["height"] = json!("auto");
    let tree = compose(&text(LONG), json!([one]), json!([]));
    let rect = &frame(&tree, 0, "a")["rect"];
    // Five lines go into its width, and the tree tells its height as a width.
    let lines = held(&tree, 0, "a").iter().map(|b| b["lines"].as_array().unwrap().len()).max();
    assert!(lines == Some(5) && number(&rect["width"]) < 700. && spills(&tree) == 0., "{lines:?} {rect}");
}

#[test]
fn the_automatic_height_of_a_turned_frame_follows_its_winning_text_scale() {
    // At 37 px across, a 40 px line cannot fit at full size, however
    // tall its frame. At 92.5% it needs only the length of the words.
    for (width, cap, body, scale, height) in [
        (37., Value::Null, "First words.", 0.925, 129.02),
        (37., px(500.), "First words.", 0.925, 129.02),
        (37., px(100.), "First words.", 0.7, 97.92),
        (75., Value::Null, "First words.\n\nSecond.", 0.925, 129.02),
        (32., Value::Null, "A.", 0.8, 32.),
    ] {
        let one = auto("a", 20., width, json!({"maxHeight":cap,"fit":{"minScale":0.6}}));
        let tree = compose(&text(body), json!([one]), json!([]));
        let own = frame(&tree, 0, "a");
        assert!((number(&own["scale"]) - scale).abs() < 1e-8, "{own}");
        assert!((number(&own["rect"]["width"]) - height).abs() < 1., "{own}");
        assert_eq!(spills(&tree), 0.);
    }
}

#[test]
fn the_turn_keeps_the_declared_minimum_under_the_height_of_the_story() {
    let one = auto("a", 20., 35., json!({"minHeight":px(210.),"columns":2,"columnGap":px(20.),"fit":{"minScale":0.6}}));
    let tree = compose(&text("First words."), json!([one]), json!([]));
    let own = frame(&tree, 0, "a");
    assert!((number(&own["rect"]["width"]) - 261.6).abs() < 1., "{own}");
    assert!((number(&own["declaredRect"]["width"]) - 210.).abs() < 0.01, "{own}");
    let drawn = &own["declaredRect"];
    let actual = &own["rect"];
    // Both heights start at the same edge of the template and turn
    // around their own centers when written to the exchange tree.
    let inset = (number(&actual["width"]) - 210.) / 2.;
    assert!((number(&drawn["x"]) - number(&actual["x"]) - inset).abs() < 0.01, "{own}");
    assert!((number(&drawn["y"]) - number(&actual["y"]) + inset).abs() < 0.01, "{own}");
}

#[test]
fn a_turned_frame_that_sends_every_word_keeps_its_width_on_the_page() {
    for (page, writing) in [("horizontal-tb", "vertical-rl"), ("vertical-rl", "horizontal-tb")] {
        let one = slot(
            "a",
            20.,
            (35., 0.),
            json!({"height":"auto","writingMode":writing,"maxHeight":px(380.),
            "fit":{"minScale":0.6,"preferContinue":false},"overflow":{"continueIn":"next-page","fromMark":"From {page}","mark":"To {page}"}}),
        );
        let tree = set(page, &text("Word.\n\nSecond.\n\nThird."), json!([one]), json!([]));
        let own = frame(&tree, 0, "a");
        assert_eq!(own["collapsed"], true, "{own}");
        assert!(own["continuesTo"].is_string());
        assert_eq!(number(&own["rect"]["width"]), 0., "{own}");
        assert!((number(&own["rect"]["height"]) - 35.).abs() < 0.01, "{own}");
        let last = frame(&tree, 1, "a");
        assert_eq!(number(&last["scale"]), 0.6, "{last}");
        assert!((number(&last["overflowPx"]) - 37.).abs() < 0.01, "{last}");
    }
}

#[test]
fn the_title_must_fit_the_shorter_lines_of_a_shrunken_turned_frame() {
    let one = auto("a", 20., 180., json!({"style":"again","fit":{"minScale":0.6}}));
    let tree =
        compose(&text("title=\"Several words of a long title\"\nWord.\n\nSecond.\n\nThird."), json!([one]), json!([]));
    let own = frame(&tree, 0, "a");
    assert!(number(&own["scale"]) < 1., "{own}");
    let title = held(&tree, 0, "a")[0]["designOverlay"]["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["attr"] == "title")
        .unwrap();
    let width = number(&title["bbox"]["width"]);
    for line in title["lines"].as_array().unwrap() {
        assert!(number(&line["width"]) <= width + 0.01, "{width} {line}");
    }
}

#[test]
fn the_automatic_height_of_a_shrunken_frame_includes_both_columns() {
    let one = auto("a", 20., 35., json!({"columns":2,"columnGap":px(20.),"fit":{"minScale":0.6}}));
    let tree = compose(&text("First words.\n\n:::columnbreak\n\nSecond."), json!([one]), json!([]));
    let own = frame(&tree, 0, "a");
    assert!((number(&own["scale"]) - 0.875).abs() < 1e-8, "{own}");
    assert!((number(&own["rect"]["width"]) - 261.6).abs() < 1., "{own}");
    assert_eq!(spills(&tree), 0.);
    let blocks = held(&tree, 0, "a");
    let printed: Vec<_> = blocks.iter().filter_map(|b| b["lines"][0]["text"].as_str()).collect();
    assert_eq!(printed, ["First words.", "Second."]);
}

#[test]
fn editing_a_reduced_automatic_frame_moves_its_dependant_in_both_page_directions() {
    let source = text("First words.").replacen("\n::::\n", "\n\n:::frame{slot=b}\nAfter.\n:::\n::::\n", 1);
    let at = source.find("First words").unwrap();
    let short = source.replacen("First words", "A", 1);
    for (page, direction) in [("horizontal-tb", "vertical-rl"), ("vertical-rl", "horizontal-tb")] {
        let one = auto("a", 20., 37., json!({"writingMode":direction,"fit":{"minScale":0.6}}));
        let next = slot(
            "b",
            0.,
            (188., 110.),
            json!({
                "placement":{"anchor":{"to":"#a","edge":"below"},"offset":{"x":px(0.),"y":px(8.)}}
            }),
        );
        let frames = json!([one, next]);
        let (engine, document) = book(page, &source, frames.clone(), json!([]));
        let mut session = engine.session(document).unwrap();
        let original = session.compose().unwrap();
        let updated = session.edit(Edit::new(&original, 0, at..at + 11, "A")).unwrap().snapshot;
        let tree = original.document_tree();
        let edited = updated.document_tree();
        let fresh = set(page, &short, frames, json!([]));
        assert!(edited == fresh, "{page}");
        let delta = |name, field: &str| {
            number(&frame(&tree, 0, name)["rect"][field]) - number(&frame(&edited, 0, name)["rect"][field])
        };
        let shift = delta("a", "width");
        assert!((shift - 97.).abs() < 1., "{page} {shift}");
        assert!((delta("b", "y") - shift).abs() < 1e-8, "{page}");
        let restored = session.edit(Edit::new(&updated, 0, at..at + 1, "First words")).unwrap().snapshot;
        assert!(restored.document_tree() == tree, "{page}");
    }
}

#[test]
fn the_last_frame_of_a_received_chain_divides_a_box_that_goes_on() {
    let sent = json!([slot("a", 50., (500., 20.), json!({"overflow":{"continueIn":"page:late"}}))]);
    let last = json!([slot("z", 50., (500., 60.), json!({"next":"y"})), slot("y", 300., (500., 400.), json!({}))]);
    let body = format!(":::callout{{type=\"open\"}}\n{}\n:::", LONG.repeat(6));
    let tree = compose(&text(&body), sent, last);
    assert!(held(&tree, 2, "y").iter().any(|b| b["type"] == "paragraph"));
    assert!(tree["pages"].as_array().unwrap().len() > 3 && spills(&tree) == 0.);
}

fn auto(name: &str, y: f64, width: f64, more: Value) -> Value {
    let mut frame = slot(name, y, (width, 0.), vertical(more));
    frame["height"] = json!("auto");
    frame
}
/// The frames of a tree that hold something: the page, the name, the scale,
/// and the number of pictures and tables.
fn filled(tree: &Value) -> Vec<(usize, String, f64, usize)> {
    let mut out = vec![];
    for (page, p) in tree["pages"].as_array().unwrap().iter().enumerate() {
        for f in p["composed"]["frames"].as_array().into_iter().flatten() {
            let name = f["name"].as_str().unwrap();
            let blocks = held(tree, page, name);
            if blocks.len() > 1 {
                let objects = blocks.iter().filter(|b| b["type"] == "resource").count();
                out.push((page, name.to_string(), number(&f["scale"]), objects));
            }
        }
    }
    out
}

#[test]
fn an_automatic_frame_that_receives_a_story_sends_on_what_does_not_fit() {
    let boxed = ":::callout{type=\"plain\"}\n::resource{id=\"table\"}\n:::\n\n";
    let sent = |to: &str| json!([slot("a", 50., (500., 10.), json!({"overflow":{"continueIn":to}}))]);
    for (to, page) in [("page:late", 2), ("template:q", 1)] {
        // Two of the three boxes are deeper than the frame.
        let last = json!([auto("z", 50., 300., json!({"overflow":{"continueIn":"next-page"}}))]);
        let tree = compose(&text(&boxed.repeat(3)), sent(to), last);
        let each: Vec<_> = (page..page + 3).map(|page| (page, "z".to_string(), 1., 1)).collect();
        assert_eq!(filled(&tree), each, "{to}");
        assert_eq!(spills(&tree), 0.);
        // One that can still grow does not set its text smaller.
        let tree = compose(&text(&format!("{LONG}\n\n{boxed}")), sent(to), json!([auto("z", 50., 500., json!({}))]));
        assert_eq!((filled(&tree), spills(&tree)), (vec![(page, "z".into(), 1., 1)], 0.));
    }
}

#[test]
fn an_automatic_frame_looks_for_its_height_on_every_added_page() {
    let one = json!([auto("a", 50., 300., json!({"overflow":{"continueIn":"next-page"}}))]);
    let boxed = ":::callout{type=\"plain\"}\n::resource{id=\"table\"}\n:::\n\n";
    let tree = compose(&text(&format!("{LONG}\n\n{}", boxed.repeat(2))), one, json!([]));
    let frames = filled(&tree);
    let own: Vec<_> = frames.iter().map(|f| number(&frame(&tree, f.0, "a")["rect"]["width"])).collect();
    assert!(own.len() == 3 && own[1] > own[2] && own[2] >= 2. * LINE, "{frames:?} {own:?}");
    assert!(frames.iter().all(|f| f.2 == 1.) && spills(&tree) == 0.);
}

#[test]
fn a_box_with_only_an_object_gives_an_automatic_frame_a_real_height() {
    let boxed = ":::callout{type=\"plain\"}\n::resource{id=\"table\"}\n:::";
    let sent = json!({"overflow":{"continueIn":"page:late"}});
    let taker = || auto("z", 50., 300., json!({}));
    let first = compose(&text(boxed), json!([auto("a", 50., 300., json!({}))]), json!([]));
    let away = compose(&text(boxed), json!([auto("a", 50., 300., sent.clone())]), json!([taker()]));
    let late = compose(&text(boxed), json!([slot("a", 50., (500., 10.), sent)]), json!([taker()]));
    let pair = json!([slot("a", 50., (500., 10.), json!({"next":"b"})), auto("b", 300., 300., json!({}))]);
    let linked = compose(&text(boxed), pair, json!([]));
    for (tree, page, name) in [(&first, 0, "a"), (&away, 0, "a"), (&late, 2, "z"), (&linked, 0, "b")] {
        let own = frame(tree, page, name)["rect"].clone();
        let table = held(tree, page, name).iter().find(|b| b["type"] == "resource").unwrap()["bbox"].clone();
        assert!(number(&table["height"]) >= 2. * LINE, "{page} {name} {table}");
        assert!(number(&own["width"]) >= 2. * LINE && spills(tree) == 0., "{page} {name} {own}");
    }
}

#[test]
fn a_vertical_frame_that_takes_nothing_sends_a_story_to_a_deeper_one() {
    let low = slot("a", 50., (500., 10.), json!({"overflow":{"continueIn":"page:late"}}));
    let first = json!([low, slot("w", 100., (700., 900.), vertical(json!({"flow":true})))]);
    let body = format!(":::callout{{type=\"plain\"}}\n{LONG}\n:::");
    // `z` is too narrow for the box. Its own template has no deeper frame.
    for (to, deep) in [("template:p", true), ("next-page", false)] {
        let z = slot("z", 50., (60., 900.), vertical(json!({"overflow":{"continueIn":to}})));
        let tree = compose(&text(&body), first.clone(), json!([z]));
        assert_eq!(spills(&tree) == 0., deep, "{to}");
        let (page, name) = if deep { (3, "w") } else { (2, "z") };
        assert!(filled(&tree).iter().any(|f| (f.0, f.1.as_str()) == (page, name)), "{to} {:?}", filled(&tree));
    }
}

#[test]
fn an_object_in_a_box_has_at_least_a_line_and_several_share_the_last_frame() {
    let art = "::resource{id=\"art\"}\n\n";
    let one = |deep: f64| json!([slot("a", 50., (deep, 900.), vertical(json!({"fit":{"shrinkText":false}})))]);
    let sizes = |deep: f64, n: usize| {
        let body = format!(":::callout{{type=\"plain\"}}\n{}:::", art.repeat(n));
        let tree = compose(&text(&body), one(deep), json!([]));
        let blocks = held(&tree, 0, "a");
        let deep = blocks.iter().filter(|b| b["type"] == "resource").map(|b| number(&b["bbox"]["height"]));
        (deep.collect::<Vec<_>>(), spills(&tree))
    };
    // The edges of the box take 20 px of the 45.
    assert_eq!(sizes(45., 1).0, [LINE]);
    let (two, over) = sizes(400., 2);
    assert!(two.len() == 2 && two[0] >= 400. / 3. && (two[0] - two[1]).abs() < 0.01 && over == 0., "{two:?} {over}");
    // Four of them would be too small, so each has what one alone has.
    let (four, over) = sizes(400., 4);
    assert!(four.iter().all(|deep| (deep - 380.).abs() < 0.01) && over > 0., "{four:?} {over}");
}

#[test]
fn the_rest_of_a_cut_paragraph_stands_in_the_mode_of_the_next_frame() {
    let body = format!(":::callout{{type=\"open\"}}\n{}\n\nWords.\n:::", LONG.repeat(2));
    for (from, to) in [
        ("vertical-lr", "vertical-rl"),
        ("vertical-rl", "vertical-lr"),
        ("vertical-rl", "horizontal-tb"),
        ("horizontal-tb", "vertical-rl"),
    ] {
        for way in ["next", "page:late"] {
            let mut more = json!({"writingMode":from});
            more[if way == "next" { "next" } else { "overflow" }] =
                if way == "next" { json!("z") } else { json!({"continueIn":way}) };
            let size = if from == "horizontal-tb" { (700., 150.) } else { (150., 700.) };
            let (a, z) = (slot("a", 50., size, more), slot("z", 800., (700., 700.), json!({"writingMode":to})));
            let tree = if way == "next" {
                compose(&text(&body), json!([a, z]), json!([]))
            } else {
                compose(&text(&body), json!([a]), json!([z]))
            };
            let blocks = held(&tree, if way == "next" { 0 } else { 2 }, "z");
            let parts: Vec<_> = blocks.iter().filter(|b| b["type"] == "paragraph").collect();
            assert!(parts.len() == 2 && spills(&tree) == 0., "{from} {to} {way}");
            // The box of the rest is as deep as its lines, and the next
            // paragraph stands after it.
            let lines = parts[0]["lines"].as_array().unwrap().len() as f64;
            let (first, next) = (&parts[0]["bbox"], &parts[1]["bbox"]);
            assert_eq!(number(&first["height"]), lines * LINE, "{from} {to} {way} {first}");
            assert!(number(&next["y"]) >= number(&first["y"]) + lines * LINE - 0.01, "{from} {to} {way}");
        }
    }
}

#[test]
fn linked_frames_with_a_mark_hold_one_object_each_when_two_do_not_fit() {
    let look = |more: Value| {
        let mut all = vertical(json!({"style":"marked"}));
        all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        all
    };
    let pair = json!([
        slot("a", 50., (700., 700.), look(json!({"next":"b"}))),
        slot("b", 800., (500., 400.), look(json!({"overflow":{"continueIn":"next-page"}})))
    ]);
    // As in 1.x, the story begins on the page after its own.
    let tree = compose(&text(&"::resource{id=\"table\"}\n\n".repeat(2)), pair, json!([]));
    assert_eq!(filled(&tree), [(1, "a".into(), 1., 1), (1, "b".into(), 1., 1)]);
    assert_eq!(spills(&tree), 0.);
    // The mark of the first frame has its room beside the table.
    let [a, b] = ["a", "b"].map(|name| across(&tree, 1, name));
    assert!(a > 10. * LINE && a + 2. * LINE < 680. && b > 6. * LINE, "{a} {b}");
}

#[test]
fn a_group_with_only_an_object_gives_an_automatic_frame_a_real_height() {
    let table = "::resource{id=\"table\"}";
    let group = format!(":::columns{{count=2}}\n{table}\n:::");
    let sizes = |tree: &Value, page: usize, name: &str| {
        let blocks = held(tree, page, name);
        let tables = blocks.iter().filter(|b| b["type"] == "resource").map(|b| &b["bbox"]);
        tables.map(|own| [number(&own["width"]), number(&own["height"])]).collect::<Vec<_>>()
    };
    for style in ["plain", "again"] {
        for (body, columns) in [(group.as_str(), 1), (table, 2)] {
            let one = json!([auto("a", 50., 300., json!({"style":style,"columns":columns}))]);
            let tree = compose(&text(body), one, json!([]));
            let sizes = sizes(&tree, 0, "a");
            assert!(sizes[0].iter().all(|side| *side > 5. * LINE) && spills(&tree) == 0., "{style} {sizes:?}");
        }
    }
    // One too low goes on to a deeper frame with what follows it. A group that
    // ends the story stays, with several objects too.
    let first = json!([slot("a", 50., (60., 300.), vertical(json!({"overflow":{"continueIn":"page:late"}})))]);
    let go = |body: &str| compose(&text(body), first.clone(), json!([auto("z", 50., 300., json!({}))]));
    let tree = go(&format!("{group}\n\n{LONG}"));
    assert!(sizes(&tree, 2, "z")[0][1] > 5. * LINE && spills(&tree) == 0.);
    let tree = go(&format!(":::columns{{count=2}}\n{table}\n\n{table}\n:::"));
    assert!(sizes(&tree, 0, "a").len() == 2 && sizes(&tree, 0, "a").iter().all(|own| own[0] > 2. * LINE));
}

#[test]
fn the_columns_of_an_automatic_vertical_frame_keep_their_gap() {
    let one = json!([auto("a", 50., 300., json!({"columns":3,"columnGap":px(20.)}))]);
    let tree = compose(&text("Words of a line."), one, json!([]));
    let blocks = held(&tree, 0, "a");
    let lines = blocks[1..].iter().flat_map(|b| b["lines"].as_array().unwrap());
    let mut heads: Vec<_> = lines.map(|l| number(&l["bbox"]["x"])).collect();
    heads.dedup();
    // The gaps are longer than the frame, whose columns are 1 px long, as in 1.x.
    assert_eq!(heads.len(), 3);
    assert!(heads.windows(2).all(|two| (two[1] - two[0] - 21.).abs() < 0.01), "{heads:?}");
}

#[test]
fn an_automatic_frame_that_takes_nothing_did_not_grow() {
    let boxed = format!(":::callout{{type=\"plain\"}}\n{}\n:::", LONG.repeat(5));
    let mut second = slot("b", 760., (300., 0.), json!({"overflow":{"continueIn":"template:q"}}));
    second["height"] = json!("auto");
    let pair = json!([slot("a", 20., (200., 500.), vertical(json!({"next":"b"}))), second]);
    let mut last = slot("z", 50., (700., 0.), json!({}));
    last["height"] = json!("auto");
    let tree = compose(&text(&boxed), pair, json!([last]));
    let own = frame(&tree, 0, "b");
    assert_eq!((number(&own["rect"]["height"]), &own["blockIds"]), (0., &json!([])));
    let log = tree["pages"][0]["composed"]["log"].as_array().cloned().unwrap_or_default();
    assert!(log.iter().all(|l| l["frame"] != "b" || l["kind"] != "grew"), "{log:?}");
}

#[test]
fn an_edit_of_the_text_before_an_object_gives_it_the_size_of_a_new_composition() {
    let table = "::resource{id=\"table\"}";
    let fixed = px(900.);
    for (mode, columns, height, last) in [
        // The room of what stands in columns follows from the text before it.
        ("horizontal-tb", 2, &fixed, table),
        ("vertical-rl", 2, &fixed, table),
        ("vertical-rl", 2, &json!("auto"), table),
        // So does that of what stands in a frame that grows with its text.
        ("vertical-rl", 1, &json!("auto"), table),
        ("vertical-rl", 1, &json!("auto"), "::resource{id=\"art\"}"),
    ] {
        let more = vertical(json!({"columns":columns,"columnGap":px(20.)}));
        let mut one = slot("a", 50., (900., 900.), more);
        one["height"] = height.clone();
        let long = text(&format!("{}{last}", format!("{LONG}\n\n").repeat(2)));
        let short = long.replacen(&LONG[20..120], "", 1);
        let end = 20 + long.find(LONG).unwrap();
        let sizes = [(&long, end..end + 100, "", &short), (&short, end..end, &LONG[20..120], &long)].map(
            |(from, range, put, to)| {
                let (engine, document) = book(mode, from, json!([one]), json!([]));
                let mut session = engine.session(document).unwrap();
                let view = session.compose().unwrap();
                let edited = session.edit(Edit::new(&view, 0, range, put)).unwrap().snapshot.document_tree();
                let fresh = set(mode, to, json!([one]), json!([]));
                let [got, own] = [&edited, &fresh].map(|tree| across(tree, 0, "a"));
                assert!(edited == fresh, "{mode} {columns} {height} {last}: {got} {own}");
                own
            },
        );
        assert!(sizes[0] >= sizes[1] + LINE - 0.01, "{mode} {columns} {height} {last}: {sizes:?}");
    }
}

#[test]
fn an_automatic_frame_low_on_a_vertical_page_gives_an_object_the_room_under_it() {
    let art = "::resource{id=\"art\"}";
    let group = format!(":::columns{{count=2}}\n{art}\n\nWord.\n:::");
    let sent = |to: &str| json!({"overflow":{"continueIn":to}});
    for (y, object) in [(300., art), (700., art), (700., &group)] {
        let body = text(&format!("Words of a line.\n\n{object}"));
        let one = |name: &str, more: Value| json!([auto(name, y, 900., more)]);
        let pair = json!([slot("a", 50., (500., 10.), json!({"next":"b"})), auto("b", y, 900., json!({}))]);
        let low = json!([slot("a", 50., (500., 10.), sent("page:late"))]);
        let sizes = [
            (set("vertical-rl", &body, one("a", json!({})), json!([])), 0, "a"),
            (set("vertical-rl", &body, one("a", sent("next-page")), json!([])), 0, "a"),
            (set("vertical-rl", &body, low, one("z", json!({}))), 2, "z"),
            (set("vertical-rl", &body, pair, json!([])), 0, "b"),
        ]
        .map(|(tree, page, name)| {
            assert_eq!(spills(&tree), 0., "{y} {object} {name}");
            // Its box ends where the frame does, at the foot of the page area.
            let own = &frame(&tree, page, name)["rect"];
            let blocks = held(&tree, page, name);
            let picture = &blocks.iter().find(|b| b["type"] == "resource").unwrap()["bbox"];
            let foot = |own: &Value| number(&own["y"]) + number(&own["height"]);
            assert!((foot(own) - foot(picture)).abs() < 0.01, "{y} {object} {name}: {own} {picture}");
            number(&picture["height"])
        });
        assert!(sizes[0] > 300. && sizes.iter().all(|size| (size - sizes[0]).abs() < 0.01), "{y} {object}: {sizes:?}");
    }
}

#[test]
fn a_group_divided_over_two_pages_leaves_its_object_a_real_size() {
    let one = json!([auto("a", 50., 400., json!({"overflow":{"continueIn":"next-page","fromMark":"From {page}"}}))]);
    for before in 2..5 {
        let words = format!("{LONG}\n\n").repeat(before);
        let group = format!(":::columns{{count=2}}\n{}\n\n::resource{{id=\"table\"}}\n:::", &LONG[..60]);
        let tree = compose(&text(&format!("{words}{group}")), one.clone(), json!([]));
        // The words of the group end the first page. The mark has its room
        // over the table when the height of the next frame is looked for.
        let frames: Vec<_> = filled(&tree).iter().map(|f| (f.0, f.3)).collect();
        assert_eq!(frames, [(0, 0), (1, 1)], "{before}");
        let blocks = held(&tree, 1, "a");
        let table = &blocks.iter().find(|b| b["type"] == "resource").unwrap()["bbox"];
        assert!(number(&table["width"]) > 300. && number(&table["height"]) > 3. * LINE, "{before} {table}");
        assert_eq!(spills(&tree), 0., "{before}");
    }
}

#[test]
fn a_story_whose_last_frame_takes_nothing_ends_there_with_smaller_text() {
    let first = json!([slot("a", 50., (800., 100.), json!({"overflow":{"continueIn":"page:late"}}))]);
    let last = json!([
        slot("z", 50., (700., 210.), json!({"next":"y"})),
        slot("y", 900., (700., 100.), json!({"overflow":{"continueIn":"next-page"}}))
    ]);
    let tree = |words: usize| {
        let boxed = format!(":::callout{{type=\"plain\"}}\n{}\n:::", vec!["Word"; words].join(" "));
        compose(&text(&format!("Words.\n\n:::columnbreak\n\n{LONG}\n\n{boxed}")), first.clone(), last.clone())
    };
    let taken = |page: usize, name: &str, scale: f64| (page, name.to_string(), scale, 0);
    // The box fits the last frame, or fits it with smaller text, as in 1.x.
    // Else the story goes on as it is.
    let (whole, small, more) = (tree(16), tree(20), tree(28));
    assert_eq!(filled(&whole)[1..], [taken(2, "z", 1.), taken(2, "y", 1.)]);
    assert_eq!(filled(&small)[1..], [taken(2, "z", 0.9), taken(2, "y", 0.9)]);
    assert_eq!(filled(&more)[1..], [taken(2, "z", 1.), taken(3, "z", 1.)]);
    assert!([whole, small, more].iter().all(|tree| spills(tree) == 0.));
}

#[test]
fn an_object_in_columns_leaves_room_for_the_mark_under_a_frame_that_receives_it() {
    let art = "::resource{id=\"art\"}";
    let next = json!({"continueIn":"next-page","mark":"To {page}"});
    let group = format!(":::columns{{count=2}}\n{art}\n\n{LONG}\n:::");
    let mut objects = 0;
    for (columns, piece) in [(1, group.as_str()), (2, art), (3, art)] {
        // The picture comes after the head of the story, and again later.
        for before in 1..6 {
            let words = format!("{LONG}\n\n").repeat(before);
            let body = text(&format!("{words}{piece}\n\n{words}{piece}\n\n{LONG}"));
            let more = |rest: Value| {
                let mut all =
                    json!({"writingMode":"vertical-rl","style":"again","columns":columns,"columnGap":px(20.)});
                all.as_object_mut().unwrap().extend(rest.as_object().unwrap().clone());
                all
            };
            let beside = |mut frame: Value| {
                frame["placement"]["offset"]["x"] = px(600.);
                frame
            };
            let size = (400., 520. * columns as f64);
            // As in 1.x, the frame that receives has the columns of the sender.
            let sent = json!({"columns":columns,"overflow":{"continueIn":"page:late"}});
            let ways = [
                // The frame itself again, a named page, and two linked frames.
                (json!([slot("a", 50., size, more(json!({"overflow":next})))]), json!([])),
                (
                    json!([slot("a", 50., (500., 90.), sent)]),
                    json!([slot("z", 50., size, more(json!({"overflow":next})))]),
                ),
                (
                    json!([
                        slot("a", 50., size, more(json!({"next":"b"}))),
                        beside(slot("b", 50., size, more(json!({"overflow":next}))))
                    ]),
                    json!([]),
                ),
            ];
            for (way, (first, last)) in ways.into_iter().enumerate() {
                let tree = compose(&body, first, last);
                let case = format!("{columns} columns, {before} before, way {way}");
                assert_eq!(spills(&tree), 0., "{case}: {:?}", filled(&tree));
                assert!(filled(&tree).iter().all(|f| f.2 == 1.), "{case}: {:?}", filled(&tree));
                for page in tree["pages"].as_array().unwrap() {
                    for block in page["floats"].as_array().into_iter().flatten().filter(|b| b["type"] == "resource") {
                        assert!(number(&block["bbox"]["height"]) >= LINE - 0.01, "{case}: {block}");
                        objects += 1;
                    }
                }
            }
        }
    }
    assert_eq!(objects, 3 * 5 * 3 * 2);
}

#[test]
fn an_object_in_a_later_column_gives_up_what_the_text_beside_it_needs() {
    let words = format!("{LONG}\n\n").repeat(4);
    let body = text(&format!("{words}::resource{{id=\"art\"}}\n\n{LONG}"));
    let set = |width: f64| {
        let more = json!({"columns":2,"columnGap":px(20.),"fit":{"minScale":1.}});
        let tree = compose(&body, json!([slot("a", 50., (width, 1000.), vertical(more))]), json!([]));
        (spills(&tree), across(&tree, 0, "a"))
    };
    // No line can be divided, so a column is seldom full.
    assert_eq!([580., 600., 620.].map(set), [(0., 260.), (0., 280.), (0., 300.)]);
    // It keeps a third of a column: else the text goes past the foot.
    assert_eq!(set(500.), (20., 120.));
}

#[test]
fn the_mark_over_the_end_of_a_story_has_its_room_in_an_automatic_frame() {
    // In short lines the mark is several lines deep.
    let mut deep = 0;
    for words in 2..14 {
        let more = "Words and more of them. ".repeat(words);
        let sent = json!({"overflow":{"continueIn":"page:late","fromMark":"From the page {page} before this"}});
        let first = json!([slot("a", 50., (500., 130.), sent)]);
        let last = json!([auto("z", 50., 400., json!({"writingMode":"vertical-rl"}))]);
        let tree = compose(&text(&more), first, last);
        assert_eq!(spills(&tree), 0., "{words}: {:?}", filled(&tree));
        deep += filled(&tree).iter().filter(|f| f.0 > 0).count();
    }
    assert!(deep > 0);
}
