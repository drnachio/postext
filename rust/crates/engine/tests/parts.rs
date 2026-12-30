//! Division of the book, source identity and transitions back to normal flow.
use postext_engine::{
    Chapter, Document, Edit, Engine, Rect, Snapshot,
    vdt::{BlankReason, Decoration, LineRole},
};
use serde_json::{Value, json};
use std::sync::Arc;

fn engine() -> Engine {
    let mut engine = Engine::new();
    for (name, data) in [
        ("EB Garamond", include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice()),
        ("EB Garamond", include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf").as_slice()),
        ("Open Sans", include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf").as_slice()),
        ("Open Sans", include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-700.ttf").as_slice()),
    ] {
        engine.register_font(name, data).unwrap();
    }
    engine
}
fn pt(n: usize) -> Value {
    json!({"unit":"pt","value":n})
}
fn settings() -> Value {
    json!({"page":{"width":pt(360),"height":pt(246),"dpi":72,
        "margins":{"top":pt(18),"right":pt(18),"bottom":pt(18),"left":pt(18)}},
        "layout":{"layoutType":"double"},
        "header":{"elements":[]},"footer":{"elements":[{"kind":"text","id":"running","content":"{pageNumber}/{totalPages} {partNumber} {partTitle}"}]},
        "parts":{"margins":{"top":pt(60),"right":pt(24),"bottom":pt(12),"left":pt(30)}},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":pt(12),"lineHeight":pt(16),
            "firstLineIndent":pt(0),"textAlign":"left","hyphenation":{"enabled":false}}})
}
fn book(text: &str) -> Document {
    Document::markdown(text).with_config(settings()).unwrap()
}
fn body(v: &Snapshot) -> Vec<&str> {
    v.pages()
        .flat_map(|p| {
            p.lines().filter_map(|(f, l)| {
                (p.part_opener().is_none_or(|part| f.block != part.block) && l.role == LineRole::Body)
                    .then_some(l.text())
            })
        })
        .collect()
}
fn footer(v: &Snapshot, n: usize) -> &str {
    let page = v.page(n).unwrap();
    page.decorations
        .iter()
        .zip(page.decoration_sources.iter())
        .find_map(|(dec, origin)| match (dec, origin) {
            (Decoration::Text(l), postext_engine::vdt::DecorationSource::Footer(_)) => Some(l.text()),
            _ => None,
        })
        .unwrap()
}
fn fresh(e: &Engine, v: &Snapshot) {
    let built = e.compose(v.document()).unwrap();
    assert_eq!(v.page_number_restarts(), built.page_number_restarts());
    assert_eq!(v.diagnostics(), built.diagnostics());
    assert!(v.pages().eq(built.pages()));
}

#[test]
fn the_title_is_relative_to_the_fence_and_shared_with_its_running_marks() {
    let source = "Preface 🦉.\n\n:::part{number=\" III \" title=\"  River 🦉 flows  \" style=blue palette=\"band=#BAD; bad=abcd, other: 0077AA band:#abc12388\"}\n:::\n\nFinal.";
    let engine = engine();
    let mut s = engine.session(book(source)).unwrap();
    let old = s.compose().unwrap();
    assert_eq!(old.page_count(), 4);
    let p = old.page(2).unwrap();
    assert_eq!(p.content, Rect::new(30., 60., 306., 174.));
    assert_eq!(p.columns.len(), 1);
    let op = p.part_opener().unwrap();
    assert_eq!(&*op.number, "III");
    assert_eq!(&*op.title, "River 🦉 flows");
    assert_eq!(op.style.as_deref(), Some("blue"));
    assert_eq!(op.palette.len(), 2);
    assert_eq!(&*op.palette["band"], "#abc12388");
    assert_eq!(&*op.palette["other"], "#0077aa");
    assert!(old.part_title_source(0).is_none());
    for page in [1, 2, 3] {
        assert!(Arc::ptr_eq(p.part.as_ref().unwrap(), old.page(page).unwrap().part.as_ref().unwrap()));
        assert_eq!(old.page(page).unwrap().part_opener().is_some(), page == 2);
        let source_range = old.part_title_source(page).unwrap();
        assert_eq!(&source[source_range.bytes()], "River 🦉 flows");
        assert_eq!(source_range.start.utf16, source[..source_range.start.utf8].encode_utf16().count());
    }
    assert_eq!(old.page(1).unwrap().blank_reason, Some(BlankReason::Parity));
    assert_eq!(footer(&old, 1), "2/4 III River 🦉 flows");
    let change = s.edit(Edit::new(&old, 0, 0..7, "First preface")).unwrap();
    let moved = &change.snapshot;
    assert_eq!(moved.part_title_source(3).unwrap().start.utf8, old.part_title_source(3).unwrap().start.utf8 + 6);
    assert!(Arc::ptr_eq(&old.retain_page(2).unwrap(), &moved.retain_page(2).unwrap()));
    fresh(&engine, moved);
    let update = s.edit(Edit::new(moved, 0, moved.part_title_source(2).unwrap().bytes(), "Gardens")).unwrap();
    for page in 1..4 {
        assert!(update.damage.iter().any(|d| d.page == page));
        assert!(footer(&update.snapshot, page).ends_with("III Gardens"));
    }
    assert_eq!(footer(&old, 3), "4/4 III River 🦉 flows");
    fresh(&engine, &update.snapshot);
}

#[test]
fn empty_dividers_hold_folios_without_a_trailing_leaf() {
    let e = engine();
    let divider = ":::part{number=\"4\"}\n:::";
    let source = format!("One.\n\n:::numbering{{startAt=13 format=upper-roman}}\n\n{divider}\n\n{divider}");
    let v = e.compose(&book(&source)).unwrap();
    assert_eq!(v.pages().map(|p| &*p.label).collect::<Vec<_>>(), ["1", "2", "XIII", "XIV", "XV"]);
    assert_eq!(v.page_number_restarts(), [2]);
    for n in [2, 4] {
        assert!(v.page(n).unwrap().part_opener().is_some());
        assert_eq!(&source[v.part_title_source(n).unwrap().bytes()], ":::part{number=\"4\"}");
    }
    let v = e.compose(&book(&format!(":::numbering{{start=13}}\n\n{divider}"))).unwrap();
    assert_eq!(v.page_count(), 1);
    assert_eq!(&*v.page(0).unwrap().label, "1");
}

#[test]
fn hidden_parts_wait_for_following_content_and_never_split_a_column_run() {
    let e = engine();
    for page in ["false", "No", "OFF", "0"] {
        let v = e
            .compose(&book(&format!(
                "One.\n\n:::part{{number=I title=\"Water\" page=\"{page}\"}}\nNot printed.\n:::\n\nTwo."
            )))
            .unwrap();
        assert_eq!(v.page_count(), 1);
        assert_eq!(body(&v), ["One.", "Two."]);
        let p = v.page(0).unwrap();
        assert_eq!(p.columns[1].fragments.len(), 1);
        assert!(p.part_opener().is_none());
        assert_eq!(footer(&v, 0), "1/1 I Water");
    }
    let v = e.compose(&book("One.\n\n:::part{title=\"Later\" page=false}\n:::")).unwrap();
    assert!(v.page(0).unwrap().part.is_none());
}

#[test]
fn a_part_uses_one_unbalanced_frame_then_returns_to_the_book() {
    let e = engine();
    let paragraphs = (1..=13).map(|i| format!("Paragraph {i}.")).collect::<Vec<_>>();
    let v =
        e.compose(&book(&format!(":::part{{title=\"Source\"}}\n{}\n:::\n\nFinal.", paragraphs.join("\n\n")))).unwrap();
    assert_eq!(v.page_count(), 3);
    let opener = v.page(0).unwrap();
    assert_eq!(opener.columns[0].flow_bounds.height, 174.);
    assert_eq!(opener.columns[0].fragments.len(), 10);
    let rest = v.page(1).unwrap();
    assert_eq!(rest.columns[0].fragments.len(), 2);
    assert_eq!(rest.columns[1].fragments.len(), 1);
    assert_eq!(rest.columns[0].flow_bounds.height, 32.);
    assert_eq!(body(&v)[..13], paragraphs);
    assert_eq!(body(&v)[13], "Final.");
}

#[test]
fn manual_breaks_keep_capacity_and_automatic_boundaries_use_the_last_grid_row() {
    let e = engine();
    for n in [1, 2, 7, 13, 14, 25] {
        let prefix = "Text.\n\n".repeat(n);
        for (marker, height) in [(":::pagebreak", 210.), (":::part{title=\"End\"}\n:::", n.div_ceil(2) as f64 * 16.)] {
            let v = e.compose(&book(&format!("{prefix}{marker}"))).unwrap();
            assert_eq!(v.page(0).unwrap().columns[0].flow_bounds.height, height);
            assert_eq!(v.page(0).unwrap().columns[1].flow_bounds.height, height);
            assert_eq!(body(&v).len(), n);
        }
    }
}

#[test]
fn a_divider_in_a_later_chapter_restores_the_original_body_and_list_style() {
    let e = engine();
    let mut cfg = settings();
    cfg["parts"]["bodyStyle"] = json!({"fontFamily":"Open Sans","fontSize":pt(15),"lineHeight":pt(19),
        "numberColor":{"hex":"#006677"},"orderedLists":{"numberFormat":"upper-roman","separator":")"}});
    let source = ":::part{title=\"The valley\"}\n1. A list\n2. Another item\n:::\n\n1. Last";
    let d = Document::book(
        "Atlas",
        "en",
        vec![Chapter::new("one.md", "One", "Preamble."), Chapter::new("two.md", "Two", source)],
        cfg,
    )
    .unwrap();
    let v = e.compose(&d).unwrap();
    assert_eq!(v.part_title_source(2).unwrap().chapter, 1);
    let labels: Vec<_> =
        v.pages().flat_map(|p| p.lines()).filter(|(_, l)| l.role == LineRole::Marker).map(|(_, l)| l.text()).collect();
    assert_eq!(labels, ["I)", "II)", "1."]);
    let h: Vec<_> = v
        .pages()
        .flat_map(|p| p.lines())
        .filter(|(f, l)| matches!(f.role, postext_engine::vdt::Role::ListItem(_)) && l.role == LineRole::Body)
        .map(|(_, l)| l.bounds.height)
        .collect();
    assert_eq!(h, [19., 19., 16.]);
}

#[test]
fn a_visible_empty_divider_is_a_real_contents_destination_in_reading_order() {
    let e = engine();
    let mut cfg = settings();
    cfg["layout"]["layoutType"] = "single".into();
    let index = ":::toc{levels=\"1\"}";
    let source = ":::numbering{startAt=13 format=upper-roman}\n\n:::part{number=\"III\" title=\"Upstream\"}\n:::\n\n# First\n\nBody.";
    let d = Document::book(
        "Atlas",
        "en",
        vec![Chapter::new("index.md", "Index", index), Chapter::new("one.md", "River", source)],
        cfg,
    )
    .unwrap();
    let v = e.compose(&d).unwrap();
    let entry = v.reading_order().find(|r| r.first.contents_entry().is_some_and(|e| e.level == 0)).unwrap();
    let record = entry.first.contents_entry().unwrap();
    let dest = v.contents_destination(entry.first).unwrap();
    let opening = v.page(dest.page).unwrap();
    let band = opening.part_band.as_ref().unwrap();
    let part = opening.part_opener().unwrap();
    assert_eq!(record.target, part.block);
    assert_eq!(record.destination, Some(part.block));
    assert_eq!(record.label.as_deref(), Some("XIII"));
    assert_eq!(&*opening.label, "XIII");
    assert_eq!(dest.fragment, band.fragment);
    assert_eq!(v.locations(part.block), [dest]);
    assert!(opening.columns[0].fragments.is_empty());
    let f = v.fragment(dest).unwrap();
    assert_eq!(f.role, postext_engine::vdt::Role::Heading(1));
    assert_eq!(opening.fragment_flow_box(dest.fragment), Some(f.bounds));
    let printed: Vec<_> = v.reading_order().filter(|r| r.id == part.block).map(|r| &*r.text.unwrap().value).collect();
    assert_eq!(printed, ["III Upstream"]);
    assert_eq!(v.resolved_text(part.block), Some(&band.text));
}

#[test]
fn title_ink_has_real_grapheme_stops_in_each_writing_mode() {
    use postext_engine::{Affinity, LineId, Position, Selection, Target};
    let e = engine();
    let text = ":::part{number=\"VIII\" title=\"  Río fluye  \"}\n:::";
    for mode in ["horizontal-tb", "vertical-rl", "vertical-lr"] {
        let mut cfg = settings();
        cfg["layout"] = json!({"layoutType":"single","writingMode":mode});
        let v = e.compose(&Document::markdown(text).with_config(cfg).unwrap()).unwrap();
        let p = v.page(0).unwrap();
        let op = p.part_opener().unwrap();
        let location = v.locations(op.block)[0];
        let f = v.fragment(location).unwrap();
        let line = &f.lines[0];
        let source = v.part_title_source(0).unwrap();
        assert_eq!(v.line_source(f, line), Some(source), "{mode}");
        assert_eq!(line.text(), "VIII Río fluye");
        assert!(line.line.glyphs.iter().take(4).all(|g| g.source().is_empty()));
        let carets = v.carets(LineId { location, line: 0 }).unwrap();
        let stops = carets.iter().map(|c| c.offset.utf8).collect::<std::collections::BTreeSet<_>>();
        let mut expected = std::collections::BTreeSet::new();
        for (byte, _) in text[source.bytes()].char_indices() {
            let at = source.start.utf8 + byte;
            expected.insert(at);
            let caret = v.caret(Position::new(0, at), Affinity::Downstream).unwrap();
            assert_eq!(caret.offset.utf8, at, "{mode}");
            let back = v.caret_at(0, caret.center()).unwrap();
            assert_eq!(back.offset.utf8, at, "{mode}");
        }
        expected.insert(source.end.utf8);
        assert_eq!(stops, expected);
        let selection = Selection::from(source);
        let h = v.highlights(&[selection]).unwrap();
        assert_eq!(h.len(), 1, "{mode}");
        assert_eq!(h[0].location, location);
        assert_eq!(h[0].source, source);
        assert_eq!(v.selected_source(selection, "").unwrap(), "Río fluye");
        let hit = v.hit_test(0, h[0].bounds.center()).unwrap();
        assert_eq!(hit.source, source);
        assert!(matches!(hit.target,Target::Text(c) if c.line.location==location));
        assert!(p.bounds.contains(h[0].bounds.center()));
    }
}

#[test]
fn a_designed_title_shares_only_the_authored_letters_with_the_source() {
    use postext_engine::{
        Selection,
        vdt::{DecorationSource, PartContent},
    };
    let mut cfg = settings();
    cfg["parts"]["design"] = json!({"elements":[
        {"id":"band","kind":"box","style":{"backgroundColor":{"paletteId":"accent","hex":"#abcdef"}},
           "placement":{"anchor":{"to":"page","edge":"top-left"},"size":{"width":"fill","height":pt(40)}}},
        {"id":"name","kind":"text","fontSize":pt(10),"content":"Book {numberDecimal} / {titleText}",
            "placement":{"anchor":{"edge":"top"},"offset":{"y":pt(12)},"size":{"width":pt(145),"height":"auto"}},
            "overflow":"wrap","align":"center"}]});
    let source = ":::part{number=\"第十二部\" title=\"A chapter in the history of the green and high hills\" palette=\"accent=#445566\"}\n:::";
    let v = engine().compose(&Document::markdown(source).with_config(cfg).unwrap()).unwrap();
    let page = v.page(0).unwrap();
    let band = page.part_band.as_ref().unwrap();
    let f = &page.fragments[band.fragment];
    assert_eq!(band.elements.len(), 2);
    assert!(matches!(band.elements[0].content,PartContent::Box(c)if c==postext_engine::Color::rgb(68,85,102)));
    assert!(page.decoration_sources.iter().any(|d| matches!(d,DecorationSource::Part(Some(id))if &**id=="band")));
    assert_eq!(f.lines.len(), 2);
    assert!(f.lines[0].text().starts_with("Book 12 / A chapter"));
    let selection = Selection::from(v.part_title_source(0).unwrap());
    let ranges = v.highlights(&[selection]).unwrap();
    assert_eq!(ranges.len(), 2);
    for (l, h) in f.lines.iter().zip(ranges) {
        let s = v.line_source(f, l).unwrap();
        assert_eq!(s, h.source);
        assert!(l.text().ends_with(&source[s.bytes()]));
    }
    assert_eq!(v.reading_order().count(), 1);
    assert_eq!(
        v.reading_order().next().unwrap().text.unwrap().value.as_ref(),
        "第十二部 A chapter in the history of the green and high hills"
    );
}

#[test]
fn a_text_slot_defaults_to_eight_points_centered_on_both_axes() {
    let mut cfg = settings();
    cfg["bodyText"]["fontFamily"] = json!("Open Sans");
    cfg["bodyText"]["fontWeight"] = json!(700);
    cfg["bodyText"]["italic"] = json!(true);
    cfg["parts"]["design"] = json!({"elements":[{
        "kind":"text","content":"{titleText}",
        "placement":{"anchor":{"to":"page","edge":"top"},"size":{"width":pt(180),"height":pt(60)}}
    }]});
    let source = ":::part{title=\"Dawn\"}\n:::";
    let view = engine().compose(&Document::markdown(source).with_config(cfg).unwrap()).unwrap();
    let page = view.page(0).unwrap();
    let band = page.part_band.as_ref().unwrap();
    assert_eq!(band.elements[0].bounds, Rect::new(90., 0., 180., 60.));
    let placed = &page.fragments[band.fragment].lines[0];
    let l = &placed.line;
    assert!((l.height - 9.6).abs() < 1e-8);
    assert!((placed.bounds.y - 25.2).abs() < 1e-8);
    assert!((placed.bounds.x + l.alignment + l.natural * 0.5 - 180.).abs() < 1e-8);
    assert_eq!(placed.text(), "Dawn");
}

/// The places are those of 1.x for the same source.
#[test]
fn the_blank_back_of_a_part_takes_a_design_of_its_own() {
    let px = |n: f64| json!({"value":n,"unit":"px"});
    let place = |edge: &str| json!({"to":"container","edge":edge});
    let odd = json!({"enabled":true,"parity":"odd"});
    let config = json!({"parts":{"breakAfter":odd,"versoDesign":{"elements":[
        {"id":"b","kind":"box","style":{"backgroundColor":{"hex":"#ddeeff","model":"hex"}},
            "placement":{"anchor":place("top-left"),"size":{"width":px(100.),"height":px(80.)}}},
        {"id":"t","kind":"text","content":"Part {number}: {titleText}","fontFamily":"EB Garamond","fontSize":px(20.),
            "placement":{"anchor":place("bottom-left"),"offset":{"x":px(30.),"y":px(-40.)}}}]}}});
    let source = |after: &str| format!("Before.\n\n:::part{{number=\"2\" title=\"The garden\"}}\n:::\n\n{after}");
    let compose = |after: &str| {
        engine().compose(&Document::markdown(source(after)).with_config(config.clone()).unwrap()).unwrap()
    };
    let v = compose("Text.");
    let opening = v.pages().find(|p| p.part_opener().is_some()).unwrap().index;
    let back = v.page(opening + 1).unwrap();
    assert!(back.fragments.is_empty());
    let boxes: Vec<_> = back
        .decorations
        .iter()
        .filter_map(|d| if let Decoration::Fill(r, c) = d { Some((*r, c.hex())) } else { None })
        .collect();
    assert!(boxes.contains(&(Rect::new(0., 0., 100., 80.), "#ddeeff".into())), "{boxes:?}");
    let text = back.decorations.iter().find_map(|d| match d {
        Decoration::Text(l) if l.line.text.starts_with("Part") => Some(l),
        _ => None,
    });
    let line = text.unwrap();
    assert_eq!(&*line.line.text, "Part 2: The garden");
    assert!((line.baseline() - 2789.8457).abs() < 0.01 && (line.origin().x - 30.).abs() < 0.01, "{}", line.baseline());
    // Another page of the part has no such design.
    assert!(v.pages().filter(|p| p.index != back.index).all(|p| {
        !p.decorations.iter().any(|d| matches!(d, Decoration::Text(l) if l.line.text.starts_with("Part")))
    }));
}

/// The tree gives the frame of a part on the axes of the text.
#[test]
fn the_frame_of_a_part_is_turned_with_vertical_text() {
    let mut config = settings();
    config["locale"] = "ja".into();
    config["layout"] = json!({"layoutType":"single","writingMode":"vertical-rl"});
    let doc = Document::markdown(":::part{number=1 title=\"Water\"}\n:::\n\nText.").with_config(config).unwrap();
    let tree = engine().compose(&doc).unwrap().document_tree();
    let page = tree["pages"].as_array().unwrap().iter().find(|p| p["openerBand"].is_object()).unwrap();
    let size = |v: &Value, key: &str| v[key].as_f64().unwrap().round();
    let frame = &page["openerBand"]["bbox"];
    assert_eq!((size(page, "width"), size(page, "height")), (360., 246.));
    assert_eq!((size(frame, "width"), size(frame, "height")), (246., 360.));
}

#[test]
fn part_dividers_can_retain_a_cover_from_a_larger_trim() {
    let mut c = settings();
    c["parts"]["margins"]["top"] = pt(238);
    let doc = Document::markdown(":::part{title=\"Heading\"}\nA new part.\n:::\n\nFinal.").with_config(c).unwrap();
    let v = engine().compose(&doc).unwrap();
    let area = v.page(0).unwrap().content;
    assert_eq!((area.x, area.width), (30., 306.));
    assert_eq!((area.y, area.height), (18., 210.));
    let notices = v.setting_notices();
    let top = notices.iter().find(|n| n.path == "parts.margins.top").unwrap();
    assert_eq!((top.value.as_str(), top.used.as_str()), ("238pt", "18pt"));
    assert_eq!(doc.config()["parts"]["margins"]["top"], pt(238));
}
