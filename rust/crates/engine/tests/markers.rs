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

const TASKS: &str = "- [ ] Record the tide\n- [x] Check the time";
fn plain_tasks(source: &str, cfg: Value) -> Document {
    Document::book("Harbour", "en", vec![Chapter::new("one.md", "", source)], cfg).unwrap()
}

#[test]
fn task_geometry_is_upright_and_editable_only_in_its_body() {
    use postext_engine::{Point, Position, Selection, Target, TaskMark};
    for (direction, writing) in
        [("ltr", "horizontal-tb"), ("rtl", "horizontal-tb"), ("ltr", "vertical-rl"), ("ltr", "vertical-lr")]
    {
        let mut cfg = settings();
        cfg["direction"] = json!(direction);
        cfg["layout"]["writingMode"] = json!(writing);
        cfg["unorderedLists"]["fontWeight"] = json!(700);
        cfg["unorderedLists"]["taskCompletedColor"] = json!({"model":"hex","hex":"#356883"});
        let v = engine().compose(&plain_tasks(TASKS, cfg)).unwrap();
        let r = rows(&v, 0);
        assert_eq!(r.len(), 2);
        let mut order = v.reading_order();
        for (i, (marker, body)) in r.iter().enumerate() {
            let item = order.next().unwrap();
            let text = item.text.unwrap().value.as_ref();
            assert_eq!(text, if i == 0 { "Record the tide" } else { "Check the time" });
            assert_eq!(marker.text(), if i == 0 { "☐" } else { "☑" });
            assert_eq!(marker.line.task, Some(TaskMark { checked: i == 1, weight: 700 }));
            assert_eq!(marker.line.source, 0..0);
            assert!(marker.line.glyphs.is_empty() && marker.line.runs.is_empty());
            assert_eq!(marker.line.missing_glyphs(), 0);
            assert!(body.task_box().is_none());
            assert!(body.line.runs.iter().all(|r| r.strike == (i == 1)));
            if i == 1 {
                assert!(body.line.runs.iter().all(|r| r.color.g == 0x68))
            }
            let label = marker.task_box().unwrap();
            assert_eq!(label.color.r, 0xc5);
            let area = label.bounds;
            assert_eq!(marker.ink_bounds(), Some(area));
            near(area.width, 19.2);
            near(area.height, area.width);
            near(label.stroke, 1.92);
            near(label.outline().width, area.width - label.stroke);
            if i == 0 {
                assert_eq!(label.tick(), None);
            } else {
                for (p, (x, y)) in label.tick().unwrap().iter().zip([(0.22, 0.52), (0.42, 0.72), (0.78, 0.28)]) {
                    near(p.x, area.x + x * area.width);
                    near(p.y, area.y + y * area.height)
                }
            }
            let hit = v.hit_test(0, area.origin() + Point::new(9., 9.)).unwrap();
            assert_eq!(hit.target, Target::Auxiliary(LineRole::Marker));
            assert_eq!(hit.block, item.id);
            let start = TASKS.find(text).unwrap();
            let sel = Selection::new(Position::new(0, start), Position::new(0, start + text.len()));
            assert_eq!(v.selected_source(sel, "").unwrap(), text);
            let highlighted = v.highlights(&[sel]).unwrap();
            assert!(!highlighted.is_empty());
            for h in highlighted {
                assert_ne!(v.fragment(h.location).unwrap().lines[h.line.unwrap()].role, LineRole::Marker);
                assert!(h.source.start.utf8 >= start);
            }
        }
        assert!(order.next().is_none());
    }
}

