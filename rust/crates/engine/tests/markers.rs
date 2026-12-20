//! Placement checks for list bodies and labels. Keep assertions in the
//! exchange axes so the same example can exercise mirrored pages.
use postext_engine::{Chapter, Document, Engine, PlacedLine, Snapshot, vdt::LineRole};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn px(n: i32) -> Value {
    json!({"unit":"px","value":n})
}
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", FACE).unwrap();
    e
}
fn settings() -> Value {
    let none = json!({"top":px(0),"left":px(0),"bottom":px(0),"right":px(0)});
    json!({
        "page":{"width":px(1240),"height":px(1660),"dpi":150},
        "layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "pageTemplates":[{"id":"p","area":"trim","frames":[{"name":"story","style":"box","width":px(680),"height":px(1100)}]}],
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),"firstLineIndent":px(0),
            "textAlign":"left","hyphenation":{"enabled":false},"paragraphSpacing":false},
        "calloutStyles":[{"id":"box","name":"Box","title":"","padding":none,"body":{}},
                         {"id":"tight","name":"Next","title":"","padding":none,"body":{},"lists":{"gap":px(2),"itemSpacing":px(1)}}],
        "orderedLists":{"indent":px(19),"gap":px(8),"itemSpacing":px(12),"color":{"model":"hex","hex":"#123460"}},
        "unorderedLists":{"indent":px(7),"gap":px(13),"itemSpacing":px(2),"color":{"model":"hex","hex":"#c51021"}}
    })
}
fn doc(text: &str, cfg: Value) -> Document {
    let source = format!("::::page{{template=p}}\n:::frame{{slot=story}}\n{text}\n:::\n::::");
    Document::book("Workbook", "en", vec![Chapter::new("one.md", "", source)], cfg).unwrap()
}
fn compose(text: &str, cfg: Value) -> Snapshot {
    engine().compose(&doc(text, cfg)).unwrap()
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}")
}
fn rows(view: &Snapshot, page: usize) -> Vec<(&PlacedLine, &PlacedLine)> {
    view.page(page)
        .unwrap()
        .fragments
        .iter()
        .filter_map(|f| {
            let marker = f.lines.iter().find(|l| l.role == LineRole::Marker)?;
            let body = f.lines.iter().find(|l| l.role == LineRole::Body)?;
            Some((marker, body))
        })
        .collect()
}
const NUMBERS: &str = "8. One\n9. Two\n10. Three";

#[test]
fn a_box_inherits_the_unordered_gap_and_indent_while_a_bare_frame_keeps_each_kind() {
    for (bare, indent, gap, step) in [(true, 19., 8., 54.), (false, 7., 13., 44.)] {
        let mut cfg = settings();
        if bare {
            cfg["pageTemplates"][0]["frames"][0].as_object_mut().unwrap().remove("style");
        }
        let v = compose(NUMBERS, cfg);
        let r = rows(&v, 0);
        assert_eq!(r.len(), 3);
        near(r[2].0.bounds.x, indent);
        for (marker, body) in &r {
            near(body.bounds.x - marker.bounds.right(), gap);
            near(body.bounds.x, r[0].1.bounds.x);
        }
        near(r[1].1.baseline() - r[0].1.baseline(), step);
        assert_eq!(r[2].0.text(), "10.");
        assert_eq!(r[2].0.line.base_color.b, 0x60);
    }
}

#[test]
fn metric_size_is_independent_of_paint_size_and_offset() {
    let normal = compose(NUMBERS, settings());
    let mut cfg = settings();
    cfg["calloutStyles"][0]["body"] = json!({"fontSize":px(24),"lineHeight":px(33)});
    cfg["orderedLists"]["numberVerticalOffset"] = px(4);
    cfg["calloutStyles"][0]["lists"] = json!({"color":{"model":"hex","hex":"#c51021"}});
    let small = compose(NUMBERS, cfg);
    for ((a, b), (m, t)) in rows(&normal, 0).iter().zip(rows(&small, 0)) {
        near(a.bounds.x, m.bounds.x);
        near(b.bounds.x, t.bounds.x);
        near(m.line.runs[0].size, 24.);
        near(m.baseline(), t.baseline() + 4.);
        assert_eq!(m.line.base_color.r, 0xc5);
    }
}

