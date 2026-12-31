//! The title, the label and the marks of a frame, over the text that it is
//! given, and the width of what a story takes with it to another frame.
use postext_engine::{
    CONFIG_VERSION, Chapter, Document, Edit, Engine, FontDescriptor, HeldTree, OpenOptions, Snapshot,
};
use serde_json::{Value, json};

const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/");
const LONG: &str = "Hills and runs for many miles through a dry valley before it meets the sea at a wide mouth where \
    boats wait for the evening tide the river rises in the hills.";

fn px(n: f64) -> Value {
    json!({"value":n,"unit":"px"})
}
fn at(y: f64) -> Value {
    json!({"anchor":{"to":"trim","edge":"top-left"},"offset":{"x":px(50.),"y":px(y)}})
}
fn engine() -> Engine {
    let mut engine = Engine::new();
    for (weight, file) in [(400, "EBGaramond-400.ttf"), (700, "EBGaramond-700.ttf")] {
        let bytes = std::fs::read(format!("{FONTS}{file}")).unwrap();
        engine.register_font(FontDescriptor::new("EB Garamond").style(weight, false), bytes).unwrap();
    }
    engine.register_font("Open Sans", std::fs::read(format!("{FONTS}OpenSans-400.ttf")).unwrap()).unwrap();
    engine
}
/// A page with a story in the frame `a`, and a page `late` whose frame `z`
/// can take the rest. A body can begin with a line of attributes.
fn text(body: &str) -> String {
    let (attrs, body) = body.split_once('\n').filter(|(line, _)| line.starts_with("title=")).unwrap_or(("", body));
    format!(
        "::::page{{template=p}}\n:::frame{{slot=a {attrs}}}\n{body}\n:::\n::::\n\nBetween.\n\n\
         ::::page{{template=q id=late}}\n::::\n"
    )
}
fn document(body: &str, frames: Value, last: Value) -> Document {
    let edge = || json!({"top":px(10.),"bottom":px(10.),"left":px(10.),"right":px(10.)});
    let look = |id: &str, more: Value| {
        let mut style = json!({"id":id,"padding":edge(),"body":{"fontSize":px(32.),"lineHeight":px(40.)}});
        style.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        style
    };
    let config = json!({
        "page":{"sizePreset":"custom","width":px(1200.),"height":px(1700.),"dpi":96},
        "pageTemplates":[{"id":"p","frames":frames},{"id":"q","frames":[last]}],"layout":{"layoutType":"single"},
        "codeStyle":{"fontFamily":"Open Sans","fontWeight":400,"fontSize":px(20.)},
        "calloutStyles":[look("plain", json!({})), look("open", json!({"keepTogether":false})),
            look("head", json!({"title":"Speech"})), look("again", json!({"title":"Speech","repeatTitle":true})),
            look("marked", json!({"title":"Speech","continuesMarkerEnabled":true}))],
        "headings":{"fontFamily":"EB Garamond"},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32.),"lineHeight":px(40.),
        "hyphenation":{"enabled":false},"firstLineIndent":px(0.),"textAlign":"left"}
    });
    let svg = |n: usize| json!({"fileId":format!("{n}.svg"),"width":2000,"height":1000,"viewBox":"0 0 2000 1000"});
    let cells = json!([[{"text":"One"},{"text":"Two"}],[{"text":"Three"},{"text":"Four"}]]);
    let manifest = json!({"id":"titles","name":"Titles","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "config":config,"chapters":[{"file":"one.md","title":"One"}],
        "resources":[{"id":"art","kind":"svg","typeId":"figure","altText":"Art","svg":svg(1)},
            {"id":"grid","kind":"table","typeId":"table","table":{"headerRows":1,"rows":cells}}]});
    let files =
        [("1.svg".into(), b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 2000 1000'/>".to_vec().into())];
    OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("one.md", "One", text(body))], files.into_iter().collect())
        .unwrap()
}
fn compose(body: &str, frames: Value, last: Value) -> Value {
    engine().compose(&document(body, frames, last)).unwrap().document_tree()
}
/// The frame `a` with these settings, and one that follows it on the page.
fn pair(first: Value, second: Value) -> Value {
    let whole = |name: &str, y: f64, more: Value| {
        let mut frame = json!({"name":name,"placement":at(y),"width":px(500.),"height":px(300.)});
        frame.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        frame
    };
    json!([whole("a", 50., first), whole("b", 900., second)])
}
fn receiver(width: f64, style: Value) -> Value {
    json!({"name":"z","placement":at(50.),"width":px(width),"height":px(1500.),"flow":true,"style":style})
}
fn frame<'a>(tree: &'a Value, page: usize, name: &str) -> &'a Value {
    let frames = tree["pages"][page]["composed"]["frames"].as_array().unwrap();
    frames.iter().find(|f| f["name"] == name).unwrap()
}
/// The blocks of a frame: its box, when it has one, and what stands in it.
fn held<'a>(tree: &'a Value, page: usize, name: &str) -> Vec<&'a Value> {
    let ids = frame(tree, page, name)["blockIds"].as_array().unwrap();
    let blocks = tree["pages"][page]["floats"].as_array();
    ids.iter().map(|id| blocks.unwrap().iter().find(|b| b["id"] == *id).unwrap()).collect()
}
/// The words that the box of a frame prints, from the top.
fn printed(tree: &Value, page: usize, name: &str) -> Vec<String> {
    let blocks = held(tree, page, name);
    let Some(own) = blocks.first() else { return vec![] };
    let words = own["designOverlay"]["blocks"].as_array().unwrap().iter().filter(|b| b["kind"] == "text");
    words.map(|b| b["lines"][0]["text"].as_str().unwrap().to_string()).collect()
}
fn number(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

#[test]
fn a_frame_without_ink_goes_from_the_first_to_the_last_thing_that_it_holds() {
    let bodies = [
        ":::space{lines=1}\n\n:::space{lines=2}",
        ":::columnbreak\n\n* * *\n\n:::numbering{format=lower-roman}",
        "* * *\n\n:::pagebreak",
    ];
    for body in bodies {
        let around = [body.to_string(), format!(":::toc\n\n{body}"), format!("{body}\n\n:::toc")];
        for whole in around {
            let tree = compose(&whole, pair(json!({}), json!({})), receiver(500., Value::Null));
            let from = text(&whole).find(body).unwrap();
            let own = frame(&tree, 0, "a");
            assert_eq!(own["sourceStart"], from, "{whole}");
            assert_eq!(own["sourceEnd"], from + body.len(), "{whole}");
            // It has a box, in which nothing is drawn.
            assert_eq!(own["blockIds"], json!(["cp0:a"]), "{whole}");
        }
    }
}

#[test]
fn what_goes_on_in_a_frame_of_another_width_takes_that_width() {
    let pieces = [
        ("::resource{id=\"art\"}".to_string(), "resource"),
        ("::resource{id=\"grid\"}".to_string(), "resource"),
        (format!(":::callout{{type=\"plain\"}}\n{LONG}\n:::"), "callout"),
        ("```js\nlet one = 1;\n```".to_string(), "callout"),
        ("$$\nx^2\n$$".to_string(), "mathDisplay"),
        (LONG.to_string(), "paragraph"),
    ];
    let ways = [
        (json!({"overflow":{"continueIn":"page:late"}}), 2, "z"),
        (json!({"overflow":{"continueIn":"page:late#z"}}), 2, "z"),
        (json!({"overflow":{"continueIn":"template:q"}}), 1, "z"),
        (json!({"next":"b"}), 0, "b"),
    ];
    // The size of a piece and the words and width of each of its lines.
    let set = |tree: &Value, page: usize, name: &str, kind: &str| {
        let last = held(tree, page, name).into_iter().rev().find(|b| b["type"] == kind).unwrap().clone();
        let lines = last["lines"].as_array().into_iter().flatten();
        let lines: Vec<_> = lines.map(|l| (l["text"].clone(), number(&l["bbox"]["width"]).round())).collect();
        (number(&last["bbox"]["width"]), number(&last["bbox"]["height"]).round(), lines)
    };
    for (body, kind) in &pieces {
        let wide = json!([pair(json!({"width":px(800.),"height":px(600.)}), json!({}))[0]]);
        let alone = set(&compose(body, wide, receiver(800., Value::Null)), 0, "a", kind);
        assert_eq!(alone.0, 800., "{body}");
        for (first, page, name) in &ways {
            // The frame holds words, or is too low for anything.
            for (before, height) in [(format!("{LONG}\n\n:::columnbreak\n\n"), 300.), (String::new(), 10.)] {
                let mut frames = pair(first.clone(), json!({"width":px(800.),"height":px(600.)}));
                frames[0]["height"] = px(height);
                let tree = compose(&format!("{before}{body}"), frames, receiver(800., Value::Null));
                assert_eq!(set(&tree, *page, name, kind), alone, "{height} {first} {body}");
            }
        }
    }
}

#[test]
fn a_box_that_goes_on_in_a_named_page_can_be_divided_there() {
    let body = format!("Word.\n\n:::columnbreak\n\n:::callout{{type=\"open\"}}\n{}\n:::", format!("{LONG} ").repeat(6));
    let mut last = receiver(700., json!("head"));
    last["height"] = px(400.);
    let tree = compose(&body, pair(json!({"overflow":{"continueIn":"page:late"}}), json!({})), last);
    let parts: Vec<_> = (2..4).map(|page| held(&tree, page, "z")).collect();
    let id = |n: usize| parts[n][1]["id"].as_str().unwrap();
    assert_eq!((parts[0][1]["type"].as_str(), parts[1][1]["type"].as_str()), (Some("callout"), Some("callout")));
    assert!(id(0) != id(1) && parts.iter().all(|p| number(&p[1]["bbox"]["width"]) == 680.));
    assert_eq!(number(&frame(&tree, 2, "z")["overflowPx"]), 0.);
}

#[test]
fn an_edit_on_either_page_keeps_the_width_of_the_frame_that_receives() {
    let body = format!(
        "{LONG}\n\n:::columnbreak\n\nSecond words.\n\n::resource{{id=\"art\"}}\n\n::resource{{id=\"grid\"}}\n\n\
         :::callout{{type=\"plain\"}}\n{LONG}\n:::\n\n```js\nlet one = 1;\n```\n\n$$\nx^2\n$$"
    );
    for way in ["page:late", "page:late#z", "template:q", "next-page"] {
        let frames = pair(json!({"style":"again","overflow":{"continueIn":way,"fromMark":"From {page}"}}), json!({}));
        let engine = engine();
        let mut session = engine.session(document(&body, frames, receiver(800., json!("again")))).unwrap();
        let mut view: Snapshot = session.compose().unwrap();
        let mut source = text(&body);
        for (word, put) in [("Hills", "The hills"), ("Second", "Then more second"), ("Between", "In between")] {
            let from = source.find(word).unwrap();
            source.replace_range(from..from + word.len(), put);
            view = session.edit(Edit::new(&view, 0, from..from + word.len(), put)).unwrap().snapshot;
            let clean = engine.compose(view.document()).unwrap();
            assert_eq!(view.document_tree(), clean.document_tree(), "{way} {word}");
        }
    }
}

#[test]
fn an_edit_on_another_page_keeps_the_notice_of_a_divided_word_in_a_mark() {
    let down = json!({"writingMode":"vertical-rl","overflow":{"continueIn":"page:late","fromMark":"From {page}"}});
    let frames = pair(down, json!({}));
    let mut last = receiver(700., Value::Null);
    last["height"] = px(60.);
    last["writingMode"] = json!("vertical-rl");
    let engine = engine();
    let body = [LONG; 6].join("\n\n");
    let mut session = engine.session(document(&body, frames, last)).unwrap();
    let view: Snapshot = session.compose().unwrap();
    let mut reader = HeldTree::new(&view);
    let told = |tree: &Value| {
        let all = tree["contentWarnings"].as_array().unwrap().iter();
        all.filter(|w| w["kind"] == "wordDividedByCharacter").cloned().collect::<Vec<_>>()
    };
    assert!(!told(&view.document_tree()).is_empty());
    let from = text(&body).find("Hills").unwrap();
    let edited = session.edit(Edit::new(&view, 0, from..from, "x ")).unwrap();
    reader.edited(&edited);
    let whole = edited.snapshot.document_tree();
    assert_eq!(told(&reader.update(&edited.snapshot)), told(&whole));
}

#[test]
fn the_title_stands_over_the_first_piece_wherever_it_is_placed() {
    let art = "::resource{id=\"art\"}";
    let low = |more: Value| {
        let mut frame = json!({"height":px(100.),"style":"head"});
        frame.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        frame
    };
    let ways = [
        (low(json!({"next":"b"})), json!({"height":px(500.),"style":"head"}), 0, "b"),
        (low(json!({"overflow":{"continueIn":"page:late"}})), json!({}), 2, "z"),
        (low(json!({"overflow":{"continueIn":"template:q"}})), json!({}), 1, "z"),
    ];
    for (first, second, page, name) in ways {
        let tree = compose(art, pair(first.clone(), second), receiver(500., json!("head")));
        // The first frame takes nothing, and has no box.
        assert_eq!(frame(&tree, 0, "a")["blockIds"], json!([]), "{first}");
        assert_eq!(frame(&tree, 0, "a")["sourceStart"], Value::Null, "{first}");
        assert_eq!(printed(&tree, page, name), ["Speech"], "{first}");
    }
    // After the first piece only a style that asks for it prints it again.
    for (style, title) in [("head", vec!["From 1"]), ("again", vec!["Speech (cont.)", "From 1"])] {
        let first = json!({"style":style,"overflow":{"continueIn":"page:late","fromMark":"From {page}"}});
        let tree = compose(&LONG.repeat(4), pair(first, json!({})), receiver(500., json!(style)));
        assert_eq!(printed(&tree, 0, "a"), ["Speech", "Continued"]);
        assert_eq!(printed(&tree, 2, "z"), title);
    }
}

#[test]
fn the_title_of_the_fence_is_told_where_it_is_printed() {
    let frames = pair(json!({"height":px(100.),"overflow":{"continueIn":"page:late"}}), json!({}));
    let body = "title=\"Own words\"\n::resource{id=\"art\"}";
    let from = text(body).find("Own words").unwrap();
    let tree = compose(body, frames, receiver(500., json!("head")));
    let blocks = held(&tree, 2, "z");
    let words = blocks[0]["designOverlay"]["blocks"].as_array().unwrap();
    let title = words.iter().find(|b| b["kind"] == "text").unwrap();
    assert_eq!(title["lines"][0]["text"], "Own words");
    assert_eq!((&title["sourceStart"], &title["sourceEnd"]), (&json!(from), &json!(from + 9)));
}

#[test]
fn room_at_the_head_stays_under_a_title() {
    let top = |body: &str, style: Value| {
        let tree = compose(body, pair(json!({"style":style}), json!({})), receiver(500., Value::Null));
        number(&held(&tree, 0, "a")[1]["bbox"]["y"])
    };
    for (room, depth) in [(":::space{lines=2}", 80.), ("* * *", 40.)] {
        let body = format!("{room}\n\nWords.");
        assert_eq!(top(&body, json!("head")) - top("Words.", json!("head")), depth);
        assert_eq!(top(&body, json!("plain")), top("Words.", json!("plain")));
    }
}

#[test]
fn a_frame_with_a_height_of_its_content_counts_its_title_and_its_marks() {
    let height = |body: &str, more: Value| {
        let mut first = json!({"height":"auto","style":"head"});
        first.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        number(&frame(&compose(body, pair(first, json!({})), receiver(500., json!("head"))), 0, "a")["rect"]["height"])
    };
    // The gap under the title stands only over something with ink.
    let (one, gap) = (height("Words.", json!({})), 16.);
    let title = one - 40. - gap - 20.;
    assert!(title > 0.);
    assert!((height(":::space{lines=1}", json!({})) - (20. + title + 40.)).abs() < 1e-6);
    // The mark stands under a piece that the author ends.
    let sent = json!({"overflow":{"continueIn":"page:late"}});
    let cut = "Words.\n\n:::columnbreak\n\nMore words.";
    assert!((height(cut, sent.clone()) - (one + 40.)).abs() < 1e-6);
    let linked = |style: &str| json!({"next":"b","style":style});
    assert!((height(cut, linked("head")) - one).abs() < 1e-6);
    assert!((height(cut, linked("marked")) - (one + 40.)).abs() < 1e-6);
    // A break with nothing after it sends nothing.
    assert!((height("Words.\n\n:::columnbreak", sent) - one).abs() < 1e-6);
}

#[test]
fn a_style_with_a_mark_prints_it_between_linked_frames() {
    for (style, words) in [("head", vec!["Speech"]), ("marked", vec!["Speech", "Continued"])] {
        let tree = compose(
            &LONG.repeat(3),
            pair(json!({"style":style,"next":"b"}), json!({"style":style,"height":px(700.)})),
            receiver(500., Value::Null),
        );
        assert_eq!(printed(&tree, 0, "a"), words);
        assert_eq!(printed(&tree, 0, "b"), Vec::<String>::new());
    }
}

#[test]
fn a_story_goes_on_before_its_text_gets_smaller() {
    let first = json!({"height":"auto","maxHeight":px(300.),"next":"b"});
    let second = json!({"height":px(200.),"overflow":{"continueIn":"page:late"}});
    let tree = compose(&LONG.repeat(5), pair(first, second), receiver(500., Value::Null));
    for (page, name) in [(0, "a"), (0, "b"), (2, "z")] {
        assert_eq!(number(&frame(&tree, page, name)["scale"]), 1.);
        assert!(!held(&tree, page, name).is_empty());
    }
}

#[test]
fn a_frame_with_a_height_of_its_content_sends_on_what_follows_each_break() {
    let body = ["One.", "Two.", "::resource{id=\"art\"}", "Four."].join("\n\n:::columnbreak\n\n");
    for (way, first) in [("page:late", 2), ("template:q", 1)] {
        for style in [Value::Null, json!("head"), json!("again")] {
            let mut last = receiver(500., style.clone());
            last["height"] = json!("auto");
            let tree = compose(&body, pair(json!({"overflow":{"continueIn":way}}), json!({})), last);
            for page in first..first + 3 {
                assert_eq!(number(&frame(&tree, page, "z")["overflowPx"]), 0., "{way} {style} {page}");
                let pieces = held(&tree, page, "z").iter().filter(|b| b["type"] != "callout").count();
                assert_eq!(pieces, 1, "{way} {style} {page}");
            }
        }
    }
}

#[test]
fn an_auto_height_title_has_no_roundoff_overflow_in_the_editor() {
    let mm = |v: f64| json!({"unit":"mm","value":v});
    let pt = |v: f64| json!({"unit":"pt","value":v});
    let config = json!({
        "page":{"dpi":300,"width":mm(230.),"height":mm(288.),
            "margins":{"top":mm(24.),"bottom":mm(22.),"left":mm(22.),"right":mm(22.)}},
        "bodyText":{"fontSize":pt(12.),"lineHeight":pt(18.)},
        "headings":{"balancing":{"enabled":false},"levels":[
            {"level":1,"fontSize":pt(22.),"lineHeight":pt(26.),"breakBefore":{"enabled":false}}]},
        "calloutStyles":[{"id":"tab","padding":{"top":mm(1.5),"right":mm(4.),"bottom":mm(1.5),"left":mm(4.)}}],
        "pageTemplates":[{"id":"t","frames":[
            {"name":"title","style":"tab","takes":"h1","width":mm(170.),
                "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":mm(-4.),"y":mm(-2.)}}}]}]
    });
    let text = "::::page{template=t}\n# Comprar amb seny\n\n::::";
    let view = engine().compose(&Document::markdown(text).with_config(config).unwrap()).unwrap();
    let tree = view.document_tree();
    let title = frame(&tree, 0, "title");
    assert!(!title["blockIds"].as_array().unwrap().is_empty());
    assert_eq!(number(&title["overflowPx"]), 0.);
}

