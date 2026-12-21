use super::{Point, Target, Value, json, view};

#[test]
fn the_clicked_band_and_the_adjacent_lines_advance_are_distinct_targets() {
    for mode in ["horizontal-tb", "vertical-rl", "vertical-lr"] {
        let doc = view(
            "I  \nThis is a longer line.",
            "en",
            json!({"layout":{"layoutType":"single","writingMode":mode},
                "bodyText":{"textAlign":"left","firstLineIndent":{"value":0,"unit":"px"}}}),
        );
        let f = &doc.page(0).unwrap().fragments[0];
        let first = f.lines[0].advance_bounds();
        let second = f.lines[1].advance_bounds();
        let p = if mode == "horizontal-tb" {
            Point::new(second.center().x, first.center().y)
        } else {
            Point::new(first.center().x, second.center().y)
        };
        assert!(f.bounds.contains(p) && !first.contains(p));
        let p = f.transform.apply(p);
        assert!(matches!(doc.hit_test(0, p).unwrap().target, Target::Fragment), "{mode}");
        let at = doc.caret_at(0, p).unwrap();
        assert_eq!(at.line.line, 0, "{mode}");
        assert_eq!(doc.nearest_caret(0, p).unwrap().line.line, 1, "{mode}");
        assert!(doc.caret_at(0, Point::ZERO).is_none());
    }
}

#[test]
fn a_rotated_frame_uses_the_local_block_axis_and_the_earlier_row_on_a_shared_edge() {
    let source = "::::page{template=p}\n:::frame{slot=a}\nI  \nThis is a longer line.\n:::\n::::";
    let px = |value| json!({"unit":"px","value":value});
    for degrees in [-23, 0, 29] {
        let doc = view(
            source,
            "en",
            json!({
                "layout":{"layoutType":"single"},
                "bodyText":{"textAlign":"left","fontSize":px(18),"lineHeight":px(24),"firstLineIndent":px(0)},
                "pageTemplates":[{"id":"p","frames":[{"name":"a","rotate":degrees,
                    "width":px(300),"height":px(170),
                    "placement":{"offset":{"x":px(90),"y":px(140)}}}]}]
            }),
        );
        let f = &doc.page(0).unwrap().fragments[0];
        let a = f.lines[0].advance_bounds();
        let b = f.lines[1].advance_bounds();
        let click = |y| doc.caret_at(0, f.transform.apply(Point::new(b.center().x, y))).unwrap().line.line;
        assert_eq!(click(a.center().y), 0, "rotation {degrees}");
        assert_eq!(click(b.center().y), 1, "rotation {degrees}");
        if degrees == 0 {
            assert_eq!(a.bottom(), b.y);
            assert_eq!(click(b.y), 0);
            assert_eq!(click(b.y + 0.001), 1);
        }
    }
}

#[test]
fn receiver_clicks_match_the_editor_and_retain_exact_hits_and_drag_snapping() {
    const INPUTS: &str = include_str!("../../../../migration/baseline/composed/line-clicks.ndjson");
    const BEFORE: &str = include_str!("../../../../migration/results/composed/line-clicks-before.ndjson");
    let mut count = 0;
    for (raw, old) in INPUTS.lines().zip(BEFORE.lines()) {
        let req: Value = serde_json::from_str(raw).unwrap();
        let old: Value = serde_json::from_str(old).unwrap();
        let key = req["key"].as_str().unwrap();
        assert_eq!(key, old["key"]);
        let doc = view(req["markdown"].as_str().unwrap(), "en", req["config"].clone());
        for (i, p) in req["points"].as_array().unwrap().iter().enumerate() {
            let at = Point::new(p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
            let click = doc.caret_at(0, at).map(|c| c.offset.utf16);
            let drag = doc.nearest_caret(0, at).map(|c| c.offset.utf16);
            let hit = doc.hit_test(0, at).map(|h| match h.target {
                Target::Text(c) => json!(["text", c.offset.utf16]),
                Target::Fragment => json!(["fragment"]),
                _ => json!(["other"]),
            });
            assert_eq!(json!(click), req["caret"][i], "{key} {at:?}");
            assert_eq!(json!(drag), old["drag"][i], "{key} {at:?}");
            assert_eq!(json!(hit), old["hit"][i], "{key} {at:?}");
            count += 1;
        }
    }
    assert_eq!(count, 1080);
}
