use postext_engine::{Chapter, Document, Edit, Engine, Error, Page, Snapshot, vdt::Role};
use serde_json::{Value, json};
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", ROMAN).unwrap();
    e
}
fn book(s: &str, config: Value) -> Document {
    Document::book("Notes", "en", vec![Chapter::new("x.md", "Chapter", s)], config).unwrap()
}
fn compose(s: &str, notes: Value) -> Snapshot {
    engine().compose(&book(s, json!({"footnotes":notes,"layout":{"layoutType":"single"}}))).unwrap()
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 0.001, "{a} != {b}")
}
#[test]
fn notes_are_reserved_once_and_keep_the_definition_source() {
    let source = "A sentence.[^a] Cited again.[^a]\n\n[^a]: A short note.";
    let v = compose(source, json!({}));
    let p = v.page(0).unwrap();
    assert_eq!(p.notes().count(), 1);
    assert_eq!(p.floats().count(), 0);
    let note = p.notes().next().unwrap();
    assert_eq!(note.lines[0].text(), "1\u{2002}A short note.");
    let shown = v.resolved_text(note.block).expect("the note keeps the text that was measured");
    assert_eq!(shown.value.as_ref(), note.lines[0].text());
    assert_eq!(shown.original(2), Some(0));
    assert_eq!(shown.original(6), Some(4));
    assert!(v.paragraph_style(note.block).is_some());
    let r = v.line_source(note, &note.lines[0]).unwrap();
    assert_eq!(&source[r.bytes()], "A short note.");
    assert_eq!(p.note_areas.len(), 1);
    let area = &p.note_areas[0];
    assert_eq!(area.fragments, 1..2);
    near(area.bounds.y, p.columns[0].flow_bounds.bottom());
    near(area.bounds.bottom(), p.content.bottom());
    near(area.bounds.height, 65.4166666667);
    let rule = area.rule.unwrap().0;
    near(rule.width, p.content.width * 0.3);
    near(rule.height, 0.5 * v.styles().page.dpi / 72.);
    near(p.columns[0].used, 50.);
    assert_eq!(v.locations(note.block).len(), 1);
    assert_eq!(v.fragment(v.locations(note.block)[0]), Some(note));
}
#[test]
fn note_numbers_follow_their_actual_page_and_column() {
    let s = "Before.[^a]\n\n:::columnbreak\n\nAfter.[^b]\n\n[^a]: A note.\n\n[^b]: A second note.";
    for (numbering, expected) in [("column", "*"), ("page", "**"), ("document", "**")] {
        let d = book(
            s,
            json!({"footnotes":{"numbering":numbering,"numberFormat":"symbols","symbols":["*"],"markerTemplate":"({n})"}}),
        );
        let result = engine().compose(&d).unwrap();
        assert_eq!(result.page_count(), 1);
        assert!(result.statistics().converged);
        let page = result.page(0).unwrap();
        assert_eq!(page.note_areas.len(), 2);
        let first = page.notes().next().unwrap();
        assert_eq!(first.column, 0);
        let next = page.notes().nth(1).unwrap();
        assert_eq!(next.column, 1);
        assert_eq!(next.lines[0].text(), format!("({expected})\u{2002}A second note."));
        assert_eq!(page.fragments[1].lines[0].text(), format!("After.({expected})"));
        if numbering == "column" {
            assert_eq!(result.statistics().passes, 2);
        }
    }
}
#[test]
fn chapter_end_follows_text_or_aligns_last_line_to_foot() {
    let s = "One note.[^a] Then another[^b].\n\n[^a]: A note.\n\n[^b]: Another small note.";
    for (align, top) in [("foot", 2531.75853), ("text", 316.22047)] {
        let v = compose(s, json!({"placement":"chapterEnd","chapterEndAlign":align}));
        let page = v.page(0).unwrap();
        let first = page.notes().next().unwrap();
        assert!(!first.floating);
        near(first.bounds.y, top);
        near(page.columns[0].used, 150.);
        let last = page.notes().last().unwrap();
        if align == "foot" {
            near(last.lines[0].bounds.bottom(), page.content.bottom());
        }
    }
}
#[test]
fn only_the_closing_chapter_notes_may_move_to_the_foot_of_a_column() {
    let s = (1..=3)
        .map(|n| format!("# Chapter {n}\n\nBody {n}.[^n{n}]\n\n[^n{n}]: Note {n}."))
        .collect::<Vec<_>>()
        .join("\n\n");
    let e = engine();
    for kind in ["single", "double"] {
        for align in ["foot", "text"] {
            let config = json!({
                "page":{"width":{"value":110,"unit":"mm"},"height":{"value":220,"unit":"mm"},"dpi":150},
                "layout":{"layoutType":kind,"columnBalancing":true},
                "bodyText":{"fontSize":{"value":10,"unit":"pt"},"lineHeight":{"value":13,"unit":"pt"}},
                "headings":{"levels":[{"level":1,"span":"column","breakBefore":{"enabled":false}}]},
                "footnotes":{"placement":"chapterEnd","chapterEndAlign":align}
            });
            let view = e.compose(&book(&s, config)).unwrap();
            assert_eq!(view.page_count(), 1);
            let page = view.page(0).unwrap();
            assert_eq!(page.note_areas.len(), 3);
            for (i, note) in page.notes().enumerate() {
                assert_eq!(note.lines[0].text(), format!("1\u{2002}Note {}.", i + 1));
            }
            let tree = view.document_tree();
            let areas = tree["pages"][0]["footnoteAreas"].as_array().unwrap();
            for column in page.columns.iter() {
                let mut top = column.bounds.y;
                for &index in column.fragments.iter() {
                    let f = &page.fragments[index];
                    for l in f.lines.iter() {
                        assert!(l.bounds.y >= top - 0.001, "{kind} {align} {} at {} after {top}", l.text(), l.bounds.y);
                        top = l.bounds.bottom();
                    }
                }
                let same = page.note_areas.iter().filter(|a| a.column == column.index);
                let Some(bounds) = same.clone().map(|a| a.bounds).reduce(postext_engine::Rect::union) else {
                    continue;
                };
                assert!(bounds.y >= column.bounds.y - 0.001, "{kind} {align} {bounds:?}");
                let area = areas.iter().find(|a| a["columnIndex"] == column.index).unwrap();
                let ids: Vec<_> = same.map(|a| page.fragments[a.fragments.start].anchor.as_deref().unwrap()).collect();
                assert_eq!(area["noteIds"], json!(ids));
                near(area["bbox"]["y"].as_f64().unwrap(), bounds.y);
                near(area["bbox"]["height"].as_f64().unwrap(), bounds.height);
            }
            let last = page.notes().last().unwrap();
            let foot = page.columns[last.column].flow_bounds.bottom();
            if align == "foot" {
                near(last.lines.last().unwrap().bounds.bottom(), foot);
            } else if kind == "single" {
                assert!(last.bounds.bottom() < foot - 100.);
            }
        }
    }
}
#[test]
fn closing_figures_follow_the_final_position_of_chapter_notes() {
    use postext_engine::{CONFIG_VERSION, OpenOptions};
    let e = engine();
    let compose = |height, align, hug| {
        let config = json!({
            "page":{"sizePreset":"custom","width":{"value":120,"unit":"mm"},"height":{"value":height,"unit":"mm"},"dpi":150},
            "layout":{"layoutType":"single","hugClosingFloats":hug},
            "bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":10,"unit":"pt"},"lineHeight":{"value":13,"unit":"pt"}},
            "footnotes":{"placement":"chapterEnd","chapterEndAlign":align}
        });
        let source = "A sentence.[^a]\n\n[^a]: Read :ref{id=\"pic\"}.";
        let manifest = json!({
            "id":"notes","name":"Notes","version":2,"locale":"en","configVersion":CONFIG_VERSION,
            "chapters":[{"file":"x.md","title":""}],"config":config,
            "resources":[{"id":"pic","kind":"svg","typeId":"figure","placement":{"span":"page"},
                "svg":{"source":"<svg xmlns='http://www.w3.org/2000/svg' width='700' height='200'/>","width":700,"height":200},
                "caption":"Many miles through a dry valley before it"}]
        });
        let doc = OpenOptions::default()
            .from_parts(manifest, vec![Chapter::new("x.md", "", source)], Default::default())
            .unwrap();
        let view = e.compose(&doc).unwrap();
        assert_eq!(view.page_count(), 1);
        let page = view.page(0).unwrap();
        assert_eq!(page.notes().count(), 1);
        assert_eq!(page.floats().count(), 1);
        let note = page.notes().next().unwrap();
        let figure = page.floats().next().unwrap();
        let end = note.lines.last().unwrap().bounds.bottom();
        assert!(end < figure.bounds.y, "{height} {align} {hug} {end} {:?}", figure.bounds);
        assert!(figure.bounds.bottom() <= page.content.bottom() + 0.01);
        (end, figure.bounds.y)
    };
    for height in [116, 170] {
        let foot = compose(height, "foot", true);
        let text = compose(height, "text", true);
        assert_eq!(foot, compose(height, "foot", false));
        assert!(text.0 < foot.0 && text.1 < foot.1);
    }
}