#[test]
fn nested_levels_keep_their_own_bullet_and_absolute_indent_until_overridden() {
    let mut cfg = settings();
    let red = json!({"model":"hex","hex":"#c51021"});
    let navy = json!({"model":"hex","hex":"#2f4289"});
    cfg["unorderedLists"]["levels"] = json!([{"level":2,"indent":px(80),"bulletChar":"–","color":navy}]);
    cfg["calloutStyles"][0]["lists"] = json!({"bulletChar":"•","color":red});
    let source = "- A\n  - B\n  - C\n- D";
    let view = compose(source, cfg.clone());
    let r = rows(&view, 0);
    assert_eq!(r.len(), 4);
    assert_eq!(r[1].0.text(), "–");
    near(r[1].0.bounds.x, 80.);
    assert_eq!(r[1].0.line.base_color.b, 0x89);
    cfg["calloutStyles"][0]["lists"] =
        json!({"bulletChar":"*","bulletFontSize":px(21),"color":{"model":"hex","hex":"#123460"}});
    let changed = compose(source, cfg);
    for (item, (marker, body)) in rows(&changed, 0).iter().enumerate() {
        assert_eq!(marker.text(), "*");
        near(marker.line.runs[0].size, 21.);
        near(marker.bounds.x, if item == 1 || item == 2 { 80. } else { 7. });
        near(marker.baseline() - 0.3 * 21., body.baseline() - 0.3 * 32.);
        assert_eq!(marker.line.base_color.b, 0x60);
    }
}

fn turn(height: i32) -> Value {
    let mut cfg = settings();
    let f = &mut cfg["pageTemplates"][0]["frames"][0];
    f["width"] = px(500);
    f["height"] = px(height);
    f["overflow"] = json!({"continueIn":"template:q","mark":false});
    cfg["pageTemplates"].as_array_mut().unwrap().push(json!({
        "id":"q","area":"trim","frames":[{"name":"story","style":"tight","width":px(500),"height":px(510)}]
    }));
    cfg
}
const TAKE: &str = "Take a sheet of paper and draw the outline of a bird.";
fn many(n: usize, repeat: usize) -> String {
    let sentence = vec![TAKE; repeat].join(" ");
    (8..8 + n).map(|k| format!("{k}. {sentence}")).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_receiving_frame_repositions_remaining_items_while_keeping_the_run_column() {
    let mut cfg = turn(375);
    cfg["calloutStyles"][1]["lists"] = json!({"indent":px(21),"gap":px(2),"itemSpacing":px(8)});
    let v = compose(&many(7, 1), cfg);
    assert_eq!(v.page_count(), 2);
    let first = rows(&v, 0);
    let next = rows(&v, 1);
    assert_eq!(first.len(), 4);
    assert_eq!(next.len(), 3);
    assert_eq!(next[0].0.text(), "12.");
    near(first[2].0.bounds.x, 7.);
    near(next[0].0.bounds.x, 21.);
    near(next[0].1.bounds.x - first[0].1.bounds.x, 3.);
    near(next[1].1.baseline() - next[0].1.baseline(), 92.);
    near(first[1].1.baseline() - first[0].1.baseline(), 86.);
}

#[test]
fn a_repeated_frame_name_does_not_repeat_the_opening_tab_or_title() {
    let mut cfg = turn(375);
    cfg["calloutStyles"][0]["label"] = json!({"position":"top-left","height":px(29),"offset":px(19),"fontSize":px(17)});
    cfg["pageTemplates"][1]["frames"][0]["style"] = json!("box");
    let source =
        format!("::::page{{template=p}}\n:::frame{{slot=story label=Stage title=Guide}}\n{}\n:::\n::::", many(7, 1));
    let book = Document::book("Workbook", "en", vec![Chapter::new("one.md", "", source)], cfg).unwrap();
    let v = engine().compose(&book).unwrap();
    assert_eq!(v.page_count(), 2);
    let panel = |i| v.page(i).unwrap().composed.as_ref().unwrap().frames[0].panel.as_ref().unwrap();
    assert!(panel(0).label.is_some() && !panel(0).title.is_empty());
    assert!(panel(1).label.is_none() && panel(1).title.is_empty());
    near(rows(&v, 1)[0].1.bounds.y, 0.);
}

#[test]
fn when_a_cut_after_one_item_is_forbidden_cut_inside_it_and_keep_one_label() {
    let mut cfg = turn(375);
    cfg["calloutStyles"][1]["lists"] = json!({"indent":px(21),"gap":px(2),"itemSpacing":px(8)});
    let view = compose(&many(3, 4), cfg);
    let labels: Vec<_> = view
        .pages()
        .flat_map(|p| p.lines())
        .filter(|(_, l)| l.role == LineRole::Marker)
        .map(|(_, l)| l.text())
        .collect();
    assert_eq!(labels, ["8.", "9.", "10."]);
    assert_eq!(view.page(0).unwrap().lines().filter(|(_, l)| l.role == LineRole::Body).count(), 5);
    let (a, b) = view.page(1).unwrap().lines().next().unwrap();
    assert_eq!(b.role, LineRole::Body);
    assert!(a.first_line > 0);
    near(b.bounds.x, rows(&view, 1)[0].1.bounds.x);
}