#[test]
fn paths_in_a_culled_list_have_the_same_ink_as_the_public_geometry() {
    use postext_engine::{Brush, Command, Owner, Path, PathElement, Point, Rect};
    let mut cfg = settings();
    cfg["unorderedLists"]["fontWeight"] = json!(400);
    let v = compose(TASKS, cfg);
    for (i, (marker, _)) in rows(&v, 0).iter().enumerate() {
        let label = marker.task_box().unwrap();
        let p = label.bounds.origin();
        near(label.stroke, 19.2 * 400. / 7000.);
        let list = v.display_region(0, Rect::new(p.x, p.y, 1., 1.)).unwrap();
        let mut transform = None;
        let mut outlines = 0;
        let mut ticks = 0;
        for cmd in list.commands {
            match cmd {
                Command::Push(g) if matches!(g.owner,Owner::Line(_,l) if l.task_box().is_some()) => {
                    assert!(transform.replace(g.transform).is_none());
                    assert_eq!(g.transform.apply(Point::ZERO), p);
                }
                Command::Path(Path::Rect(rect), Brush::Stroke(color, w)) if color == label.color => {
                    let t = transform.unwrap();
                    near(t.bounds(rect).x, label.outline().x);
                    near(t.bounds(rect).width, label.outline().width);
                    near(w * label.bounds.width / 100., label.stroke);
                    outlines += 1;
                }
                Command::Path(Path::Contours(seq), Brush::RoundStroke(color, w)) => {
                    assert_eq!(color, label.color);
                    near(w * label.bounds.width / 100., label.stroke);
                    let [PathElement::Move(a), PathElement::Line(b), PathElement::Line(c)] = seq else {
                        panic!("incorrect tick")
                    };
                    for (src, want) in [a, b, c].into_iter().zip(label.tick().unwrap()) {
                        let point = transform.unwrap().apply(*src);
                        near(point.x, want.x);
                        near(point.y, want.y);
                    }
                    ticks += 1;
                }
                Command::Glyphs(_) => panic!("only a square is visible"),
                _ => {}
            }
        }
        assert_eq!((outlines, ticks), (1, i));
    }
}

#[test]
fn custom_characters_keep_font_metrics_and_unavailable_families_do_not_affect_drawings() {
    let mut cfg = settings();
    cfg["unorderedLists"]["fontFamily"] = json!("No such face");
    let mut strict = engine();
    strict.options_mut().strict_fonts = true;
    let v = strict.compose(&plain_tasks(TASKS, cfg.clone())).unwrap();
    assert!(rows(&v, 0).iter().all(|r| r.0.task_box().is_some()));
    cfg["unorderedLists"]["taskBox"] = json!("character");
    let v = engine().compose(&plain_tasks(TASKS, cfg)).unwrap();
    for (marker, _) in rows(&v, 0) {
        assert!(marker.line.task.is_none());
        assert!(!marker.line.glyphs.is_empty());
        assert!(marker.line.missing_glyphs() > 0);
    }
    let mut cfg = settings();
    cfg["unorderedLists"]["taskCheckedChar"] = json!("X");
    cfg["unorderedLists"]["bulletFontSize"] = px(15);
    cfg["unorderedLists"]["fontWeight"] = json!(200);
    cfg["unorderedLists"]["taskCompletedStrikethrough"] = json!(false);
    let framed = compose(TASKS, cfg);
    let r = rows(&framed, 0);
    let b = r[0].0.task_box().unwrap();
    near(b.bounds.width, 9.);
    near(b.stroke, 0.45);
    assert_eq!(r[1].0.text(), "X");
    assert!(r[1].0.task_box().is_none());
    assert_eq!(r[1].0.line.missing_glyphs(), 0);
    assert!(r[1].1.line.runs.iter().all(|r| !r.strike));
}

#[test]
fn toggling_a_box_preserves_the_previous_result_and_matches_fresh_composition() {
    use postext_engine::Edit;
    for fixed in [false, true] {
        let d = if fixed { doc(TASKS, settings()) } else { plain_tasks(TASKS, settings()) };
        let e = engine();
        let mut s = e.session(d).unwrap();
        let mut before = s.compose().unwrap();
        for (word, checked) in [("x", true), (" ", false)] {
            let text = before.document().chapter(0).unwrap().source.text();
            let start = text.find('[').unwrap() + 1;
            let edit = Edit::new(&before, 0, start..start + 1, word);
            let update = s.edit(edit).unwrap();
            assert!(!update.damage.is_empty());
            let fresh = e.compose(s.document()).unwrap();
            assert_eq!(rows(&before, 0)[0].0.task_box().unwrap().checked, !checked);
            assert_eq!(rows(&update.snapshot, 0)[0].0.task_box().unwrap().checked, checked);
            assert_eq!(rows(&update.snapshot, 0), rows(&fresh, 0));
            before = update.snapshot;
        }
    }
}
