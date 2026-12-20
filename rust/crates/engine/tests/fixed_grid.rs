//! Placement, wrapping, edits and row clipping through the public VDT.
//! Coordinates correspond to the paired controls in cards.mjs.
use postext_engine::{Chapter, ComposedFrame, Document, Edit, Engine, Rect, Session, Snapshot, merge_config};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const LINE: &str = "The valley follows the river all the way to the sea.";
fn px(v: i32) -> Value {
    json!({"unit":"px","value":v})
}

fn source(captions: &[&str], note: bool) -> String {
    let mut text = "::::page{template=p}\n".to_owned();
    for (i, s) in captions.iter().enumerate() {
        text.push_str(&format!(
            ":::frame{{slot=photo}}\n{}. By the shore.\n\n:::frame{{slot=caption}}\n{s}\n:::\n",
            i + 1
        ));
        if note {
            text.push_str(":::frame{slot=note}\nPlace.\n:::\n");
        }
        text.push_str(":::\n\n");
    }
    text.push_str("::::");
    text
}
fn anchor(to: &str, edge: &str, x: i32, y: i32) -> Value {
    json!({"placement":{"anchor":{"to":to,"edge":edge},"offset":{"x":px(x),"y":px(y)}}})
}
fn grid(text: &str, main: Value, caption: Value, height: i32, note: bool) -> Session {
    let mut e = Engine::new();
    e.register_font("EB Garamond", FACE).unwrap();
    let mut frames = vec![
        merge_config(&json!({"name":"photo"}), &main),
        merge_config(&merge_config(&json!({"name":"caption"}), &anchor("#photo", "below", 0, 10)), &caption),
    ];
    let order = if note {
        frames.push(merge_config(&json!({"name":"note"}), &anchor("#caption", "below", 5, 9)));
        vec!["photo", "note", "caption"]
    } else {
        vec!["photo", "caption"]
    };
    let config = json!({
        "page":{"width":px(1200),"height":px(1440)},"header":{"elements":[]},"footer":{"elements":[]},
        "layout":{"layoutType":"single"},
        "bodyText":{"textAlign":"left","fontFamily":"EB Garamond","fontSize":px(26),"lineHeight":px(32),
            "firstLineIndent":px(0),"hyphenation":{"enabled":false}},
        "pageTemplates":[{"id":"p","area":"trim","frames":frames,"groups":[{
            "name":"cards","kind":"grid","columns":3,"columnGap":px(14),"rowGap":px(27),
            "repeat":{"frames":order},
            "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(72),"y":px(88)},
             "size":{"width":px(739),"height":px(height)}}
        }]}]
    });
    e.session(Document::book("Atlas", "en", vec![Chapter::new("x.md", "", text)], config).unwrap()).unwrap()
}
fn frame<'a>(doc: &'a Snapshot, name: &str) -> &'a ComposedFrame {
    doc.page(0).unwrap().composed.as_ref().unwrap().frame(name).unwrap()
}

#[test]
fn the_column_is_the_measure_before_shaping_and_after_an_edit() {
    let text = source(&["Ash.", LINE, "Fir.", "Maple."], false);
    let make = |text: &str| grid(text, json!({}), json!({}), 1030, false);
    let mut work = make(&text);
    let old = work.compose().unwrap();
    let rect = frame(&old, "caption[2]").rect;
    assert_eq!(rect, Rect::new(323., 130., 237., 96.));
    assert_eq!(frame(&old, "photo[1]").rect.height, 96.);
    assert_eq!(frame(&old, "photo[4]").rect.y, 253.);
    let at = text.find(LINE).unwrap();
    let start = old.frame_source(0, "caption[2]").unwrap().start.utf8;
    assert_eq!(at, start);
    let new = work.edit(Edit::new(&old, 0, start..start + LINE.len(), "Birch.")).unwrap().snapshot;
    assert_eq!(frame(&new, "caption[2]").rect, Rect::new(323., 130., 237., 32.));
    assert_eq!(frame(&new, "photo[4]").rect.y, 189.);
    assert_eq!(frame(&old, "caption[2]").rect, rect);
    let cold = make(&text.replace(LINE, "Birch.")).compose().unwrap();
    assert!(cold.pages().eq(new.pages()));
    assert_eq!(cold.frame_source(0, "photo[4]"), new.frame_source(0, "photo[4]"));
}