#[test]
fn sub_and_superscript_share_one_advance_and_keep_two_source_ranges() {
    let s = "A term T~0~^2^ and one T^2^~0~.";
    let v = compose(s, json!({}));
    let line = &v.page(0).unwrap().fragments[0].lines[0].line;
    near(line.natural, 282.7895);
    let mut origin = vec![];
    for run in line.runs.iter().filter(|r| r.size < v.styles().body.text.size) {
        let g = line.glyphs[run.glyphs.start];
        near(run.size, 0.583 * v.styles().body.text.size);
        assert_eq!(&s[g.source()], &line.text[run.text.clone()]);
        origin.push(g.origin);
    }
    assert_eq!(origin.len(), 4);
    near(origin[0].x, origin[1].x);
    near(origin[2].x, origin[3].x);
    assert!(origin[0].y > origin[1].y && origin[2].y < origin[3].y);
}
#[test]
fn long_notes_continue_without_losing_text_or_overlapping_body() {
    let note = "The light it gave was small, but enough to find the step. ".repeat(48);
    let s = format!("A sentence.[^a]\n\n[^a]: {note}");
    let d = book(
        &s,
        json!({"page":{"height":{"value":8,"unit":"cm"},"width":{"value":10,"unit":"cm"}},"layout":{"layoutType":"single"},"bodyText":{"hyphenation":{"enabled":false}}}),
    );
    let mut engine = engine();
    let v = engine.compose(&d).unwrap();
    assert!(v.page_count() > 1);
    let mut word_count = 0;
    let mut expected = 0;
    for page in v.pages() {
        for n in page.notes() {
            assert_eq!(n.first_line, expected);
            expected += n.lines.len();
            assert!(n.bounds.bottom() <= page.content.bottom() + 0.001);
            for f in page.fragments.iter().filter(|f| !matches!(f.role, Role::Note(_))) {
                assert!(!n.bounds.intersects(f.bounds));
            }
            word_count += n.lines.iter().map(|l| l.text().split_whitespace().count()).sum::<usize>();
        }
    }
    assert_eq!(word_count, note.split_whitespace().count() + 1);
    engine.options_mut().max_pages = 1;
    assert!(matches!(engine.compose(&d), Err(Error::Limit(_))));
}
#[test]
fn editing_a_definition_moves_the_note_and_preserves_old_pages() {
    let s = "First.[^x]\n\n:::pagebreak\n\nAfter.\n\n[^x]: Small.";
    let engine = engine();
    let mut session = engine.session(book(s, json!({"layout":{"layoutType":"single"}}))).unwrap();
    let v = session.compose().unwrap();
    let first = v.page(0).unwrap().notes().next().unwrap().bounds.y;
    let a = s.find("Small").unwrap();
    let update = session.edit(Edit::new(&v, 0, a..a + 5, &"A longer note with many words. ".repeat(12))).unwrap();
    let changed = &update.snapshot;
    assert!(changed.page(0).unwrap().notes().next().unwrap().bounds.y < first);
    near(v.page(0).unwrap().notes().next().unwrap().bounds.y, first);
    assert_eq!(changed.pages().flat_map(Page::notes).count(), 1);
    assert!(changed.pages().eq(engine.compose(changed.document()).unwrap().pages()));
    assert!(update.damage.iter().any(|d| d.page == 0));
}

