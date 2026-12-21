//! Public APIs only. Neither ranges nor placed ink come from an exchange file.
use postext_engine::{
    Affinity, CancellationToken, Chapter, Command, Composer, Document, Edit, Engine, Error, FontLibrary, Owner, Path,
    Point, Position, Selection, Snapshot, Styles, TabAlign, TabLeaderKind, TabLength, TabPosition, TabSettings,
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
    assert!(display.commands.iter().any(|c| matches!(c,Command::Path(Path::Rule(a,b),_)
        if (a.x-rule.x).abs()<1e-6 && (b.x-510.).abs()<1e-6 && a.y==b.y)));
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
        let token = CancellationToken::new();
        assert!(matches!(session.edit_with(edit.clone(), &token, |_| token.cancel()), Err(Error::Cancelled)));
        assert_eq!(session.snapshot().unwrap().revision(), original.revision());
        let next = session.edit(edit).unwrap().snapshot;
        let fresh = e.compose(next.document()).unwrap();
        assert!(next.pages().eq(fresh.pages()));
        assert_eq!(next.diagnostics(), fresh.diagnostics());
        assert_eq!(tail.text(), "Water\t15,80");
        if find != "Water" {
            let frame = next.page(0).unwrap().frame_content("tail").unwrap();
            let after = &frame.last().unwrap().lines[0].line.tabs()[0];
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
