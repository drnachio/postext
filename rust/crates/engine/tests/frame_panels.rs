//! A frame's writing axes, text scale, rotation and source are independent.
use postext_engine::{
    CancellationToken, Chapter, Document, Edit, Engine, Error, FrameText, Selection, Snapshot,
    paint::{Command, Owner},
};
use serde_json::{Value, json};

const STORY: &str = "Water moves between green stones and trees. Across the river lies the village.";
const LONG: &str = "Small streams flowing from beneath a glacier to water the olive groves";
const SHORT: &str = "Reeds at sunset";
fn px(n: usize) -> Value {
    json!({"unit":"px","value":n})
}
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font(
        "EB Garamond",
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
    )
    .unwrap();
    e
}
fn card(mode: &str, rtl: bool, frame: Value, label: &str, title: &str, text: &str) -> Document {
    let mut slot = json!({"name":"body","style":"pond","width":px(536),
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(93),"y":px(156)}}});
    slot.as_object_mut().unwrap().extend(frame.as_object().unwrap().clone());
    let style = json!({"fontSize":px(30),"lineHeight":px(42),"fontFamily":"EB Garamond","firstLineIndent":px(0),
        "textAlign":"left","hyphenation":{"enabled":false},"snapToGrid":false});
    let config = json!({
        "page":{"width":px(1760),"height":px(1960)},"layout":{"layoutType":"single","writingMode":mode},
        "direction":if rtl{"rtl"}else{"ltr"},"bodyText":style,"pageTemplates":[{"id":"p","area":"trim","frames":[slot]}],
        "header":{"elements":[]},"footer":{"elements":[]},
        "calloutStyles":[{"id":"reed","padding":{"left":px(38),"right":px(23),"top":px(14),"bottom":px(21)},
            "label":{"position":"top-left","height":px(40),"paddingX":px(14),"offset":px(32),"inset":px(11),
                "fontFamily":"EB Garamond","fontWeight":400,"fontSize":px(24)},
            "titleStyle":{"fontFamily":"EB Garamond","fontSize":px(27),"fontWeight":400,"lineHeight":px(34),
                "indent":px(13),"gap":px(12),"letterSpacing":px(0),"textTransform":"none"},"body":style},
            {"id":"bank","extends":"reed"},{"id":"pond","extends":"bank"}]});
    let markdown =
        format!("::::page{{template=p}}\n:::frame{{slot=body label=\"{label}\" title=\"{title}\"}}\n{text}\n:::\n::::");
    Document::book(
        "Atlas",
        if text.contains('川') { "ja" } else { "en" },
        vec![Chapter::new("x.md", "Water", markdown.as_str())],
        config,
    )
    .unwrap()
}
fn frame(v: &Snapshot) -> &postext_engine::ComposedFrame {
    v.page(0).unwrap().composed.as_ref().unwrap().frame("body").unwrap()
}
fn eq(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}
fn source(v: &Snapshot, key: &str) -> String {
    let span = v.frame_attribute(0, "body", key).unwrap();
    v.selected_source(Selection::from(span), "").unwrap().to_string()
}

#[test]
fn label_and_title_take_depth_in_their_own_writing_axes() {
    let e = engine();
    for mode in ["horizontal-tb", "vertical-rl", "vertical-lr"] {
        let v = e.compose(&card(mode, false, json!({}), "Lake", SHORT, STORY)).unwrap();
        let f = frame(&v);
        let panel = f.panel.as_ref().unwrap();
        let surface = panel.surfaces[0].bounds;
        let tab = panel.surfaces.last().unwrap().bounds;
        let first = &v.page(0).unwrap().fragments[f.fragments.start].lines[0];
        let mode = f.writing;
        eq(mode.measure(f.rect), 536.);
        eq(mode.depth(f.rect), 197.);
        eq(mode.depth(surface), 165.);
        eq(mode.depth(tab), 40.);
        eq(mode.measure(tab), 72.208);
        assert_eq!(tab, mode.physical(f.rect, 11., 0., mode.measure(tab), 40.));
        assert_eq!(first.bounds, mode.physical(f.rect, 38., 92., first.line.natural, 42.));
        assert_eq!(first.line.measure, 475.);
        assert_eq!(f.panel_line(FrameText::Label).unwrap().line.writing, mode);
        assert_eq!(f.panel_line(FrameText::Title(0)).unwrap().line.writing, mode);
        assert!(f.panel_bounds(FrameText::Title(1)).is_none());
        assert_eq!(source(&v, "label"), "Lake");
        assert_eq!(source(&v, "title"), SHORT);
    }
}

