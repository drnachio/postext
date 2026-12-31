//! Words that a figure sets on its picture: in the layout, in the checks
//! and in every output.
#![cfg(feature = "raster")]
#[path = "common/pages.rs"]
mod pages;

use postext_compress::unzip;
use postext_engine::{
    Alignment, Edit, Format, Reflow, Snapshot,
    interactive::Target,
    quality::LabelConcern,
    vdt::{Object, PictureLabel},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MAP: &str = r#"Before the map.

:::figure{resource="map"}
::label[The *old* town]{at="town"}
::label[West coast]{at="coast"}
::label[Nowhere]{at="lost"}
:::label{at="10% 90%" style="key"}
Road
River
:::
:::

After the map."#;

fn ink(hex: &str) -> Value {
    json!({"hex": hex, "model": "hex"})
}

fn styles() -> Value {
    json!([
        {"id": "sea", "fontSize": pages::px(14.), "fontStyle": "italic", "halo": {"width": pages::px(2.), "color": ink("#ffffff")}},
        {"id": "city", "fontSize": pages::px(12.), "background": ink("#ffeecc"), "padding": pages::px(3.),
            "border": {"width": pages::px(1.), "color": ink("#aa2222")},
            "leader": {"width": pages::px(1.), "color": ink("#0000aa")}},
        {"id": "key", "kind": "legend", "fontSize": pages::px(10.)}
    ])
}

fn map() -> Value {
    json!({"id": "map", "typeId": "figure", "kind": "svg", "createdAt": 0, "updatedAt": 0, "altText": "A map of the bay",
    "svg": {"fileId": "bee.svg", "width": 400, "height": 200},
    "anchors": [
        {"id": "town", "x": 0.7, "y": 0.5, "style": "city", "rotate": -20, "labelAt": {"x": 0.7, "y": 0.2}},
        {"id": "coast", "x": 0.2, "y": 0.4, "style": "sea", "width": 0.1, "align": "center"},
        {"id": "mute", "x": 0.5, "y": 0.9, "style": "city"}
    ]})
}

fn book(text: &str) -> Snapshot {
    pages::view(text, json!({"labelStyles": styles()}), &[map()])
}

fn labels(view: &Snapshot) -> Vec<PictureLabel> {
    let image = view.pages().flat_map(|p| p.fragments.iter()).find_map(|f| match f.object.as_deref() {
        Some(Object::Image(image)) => image.labels.clone(),
        _ => None,
    });
    image.unwrap().items.to_vec()
}

fn members(bytes: &[u8]) -> BTreeMap<String, String> {
    let list = unzip(bytes, 0).unwrap();
    list.into_iter()
        .map(|m| (String::from_utf8(m.name).unwrap(), String::from_utf8_lossy(&m.data).into_owned()))
        .collect()
}

/// These parts follow one another.
fn ordered(text: &str, parts: &[&str]) {
    let mut at = 0;
    for part in parts {
        at += text[at..].find(part).unwrap_or_else(|| panic!("{part} in {}", &text[at..])) + part.len();
    }
}

#[test]
fn labels_stand_at_their_points_with_the_look_of_their_style() {
    let view = book(MAP);
    let all = labels(&view);
    let words: Vec<_> = all.iter().map(PictureLabel::reading).collect();
    assert_eq!(words, ["The old town", "West coast", "Road; River"]);
    let [town, coast, key] = &all[..] else { panic!() };
    assert!(town.plate.is_some() && !town.leader.is_empty() && town.turn == -20. && town.halo.is_none());
    assert!(coast.plate.is_none() && coast.leader.is_empty() && coast.halo.is_some_and(|h| h.1 == 2.));
    assert_eq!((coast.lines.len(), coast.align), (2, Alignment::Center));
    assert_eq!((key.lines.len(), key.align, key.legend), (2, Alignment::Left, true));
    let object = view.pages().next().unwrap().fragments.iter().find_map(|f| f.object.as_deref()).unwrap();
    let Object::Image(image) = object else { panic!() };
    assert_eq!(image.alternative(view.document()), "A map of the bay (Nowhere)");
}

#[test]
fn checks_name_the_label_and_its_words_in_the_text() {
    let view = book(MAP);
    let found: Vec<_> = view.label_notices().into_iter().map(|n| (n.concern.code(), n.source, n.concern)).collect();
    let codes: Vec<_> = found.iter().map(|f| f.0).collect();
    assert_eq!(codes, ["labelAnchorUnknown", "anchorUnlabelled"]);
    assert_eq!(&MAP[found[0].1.bytes()], "Nowhere");
    assert!(matches!(&found[1].2, LabelConcern::Unlabelled { anchor, .. } if &**anchor == "mute"));

    // The words read on a plate or in an outline have a known ground.
    let missing = book(&MAP.replace("West coast", "بحر")).missing_characters();
    assert!(missing.iter().any(|m| m.characters.contains(&'ب')), "{missing:?}");
}

#[test]
fn a_point_on_a_label_answers_with_its_number_and_its_source() {
    let view = book(MAP);
    let page = view.pages().next().unwrap();
    let (f, image) = page
        .fragments
        .iter()
        .find_map(|f| match f.object.as_deref() {
            Some(Object::Image(image)) => Some((f, image)),
            _ => None,
        })
        .unwrap();
    for (label, words) in labels(&view).iter().zip(["The *old* town", "West coast", "Road\nRiver"]) {
        let centre = label.extent().center();
        let at = f.transform.apply(label.placement(image.bounds.origin()).apply(centre));
        let hit = view.hit_test(0, at).unwrap();
        assert_eq!(hit.target, Target::Label(label.index));
        assert_eq!(MAP[hit.source.bytes()].trim(), words);
    }
}

#[test]
fn a_book_for_readers_draws_the_labels_and_lists_their_words() {
    let view = book(MAP);
    let epub = members(&view.export(Format::Epub).unwrap().bytes);
    let page = &epub["OEBPS/text/chapter-001.xhtml"];
    ordered(
        page,
        &[
            r#"<span class="pt-labelled">"#,
            r#"alt="A map of the bay (Nowhere)""#,
            r#"<svg class="pt-label-layer""#,
            r#"aria-hidden="true""#,
            "</svg></span>",
            r#"<ul class="pt-figure-labels"><li>The old town</li><li>West coast</li><li>Road; River</li></ul>"#,
        ],
    );
    assert!(epub["OEBPS/content.opf"].contains(r#"properties="svg""#));
    assert!(epub["OEBPS/styles/book.css"].contains(".pt-labelled{"));
    let fixed = String::from_utf8(view.export(Format::Html).unwrap().bytes).unwrap();
    ordered(&fixed, &["class=\"copy\"", "matrix(", "The old town </span>", "West </span>", "River </span>"]);

    let plain = members(&book("No map.").export(Format::Epub).unwrap().bytes);
    assert!(!plain["OEBPS/styles/book.css"].contains("pt-labelled"));
}

#[test]
fn word_has_the_labels_on_a_facsimile_and_under_a_picture_that_flows() {
    let view = book(MAP);
    let flow = members(&view.export(Format::DocxSemantic).unwrap().bytes);
    ordered(
        &flow["word/document.xml"],
        &["<wp:inline", "PostextFigurelabels", ">The </w:t>", ">old</w:t>", " · ", "West coast", "Nowhere", "Road"],
    );
    assert!(flow["word/styles.xml"].contains("Postext Figure labels"));
    let fixed = members(&view.export(Format::DocxFacsimile).unwrap().bytes);
    let xml = &fixed["word/document.xml"];
    assert!(xml.contains("A map of the bay (Nowhere)"));
    ordered(xml, &["<pic:pic", "0000AA", "FFEECC", "rot=\"-1200000\"", ">Road</w:t>", ">River</w:t>"]);
}

#[test]
fn indesign_has_a_frame_for_each_label() {
    let files = members(&book(MAP).export(Format::Idml).unwrap().bytes);
    let stories: Vec<_> = files.iter().filter(|(name, _)| name.starts_with("Stories/")).map(|f| f.1).collect();
    let with = |word: &str| stories.iter().filter(|s| s.contains(&format!("<Content>{word}</Content>"))).count();
    // The outline of the letters stands in a frame below them.
    assert_eq!([with("town"), with("coast"), with("River")], [1, 2, 1]);
}

#[test]
fn the_tree_keeps_what_a_painter_of_1x_reads() {
    let tree = book(MAP).document_tree();
    let mut found = vec![];
    fn walk(v: &Value, out: &mut Vec<Value>) {
        match v {
            Value::Object(o) => {
                out.extend(o.get("labels").filter(|l| l.is_array()).cloned());
                o.values().for_each(|v| walk(v, out));
            }
            Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            _ => (),
        }
    }
    walk(&tree, &mut found);
    let all = found.iter().find(|l| l.as_array().unwrap().len() == 4).unwrap();
    assert_eq!(all[0]["anchorRef"], "map#town");
    assert_eq!(all[0]["layout"]["rotate"], -20.);
    assert_eq!(all[0]["layout"]["leader"]["endCap"], "dot");
    assert!(all[2]["layout"].is_null() && all[3]["layout"]["legend"] == true);
    let at = |l: &Value| MAP[l["start"].as_u64().unwrap() as usize..l["end"].as_u64().unwrap() as usize].to_owned();
    let places: Vec<_> = all.as_array().unwrap().iter().map(|l| at(&l["atSource"])).collect();
    assert_eq!(places, ["town", "coast", "lost", "10% 90%"]);
}

#[test]
fn an_edited_label_is_set_as_in_a_new_book() {
    let engine = pages::engine();
    let over = json!({"labelStyles": styles()});
    let mut session = engine.session(pages::document(MAP, over, &[map()])).unwrap();
    let mut view = session.compose().unwrap();
    for (old, new) in
        [("West", "Northern"), ("Road", "Path"), ("at=\"lost\"", "at=\"mute\""), ("Before", "Long before")]
    {
        let at = view.document().chapter(0).unwrap().source.text().find(old).unwrap();
        view = session.edit(Edit::new(&view, 0, at..at + old.len(), new)).unwrap().snapshot;
        let clean = engine.compose(view.document()).unwrap();
        assert!(view.pages().eq(clean.pages()), "after {new}");
    }
    assert_eq!(labels(&view).len(), 4);
}

/// A text beside a labelled picture in a composed page. The sheet that
/// `flow/fixed/retained.rs` repeats has the picture without its labels.
#[test]
fn a_text_beside_the_picture_keeps_its_labels() {
    let engine = pages::engine();
    let at =
        |y: f64| json!({"anchor":{"to":"container","edge":"top-left"},"offset":{"x":pages::px(60.),"y":pages::px(y)}});
    let frames = json!([{"name":"map","width":pages::px(300.),"height":pages::px(200.),"placement":at(60.)},
        {"name":"key","width":pages::px(300.),"height":pages::px(200.),"placement":at(300.)}]);
    let over = json!({"labelStyles": styles(), "pageTemplates": [{"id":"p","area":"trim","frames":frames}]});
    let text = "::::page{template=p}\n:::figure{resource=\"map\" slot=\"map\"}\n::label[Town]{at=\"coast\"}\n:::\n\n\
        :::frame{slot=key}\nWords to know.\n:::\n::::\n";
    let mut session = engine.session(pages::document(text, over, &[map()])).unwrap();
    let mut view = session.compose().unwrap();
    assert_eq!(labels(&view).len(), 1);
    let at = text.find(" to know").unwrap();
    for new in [" that are good", " and many more words that need another line in the frame"] {
        view = session.edit(Edit::new(&view, 0, at..at, new)).unwrap().snapshot;
        assert!(view.pages().eq(engine.compose(view.document()).unwrap().pages()), "after {new}");
    }
}

#[test]
fn a_label_follows_the_number_and_the_page_of_what_it_names() {
    let text = MAP.replace("West coast", r#"See :ref{id="bee"} at :ref{id="end" style=page}"#)
        + "\n\n:::figure{resource=\"bee\"}\n::caption[A bee.]\n:::\n\n## End {#end}\n\nWords.\n";
    let engine = pages::engine();
    let mut second = map();
    second["id"] = "sketch".into();
    let mut session =
        engine.session(pages::document(&text, json!({"labelStyles": styles()}), &[map(), second])).unwrap();
    let mut view = session.compose().unwrap();
    let mut seen = vec![];
    let story = format!("\n\n{}\n\n", [pages::STORY; 30].join(" "));
    for (old, new) in [
        ("\n\nAfter", "\n\n:::figure{resource=\"sketch\"}\n::caption[A sketch.]\n:::\n\nAfter"),
        ("After the map.", &story),
        (&story, "After the map."),
    ] {
        let at = view.document().chapter(0).unwrap().source.text().find(old).unwrap();
        view = session.edit(Edit::new(&view, 0, at..at + old.len(), new)).unwrap().snapshot;
        assert!(view.pages().eq(engine.compose(view.document()).unwrap().pages()), "after {new}");
        seen.push(labels(&view)[1].reading());
    }
    assert!(seen[0].contains("3") && seen[0] != seen[1] && seen[0] == seen[2], "{seen:?}");
}

/// A page that is made again after an edit takes the labels of the page
/// before, also when the text moves the picture down.
#[test]
fn a_sheet_made_again_keeps_the_labels_of_its_pictures() {
    let engine = pages::engine();
    let at = |to: &str, edge: &str| json!({"anchor":{"to":to,"edge":edge},"offset":{"y":pages::px(10.)}});
    for moves in [false, true] {
        let (key, map_at) = if moves {
            (json!({"height":"auto","placement":at("container", "top-left")}), at("#key", "below"))
        } else {
            (json!({"height":pages::px(200.),"placement":at("#map", "below")}), at("container", "top-left"))
        };
        let mut frames =
            json!([{"name":"map","width":pages::px(300.),"height":pages::px(200.),"placement":map_at}, key]);
        frames[1]["name"] = "key".into();
        frames[1]["width"] = pages::px(300.);
        let over = json!({"labelStyles": styles(), "pageTemplates": [{"id":"p","area":"trim","frames":frames}]});
        let page = "::::page{template=p}\n:::figure{resource=\"map\" slot=\"map\"}\n::label[Town]{at=\"coast\"}\n:::\n\n\
            :::frame{slot=key}\nWords to know.\n:::\n::::\n";
        let text = [page; 3].join("\n");
        let mut session = engine.session(pages::document(&text, over, &[map()])).unwrap();
        let mut view = session.compose().unwrap();
        assert_eq!(view.page_count(), 3);
        let top = |view: &Snapshot| view.page(0).unwrap().composed.as_ref().unwrap().frame("map").unwrap().rect.y;
        let (first, place) = (labels(&view), top(&view));
        let start = text.find(" to know").unwrap();
        let long = format!(" that say more. {}", pages::STORY);
        for (old, new) in [("", long.as_str()), (long.as_str(), "")] {
            let change = session.edit(Edit::new(&view, 0, start..start + old.len(), new)).unwrap();
            view = change.snapshot;
            let fresh = engine.compose(view.document()).unwrap();
            assert!(view.pages().eq(fresh.pages()), "{moves} {new}");
            assert_eq!(view.diagnostics(), fresh.diagnostics(), "{moves} {new}");
            assert_eq!((change.reflow, view.statistics().measured), (Reflow::Region, 1), "{moves} {new}");
            assert_eq!(labels(&view), first, "{moves} {new}");
            assert_eq!(top(&view) == place, !moves || new.is_empty(), "{moves} {new}");
        }
    }
}

#[test]
fn label_references_use_heading_names_and_report_the_exact_missing_target() {
    let source = r#"# One

## Two {#sec}

See :ref{id="sec"} and :ref{id="map"}.

:::figure{resource="map"}
::label[🗺 Label: :ref{id="sec"} and :ref{id="nothing"}]{at="20% 40%"}
:::label{at="30% 60%"}
@fig:two and @fig:lost here, a formula $a^{2}$.
:::
:::

::resource{id="two"}"#;
    let mut image = map();
    image["caption"] = r#"See :ref{id="sec"} and @fig:two."#.into();
    image["placement"] = json!({"position":"here"});
    let mut other = map();
    other["id"] = "two".into();
    for input in [source.to_string(), source.replace('\n', "\r\n")] {
        let v = pages::view(&input, json!({}), &[image.clone(), other.clone()]);
        let printed: Vec<_> = labels(&v).iter().map(PictureLabel::reading).collect();
        assert!(printed[0].contains("Label: Two and ?"), "{printed:?}");
        assert_eq!(printed[1].matches('?').count(), 1, "{printed:?}");
        let lines: Vec<_> = v
            .pages()
            .flat_map(|p| &p.fragments[..])
            .flat_map(|f| &f.lines[..])
            .map(|l| l.line.accessible_text().into_owned())
            .collect();
        assert!(lines.iter().any(|l| l.contains("See Two and Fig.")), "{lines:?}");
        let found: Vec<_> = v
            .name_notices()
            .into_iter()
            .filter(|n| n.problem == postext_engine::quality::NameProblem::UnknownReference)
            .collect();
        assert_eq!(found.len(), 2, "{found:?}");
        for (n, (key, written)) in found.iter().zip([("nothing", r#":ref{id="nothing"}"#), ("fig:lost", "@fig:lost")]) {
            assert_eq!(n.name.as_ref(), key);
            assert_eq!(n.within.as_deref(), Some("map"));
            assert_eq!(n.page, v.reference_location("map").map(|at| at.page));
            assert_eq!(&input[n.source.bytes()], written);
            assert_eq!(n.source.start.utf16, input[..input.find(written).unwrap()].encode_utf16().count());
        }
    }
}

#[test]
fn a_letter_before_a_label_keeps_the_other_pages_and_moves_the_source() {
    let engine = pages::engine();
    let mut image = map();
    image["placement"] = json!({"position":"here"});
    let figure = ":::figure{resource=\"map\"}\n::label[Look at @fig:lost here]{at=\"20% 40%\"}\n:::";
    for i in [60, 90] {
        let mut paragraphs = vec![pages::STORY; 120];
        paragraphs[i] = figure;
        let text = paragraphs.join("\n\n");
        let mut session = engine.session(pages::document(&text, json!({}), &[image.clone()])).unwrap();
        let initial = session.compose().unwrap();
        let at = 30 * (pages::STORY.len() + 2) + 1;
        let edit = session.edit(Edit::new(&initial, 0, at..at, "h")).unwrap();
        let v = edit.snapshot;
        let stats = v.statistics();
        assert_eq!((edit.reflow, stats.measured), (Reflow::Paragraph, 1));
        assert!(stats.reused_pages >= 7, "{stats:?}");
        let fresh = engine.compose(v.document()).unwrap();
        assert!(v.document_tree() == fresh.document_tree(), "figure in paragraph {i}");
        let place = |v: &Snapshot| v.name_notices().into_iter().find(|f| f.name.as_ref() == "fig:lost").unwrap().source;
        assert_eq!(place(&v).start.utf16, text.find("@fig:lost").unwrap() + 1);
        assert_eq!(place(&v), place(&fresh));
        let undo = session.edit(Edit::new(&v, 0, at..at + 1, "")).unwrap().snapshot;
        assert!(undo.document_tree() == initial.document_tree());
        assert_eq!(place(&undo), place(&initial));
    }
}

#[test]
fn an_off_centre_picture_in_a_leftward_spread_moves_only_the_label_on_the_fold() {
    let mm = |v: f64| json!({"value":v,"unit":"mm"});
    let config = json!({
        "page":{"width":mm(100.),"height":mm(130.),"sizePreset":"custom","dpi":254,
            "margins":{"top":mm(10.),"bottom":mm(10.),"left":mm(10.),"right":mm(10.)}},
        "direction":"rtl",
        "pageTemplates":[{"id":"atlas","spread":true,"gutter":mm(8.),"frames":[
            {"name":"map","crossGutter":true,"width":mm(180.),"height":mm(60.),
             "placement":{"anchor":{"to":"container","edge":"top-left"}}},
            {"name":"text","flow":true,"width":mm(80.),"placement":{"anchor":{"to":"#map","edge":"below"}}}
        ]}]
    });
    let text = r#"::::page{template="atlas" spread}
A text.

:::figure{resource="m" slot="map"}
::label[Stone bridge a]{at="a"}
::label[Stone bridge b]{at="b"}
::label[Stone bridge c]{at="c"}
:::
::::"#;
    let mut image = map();
    image["id"] = "m".into();
    image["svg"] = json!({"fileId":"bee.svg","width":1500,"height":600});
    image["anchors"] = json!([{"id":"a","x":0.36,"y":0.2},{"id":"b","x":0.58,"y":0.45},{"id":"c","x":0.64,"y":0.7}]);
    let normal = pages::view(text, config.clone(), &[image.clone()]);
    for point in image["anchors"].as_array_mut().unwrap() {
        point["gutter"] = "cross".into();
    }
    let allowed = pages::view(text, config, &[image]);
    let positions = |view: &Snapshot| {
        let mut seen = Vec::new();
        for p in view.pages() {
            let Some(half) = p.composed.as_ref().and_then(|c| c.half) else { continue };
            let fold = if half == 0 { p.trim.x } else { p.trim.right() };
            for f in p.fragments.iter() {
                let Some(Object::Image(m)) = f.object.as_deref() else { continue };
                for label in m.labels.as_ref().unwrap().items.iter() {
                    let axes = label.placement(m.bounds.origin()).then(f.transform);
                    let r = axes.bounds(label.extent());
                    seen.push((label.index, r.x - fold, r.right() - fold));
                }
            }
        }
        seen
    };
    let before = positions(&allowed);
    let after = positions(&normal);
    assert_eq!((before.len(), after.len()), (3, 3), "{before:?} {after:?}");
    for (old, new) in before.iter().zip(&after) {
        if old.0 == 0 {
            assert!(old.1 < 40. && old.2 > -40., "{before:?}");
            assert!((new.1 - 40.).abs() < 1e-6 || (new.2 + 40.).abs() < 1e-6, "{after:?}");
        } else {
            assert!(old.1 >= 40. || old.2 <= -40., "{before:?}");
            assert_eq!(old, new);
        }
    }
}

#[test]
fn a_horizontal_label_has_the_same_text_metrics_on_a_vertical_page() {
    let text = ":::figure{resource=\"map\"}\n::label[1914—1915]{at=\"p\"}\n:::";
    let mut image = map();
    image["anchors"] = json!([{"id":"p","x":0.5,"y":0.5,"style":"year"}]);
    let set = |mode: &str| {
        let cfg = json!({"layout":{"layoutType":"single","writingMode":mode},"locale":"zh",
            "labelStyles":[{"id":"year","fontFamily":"EB Garamond","fontSize":pages::px(14.),
                "background":ink("#ffffff"),"padding":pages::px(0.)}]});
        let view = pages::view(text, cfg, std::slice::from_ref(&image));
        let label = labels(&view).remove(0);
        assert!(label.plate.is_some() && !label.lines[0].line.writing.vertical());
        assert_eq!(label.reading(), "1914—1915");
        (label.extent(), label.lines[0].baseline(), label.bounds)
    };
    assert_eq!(set("horizontal-tb"), set("vertical-rl"));
}
