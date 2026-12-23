//! Column zero is the first text receiver on either side of the sheet.
use super::engine;
use postext_engine::{Chapter, Document, Rect, Styles, Target};
use serde_json::{Value, json};

fn config(role: &str, side: &str, share: Value) -> Value {
    json!({
        "page":{"dpi":72,"width":{"value":540,"unit":"pt"},"height":{"value":162,"unit":"pt"},
        "margins":{"top":{"value":20,"unit":"pt"},"bottom":{"value":20,"unit":"pt"},
        "left":{"value":20,"unit":"pt"},"right":{"value":20,"unit":"pt"},"mirror":true}},
        "header":{"elements":[]},"footer":{"elements":[]},
        "layout":{"layoutType":"oneAndHalf","sideColumnRole":role,"sideColumnSide":side,
        "sideColumnPercent":share,"gutterWidth":{"value":12,"unit":"pt"},
        "columnRule":{"enabled":true,"lineWidth":{"value":1,"unit":"pt"}}},
        "headings":{"balancing":{"enabled":false}},
        "bodyText":{"fontFamily":"Open Sans","fontSize":{"value":10,"unit":"pt"},
        "lineHeight":{"value":13,"unit":"pt"},"paragraphSpacing":false,"hyphenation":{"enabled":false},
        "firstLineIndent":{"value":0,"unit":"pt"},"textAlign":"left"}
    })
}
fn doc(text: &str, cfg: Value) -> Document {
    Document::book("Side", "en", vec![Chapter::new("x.md", "", text)], cfg).unwrap()
}

#[test]
fn the_side_share_precedes_the_gutter_and_only_the_reserved_slot_is_skipped() {
    let source = (1..=23).map(|i| format!("Bay {i}.")).collect::<Vec<_>>().join("\n\n");
    let e = engine();
    for (role, pages, count) in [("text", 2, 2), ("floats", 3, 1)] {
        let view = e.compose(&doc(&source, config(role, "left", json!(33)))).unwrap();
        let style = &view.styles().page;
        assert_eq!(view.page_count(), pages);
        let slots = style.slots(0, false);
        assert_eq!(slots, [Rect::new(197., 20., 323., 122.), Rect::new(20., 20., 165., 122.)]);
        assert_eq!(style.frames(0, false), slots[..count]);
        for page in view.pages() {
            assert_eq!(page.columns.len(), 2);
            for (slot, c) in slots.iter().zip(page.columns.iter()) {
                assert_eq!(c.flow_bounds, *slot);
                assert_eq!(c.reserved_for_floats, role == "floats" && c.index == 1);
                if c.reserved_for_floats {
                    assert_eq!(c.used, 0.);
                    assert!(c.fragments.is_empty());
                }
            }
            assert!(
                page.decorations.iter().any(
                    |d| matches!(d,postext_engine::vdt::Decoration::Fill(b,_) if *b==Rect::new(190.5,20.,1.,122.))
                )
            );
        }
        let first = &view.page(0).unwrap().fragments[0];
        let hit = view.hit_test(0, first.lines[0].bounds.center()).unwrap();
        assert!(matches!(hit.target,Target::Text(c) if c.offset.utf16<=6));
        assert_eq!(first.column, 0);
    }
}

#[test]
fn mirrored_roles_follow_the_binding_and_explicit_sides_stay_fixed() {
    for (side, normal) in
        [("left", [true, true]), ("right", [false, false]), ("inner", [true, false]), ("outer", [false, true])]
    {
        for binding in ["left", "right"] {
            let mut cfg = config("text", side, json!("27.5"));
            cfg["page"]["binding"] = binding.into();
            let styles = Styles::resolve(&cfg, "en").unwrap();
            assert!(styles.side_column_issues().is_empty());
            for i in [0, 1] {
                let v = styles.page.frames(i, false);
                assert_eq!(v[0].width, 350.5);
                assert_eq!(v[1].width, 137.5);
                assert_eq!(v[1].x < v[0].x, normal[i ^ usize::from(binding == "right")]);
            }
        }
    }
}

