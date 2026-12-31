//! Public APIs only. Neither ranges nor placed ink come from an exchange file.
use postext_engine::{
    Affinity, Brush, CancellationToken, Chapter, Command, Composer, Document, Edit, Engine, Error, FontLibrary, Owner,
    Path, Point, Position, Selection, Snapshot, Styles, TabAlign, TabLeaderKind, TabLength, TabPosition, TabSettings,
    TabStop,
};
use serde_json::{Value, json};
use std::sync::Arc;

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const SANS: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf");

fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", ROMAN).unwrap();
    e.register_font("Open Sans", SANS).unwrap();
    e
}
fn px(n: usize) -> Value {
    json!({"unit":"px","value":n})
}
fn close(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-6, "{x} px != {y} px")
}

fn settings() -> Value {
    json!({
        "page":{"width":px(1620),"height":px(2250),"dpi":150},
        "layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),"textAlign":"left",
        "firstLineIndent":px(0),"snapToGrid":false,"hyphenation":{"enabled":false}},
        "pageTemplates":[{"id":"menu","area":"trim","frames":[{"name":"prices","flow":true,"width":px(510)}]}]
    })
}
fn source(s: &str) -> String {
    format!("::::page{{template=menu}}\n{s}\n::::")
}
fn book(s: &str, config: Value) -> Document {
    Document::book("Menu", "es", vec![Chapter::new("x.md", "", source(s))], config).unwrap()
}
fn line(v: &Snapshot) -> &postext_engine::PlacedLine {
    &v.page(0).unwrap().frame_content("prices").unwrap()[0].lines[0]
}

#[test]
fn the_separator_uses_the_publication_locale_and_the_indent_only_once() {
    let e = engine();
    let mut c = settings();
    c["bodyText"]["language"] = json!("en");
    c["bodyText"]["firstLineIndent"] = px(33);
    c["bodyText"]["tabStops"] = json!([{"position":"70%","align":"decimal","leader":". ","leaderGap":px(5)}]);
    let v = e.compose(&book("Café :tab 12,50", c)).unwrap();
    let l = line(&v);
    assert_eq!(l.text(), "Café\t12,50");
    let row = &l.line;
    let [t] = row.tabs() else { panic!() };
    assert_eq!((t.align, t.offset), (TabAlign::Decimal, 4));
    close(t.at, 357.);
    close(t.start, 57.344);
    close(t.end + 33. + 30.72, 357.);
    let comma = row.glyphs.iter().find(|g| g.cluster == 7 && g.cluster_end == 8).unwrap();
    close(l.origin().x + comma.pen, 357.);
    let leader = t.leader.as_ref().unwrap();
    let TabLeaderKind::Text(pattern) = &leader.kind else { panic!() };
    assert!(pattern.starts_with(". .") && pattern.ends_with('.'));
    close(leader.x + leader.width, t.end - 5.);
    for run in row.runs.iter().filter(|r| r.is_leader()) {
        assert_eq!(row.run_text(run), Some(""));
        assert!(run.span.is_none() && run.hyperlink_span().is_none());
        assert!(row.run_glyphs(run).unwrap().iter().all(|g| g.source().is_empty() && g.cluster == g.cluster_end));
    }
}

#[test]
fn leader_ink_is_paint_only_and_the_gap_is_one_selectable_character() {
    let s = "Café :tab{at=380px align=end leader=. gap=4px} 8,25";
    let raw = source(s);
    let v = engine().compose(&book(s, settings())).unwrap();
    let l = line(&v);
    let t = &l.line.tabs()[0];
    let a = raw.find(":tab").unwrap();
    let b = raw.rfind('}').unwrap() + 1;
    let from = Position::new(0, a);
    let to = Position::new(0, b);
    let selection = Selection::new(from, to);
    assert_eq!(v.selected_source(selection, "").unwrap(), &raw[a..b]);
    let hit = v.highlights(&[selection]).unwrap();
    assert_eq!(hit.len(), 1);
    close(hit[0].bounds.x, l.origin().x + t.start);
    close(hit[0].bounds.width, t.end - t.start);
    // A hit at equal distance prefers the downstream edge. The trailing
    // source space and the start of the field share that point.
    let next = raw.find("8,25").unwrap();
    close(v.caret(to, Affinity::Upstream).unwrap().start.x, l.origin().x + t.end);
    for share in [0.01, 0.12, 0.35, 0.58, 0.67, 0.89, 0.99] {
        let p = Point::new(l.origin().x + t.start + share * (t.end - t.start), l.bounds.center().y);
        let at = v.caret_at(0, p).unwrap();
        assert_eq!(at.offset.utf8, if share < 0.5 { a } else { next });
        assert_eq!(at.offset.utf16, raw[..at.offset.utf8].encode_utf16().count());
        assert_eq!(v.caret(Position::new(0, at.offset.utf8), Affinity::Downstream).unwrap().line, at.line);
    }
    let display = v.display_list(0).unwrap();
    assert!(display.commands.iter().any(|c| matches!(c,Command::Push(g)if matches!(g.owner,Owner::Decoration))));
    assert!(
        display
            .commands
            .iter()
            .any(|c| matches!(c,Command::Glyphs(g)if g.run.is_leader()&&g.text.is_empty()&&!g.glyphs.is_empty()))
    );
}

