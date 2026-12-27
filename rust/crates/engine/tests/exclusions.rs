//! Exclusions remain independent of text source, caret and graphic operations.
use postext_engine::{
    CONFIG_VERSION, CancellationToken, Chapter, Document, Edit, Engine, Error, OpenOptions, Selection, Snapshot,
    paint::Command,
};
use serde_json::{Value, json};

const TEXT: &str = "In the middle course, farmers open small canals so the river water runs between the rows. Without it, tomatoes and lettuces would not grow in summer. A single canal can carry water for many kilometres.";
fn px(n: usize) -> Value {
    json!({"unit":"px","value":n})
}
fn place(x: usize, y: usize) -> Value {
    json!({"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(x),"y":px(y)}})
}
fn engine() -> Engine {
    let mut e = Engine::new();
    for family in ["EB Garamond", "Lora", "Open Sans"] {
        e.register_font(family, include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice())
            .unwrap();
    }
    e
}
fn frames() -> Vec<Value> {
    vec![
        json!({"name":"body","width":px(500),"height":px(1430),"placement":place(72,80)}),
        json!({"name":"mask","width":px(134),"height":px(161),"placement":place(72,80),"exclude":"push","layer":2}),
    ]
}
fn book(frames: Vec<Value>, picture: Option<Value>, rtl: bool) -> (String, Document) {
    book_mode(frames, picture, rtl, "horizontal-tb")
}
fn book_mode(frames: Vec<Value>, picture: Option<Value>, rtl: bool, mode: &str) -> (String, Document) {
    let config = json!({
        "page":{"width":px(1830),"height":px(1820)},
        "layout":{"layoutType":"single","writingMode":mode,"wrap":{"gap":px(0)}},
        "direction":if rtl {"rtl"}else{"ltr"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),"firstLineIndent":px(0),
            "textAlign":"left","snapToGrid":false,"hyphenation":{"enabled":false}},
        "pageTemplates":[{"id":"p","area":"trim","frames":frames}]
    });
    let last = if picture.is_some() { "\n\n::resource{id=\"pic\" slot=mask}" } else { "" };
    let text = format!("::::page{{template=p}}\n:::frame{{slot=body}}\n{TEXT}\n:::{last}\n::::");
    let manifest = json!({"id":"water","name":"Water","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"sample.md","title":"Sample"}],"config":config,"resources":picture.into_iter().collect::<Vec<_>>()});
    let doc = OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("sample.md", "Sample", text.as_str())], Default::default())
        .unwrap();
    (text, doc)
}
fn body(s: &Snapshot) -> &postext_engine::Fragment {
    &s.page(0).unwrap().frame_content("body").unwrap()[0]
}
fn check(v: &Snapshot, text: &str) {
    let mut parts = vec![];
    for page in v.pages() {
        for name in ["body", "tail"] {
            for f in page.frame_content(name).unwrap_or_default() {
                for l in f.lines.iter() {
                    let r = v.line_source(f, l).unwrap();
                    let selection = Selection::from(r);
                    assert_eq!(v.selected_source(selection, "").unwrap(), l.text());
                    assert!(v.highlights(&[selection]).unwrap().iter().any(|h| h.location.page == page.index));
                    let hit = v.hit_test(page.index, f.transform.apply(l.advance_bounds().center())).unwrap();
                    assert_eq!(hit.block, f.block);
                    parts.push(l.text());
                }
            }
        }
    }
    assert_eq!(parts.join(" "), text);
}

#[test]
fn the_first_and_last_affected_lines_survive_an_edit_and_cancellation() {
    let (src, doc) = book(frames(), None, false);
    let e = engine();
    let mut session = e.session(doc).unwrap();
    let old = session.compose().unwrap();
    let lines = &body(&old).lines;
    assert_eq!(lines[0].text(), "In the middle course, farmers");
    assert_eq!(lines[3].bounds.x, 206.);
    assert_eq!(lines[4].bounds.x, 72.);
    check(&old, TEXT);
    let i = src.find("farmers").unwrap();
    let edit = Edit::new(&old, 0, i..i + 7, "farmers from the café");
    let token = CancellationToken::new();
    assert!(matches!(session.edit_with(edit.clone(), &token, |_| token.cancel()), Err(Error::Cancelled)));
    assert_eq!(session.snapshot().unwrap().revision(), old.revision());
    let new = session.edit(edit.clone()).unwrap().snapshot;
    assert_eq!(session.edit(edit).unwrap_err(), Error::StaleRevision);
    let fresh = e.compose(new.document()).unwrap();
    assert!(new.pages().eq(fresh.pages()));
    assert_eq!(new.diagnostics(), fresh.diagnostics());
    check(&old, TEXT);
    check(&new, &TEXT.replace("farmers", "farmers from the café"));
}

#[test]
fn preserve_the_last_line_before_a_threaded_or_repeated_cut() {
    let e = engine();
    for receiver in [0, 370, 500] {
        let mut f = frames();
        f[0]["height"] = px(168);
        if receiver != 0 {
            f[0]["next"] = json!("tail");
            f.push(json!({"name":"tail","width":px(receiver),"height":px(1380),"placement":place(705,80)}));
        } else {
            f[0]["overflow"] = json!({"continueIn":"next-page","mark":false});
        }
        let (_, doc) = book(f, None, false);
        let v = e.compose(&doc).unwrap();
        assert_eq!(body(&v).lines.last().unwrap().text(), "Without it, tomatoes and");
        check(&v, TEXT);
    }
}

#[test]
fn overlapping_insets_accumulate_and_late_boxes_keep_the_first_line() {
    let mut f = frames();
    f.push(json!({"name":"side","width":px(78),"height":px(221),"placement":place(494,80),"exclude":"push","layer":2}));
    let (_, doc) = book(f, None, false);
    let v = engine().compose(&doc).unwrap();
    let lines = &body(&v).lines;
    assert_eq!(lines[0].bounds.x, 206.);
    assert_eq!(lines[0].line.measure, 288.);
    assert_eq!(lines[4].line.measure, 422.);
    assert_eq!(lines[6].line.measure, 500.);
    check(&v, TEXT);
}

#[test]
fn visual_text_stays_on_the_free_side_of_a_mirrored_page() {
    let e = engine();
    for x in [72, 438] {
        let mut f = frames();
        f[1]["placement"] = place(x, 80);
        let (_, doc) = book(f, None, true);
        let v = e.compose(&doc).unwrap();
        let mask = v.page(0).unwrap().composed.as_ref().unwrap().frame("mask").unwrap().rect;
        for l in &body(&v).lines[..4] {
            assert!(!mask.intersects(l.advance_bounds()));
            assert_eq!(l.line.measure, 366.);
        }
        check(&v, TEXT);
    }
}

fn graphic(points: Value) -> Value {
    json!({"id":"pic","typeId":"figure","kind":"svg","caption":"","altText":"River",
        "svg":{"fileId":"image.svg","width":400,"height":400},"placement":{"position":"here"},"contour":{"points":points}})
}
fn picture_frames() -> Vec<Value> {
    let mut f = frames();
    f[1]["width"] = px(194);
    f[1].as_object_mut().unwrap().remove("height");
    f[1]["wrap"] = json!("contour");
    f
}
#[test]
fn declared_shape_clears_the_picture_and_the_full_caption_band() {
    let image = graphic(json!([{"x":0.5,"y":0},{"x":1,"y":0.5},{"x":0.5,"y":1},{"x":0,"y":0.5}]));
    let (_, doc) = book(picture_frames(), Some(image), false);
    let v = engine().compose(&doc).unwrap();
    let lines = &body(&v).lines;
    for (l, x) in lines.iter().zip([211.4472, 253.1184, 266., 237.2104, 266.]) {
        assert!((l.bounds.x - x).abs() < 1e-6);
    }
    assert!(v.diagnostics().iter().all(|d| d.code != "textWrap"));
    assert_eq!(
        v.display_list(0).unwrap().commands.iter().filter(|c| matches!(c,Command::Image(i) if &*i.id=="pic")).count(),
        1
    );
}

#[test]
fn use_only_a_trace_of_the_current_bitmap_at_the_requested_threshold() {
    let mut img = graphic(Value::Null);
    img["kind"] = json!("bitmap");
    img.as_object_mut().unwrap().remove("svg");
    img["bitmap"] = json!({"fileId":"image.png","format":"png","width":400,"height":400,"resolution":200});
    img["contour"] = json!({"traced":{"fileId":"image.png","rows":2,"threshold":0.5,"spans":[0.,0.25,0.,1.]}});
    let e = engine();
    let v = e.compose(&book(picture_frames(), Some(img.clone()), false).1).unwrap();
    assert_eq!(body(&v).lines[0].bounds.x, 120.5);
    assert_eq!(body(&v).lines[2].bounds.x, 266.);
    for (key, value) in [("fileId", json!("old.png")), ("threshold", json!(0.7)), ("rows", json!(1))] {
        let mut changed = img.clone();
        changed["contour"]["traced"][key] = value;
        let v = e.compose(&book(picture_frames(), Some(changed), false).1).unwrap();
        assert_eq!(body(&v).lines[0].bounds.x, 266.);
        let missing: Vec<_> = v.diagnostics().iter().filter(|d| d.code == "textWrap").collect();
        assert_eq!(missing.len(), 1);
        assert!(missing[0].message.contains("noContour"));
        assert!(missing[0].source.is_some());
        assert_eq!(missing[0].page, Some(0));
    }
}

/// Text runs round the opaque part of a picture that brings no outline.
#[cfg(feature = "raster")]
#[test]
fn the_outline_of_a_transparent_picture_is_traced_from_its_file() {
    const PNG: &[u8] =
        b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x08\x00\x00\x00\x08\x08\
        \x06\x00\x00\x00\xc4\x0f\xbe\x8b\x00\x00\x00\x19\x49\x44\x41\x54\x78\xda\x63\x88\xb2\x91\xfb\x0f\xc5\
        \x1a\xd8\x30\x03\x7d\x15\x60\xc5\x74\x50\x00\x00\xb4\x2c\x58\x99\xe3\x0b\xa9\x7a\x00\x00\x00\x00\x49\
        \x45\x4e\x44\xae\x42\x60\x82";
    let (text, plain) = book(picture_frames(), None, false);
    let open = |contour: Value| {
        let mut pic = json!({"id":"pic","typeId":"figure","kind":"bitmap","caption":"","altText":"River",
            "file":"resources/river.png","width":400,"height":400,"placement":{"position":"here"}});
        if !contour.is_null() {
            pic["contour"] = contour;
        }
        let manifest = json!({"id":"water","name":"Water","version":2,"locale":"en","configVersion":CONFIG_VERSION,
            "chapters":[{"file":"sample.md","title":"Sample"}],"config":plain.config(),"resources":[pic]});
        let text = text.replace("\n::::", "\n\n::resource{id=\"pic\" slot=mask}\n::::").replacen(
            "\n\n::resource{id=\"pic\" slot=mask}\n::::page",
            "\n::::page",
            1,
        );
        let files = [("resources/river.png".to_owned(), std::sync::Arc::from(PNG))].into_iter().collect();
        OpenOptions::default()
            .from_parts(manifest, vec![Chapter::new("sample.md", "Sample", text.as_str())], files)
            .unwrap()
    };
    let e = engine();
    let starts = |contour: Value| {
        let v = e.compose(&open(contour)).unwrap();
        [0, 2].map(|i| body(&v).lines[i].bounds.x)
    };
    assert_eq!(starts(Value::Null), [120.5, 266.]);
    // A trace of another file is made again, and a low threshold sees it all.
    let old = json!({"traced":{"fileId":"old.png","rows":1,"threshold":0.5,"spans":[0.,1.]}});
    assert_eq!(starts(old), [120.5, 266.]);
    assert_eq!(starts(json!({"threshold":0.1})), [266., 266.]);
    assert_eq!(starts(json!({"alpha":false})), [266., 266.]);
}

fn small_frame(limit: usize, fit: Value) -> Vec<Value> {
    let mut frames = picture_frames();
    frames[1]["height"] = px(limit);
    frames[1]["placement"] = place(378, 80);
    frames[1]["fit"] = fit;
    frames
}

#[test]
fn the_largest_picture_that_fits_preserves_the_caption_and_edit_address() {
    use postext_engine::{Target, vdt::Object};
    let img = graphic(json!([{"x":1,"y":0},{"x":1,"y":1},{"x":0,"y":1}]));
    let e = engine();
    let (src, doc) = book(small_frame(136, json!({"imageMinScale":0.3})), Some(img.clone()), false);
    let mut session = e.session(doc).unwrap();
    let v = session.compose().unwrap();
    let page = v.page(0).unwrap();
    let frame = page.composed.as_ref().unwrap().frame("mask").unwrap();
    assert!(frame.contour_wrap);
    assert_eq!(frame.scale, 1.);
    assert_eq!(frame.overflow, 0.);
    let fig = &page.frame_content("mask").unwrap()[0];
    let Object::Image(picture) = fig.object.as_deref().unwrap() else { panic!("missing picture") };
    let painted = v.display_list(0).unwrap();
    assert!(painted.commands.iter().any(|c| matches!(c,Command::Image(i) if *i==picture)));
    assert!((picture.bounds.width - 67.9).abs() < 1e-8);
    assert!((fig.bounds.height - 133.9).abs() < 1e-8);
    assert_eq!(v.hit_test(0, fig.transform.apply(picture.bounds.center())).unwrap().target, Target::Image);
    let control = e.compose(&book(small_frame(136, json!({"scaleImages":false})), Some(img), false).1).unwrap();
    let before = &control.page(0).unwrap().frame_content("mask").unwrap()[0];
    assert_eq!(before.lines[0].line, fig.lines[0].line);
    assert!((before.lines[0].bounds.y - fig.lines[0].bounds.y - 126.1).abs() < 1e-8);
    assert_ne!(body(&control).lines[0].text(), body(&v).lines[0].text());
    let start = src.find("farmers").unwrap();
    let edit = Edit::new(&v, 0, start..start + 7, "farmers from Spain");
    let token = CancellationToken::new();
    assert!(matches!(session.edit_with(edit.clone(), &token, |_| token.cancel()), Err(Error::Cancelled)));
    let modified = session.edit(edit).unwrap().snapshot;
    let fresh = e.compose(modified.document()).unwrap();
    assert!(modified.pages().eq(fresh.pages()));
    assert_eq!(modified.diagnostics(), fresh.diagnostics());
    assert_eq!(v.page(0).unwrap().frame_content("mask").unwrap()[0].bounds, fig.bounds);
}

#[test]
fn the_default_floor_oversets_and_growing_keeps_the_full_picture() {
    use postext_engine::vdt::Object;
    let e = engine();
    let image = graphic(Value::Null);
    for (fit, grow, height, overflow) in [
        (json!({}), false, 155.2, 85.2),
        (json!({"imageMinScale":0.313}), false, 60.722, 0.),
        (json!({"scaleImages":false}), false, 194., 124.),
        (json!({}), true, 194., 0.),
    ] {
        let minimum = fit["imageMinScale"].is_number();
        let mut f = small_frame(if minimum { 126 } else { 136 }, fit);
        if grow {
            f[1]["maxHeight"] = px(440);
        }
        let v = e.compose(&book(f, Some(image.clone()), false).1).unwrap();
        let page = v.page(0).unwrap();
        let frame = page.composed.as_ref().unwrap().frame("mask").unwrap();
        let fig = &page.frame_content("mask").unwrap()[0];
        let Object::Image(img) = fig.object.as_deref().unwrap() else { panic!("missing image") };
        assert!((img.bounds.height - height).abs() < 1e-8);
        let expected = if minimum { 0.722 } else { overflow };
        assert!((frame.overflow - expected).abs() < 1e-8);
        assert_eq!(page.composed.as_ref().unwrap().overflowing_frames().count(), usize::from(expected > 0.5));
        if grow {
            assert_eq!(frame.rect.height, 260.);
        }
    }
}

#[test]
fn the_exchange_space_after_an_emergency_break_has_no_ink_or_selection() {
    let mut f = frames();
    f[1]["width"] = px(500);
    f[1]["height"] = px(83);
    let (_, doc) = book(f, None, false);
    let v = engine().compose(&doc).unwrap();
    let b = body(&v);
    for (l, drawn, sent) in [(&b.lines[0], "I", "I"), (&b.lines[1], "n", "n ")] {
        assert_eq!(l.text(), drawn);
        assert!(l.line.plain_fallback);
        assert_eq!(v.exchange_line_text(b, l), sent);
        assert_eq!(l.line.glyphs.len(), 1);
        assert!(!l.line.hyphenated);
        let source = v.line_source(b, l).unwrap();
        assert_eq!(v.selected_source(Selection::from(source), "").unwrap(), drawn);
    }
    assert_eq!(b.lines[1].line.source, 1..2);
    assert_eq!(b.lines[2].line.source.start, 3);
}

#[test]
fn a_formatted_division_has_no_manuscript_character_and_needs_space() {
    let e = engine();
    for (free, expected) in [(25, "I-"), (7, "In"), (0, "In")] {
        let mut f = frames();
        f[1]["width"] = px(500 - free);
        f[1]["height"] = px(83);
        let (src, doc) = book(f, None, false);
        let mut session = e.session(doc).unwrap();
        let old = session.compose().unwrap();
        let i = src.find(TEXT).unwrap();
        let v = session.edit(Edit::new(&old, 0, i..i + 2, "*In*")).unwrap().snapshot;
        let l = &body(&v).lines[0].line;
        assert_eq!(&*l.text, expected);
        assert_eq!(l.hyphenated, free == 25);
        assert!(!l.plain_fallback);
        if l.hyphenated {
            assert_eq!(l.glyphs.last().unwrap().source(), 2..2);
            assert_eq!(body(&v).lines[1].text(), "n");
        }
        let fresh = e.compose(v.document()).unwrap();
        assert!(v.pages().eq(fresh.pages()));
    }
}

#[test]
fn a_forced_break_carries_line_insets_and_keeps_the_authored_short_line() {
    let first = "Going through the *small towns* of the **valley**, the road passes the old school and crosses the river near the market.";
    let tail = "A river changes its course between seasons. At the bend, a footpath leads across the fields and up to a row of houses.";
    let e = engine();
    let mut f = frames();
    f[1]["placement"] = place(438, 80);
    let (src, doc) = book(f, None, false);
    let mut session = e.session(doc).unwrap();
    let old = session.compose().unwrap();
    let i = src.find(TEXT).unwrap();
    let v = session.edit(Edit::new(&old, 0, i..i + TEXT.len(), &format!("{first}  \n{tail}"))).unwrap().snapshot;
    let b = body(&v);
    assert_eq!(b.lines.len(), 8);
    assert_eq!(b.lines[4].text(), "market.");
    assert_eq!(b.lines[5].text(), "A river changes its course between");
    assert_eq!(b.lines[7].text(), "across the fields and up to a row of houses.");
    assert_eq!(b.lines[4].line.source.end, first.len());
    assert_eq!(b.lines[5].line.source.start, first.len() + 3);
    for (i, l) in b.lines.iter().enumerate() {
        assert_eq!(l.line.measure, if i < 4 { 366. } else { 500. });
    }
    let fresh = e.compose(v.document()).unwrap();
    assert!(v.pages().eq(fresh.pages()));
    check(&old, TEXT);
}

#[test]
fn masked_vertical_lines_stack_in_the_declared_direction() {
    use postext_engine::WritingMode;
    let e = engine();
    for (mode, writing, step) in
        [("vertical-lr", WritingMode::VerticalLr, 42.), ("vertical-rl", WritingMode::VerticalRl, -42.)]
    {
        let (_, doc) = book_mode(frames(), None, false, mode);
        let v = e.compose(&doc).unwrap();
        let data = v.page(0).unwrap().composed.as_ref().unwrap();
        let mask = data.frame("mask").unwrap().rect;
        assert_eq!(data.frame("body").unwrap().writing, writing);
        let b = body(&v);
        let mut last: Option<f64> = None;
        for (i, l) in b.lines.iter().enumerate() {
            let rect = b.transform.bounds(l.advance_bounds());
            assert!(!mask.intersects(rect), "{mode} {i} {rect:?} {mask:?}");
            assert_eq!(l.line.measure, if i < 4 { 366. } else { 500. });
            if let Some(x) = last {
                assert!((rect.x - x - step).abs() < 1e-6);
            }
            last = Some(rect.x);
        }
        check(&v, TEXT);
    }
}

fn receivers(mask: usize, width: usize, route: bool, rtl: bool) -> (String, Document) {
    let story = format!("At noon.  \nAll is well.\n\n{TEXT}\n\n{TEXT}");
    let src = format!("::::page{{template=p}}\n:::frame{{slot=body}}\n{story}\n:::\n::::");
    let mut tail = json!({"name":"tail","width":px(width),"height":px(1270),"placement":place(705,80)});
    if route {
        tail["overflow"] = json!({"continueIn":"template:more","mark":false});
        tail["height"] = px(336);
    }
    let frames = json!([
        {"name":"body","next":"tail","width":px(500),"height":px(84),"placement":place(72,80)},
        tail,
        {"name":"mask","width":px(134),"height":px(160),"placement":place(mask,80),"exclude":"push","layer":2}
    ]);
    let config = json!({
        "page":{"width":px(1830),"height":px(1820)},
        "layout":{"layoutType":"single","wrap":{"gap":px(6)}},
        "direction":if rtl {"rtl"}else{"ltr"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),
            "firstLineIndent":px(0),"textAlign":"left","snapToGrid":false,"hyphenation":{"enabled":false}},
        "pageTemplates":[{"id":"p","area":"trim","frames":frames},
            {"id":"more","area":"trim","frames":[
                {"name":"tail","flow":true,"width":px(500),"height":px(1450),"placement":place(705,80)}
            ]}]
    });
    let doc = Document::book("Rivers", "en", vec![Chapter::new("one.md", "", src.as_str())], config).unwrap();
    (src, doc)
}