#[test]
fn invalid_shares_warn_once_per_path_and_retain_the_original_input() {
    for (value, used, side) in [(json!(-1), "1", 5.), (json!(120), "96.6", 483.), (json!("wide"), "33", 165.)] {
        let cfg = config("text", "right", value.clone());
        let view = engine().compose(&doc("i", cfg)).unwrap();
        let page = view.page(0).unwrap();
        assert!((page.columns[1].bounds.width - side).abs() < 1e-10);
        let issues = view.styles().side_column_issues();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].used, used);
        assert_eq!(issues[0].path, "layout.sideColumnPercent");
        assert_eq!(view.diagnostics().iter().filter(|d| d.code == "sideColumnPercentClamped").count(), 1);
        assert_eq!(view.document().config()["layout"]["sideColumnPercent"], value);
    }
}

#[test]
fn section_warning_uses_the_named_sections_own_margins_and_gutter() {
    let mut cfg = config("text", "right", json!(25));
    cfg["headingStyles"] = json!([{"id":"plain"},{"id":"notes",
       "margins":{"left":{"value":100,"unit":"pt"},"right":{"value":60,"unit":"pt"}},
       "layout":{"layoutType":"oneAndHalf","gutterWidth":{"value":38,"unit":"pt"},"sideColumnPercent":95}
    }]);
    let s = Styles::resolve(&cfg, "en").unwrap();
    let warnings = s.side_column_issues();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].path, "headingStyles[1].layout.sideColumnPercent");
    assert_eq!(warnings[0].used, "89");
}

#[test]
fn an_edit_before_a_vertical_cut_preserves_the_next_pages_exchange_baselines() {
    use postext_engine::Edit;
    let mut cfg = config("floats", "left", json!(33));
    cfg["page"]["height"] = json!({"value":540,"unit":"pt"});
    cfg["page"]["width"] = json!({"value":162,"unit":"pt"});
    cfg["layout"]["writingMode"] = "vertical-rl".into();
    let unit = "The last light shone across the bay. ";
    let mut text = unit.repeat(32);
    text.pop();
    let e = engine();
    let mut session = e.session(doc(&text, cfg.clone())).unwrap();
    let old = session.compose().unwrap();
    let at = unit.len() * 6;
    let changed = session.edit(Edit::new(&old, 0, at..at, "New context. ")).unwrap().snapshot;
    text.insert_str(at, "New context. ");
    let whole = e.compose(&doc(&text, cfg)).unwrap();
    assert!(changed.pages().eq(whole.pages()));
    let line = &changed.page(1).unwrap().fragments[0].lines[0];
    assert_eq!(20. + line.exchange_baseline(changed.fonts()), 30.299999999999997);
}

#[test]
fn the_next_measure_keeps_the_accepted_text_and_first_line_offset() {
    let source = "The last light shone across the bay. ".repeat(32);
    let source = source.trim_end();
    let e = engine();
    for side in ["right", "left", "inner", "outer"] {
        let cfg = config("text", side, json!(33));
        let v = e.compose(&doc(source, cfg)).unwrap();
        let mut seen = Vec::new();
        let mut used = String::new();
        for (page, p) in v.pages().enumerate() {
            for f in p.fragments.iter() {
                let col = f.column;
                let rows = &f.lines;
                seen.push((
                    page,
                    col,
                    f.first_line,
                    rows.len(),
                    rows.first().unwrap().line.plain.start,
                    rows.last().unwrap().line.plain.end,
                ));
                for placed in rows.iter() {
                    let line = &placed.line;
                    assert!(line.advance <= p.columns[col].bounds.width + 0.5);
                    assert_eq!(&source[line.plain.clone()], line.text.as_ref());
                    if !used.is_empty() {
                        used.push(' ');
                    }
                    used.push_str(&line.text);
                }
            }
        }
        assert_eq!(seen, [(0, 0, 0, 9, 0, 619), (0, 1, 9, 9, 620, 952), (1, 0, 18, 4, 953, 1183)]);
        assert_eq!(used, source);
    }
}