#[test]
fn a_form_rule_is_positioned_without_inserting_visible_characters() {
    let v = engine().compose(&book("Firma :tab{at=end leader=rule gap=2px}", settings())).unwrap();
    let l = line(&v);
    let tab = &l.line.tabs()[0];
    assert_eq!(l.text(), "Firma\t");
    assert_eq!(l.line.missing_glyphs(), 0);
    let rule = tab.leader.as_ref().unwrap();
    assert_eq!(rule.kind, TabLeaderKind::Rule);
    close(rule.x, tab.start + 2.);
    close(rule.x + rule.width, 510.);
    let display = v.display_list(0).unwrap();
    let (a, b, width) = display
        .commands
        .iter()
        .find_map(|c| match c {
            Command::Path(Path::Rule(a, b), Brush::Stroke(_, w)) => Some((*a, *b, *w)),
            _ => None,
        })
        .unwrap();
    close(a.x, rule.x);
    close(b.x, 510.);
    close(a.y, b.y);
    close(a.y, l.baseline() + 3.2);
    close(width, 1.6);
}

#[test]
fn the_rule_uses_the_body_size_even_with_extra_leading_and_small_type() {
    for (size, height, dy, stroke) in [(8, 24, 0.8, 0.5), (21, 60, 2.1, 1.05)] {
        let mut c = settings();
        c["bodyText"]["fontSize"] = px(size);
        c["bodyText"]["lineHeight"] = px(height);
        let v = engine().compose(&book("Firma :tab{at=end leader=rule}", c)).unwrap();
        let l = line(&v);
        let display = v.display_list(0).unwrap();
        let (y, width) = display
            .commands
            .iter()
            .find_map(|c| match c {
                Command::Path(Path::Rule(a, _), Brush::Stroke(_, w)) => Some((a.y, *w)),
                _ => None,
            })
            .unwrap();
        close(y - l.baseline(), dy);
        close(width, stroke);
        assert_eq!(l.line.tab_em(), Some(size as f64));
        let rule = l.tab_rule_bounds(0).unwrap();
        close(rule.center().y, y);
        close(rule.height, width);
        assert_eq!(l.tab_rule_bounds(1), None);
        let region = v.display_region(0, rule).unwrap();
        assert!(region.commands.iter().any(|c| matches!(c, Command::Path(Path::Rule(_, _), _))));
        assert!(l.ink_bounds().unwrap().right() >= 510. - 1e-6);
    }
}

#[test]
fn the_tab_uses_the_file_with_the_word_space_and_keeps_its_source() {
    let mut engine = Engine::new();
    for range in ["U+0020", "U+0021-007E"] {
        let face = postext_engine::FontDescriptor::new("EB Garamond").unicode_range(range);
        engine.register_font(face, ROMAN).unwrap();
    }
    let mut config = settings();
    config["bodyText"]["tabStops"] = json!([{"position":"4em"}]);
    let v = engine.compose(&book("a\t12", config)).unwrap();
    let row = &line(&v).line;
    assert_eq!(&*row.text, "a\t12");
    let [stop] = row.tabs() else { panic!() };
    close(stop.end, 128.);
    let tab = row.glyphs.iter().find(|g| g.cluster == 1 && g.cluster_end == 2).unwrap();
    assert_eq!(tab.source(), 1..2);
    assert_ne!(tab.id, 0);
    assert_eq!(row.missing_glyphs(), 0);
}