#[test]
fn the_decoration_keeps_the_connector_caps_as_editable_markers() {
    let source = "::::page{template=t}\n:::frame{slot=a}\nA.\n:::\n\n:::frame{slot=b}\nB.\n:::\n::::";
    let config = json!({"pageTemplates":[{"id":"t","frames":[
       {"name":"a","placement":at(50.),"width":px(300.),"height":px(100.)},
       {"name":"b","placement":at(500.),"width":px(300.),"height":px(100.)}],
       "decoration":{"elements":[{"id":"link","kind":"connector","from":{"to":"#a","edge":"bottom"},
            "to":[{"to":"#b","edge":"top"}],"routing":"straight","startCap":"ring","endCap":"arrow",
            "width":px(4.),"capSize":px(12.)}]}}]});
    let view = engine().compose(&Document::markdown(source).with_config(config).unwrap()).unwrap();
    let tree = view.document_tree();
    let blocks = tree["pages"][0]["composed"]["decoration"]["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 1);
    let path = &blocks[0];
    assert_eq!(path["kind"], "path");
    assert_eq!(path["subpaths"].as_array().unwrap().len(), 1);
    let caps = path["markers"].as_array().unwrap();
    assert_eq!(caps.len(), 2);
    assert_eq!(caps[0]["kind"], "ring");
    assert_eq!(number(&caps[0]["widthPx"]), 4.);
    assert_eq!(caps[1]["kind"], "arrow");
    assert_eq!(number(&caps[1]["sizePx"]), 12.);
    assert!(number(&caps[0]["y"]) < number(&caps[1]["y"]));
}

/// Read only the story, without marks or line breaks.
fn letters(tree: &Value, page: usize) -> String {
    held(tree, page, "a")
        .into_iter()
        .flat_map(|b| b["lines"].as_array().into_iter().flatten())
        .flat_map(|l| l["text"].as_str().unwrap_or_default().chars())
        .filter(|c| c.is_alphabetic())
        .collect()
}

#[test]
fn the_illustrations_and_their_mark_fit_before_the_break_in_a_vertical_frame() {
    let body = format!(
        ":::callout{{type=\"open\"}}\n::resource{{id=\"art\"}}\n\n::resource{{id=\"art\"}}\n:::\n\n\
         :::columnbreak\n\n## A heading of words\n\n> {LONG}"
    );
    let frames = json!([{"name":"a","placement":at(20.),"width":px(300.),"height":px(150.),
        "writingMode":"vertical-rl","columns":2,"columnGap":px(20.),
        "fit":{"minScale":0.6,"imageMinScale":0.5},
        "overflow":{"continueIn":"next-page","fromMark":"From {page}","mark":"To {page}"}}]);
    let tree = compose(&body, frames, receiver(300., Value::Null));
    let first = held(&tree, 0, "a");
    assert_eq!(first.iter().filter(|b| b["type"] == "resource").count(), 2);
    assert!(letters(&tree, 0).is_empty());
    assert_eq!(printed(&tree, 0, "a"), ["To 2"]);
    assert_eq!(printed(&tree, 1, "a")[0], "From 1");
    let mut words = String::new();
    for p in 0..tree["pages"].as_array().unwrap().len() {
        let f = frame(&tree, p, "a");
        assert_eq!(number(&f["overflowPx"]), 0., "page {p}");
        if p > 0 {
            assert!(held(&tree, p, "a").iter().all(|b| b["type"] != "resource"));
            words.push_str(&letters(&tree, p));
        }
        if f["continuesTo"].is_null() {
            break;
        }
        assert_eq!(f["continuesTo"], frame(&tree, p + 1, "a")["id"]);
    }
    let expected = format!("A heading of words{LONG}").chars().filter(|c| c.is_alphabetic()).collect::<String>();
    assert_eq!(words, expected);
}

#[test]
fn several_columns_share_a_frame_break_only_when_the_story_can_continue() {
    let body = ":::columnbreak\n\nOne.\n\n:::columnbreak\n\nTwo.\n\n:::columnbreak";
    for mode in ["horizontal-tb", "vertical-rl"] {
        let mut frames = json!([{"name":"a","placement":at(20.),"width":px(600.),"height":px(550.),
            "writingMode":mode,"columns":2,"columnGap":px(20.)}]);
        let tree = compose(body, frames.clone(), receiver(300., Value::Null));
        assert_eq!(letters(&tree, 0), "OneTwo", "{mode}");
        frames[0]["overflow"] = json!({"continueIn":"next-page"});
        let tree = compose(body, frames, receiver(300., Value::Null));
        assert_eq!(letters(&tree, 0), "One", "{mode}");
        assert_eq!(letters(&tree, 1), "Two", "{mode}");
        assert!(frame(&tree, 1, "a")["continuesTo"].is_null());
    }
}

#[test]
fn moving_a_mark_between_one_and_two_digits_reserves_the_same_room_as_a_fresh_book() {
    let engine = engine();
    let prefix = "Filler.\n\n:::pagebreak\n\n".repeat(8);
    for (width, height, outgoing) in [(160., json!("auto"), true), (160., json!("auto"), false), (90., px(400.), true)]
    {
        let mark = if outgoing { json!("On page {page}") } else { json!(false) };
        let frames = json!([{"name":"a","placement":at(20.),"width":px(width),"height":height,
            "overflow":{"continueIn":"next-page","mark":mark,"fromMark":"From page {page}"}}]);
        let doc = document("A.\n\n:::columnbreak\n\nB.", frames, receiver(300., Value::Null));
        let mut session = engine.session(doc).unwrap();
        let mut view = session.compose().unwrap();
        let mut held = HeldTree::new(&view);
        for (remove, add) in [(0, "Start.\n\n"), (0, prefix.as_str()), (prefix.len(), "")] {
            let edit = session.edit(Edit::new(&view, 0, 0..remove, add)).unwrap();
            held.edited(&edit);
            view = edit.snapshot;
            let fresh = engine.compose(view.document()).unwrap();
            let index = if add == prefix { 10 } else { 2 };
            let whole = fresh.document_tree();
            let current = view.document_tree();
            let depth = |tree: &Value| number(&frame(tree, index, "a")["rect"]["height"]);
            assert_eq!(depth(&current), depth(&whole), "page {}, width {width}", index + 1);
            assert!(view.statistics().converged);
            if width == 160. {
                let expanded = add == prefix;
                assert_eq!(depth(&current), if expanded { 120. } else { 80. });
                let sheet = view.page(index).unwrap().composed.as_ref().unwrap();
                let reservation = &sheet.continuation_marks(0)[0];
                assert!(reservation.incoming);
                assert_eq!(reservation.bounds.height, if expanded { 80. } else { 40. });
                assert_eq!(reservation.lines.len(), if expanded { 2 } else { 1 });
            }
            assert_eq!(current, whole);
            assert_eq!(held.update(&view), whole);
        }
    }
}

#[test]
fn literal_continuation_marks_do_not_need_a_folio_pass() {
    let frames = json!([{"name":"a","placement":at(20.),"width":px(160.),"height":"auto",
        "overflow":{"continueIn":"next-page","mark":"More","fromMark":"Earlier"}}]);
    let doc = document("A.\n\n:::columnbreak\n\nB.", frames, receiver(300., Value::Null));
    let engine = engine();
    let mut session = engine.session(doc).unwrap();
    let first = session.compose().unwrap();
    let prefix = "Filler.\n\n:::pagebreak\n\n".repeat(8);
    let next = session.edit(Edit::new(&first, 0, 0..0, prefix.as_str())).unwrap().snapshot;
    assert_eq!(next.statistics().passes, 1);
    assert_eq!(next.document_tree(), engine.compose(next.document()).unwrap().document_tree());
}