#[test]
fn the_next_frame_uses_its_own_insets_even_at_the_same_measure() {
    let e = engine();
    for width in [500, 410] {
        for route in [false, true] {
            for rtl in [false, true] {
                let (_, doc) = receivers(705, width, route, rtl);
                let v = e.compose(&doc).unwrap();
                assert_eq!(v.page_count(), if route { 2 } else { 1 });
                assert_eq!(body(&v).lines[0].text(), "At noon.");
                let page = v.page(0).unwrap();
                let tail = &page.frame_content("tail").unwrap()[0];
                assert_eq!(tail.first_line, 0);
                assert!(tail.lines.len() >= 5);
                for (i, l) in tail.lines.iter().enumerate() {
                    let bounds = l.advance_bounds();
                    if rtl {
                        let edge = 1830. - 705. - if i < 4 { 140. } else { 0. };
                        assert!(bounds.right() <= edge + 0.01, "{i} {bounds:?} {edge}");
                    } else {
                        assert_eq!(bounds.x, if i < 4 { 845. } else { 705. });
                    }
                }
                check(&v, &format!("At noon. All is well. {TEXT} {TEXT}"));
            }
        }
    }
}

#[test]
fn leaving_a_mask_restores_the_next_paragraph_and_keeps_old_edits_queryable() {
    let e = engine();
    let (src, doc) = receivers(72, 500, false, false);
    let mut session = e.session(doc).unwrap();
    let old = session.compose().unwrap();
    assert_eq!(body(&old).lines[0].bounds.x, 212.);
    let tail = &old.page(0).unwrap().frame_content("tail").unwrap()[0];
    assert_eq!(tail.lines[0].bounds.x, 705.);
    assert_eq!(tail.lines[1].bounds.x, 705.);
    let start = src.find("farmers").unwrap();
    let edit = Edit::new(&old, 0, start..start + 7, "farmers from Lima");
    let cancel = CancellationToken::new();
    assert!(matches!(session.edit_with(edit.clone(), &cancel, |_| cancel.cancel()), Err(Error::Cancelled)));
    assert_eq!(session.snapshot().unwrap().revision(), old.revision());
    let after = session.edit(edit).unwrap().snapshot;
    let fresh = e.compose(after.document()).unwrap();
    assert!(after.pages().eq(fresh.pages()));
    assert_eq!(after.diagnostics(), fresh.diagnostics());
    let plain = format!("At noon. All is well. {TEXT} {TEXT}");
    check(&after, &plain.replacen("farmers", "farmers from Lima", 1));
    check(&old, &plain);
}