#[test]
fn consecutive_literal_tabs_have_one_logical_character_and_distinct_leaders() {
    let mut c = settings();
    c["bodyText"]["tabStops"] = json!([{"position":"4em","align":"end","leader":"."},
        {"position":"13em","align":"end","leader":"–"}]);
    for s in ["a\t\t12", "a\t \t12"] {
        let v = engine().compose(&book(s, c.clone())).unwrap();
        let l = &line(&v).line;
        assert_eq!(&*l.text, "a\t12");
        let [a, b] = l.tabs() else { panic!() };
        assert_eq!((a.offset, b.offset), (1, 1));
        close(a.end, 128.);
        close(a.end, b.start);
        close(l.advance, 416.);
        assert!(a.leader.is_some() && b.leader.is_some());
        assert_eq!(l.runs.iter().filter(|v| v.is_leader()).count(), 2);
        let tab = l.glyphs.iter().find(|g| g.cluster == 1 && g.cluster_end == 2).unwrap();
        assert_eq!(tab.source(), 1..s.find('1').unwrap());
    }
    let v = engine().compose(&book("a\t\t12", settings())).unwrap();
    assert_eq!(line(&v).text(), "a 12");
    assert!(line(&v).line.tabs().is_empty());
}

#[test]
fn a_tab_on_its_own_has_an_editable_range_but_no_printed_line() {
    let s = ":tab{at=end leader=rule}";
    let v = engine().compose(&book(s, settings())).unwrap();
    assert_eq!(v.page(0).unwrap().lines().count(), 0);
    let f = v.frame_source(0, "prices").unwrap();
    assert_eq!(v.selected_source(f.into(), "").unwrap(), s);
    assert_eq!(v.exchange_frame_source(0, "prices"), Some(f));
}

#[test]
fn a_wrapped_tab_keeps_its_own_directive_and_the_rest_of_the_field() {
    let s = "Cup :tab All the hills of the valley";
    let mut c = settings();
    c["pageTemplates"][0]["frames"][0]["width"] = px(223);
    c["bodyText"]["tabStops"] = json!([{"position":px(155),"align":"end"}]);
    let v = engine().compose(&book(s, c)).unwrap();
    let f = &v.page(0).unwrap().frame_content("prices").unwrap()[0];
    let [a, b, last] = &*f.lines else { panic!() };
    assert_eq!(a.text(), "Cup");
    assert_eq!(b.text(), "\tAll the hills of the");
    close(b.line.tabs()[0].end, 0.);
    let r = v.line_source(f, b).unwrap();
    assert_eq!(v.selected_source(r.into(), "").unwrap(), ":tab All the hills of the");
    assert_eq!(v.selected_source(v.line_source(f, last).unwrap().into(), "").unwrap(), "valley");
}

#[test]
fn the_receiving_measure_and_both_sides_of_the_decimal_recompose_like_a_new_book() {
    let e = engine();
    let mut c = settings();
    c["bodyText"]["tabStops"] = json!([{"position":"65%","align":"decimal","leader":"."}]);
    c["bodyText"]["paragraphSpacing"] = px(0);
    c["pageTemplates"][0]["frames"] = json!([
        {"name":"prices","flow":true,"width":px(510),"height":px(84),"next":"tail"},
        {"name":"tail","width":px(420),"height":px(1500),
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(555),"y":px(0)}}}
    ]);
    let s = ":::frame{slot=prices}\nCoffee :tab 3,25\n\nTea :tab 4,00\n\nLemon :tab 1,70\n\nWater :tab 15,80\n:::";
    let raw = source(s);
    for (find, change) in [("15", "9"), ("80", "725"), ("15", "1255"), ("Water", "French spring water with ice")] {
        let mut session = e.session(book(s, c.clone())).unwrap();
        let original = session.compose().unwrap();
        let page = original.page(0).unwrap();
        let receiver = page.frame_content("tail").unwrap().last().unwrap();
        let tail = &receiver.lines[0];
        let stop = &tail.line.tabs()[0];
        close(stop.at, 273.);
        close(line(&original).line.tabs()[0].at, 331.5);
        let at = raw.find(find).unwrap();
        let edit = Edit::new(&original, 0, at..at + find.len(), change);
        let prediction = session.preview(edit.clone()).unwrap().expect("independent tab");
        assert_eq!(prediction.preserves_flow, find != "Water");
        if find != "Water" {
            close(prediction.paragraph.lines[0].tabs()[0].at, 273.);
        }
        let token = CancellationToken::new();
        assert!(matches!(session.edit_with(edit.clone(), &token, |_| token.cancel()), Err(Error::Cancelled)));
        assert_eq!(session.snapshot().unwrap().revision(), original.revision());
        let applied = session.edit(edit).unwrap();
        assert_eq!(applied.reflow == postext_engine::Reflow::Paragraph, find != "Water");
        let next = applied.snapshot;
        let fresh = e.compose(next.document()).unwrap();
        assert!(next.pages().eq(fresh.pages()));
        assert_eq!(next.diagnostics(), fresh.diagnostics());
        assert_eq!(tail.text(), "Water\t15,80");
        if find != "Water" {
            let frame = next.page(0).unwrap().frame_content("tail").unwrap();
            let final_line = &frame.last().unwrap().lines[0].line;
            assert_eq!(final_line, &prediction.paragraph.lines[0]);
            let after = &final_line.tabs()[0];
            if find == "80" {
                close(after.end, stop.end);
            } else {
                assert!((after.end - stop.end).abs() > 1.);
            }
        }
    }
}