#[test]
fn definitions_follow_their_first_exchange_call_and_keep_their_source() {
    let source = "Intro.\n\nText[^a].\n\n[^a]: Note.\n\nAgain[^a].";
    let view = compose(source, json!({}));
    let order = view.reading_order().map(|r| (r.id.index, view.interchange_index(r.first))).collect::<Vec<_>>();
    assert_eq!(order, [(0, 0), (1, 1), (2, 1), (3, 2)]);
}

#[test]
fn mode_spread_is_vertical_and_horizontal_fallback_keeps_explicit_numbering() {
    let source = "One[^a].\n\n:::pagebreak\n\nShore[^b].\n\n:::pagebreak\n\nAfter.\n\n[^a]: First.\n\n[^b]: Second.";
    for (axis, placement, default, destination) in [
        ("horizontal-tb", "column", "page", 1),
        ("vertical-rl", "spread", "spread", 2),
        ("vertical-lr", "spread", "spread", 2),
    ] {
        for requested in [None, Some("chapter"), Some("spread")] {
            let mut cfg =
                json!({"footnotes":{"placement":"spread"},"layout":{"layoutType":"single","writingMode":axis}});
            if let Some(value) = requested {
                cfg["footnotes"]["numbering"] = value.into();
            }
            let doc = book(source, cfg);
            let view = engine().compose(&doc).unwrap();
            let settings = &view.styles().settings["footnotes"];
            assert_eq!(settings["placement"], placement, "{axis}");
            assert_eq!(settings["numbering"], requested.unwrap_or(default));
            assert_eq!(view.document().config()["footnotes"]["placement"], "spread");
            let issues = view.diagnostics().iter().filter(|d| d.code == "unknownConfigValue").collect::<Vec<_>>();
            assert_eq!(issues.len(), usize::from(placement == "column"));
            assert_eq!(view.styles().footnote_placement_issue().is_some(), !issues.is_empty());
            if let Some(issue) = issues.first() {
                assert!(issue.message.contains("footnotes.placement"));
                assert!(issue.page.is_none() && issue.source.is_none());
            }
            assert!(view.statistics().converged);
            assert_eq!(view.page_count(), 3);
            let n = if requested == Some("chapter") { 2 } else { 1 };
            assert_eq!(view.page(1).unwrap().fragments[0].lines[0].text(), format!("Shore{n}."));
            let second = view.page(destination).unwrap().notes().next().unwrap();
            assert_eq!(second.lines[0].text(), format!("{n}\u{2002}Second."));
            assert_eq!(&source[view.line_source(second, &second.lines[0]).unwrap().bytes()], "Second.");
        }
    }
}