#[test]
fn a_label_can_reach_above_its_primary_and_target_a_later_declaration() {
    let fixed = json!({"height":px(88)});
    let text = source(&["Ash."], false);
    let above = merge_config(&anchor("#photo", "top-left", -2, -21), &json!({"width":px(178)}));
    let v = grid(&text, fixed.clone(), above, 1030, false).compose().unwrap();
    assert_eq!(frame(&v, "photo[1]").rect, Rect::new(72., 109., 237., 88.));
    assert_eq!(frame(&v, "caption[1]").rect, Rect::new(70., 88., 178., 32.));
    let text = source(&["Ash."], true);
    let v = grid(&text, fixed, anchor("#photo", "below", 11, 15), 1030, true).compose().unwrap();
    assert_eq!(frame(&v, "caption[1]").rect, Rect::new(83., 191., 226., 32.));
    assert_eq!(frame(&v, "note[1]").rect, Rect::new(88., 232., 221., 32.));
}

#[test]
fn a_centered_pill_uses_its_own_text_advance_and_honors_the_limit() {
    let text = source(&["Ash.", LINE, "Fir."], false);
    let mut auto = anchor("#photo", "bottom", 0, 7);
    auto["width"] = "auto".into();
    auto["maxWidth"] = px(160);
    let v = grid(&text, json!({"height":px(88)}), auto, 1030, false).compose().unwrap();
    for (i, width) in [46.01, 160., 34.596].into_iter().enumerate() {
        let a = frame(&v, &format!("photo[{}]", i + 1)).rect;
        let b = frame(&v, &format!("caption[{}]", i + 1)).rect;
        assert!((b.width - width).abs() < 1e-8);
        assert!((b.center().x - a.center().x).abs() < 1e-8);
        assert!((b.bottom() - (a.bottom() + 7.)).abs() < 1e-8);
    }
}

#[test]
fn clipping_changes_both_the_scale_and_the_next_sibling_position() {
    let text = source(&["Ash.", LINE, "Fir.", "Ash.", LINE], false);
    let v = grid(&text, json!({}), json!({}), 137, false).compose().unwrap();
    let first = frame(&v, "caption[1]");
    assert!((first.scale - 0.9).abs() < 1e-8);
    assert!((first.rect.y - 194.8).abs() < 1e-8);
    assert!((first.rect.height - 28.8).abs() < 1e-8);
    assert_eq!(first.overflow, 0.);
    assert!((frame(&v, "caption[2]").scale - 0.975).abs() < 1e-8);
    assert_eq!(frame(&v, "photo[4]").rect.height, 0.);
    assert!(frame(&v, "photo[4]").overflow > 0.);
}

#[test]
fn emptying_a_separate_caption_removes_its_cell_without_renaming_the_siblings() {
    let source = "::::page{template=p}\n:::frame{slot=photo}\nTree.\n:::\n:::frame{slot=caption}\nLeaf.\n:::\n:::frame{slot=photo}\nBay.\n:::\n::::";
    let make = |input: &str| grid(input, json!({}), json!({}), 1030, false);
    let at = source.find("Leaf.").unwrap();
    let mut work = make(source);
    let original = work.compose().unwrap();
    let old_x = frame(&original, "photo[3]").rect.x;
    let edit = Edit::new(&original, 0, at..at + 5, "");
    let changed = work.edit(edit).unwrap();
    let current = &changed.snapshot;
    assert_eq!(frame(current, "photo[3]").rect.x, old_x - 251.);
    assert_eq!(frame(&original, "photo[3]").rect.x, old_x);
    assert!(current.page(0).unwrap().composed.as_ref().unwrap().frame("caption[2]").is_none());
    let fresh = make(&source.replace("Leaf.", "")).compose().unwrap();
    assert!(fresh.pages().eq(current.pages()));
    assert_eq!(fresh.diagnostics(), current.diagnostics());
    let restored = work.edit(Edit::new(current, 0, at..at, "Leaf.")).unwrap().snapshot;
    assert!(restored.pages().eq(original.pages()));
}