#[test]
fn vertical_directives_warn_at_authored_offsets_but_literals_do_not() {
    let s = "Thé :tab avant :tab{at=end leader=rule} après\n\nTea\t5";
    let mut c = settings();
    c["layout"]["writingMode"] = json!("vertical-rl");
    let v = engine().compose(&book(s, c)).unwrap();
    let notes = v
        .diagnostics()
        .iter()
        .filter(|d| d.code == "tabInVerticalText")
        .map(|d| v.selected_source(d.source.unwrap().into(), "").unwrap())
        .collect::<Vec<_>>();
    assert_eq!(notes, [":tab", ":tab{at=end leader=rule}"]);
    assert!(v.page(0).unwrap().lines().all(|(_, l)| l.line.tabs().is_empty() && !l.text().contains('\t')));
}

#[test]
fn rtl_leaders_use_the_visual_tab_position() {
    let mut c = settings();
    c["direction"] = json!("rtl");
    c["bodyText"]["fontFamily"] = json!("Open Sans");
    c["bodyText"]["tabStops"] = json!([{"position":px(386),"align":"end","leader":".","leaderGap":px(5)}]);
    let v = engine().compose(&book("عسل :tab 32.10", c)).unwrap();
    let row = &line(&v).line;
    assert!(row.rtl);
    let tab = &row.tabs()[0];
    let leader = tab.leader.as_ref().unwrap();
    let run = row.runs.iter().find(|r| row.run_text(r) == Some("\t")).unwrap();
    let dots = row.runs.iter().find(|r| r.is_leader()).unwrap();
    assert!(run.rtl());
    close(leader.x, run.start + 5.);
    close(dots.start, leader.x);
    assert!(leader.x + leader.width <= run.start + run.advance - 5. + 0.01);
    close(row.advance, 386.);
}

#[test]
fn typed_stops_in_a_standalone_composer_keep_an_integer_at_the_end() {
    let mut library = FontLibrary::new();
    library.register("EB Garamond", ROMAN).unwrap();
    let mut worker = Composer::new(library);
    let mut style = (*Styles::resolve(&settings(), "es").unwrap().body).clone();
    style.first_indent = 13.;
    let mut stop = TabStop::new(TabPosition::Percent(70.));
    stop.align = TabAlign::Decimal;
    style.tabs = Some(Arc::new(TabSettings { stops: Arc::from([stop]), interval: Some(TabLength::Pixels(50.)) }));
    for w in 275..=492 {
        let w = w as f64;
        let p = worker.plain("Tea\t28", &style, w).unwrap();
        assert_eq!(p.lines.len(), 1);
        let l = &p.lines[0];
        let t = &l.tabs()[0];
        close(t.at, w * 0.7);
        close(l.advance + l.offset, t.at);
        close(l.glyphs.iter().map(|g| g.advance).sum(), l.advance);
        assert!(l.glyphs.iter().all(|g| g.source_end <= 6));
    }
}