#[test]
fn mode_vertical_digit_limit_applies_to_the_call_independently_of_the_citing_word() {
    for inline in [false, true] {
        let position = if inline { "inline" } else { "superscript" };
        for limit in 0..=2 {
            let cfg = json!({"cjk":{"uprightDigits":limit},"footnotes":{"markerPosition":position},
                "layout":{"layoutType":"single","writingMode":"vertical-rl"}});
            for base in ["Shore", "Shore7"] {
                let source = format!("{base}[^a].\n\n[^a]: First.");
                let view = engine().compose(&book(&source, cfg.clone())).unwrap();
                let line = &view.page(0).unwrap().fragments[0].lines[0].line;
                assert_eq!(line.text.as_ref(), format!("{base}1."));
                let combined = line.runs.iter().filter(|r| r.combined).collect::<Vec<_>>();
                assert_eq!(combined.len(), usize::from(limit > 0), "{base} {limit} {position}");
                if let Some(run) = combined.first() {
                    assert_eq!(&line.text[run.text.clone()], "1");
                    assert_eq!(run.script_size, !inline);
                    near(run.size, view.styles().body.text.size * if inline { 1. } else { 0.583 });
                }
            }
        }
    }
}

#[test]
fn mode_upright_digit_limits_are_shared_by_text_and_notes() {
    for (input, expected) in [
        (json!(0), 0),
        (json!("0"), 0),
        (json!(1), 2),
        (json!(2), 2),
        (json!("3"), 3),
        (json!(4.0), 4),
        (json!(5), 2),
        (json!("unknown"), 2),
    ] {
        let cfg = json!({"cjk":{"uprightDigits":input},"layout":{"writingMode":"vertical-rl"}});
        let styles = postext_engine::Styles::resolve(&cfg, "en").unwrap();
        assert_eq!(styles.settings["cjk"]["uprightDigits"], expected);
        assert_eq!(styles.body.cjk["uprightDigits"], expected);
        assert_eq!(styles.note.cjk["uprightDigits"], expected);
    }
}

/// The text of a note stands elsewhere, so the items above and below it are
/// one list, also when an edit brings the second one.
#[test]
fn a_note_written_between_two_items_does_not_end_their_list() {
    let source = |last: &str| format!("Text.\n\n- One[^a]\n- Two\n\n[^a]: A note.\n\n{last}\n");
    let below = |v: &Snapshot| {
        let tops: Vec<f64> = v.page(0).unwrap().fragments.iter().map(|f| f.bounds.y).collect();
        tops[3] - tops[2]
    };
    let config = || json!({"layout":{"layoutType":"single"}});
    let e = engine();
    let (list, text) = (e.compose(&book(&source("- Six"), config())), e.compose(&book(&source("Six"), config())));
    near(below(&list.unwrap()), 50.);
    let gap = below(&text.unwrap());
    assert!(gap > 50.1, "{gap}");
    let mut session = e.session(book(&source("Six"), config())).unwrap();
    let view = session.compose().unwrap();
    let at = source("").trim_end().len() + 2;
    let view = session.edit(Edit::new(&view, 0, at..at, "- ")).unwrap().snapshot;
    near(below(&view), 50.);
    let view = session.edit(Edit::new(&view, 0, at..at + 2, "")).unwrap().snapshot;
    near(below(&view), gap);
}