#[test]
fn a_continued_paragraph_respects_the_mask_at_its_first_unread_word() {
    let e = engine();
    for width in [500, 410, 590] {
        for rtl in [false, true] {
            let make = |push| {
                let mut fs = frames();
                fs[0]["height"] = px(126);
                fs[0]["next"] = json!("tail");
                fs[1]["placement"] = place(705, 80);
                fs[1]["exclude"] = if push { json!("push") } else { json!("none") };
                fs.push(json!({"name":"tail","width":px(width),"height":px(1270),"placement":place(705,80)}));
                book(fs, None, rtl)
            };
            let (src, doc) = make(true);
            let mut session = e.session(doc).unwrap();
            let old = session.compose().unwrap();
            assert_eq!(body(&old).lines.len(), 3);
            let free = e.compose(&make(false).1).unwrap();
            assert_eq!(body(&free).lines, body(&old).lines);
            let page = old.page(0).unwrap();
            let tail = &page.frame_content("tail").unwrap()[0];
            assert_eq!(tail.first_line, 3);
            assert!(tail.lines.len() >= 2);
            for (i, l) in tail.lines.iter().enumerate() {
                let b = l.advance_bounds();
                if rtl {
                    assert!(b.right() <= 1830. - 705. - if i < 4 { 134. } else { 0. } + 0.01, "{b:?}");
                } else {
                    assert_eq!(b.x, if i < 4 { 839. } else { 705. });
                }
            }
            check(&old, TEXT);
            let start = src.find("tomatoes").unwrap();
            let snapshot = session.edit(Edit::new(&old, 0, start..start + 8, "carrots and onions")).unwrap().snapshot;
            assert!(snapshot.pages().eq(e.compose(snapshot.document()).unwrap().pages()));
            check(&old, TEXT);
            check(&snapshot, &TEXT.replace("tomatoes", "carrots and onions"));
        }
    }
}