#[test]
fn edit_inline_stops_and_repeated_literal_tabs_in_place() {
    let e = engine();
    let mut c = settings();
    c["bodyText"]["tabStops"] = json!([{"position":px(125)},{"position":px(350),"align":"decimal","leader":"."}]);
    for (s, old, new, stops, position) in [
        ("Thé :tab{at=72% align=end leader=rule gap=2px} 35", "72%", "65%", 1, 331.5),
        ("Thé :tab{at=72% align=decimal decimal=,} 35,5", "35", "211", 1, 367.2),
        ("Thé\t\t35,5", "35", "812", 2, 350.),
        ("Thé\t\t35,5", "\t\t", "\t", 1, 125.),
        ("Thé 35", " ", " :tab{at=270px align=end} ", 1, 270.),
    ] {
        let mut session = e.session(book(s, c.clone())).unwrap();
        let original = session.compose().unwrap();
        let at = source(s).find(old).unwrap();
        let edit = Edit::new(&original, 0, at..at + old.len(), new);
        let prediction = session.preview(edit.clone()).unwrap().expect("self-contained field");
        assert!(prediction.preserves_flow, "{s}");
        let update = session.edit(edit).unwrap();
        assert_eq!(update.reflow, postext_engine::Reflow::Paragraph);
        let view = &update.snapshot;
        let stats = view.statistics();
        assert_eq!((stats.parsed_chapters, stats.parsed_blocks, stats.measured), (0, 1, 1));
        assert_eq!(update.damage.len(), 1);
        assert_eq!(update.damage[0].block, Some(prediction.block));
        let applied = &line(view).line;
        assert_eq!(applied, &prediction.paragraph.lines[0]);
        assert_eq!(applied.tabs().len(), stops);
        close(applied.tabs().last().unwrap().at, position);
        let fresh = e.compose(view.document()).unwrap();
        assert!(view.pages().eq(fresh.pages()));
        assert_eq!(view.diagnostics(), fresh.diagnostics());
        assert_eq!(
            view.selected_source(view.frame_source(0, "prices").unwrap().into(), "").unwrap(),
            s.replacen(old, new, 1)
        );
        assert_eq!(original.selected_source(original.frame_source(0, "prices").unwrap().into(), "").unwrap(), s);
    }
}

#[test]
fn adding_moving_and_removing_a_vertical_stop_rebuilds_its_source_warning() {
    let e = engine();
    let mut c = settings();
    c["layout"]["writingMode"] = json!("vertical-rl");
    let mut session = e.session(book("Tea 35", c)).unwrap();
    let mut view = session.compose().unwrap();
    let mut raw = source("Tea 35");
    for (old, new, n) in [(" ", " :tab ", 1), ("Tea", "Thé, café", 1), (":tab", "", 0)] {
        let at = raw.find(old).unwrap();
        raw.replace_range(at..at + old.len(), new);
        let edit = Edit::new(&view, 0, at..at + old.len(), new);
        assert!(session.preview(edit.clone()).unwrap().is_none());
        let next = session.edit(edit).unwrap();
        assert_eq!(next.reflow, postext_engine::Reflow::Publication);
        view = next.snapshot;
        let fresh = e.compose(view.document()).unwrap();
        assert!(view.pages().eq(fresh.pages()));
        assert_eq!(view.diagnostics(), fresh.diagnostics());
        let warnings = view.diagnostics().iter().filter(|d| d.code == "tabInVerticalText").collect::<Vec<_>>();
        assert_eq!(warnings.len(), n);
        if let Some(d) = warnings.first() {
            let at = raw.find(":tab").unwrap();
            assert_eq!(d.source.unwrap().bytes(), at..at + 4);
        }
    }
}