#[test]
fn a_scaled_tab_keeps_its_physical_padding_and_the_title_can_lose_a_line() {
    let e = engine();
    for (mode, rtl) in
        [("horizontal-tb", false), ("horizontal-tb", true), ("vertical-rl", false), ("vertical-lr", false)]
    {
        let v = e
            .compose(&card(
                mode,
                rtl,
                json!({"height":px(232),"width":px(370),"fit":{"minScale":0.65}}),
                "Lake",
                LONG,
                STORY,
            ))
            .unwrap();
        let f = frame(&v);
        let panel = f.panel.as_ref().unwrap();
        eq(f.scale, 0.8);
        eq(f.overflow, 0.);
        assert_eq!(panel.title.len(), 2);
        let tab = panel.surfaces.last().unwrap().bounds;
        eq(f.writing.depth(tab), 40.);
        eq(f.writing.measure(tab), 44.208 * f.scale + 28.);
        let drawn = f.panel_bounds(FrameText::Label).unwrap();
        eq(f.writing.measure(drawn), 44.208 * f.scale);
        assert!(tab.contains(drawn.center()));
        let mut rendered = vec![];
        for command in &v.display_list(0).unwrap().commands {
            if let Command::Push(g) = command
                && matches!(g.owner, Owner::Decoration)
            {
                rendered.push(g.transform);
            }
        }
        assert!(rendered.contains(&f.transform) && rendered.contains(&f.content_transform));
        if !rtl {
            assert_eq!(panel.exchange_title_text(0).unwrap(), "Small streams flowing from beneath ");
            assert_eq!(panel.title[0].text(), "Small streams flowing from beneath");
        }
        assert_eq!(source(&v, "title"), LONG);
    }
}

#[test]
fn rotated_label_and_title_hits_recover_the_current_fence_in_both_source_encodings() {
    let e = engine();
    let mut s = e
        .session(card(
            "vertical-rl",
            false,
            json!({"rotate":21,"height":px(158),"fit":{"minScale":0.65}}),
            "Été 🏞",
            SHORT,
            STORY,
        ))
        .unwrap();
    let old = s.compose().unwrap();
    let range = old.frame_attribute(0, "body", "label").unwrap();
    assert_eq!(range.bytes().len(), "Été 🏞".len());
    assert_eq!(range.utf16().len(), 6);
    assert!(old.frame_attribute(0, "body", "missing").is_none());
    assert!(old.frame_attribute(0, "other", "title").is_none());
    let edit = Edit::new(&old, 0, range.bytes(), "Reeds");
    let cancel = CancellationToken::new();
    assert!(matches!(s.edit_with(edit.clone(), &cancel, |_| cancel.cancel()), Err(Error::Cancelled)));
    assert_eq!(s.snapshot().unwrap().revision(), old.revision());
    let new = s.edit(edit).unwrap().snapshot;
    assert!(new.pages().eq(e.compose(new.document()).unwrap().pages()));
    for (v, expected) in [(&old, "Été 🏞"), (&new, "Reeds")] {
        let f = frame(v);
        for (field, spelling) in [(FrameText::Label, expected), (FrameText::Title(0), SHORT)] {
            let b = f.panel_bounds(field).unwrap();
            assert_eq!(f.panel_hit(b.center()), Some(field));
            assert_ne!(f.panel_hit(b.origin()), Some(field));
            assert_eq!(source(v, field.attribute()), spelling);
            assert_eq!(f.panel_line(field).unwrap().text(), spelling);
        }
    }
}

#[test]
fn list_numbers_keep_their_full_gap_before_a_japanese_opening_mark() {
    let e = engine();
    for mode in ["vertical-rl", "vertical-lr"] {
        let v = e
            .compose(&card(
                mode,
                false,
                json!({"width":px(984)}),
                "小川",
                "",
                "1. 川の上流と下流。\n2. 「川の上流と下流」。\n3. （川の上流と下流）。",
            ))
            .unwrap();
        let page = v.page(0).unwrap();
        let starts: Vec<_> = page
            .frame_content("body")
            .unwrap()
            .iter()
            .flat_map(|f| f.lines.iter())
            .filter(|l| l.role == postext_engine::vdt::LineRole::Body)
            .map(|l| l.bounds.y)
            .collect();
        assert_eq!(starts.len(), 3);
        eq(starts[0], starts[1]);
        eq(starts[0], starts[2]);
    }
}

#[test]
fn a_latin_story_in_an_rtl_box_can_tighten_to_three_lines() {
    let e = engine();
    for rtl in [true, false] {
        let v = e
            .compose(&card("horizontal-tb", rtl, json!({"width":px(370),"direction":"rtl"}), "Lake", SHORT, STORY))
            .unwrap();
        let page = v.page(0).unwrap();
        let lines = &page.frame_content("body").unwrap()[0].lines;
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text(), "Water moves between green");
        assert!(lines.iter().all(|l| l.line.rtl));
        eq(frame(&v).rect.height, 239.);
    }
}