#[test]
fn the_chapter_end_rule_and_its_gap_fit_even_at_a_column_head() {
    let source = "Text with a note.[^a]\n\nMore text.\n\n[^a]: The words of the note.";
    let e = engine();
    for columns in ["single", "double"] {
        let mut positions = vec![];
        for above in [json!({"value":1.41,"unit":"mm"}), json!({"value":4,"unit":"pt"})] {
            let config = json!({"footnotes":{
                "placement":"chapterEnd","chapterEndAlign":"text","spaceAbove":above,
                "spaceBelowRule":{"value":60,"unit":"pt"}
            },"layout":{"layoutType":columns}});
            let view = e.compose(&book(source, config)).unwrap();
            let p = view.page(0).unwrap();
            let note = p.notes().next().unwrap();
            let rule = p.note_areas[0].rule.unwrap().0;
            let col = &p.columns[note.column];
            assert!(rule.y >= col.bounds.y - 0.01, "{columns} {:?} starts above {:?}", rule, col.bounds);
            near(note.bounds.y - rule.bottom(), 60. * view.styles().page.dpi / 72.);
            assert!(note.bounds.bottom() <= col.flow_bounds.bottom() + 0.01);
            if let Some(last) = p.fragments.iter().rev().find(|f| f.column == note.column && f.role == Role::Paragraph)
            {
                let separation = 64. * view.styles().page.dpi / 72.;
                assert!((note.bounds.y - last.bounds.bottom() - separation).abs() < 0.1);
                assert!(rule.y >= last.bounds.bottom());
            }
            positions.push((note.column, rule.y, note.bounds.y));
        }
        let [a, b] = positions[..] else { panic!() };
        assert_eq!(a.0, b.0);
        assert!((a.1 - b.1).abs() < 0.1 && (a.2 - b.2).abs() < 0.1);
    }
}

#[test]
fn the_separator_repeats_inside_the_frame_when_an_endnote_continues() {
    let source = format!("Story.[^n]\r\n\r\n[^n]: {}", "one two three four five ".repeat(216));
    let pt = |value| json!({"value":value,"unit":"pt"});
    let e = engine();
    for mode in ["horizontal-tb", "vertical-rl", "vertical-lr"] {
        for align in ["text", "foot"] {
            let config = json!({
                "page":{"dpi":72,"width":pt(310),"height":pt(340),
                    "margins":{"top":pt(24),"bottom":pt(24),"left":pt(24),"right":pt(24)}},
                "layout":{"layoutType":"double","writingMode":mode},
                "footnotes":{"placement":"chapterEnd","chapterEndAlign":align,
                    "separator":{"enabled":true,"lineWidth":pt(1)},
                    "spaceAbove":pt(5),"spaceBelowRule":pt(12)},
                "bodyText":{"hyphenation":{"enabled":false}}
            });
            let view = e.compose(&book(&source, config)).unwrap();
            let (mut words, mut areas) = (0, 0);
            for page in view.pages() {
                for area in page.note_areas.iter() {
                    let rule = area.rule.unwrap().0;
                    let first = &page.fragments[area.fragments.start];
                    let col = page.columns[area.column].bounds;
                    let (above, below) = match mode {
                        "vertical-rl" => (col.right() - rule.right(), rule.x - first.bounds.right()),
                        "vertical-lr" => (rule.x - col.x, first.bounds.x - rule.right()),
                        _ => (rule.y - col.y, first.bounds.y - rule.bottom()),
                    };
                    assert!(above >= 4. - 0.01, "{mode} {align} {areas} {above} {rule:?} {col:?}");
                    near(below, 12.);
                    areas += 1;
                }
                for n in page.notes() {
                    words += n.lines.iter().map(|l| l.text().split_whitespace().count()).sum::<usize>();
                }
            }
            assert!(areas > 2 && view.page_count() > 1, "{mode} {align}");
            assert_eq!(words, 1081, "{mode} {align}");
        }
    }
}