#[test]
fn a_whole_moved_paragraph_remeasures_and_an_edit_uses_its_receiving_column() {
    use postext_engine::Edit;
    let unit = "The last light shone across the bay.";
    let mut source = (1..=14).map(|i| format!("{unit} {i}.")).collect::<Vec<_>>().join("\n\n");
    let e = engine();
    let cfg = config("text", "right", json!(33));
    let mut session = e.session(doc(&source, cfg.clone())).unwrap();
    let v = session.compose().unwrap();
    let p = v.page(0).unwrap();
    assert_eq!(p.fragments[8].column, 0);
    assert_eq!(p.fragments[8].lines.len(), 1);
    assert_eq!(p.fragments[9].column, 1);
    assert_eq!(p.fragments[9].lines.len(), 2);
    let pos = source.find("10.").unwrap();
    let after = session.edit(Edit::new(&v, 0, pos..pos, "Number ")).unwrap().snapshot;
    source.insert_str(pos, "Number ");
    let fresh = e.compose(&doc(&source, cfg)).unwrap();
    assert!(after.pages().eq(fresh.pages()));
    assert_eq!(v.page(0).unwrap().fragments[9].lines[1].text(), "10.");
}

#[test]
fn a_tightened_paragraph_keeps_its_tracking_after_the_turn() {
    let e = engine();
    let mut plain = config("text", "right", json!(33));
    plain["layout"] = json!({"layoutType": "single"});
    let natural = |text: &str| {
        let v = e.compose(&doc(text, plain.clone())).unwrap();
        v.page(0).unwrap().fragments[0].lines[0].line.advance
    };
    let mut tightened = 0;
    let starts = ["A", "New context"];
    for (start, repeats, share) in
        starts.iter().flat_map(|s| (26..32).flat_map(move |n| [22, 62].map(|share| (s, n, share))))
    {
        let source = format!("{start}. ") + &"The last light shone across the bay. ".repeat(repeats);
        let v = e.compose(&doc(source.trim_end(), config("text", "right", json!(share)))).unwrap();
        let mut seen = Vec::new();
        for f in v.pages().flat_map(|p| p.fragments.iter()) {
            for l in f.lines.iter().map(|l| &l.line) {
                // The last advance of a line may carry no tracking.
                let lost = (natural(&l.text) - l.advance) / l.text.chars().count() as f64;
                seen.push((f.column, lost));
            }
        }
        let chosen = seen[0].1;
        for (column, lost) in &seen {
            assert!((lost - chosen).abs() < 0.011, "share {share} column {column}: {lost} after {chosen}");
        }
        tightened += usize::from(chosen > 0.04);
    }
    assert!(tightened > 0, "no share tightened the paragraph");
}

#[test]
fn a_split_list_tail_leaves_its_margin_out_of_the_occupied_depth() {
    let text = "The last light shone across the bay. ".repeat(26);
    let e = engine();
    // 48.8% gives two equal columns. The rule does not depend on a new measure.
    for share in [33., 48.8] {
        for marker in ["1. ", "- "] {
            let source = format!("{marker}{}", text.trim_end());
            let v = e.compose(&doc(&source, config("text", "right", json!(share)))).unwrap();
            let last = v.pages().last().unwrap();
            let f = last.fragments.last().unwrap();
            assert!(f.first_line > 0, "the item must arrive split");
            assert_eq!(last.columns[f.column].used, 13. * f.lines.len() as f64, "{share} {marker}");
        }
    }
}

#[test]
fn only_paragraphs_and_selected_lists_avoid_a_short_last_line() {
    let body = "The last light shone across the bay. ".repeat(26);
    let body = body.trim_end();
    let e = engine();
    let tight = |source: &str, lists: bool, width: f64| {
        let mut cfg = config("text", "right", json!(33));
        cfg["layout"] = json!({"layoutType": "single"});
        cfg["page"]["width"]["value"] = json!(width);
        cfg["page"]["height"]["value"] = json!(900);
        cfg["bodyText"]["avoidRuntsInLists"] = json!(lists);
        let v = e.compose(&doc(source, cfg)).unwrap();
        v.page(0).unwrap().fragments[0].lines.iter().map(|l| l.text().to_string()).collect::<Vec<_>>()
    };
    let (mut paragraphs, mut lists) = (0, 0);
    for width in (200..420).step_by(3) {
        let width = f64::from(width);
        let quote = tight(&format!("> {body}"), true, width);
        assert_eq!(quote, tight(&format!("> {body}"), false, width));
        paragraphs += usize::from(quote != tight(body, true, width));
        let item = format!("- {body}");
        lists += usize::from(tight(&item, true, width) != tight(&item, false, width));
    }
    assert!(paragraphs > 0 && lists > 0, "{paragraphs} {lists}");
}