#[test]
fn a_linked_price_can_move_to_the_following_line_and_back_after_local_edits() {
    use postext_engine::{Reflow, Stage};
    let e = engine();
    let mut c = settings();
    c["bodyText"]["tabStops"] = json!([{"position":"64%","align":"decimal","leader":"."}]);
    c["pageTemplates"][0]["frames"] = json!([
        {"name":"prices","flow":true,"width":px(510),"height":px(84),"next":"tail"},
        {"name":"tail","width":px(298),"height":px(500),
         "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(615),"y":px(0)}}}
    ]);
    let s = "Thé :tab 3,00\n\nCafé :tab 4,25\n\nCitron :tab 7,30\n\nWater :tab 15,80";
    let mut raw = source(s);
    let mut session = e.session(book(s, c)).unwrap();
    let original = session.compose().unwrap();
    let mut view = original.clone();
    let long = "Freshly pressed lemon and lime juice";
    for (old, new, local) in [
        ("15", "9", true),
        ("Café", "Cacao", true),
        ("Water", long, false),
        (long, "Water", false),
        ("9,80", "8,05", true),
        (":tab 7", ":tab{at=72% align=end} 7", true),
    ] {
        let start = raw.find(old).unwrap();
        let offset = raw[..start].encode_utf16().count();
        let edit = Edit::utf16(&view, 0, offset..offset + old.encode_utf16().count(), new).unwrap();
        let preview = session.preview(edit.clone()).unwrap().unwrap();
        assert_eq!(preview.preserves_flow, local, "{old} -> {new}");
        let token = CancellationToken::new();
        let interrupted = session.edit_with(edit.clone(), &token, |p| {
            if p.stage == Stage::Complete {
                token.cancel()
            }
        });
        assert!(matches!(interrupted, Err(Error::Cancelled)));
        assert_eq!(session.snapshot().unwrap().revision(), view.revision());
        let next = session.edit(edit.clone()).unwrap();
        assert_eq!(session.edit(edit).unwrap_err(), Error::StaleRevision);
        assert_eq!(next.reflow, if local { Reflow::Paragraph } else { Reflow::Publication });
        if local {
            assert_eq!(next.snapshot.statistics().measured, 3);
            assert_eq!(next.damage[0].block, Some(preview.block));
        }
        raw.replace_range(start..start + old.len(), new);
        view = next.snapshot;
        let fresh = e.compose(view.document()).unwrap();
        assert!(view.pages().eq(fresh.pages()));
        assert_eq!(view.diagnostics(), fresh.diagnostics());
        for (f, l) in view.page(0).unwrap().lines() {
            let r = view.line_source(f, l).unwrap();
            assert_eq!(view.selected_source(r.into(), "").unwrap(), &raw[r.bytes()]);
            let hit = l.advance_bounds().center();
            assert_eq!(view.caret_at(0, hit), fresh.caret_at(0, hit));
        }
    }
    assert_eq!(line(&original).text(), "Thé\t3,00");
}

#[test]
fn tab_boxes_and_source_survive_breaks_and_shared_offsets() {
    let e = engine();
    let mut c = settings();
    c["bodyText"]["tabStops"] = json!([{"position":"4em","align":"start"},{"position":"13em","align":"end"}]);
    let raw = "Thé\t\t12  \nEau :tab{at=12em align=decimal} 3,50";
    let view = e.compose(&book(raw, c)).unwrap();
    let f = &view.page(0).unwrap().frame_content("prices").unwrap()[0];
    assert_eq!(f.lines.len(), 2);
    let [a, b] = f.lines.as_ref() else { panic!() };
    let first = view.tab_source(f, a, 0).unwrap();
    assert_eq!(view.selected_source(first.into(), "").unwrap(), "\t\t");
    assert_eq!(view.tab_source(f, a, 1), Some(first));
    assert_eq!(a.line.tabs()[0].source(), 3..5);
    assert_eq!(a.line.tabs()[1].source(), 3..5);
    let (left, right) = (a.tab_bounds(0).unwrap(), a.tab_bounds(1).unwrap());
    close(left.x + left.width, right.x);
    let marks = view.highlights(&[first.into()]).unwrap();
    assert_eq!(marks.len(), 1);
    close(left.x, marks[0].bounds.x);
    close(left.width + right.width, marks[0].bounds.width);
    let last = view.tab_source(f, b, 0).unwrap();
    assert_eq!(view.selected_source(last.into(), "").unwrap(), ":tab{at=12em align=decimal}");
    close(b.tab_bounds(0).unwrap().y, b.origin().y);
    assert_eq!(view.tab_source(f, b, 1), None);
    assert_eq!(a.tab_bounds(2), None);
    assert!(a.line.tabs().iter().all(|t| t.leader.is_none()));
}

#[test]
fn plain_and_ruled_rtl_fields_contribute_physical_selection_boxes() {
    let mut c = settings();
    c["direction"] = json!("rtl");
    c["bodyText"]["fontFamily"] = json!("Open Sans");
    c["bodyText"]["tabStops"] = json!([{"position":px(320),"align":"end"}]);
    let view = engine().compose(&book("عسل :tab 32.10\n\nعسل :tab{at=320px align=end leader=rule} 32.10", c)).unwrap();
    let mut fields = 0;
    for (f, l) in view.page(0).unwrap().lines() {
        let [tab] = l.line.tabs() else { panic!() };
        let span = view.tab_source(f, l, 0).unwrap();
        let selection = view.highlights(&[span.into()]).unwrap();
        assert_eq!(selection.len(), 1);
        let b = f.transform.bounds(l.tab_bounds(0).unwrap());
        close(b.x, selection[0].bounds.x);
        close(b.width, selection[0].bounds.width);
        assert_ne!(tab.start, tab.x);
        assert_eq!(tab.leader.is_some(), fields == 1);
        if let Some(rule) = &tab.leader {
            close(rule.x, tab.x + 16.);
            close(rule.x + rule.width, tab.x + b.width - 16.);
        }
        fields += 1;
    }
    assert_eq!(fields, 2);
}
