//! A contents item has three distinct addresses. Its editable owner is
//! the directive, its text comes from the outline, and a divider may
//! navigate to the first *following* piece of physical content.
use postext_engine::{
    CancellationToken, Chapter, Document, Edit, Engine, Error, ReadingItem, Selection, Snapshot, Target, vdt::LineRole,
};
use serde_json::{Value, json};
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font(
        "EB Garamond",
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
    )
    .unwrap();
    e
}
fn px(n: usize) -> Value {
    json!({"unit":"px","value":n})
}

fn config() -> Value {
    json!({
        "layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(46),
            "firstLineIndent":px(0),"textAlign":"left","snapToGrid":false,"hyphenation":{"enabled":false}},
        "headings":{"fontFamily":"EB Garamond","levels":[{"level":1,"breakBefore":{"enabled":false}},{"level":2}]},
        "parts":{"page":false},
        "headingStyles":[{"id":"quiet","numbered":false,"toc":false},{"id":"plain","numbered":false}],
        "toc":{"levels":[{"level":1,"fontSize":px(38),"lineHeight":px(53),"numberWidth":px(68),"numberGap":px(14)},
            {"level":2,"fontSize":px(27),"lineHeight":px(40),"indent":px(53),"marginTop":px(7)}],
            "subtitle":{"enabled":true,"fontSize":px(26),"indent":px(39)}}
    })
}
fn book(src: &str, config: Value) -> Document {
    Document::book("River", "en", vec![Chapter::new("x.md", "Water", src)], config).unwrap()
}
fn entries(v: &Snapshot) -> Vec<ReadingItem<'_>> {
    v.reading_order().filter(|r| r.first.contents_entry().is_some()).collect()
}
const SOURCE: &str = ":::toc{levels=\"1-2\"}\n\n# Hidden {style=\"quiet\"}\n\n# The *first* trip {author=\"River Song\"}\n\n## Café {style=\"plain\"}\n\n### Outside\n\n:::pagebreak\n\n# Last";

#[test]
fn the_directive_heading_folio_and_decorations_have_distinct_geometry() {
    let v = engine().compose(&book(SOURCE, config())).unwrap();
    let rows = entries(&v);
    assert_eq!(rows.len(), 3);
    let at = rows[0];
    let f = at.first;
    let entry = f.contents_entry().unwrap();
    assert_eq!(&*entry.title, "The first trip");
    assert_eq!(entry.subtitle.as_deref(), Some("River Song"));
    assert!(at.text.unwrap().spans.iter().any(|s| s.marks.italic));
    assert_ne!(entry.target, at.id);
    assert!(SOURCE[v.source(entry.target).unwrap().bytes()].starts_with("# The *first*"));
    assert_eq!(v.contents_destination(f), v.locations(entry.target).first().copied());
    let directive = v.fragment_source(f).unwrap();
    assert_eq!(v.selected_source(Selection::from(directive), "").unwrap(), ":::toc{levels=\"1-2\"}");
    let line = f.lines.iter().find(|l| l.role == LineRole::Generated).unwrap();
    let hit = v.hit_test(at.location.page, f.transform.apply(line.advance_bounds().center())).unwrap();
    assert_eq!(hit.block, at.id);
    assert_eq!(hit.location, at.location);
    assert!(matches!(hit.target, Target::Auxiliary(LineRole::Generated)));
    assert_eq!(v.line_source(f, line), Some(directive));
    let leader = line.line.runs.iter().find(|r| r.is_leader()).unwrap();
    assert_eq!(line.line.run_text(leader), Some(""));
    assert!(line.line.run_glyphs(leader).unwrap().iter().all(|g| g.cluster == g.cluster_end));
    assert!(entry.leader.as_ref().is_some_and(|s| s.len() >= 3));
    assert_eq!(line.text(), format!("The first trip {}", entry.label.as_deref().unwrap()));
    assert_eq!(at.text.unwrap().value.as_ref(), format!("{}\nRiver Song", line.text()));
    assert!(v.line_source(f, f.lines.last().unwrap()).unwrap().bytes().is_empty());
    assert!(!rows[1].first.contents_entry().unwrap().numbered);
    assert!(rows[1].first.lines.iter().all(|l| l.role != LineRole::Marker));
    for r in rows {
        let loc = v.contents_destination(r.first).unwrap();
        assert_eq!(r.first.contents_entry().unwrap().label.as_deref(), Some(&*v.page(loc.page).unwrap().label));
    }
}

#[test]
fn every_directive_retains_its_own_rows_and_cross_chapter_destinations() {
    let index = ":::toc{levels=\"1\"}\n\n:::toc{levels=\"1,2\"}";
    let river = ":::part{number=\"A\" title=\"Upstream\"}\n:::\n\n# First\n\n## Second";
    let doc = Document::book(
        "Book",
        "en",
        vec![Chapter::new("i.md", "Contents", index), Chapter::new("r.md", "River", river)],
        config(),
    )
    .unwrap();
    let v = engine().compose(&doc).unwrap();
    let rows = entries(&v);
    assert_eq!(
        rows.iter().map(|r| &*r.first.contents_entry().unwrap().title).collect::<Vec<_>>(),
        ["Upstream", "First", "Upstream", "First", "Second"]
    );
    assert_ne!(rows[0].id, rows[2].id);
    for r in rows {
        let f = r.first;
        let entry = f.contents_entry().unwrap();
        assert_eq!(entry.target.chapter, 1);
        assert_eq!(f.block.chapter, 0);
        let to = v.fragment(v.contents_destination(f).unwrap()).unwrap().block;
        if entry.level == 0 {
            assert_eq!(&*entry.number, "A");
            assert!(v.fragment_source(f).unwrap().bytes().is_empty());
            assert!(to.index > entry.target.index);
        } else {
            assert_eq!(to, entry.target);
        }
    }
}

#[test]
fn changes_to_titles_and_pagination_rebuild_only_from_committed_state() {
    let e = engine();
    let mut session = e.session(book(SOURCE, config())).unwrap();
    let old = session.compose().unwrap();
    let start = SOURCE.find("first").unwrap();
    let edit = Edit::new(&old, 0, start..start + 5, "longest");
    let token = CancellationToken::new();
    let err = session.edit_with(edit.clone(), &token, |_| token.cancel());
    assert!(matches!(err, Err(Error::Cancelled)));
    assert_eq!(session.snapshot().unwrap().revision(), old.revision());
    let renamed = session.edit(edit.clone()).unwrap().snapshot;
    assert_eq!(session.edit(edit).unwrap_err(), Error::StaleRevision);
    assert_eq!(entries(&old)[0].first.contents_entry().unwrap().title.as_ref(), "The first trip");
    assert_eq!(entries(&renamed)[0].first.contents_entry().unwrap().title.as_ref(), "The longest trip");
    let at = SOURCE.replace("first", "longest").find("# Last").unwrap();
    let added =
        session.edit(Edit::new(&renamed, 0, at..at, "An intermediate page.\n\n:::pagebreak\n\n")).unwrap().snapshot;
    let last = |v: &Snapshot| v.contents_destination(entries(v).last().unwrap().first).unwrap().page;
    assert_eq!(last(&added), last(&renamed) + 1);
    for changed in [&renamed, &added] {
        let fresh = e.compose(changed.document()).unwrap();
        assert!(changed.pages().eq(fresh.pages()));
        assert_eq!(changed.diagnostics(), fresh.diagnostics());
    }
}

#[test]
fn a_wrapped_entry_remains_one_logical_link_when_the_receiver_gets_narrower() {
    let title =
        "The meeting of the two rivers above our town and a long trip through the mountains and down to the sea";
    let src = format!("::::page{{template=p}}\n:::toc\n::::\n\n# {title}\n\n# Another trip");
    let mut c = config();
    c["pageTemplates"] = json!([{"id":"p","frames":[
        {"name":"rows","takes":"toc","width":px(490),"height":px(110),"next":"tail"},
        {"name":"tail","width":px(352),"height":px(1300),"placement":{"anchor":{"to":"#rows","edge":"bottom-left"},"offset":{"y":px(15)}}}
    ]}]);
    let v = engine().compose(&book(&src, c)).unwrap();
    let rows = entries(&v);
    assert_eq!(rows.len(), 2);
    let f = rows[0].first;
    assert!(!f.last);
    let parts: Vec<_> = v
        .locations(rows[0].id)
        .iter()
        .filter_map(|&loc| v.fragment(loc))
        .filter(|f| f.contents_entry().is_some_and(|e| &*e.title == title))
        .collect();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].contents_entry(), parts[1].contents_entry());
    let lines = parts.iter().flat_map(|f| f.lines.iter()).filter(|l| l.role == LineRole::Generated);
    let words: Vec<_> = lines.clone().flat_map(|l| l.text().split_whitespace()).collect();
    let logical = rows[0].text.unwrap();
    assert!(logical.value.split_whitespace().eq(words));
    assert_eq!(lines.clone().filter(|l| l.line.runs.iter().any(|r| r.is_leader())).count(), 1);
    assert_eq!(parts.iter().flat_map(|f| f.lines.iter()).filter(|l| l.role == LineRole::Marker).count(), 1);
    for l in lines {
        let s: String = logical
            .value
            .encode_utf16()
            .skip(l.line.plain.start)
            .take(l.line.plain.len())
            .map(|n| char::from_u32(u32::from(n)).unwrap())
            .collect();
        assert_eq!(s, l.text());
    }
}

const PART: &str =
    ":::toc{levels=\"1\"}\n\n:::part{number=\"IV\" title=\"Upstream\" palette=\"band=#556677\"}\n:::\n\n# First light";

#[test]
fn omitting_a_divider_page_keeps_its_outline_titles_without_inventing_a_destination() {
    let engine = engine();
    for ending in ["", "\n:::", "\n:::\n:::\n\n# Coast"] {
        let src = format!(
            ":::toc{{levels=\"1-2\"}}\n\n:::part{{number=A title=\"River\"}}\n\n# Morning\n\nNot printed.\n\n\
             ## Spring\n\n:::part{{number=B title=\"Downstream\"}}\n\n# Summer\n\n## Autumn{ending}"
        );
        let v = engine.compose(&book(&src, config())).unwrap();
        let rows = entries(&v);
        let closed = ending.ends_with("Coast");
        assert_eq!(rows.len(), if closed { 6 } else { 5 });
        for (row, title) in rows.iter().zip(["River", "Morning", "Spring", "Summer", "Autumn"]) {
            let entry = row.first.contents_entry().unwrap();
            assert_eq!(&*entry.title, title);
            if entry.level > 0 {
                assert!(src[v.source(entry.target).unwrap().bytes()].contains(title));
                assert!(v.locations(entry.target).is_empty());
                assert_eq!(v.contents_destination(row.first), None);
            }
        }
        if closed {
            let coast = rows[5].first;
            let entry = coast.contents_entry().unwrap();
            assert_eq!(&*entry.title, "Coast");
            let to = v.contents_destination(coast).unwrap();
            assert_eq!(v.fragment(to).unwrap().block, entry.target);
        }
    }
}

fn designed() -> Value {
    let mut cfg = config();
    cfg["parts"]["page"] = json!(true);
    cfg["toc"]["parts"] = json!({"height":px(74),"design":{"elements":[
        {"kind":"box","id":"panel","style":{"backgroundColor":{"model":"hex","hex":"#234567","paletteId":"band"}},
        "placement":{"anchor":{"to":"container","edge":"left"},"size":{"width":"fill","height":"fill"}}},
        {"kind":"text","id":"guide","content":"{numberDecimal} {titleText} {leader} {pageNumber}",
        "fontFamily":"EB Garamond","fontSize":px(37),
        "placement":{"anchor":{"to":"container","edge":"left"},"size":{"width":"fill","height":"auto"}}}
    ]}});
    cfg
}

#[test]
fn the_placed_title_and_folio_share_the_reservation_and_target() {
    use postext_engine::{Command, Owner};
    let mut cfg = config();
    cfg["parts"]["page"] = json!(true);
    let doc = book(PART, cfg);
    let v = engine().compose(&doc).unwrap();
    let item = entries(&v)[0];
    let row = item.first;
    let entry = row.contents_entry().unwrap();
    assert_eq!(entry.level, 0);
    assert_eq!(row.lines.len(), 1);
    assert_eq!(row.lines[0].text(), "");
    let design = row.contents_design().unwrap();
    assert_eq!(design.elements.len(), 2);
    assert_eq!(row.painted_lines().len(), 2);
    let label = entry.label.as_deref().unwrap();
    assert_eq!(row.painted_lines()[0].text(), "IV Upstream");
    assert_eq!(row.painted_lines()[1].text(), label);
    let to = v.contents_destination(row).unwrap();
    assert_eq!(v.page(to.page).unwrap().label.as_ref(), label);
    assert_ne!(v.page(item.location.page).unwrap().label.as_ref(), label);
    let mut ink = Vec::new();
    v.display_list(item.location.page)
        .unwrap()
        .replay(|cmd| -> Result<(), ()> {
            if let Command::Push(group) = cmd
                && let Owner::Line(Some(id), placed) = group.owner
                && id.location == item.location
            {
                assert_eq!(id.line, 0);
                assert_eq!(v.line(id), Some(&row.lines[0]));
                assert_eq!(v.line_source(row, placed), v.fragment_source(row));
                let hit = v.hit_test(id.location.page, row.transform.apply(placed.advance_bounds().center())).unwrap();
                assert_eq!(hit.location, id.location);
                assert!(matches!(hit.target, Target::Auxiliary(LineRole::Generated)));
                ink.push(placed.text().to_owned());
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(ink, ["IV Upstream", label]);
}

#[test]
fn the_divider_leader_draws_but_its_characters_have_no_source_or_spoken_text() {
    use postext_engine::{Color, vdt::PartContent};
    let v = engine().compose(&book(PART, designed())).unwrap();
    let list = entries(&v);
    let row = list[0].first;
    let design = row.contents_design().unwrap();
    assert!(matches!(design.elements[0].content,PartContent::Box(c)if c==Color::rgb(85,102,119)));
    let (panel, whole) = (design.elements[0].bounds, row.bounds);
    assert_eq!((panel.x, panel.y, panel.width), (whole.x, whole.y, whole.width));
    assert!((panel.height - whole.height).abs() < 1e-6);
    let PartContent::Text { leader: Some(leader), .. } = &design.elements[1].content else { panic!() };
    assert_eq!(leader.at, "4 Upstream".len());
    assert!(leader.text.len() >= 3 && leader.text.chars().all(|c| c == '.'));
    let line = &design.lines[0].line;
    assert_eq!(line.text.as_ref(), format!("4 Upstream {}", row.contents_entry().unwrap().label.as_deref().unwrap()));
    assert_eq!(list[0].text.unwrap().value.as_ref(), "Upstream");
    let dots = line.runs.iter().find(|r| r.is_leader()).unwrap();
    assert_eq!(line.run_text(dots), Some(""));
    let glyphs = line.run_glyphs(dots).unwrap();
    assert_eq!(glyphs.len(), leader.text.len());
    assert!(glyphs.iter().all(|g| g.cluster == g.cluster_end && g.source_start == g.source_end));
    assert_eq!(row.lines.len(), 1);
    assert_eq!(list[1].first.contents_design(), None);
}

#[test]
fn renaming_a_part_invalidates_the_index_and_opener_without_mutating_the_old_design() {
    let e = engine();
    let mut session = e.session(book(PART, designed())).unwrap();
    let old = session.compose().unwrap();
    let at = PART.find("Upstream").unwrap();
    let update = session.edit(Edit::new(&old, 0, at..at + 8, "Footbridge")).unwrap();
    assert_ne!(entries(&old)[0].first.contents_design(), entries(&update.snapshot)[0].first.contents_design());
    assert!(entries(&old)[0].first.painted_lines()[0].text().contains("Upstream"));
    assert!(entries(&update.snapshot)[0].first.painted_lines()[0].text().contains("Footbridge"));
    let fresh = e.compose(&book(&PART.replace("Upstream", "Footbridge"), designed())).unwrap();
    assert!(update.snapshot.pages().eq(fresh.pages()));
    assert_eq!(update.snapshot.diagnostics(), fresh.diagnostics());
    assert!(update.damage.len() >= 2);
}

#[test]
fn the_leader_ends_before_a_folio_wider_than_its_room() {
    let mut c = config();
    c["toc"]["pageNumber"] = json!({"width":px(1)});
    c["toc"]["leader"] = json!({"gap":px(0)});
    let source = format!("{SOURCE}\n{}", "\n:::pagebreak\n\nWater.\n".repeat(120) + "\n:::pagebreak\n\n# Sea");
    let v = engine().compose(&book(&source, c)).unwrap();
    let row = entries(&v).pop().unwrap().first;
    let line = &row.lines.iter().find(|l| l.role == LineRole::Generated).unwrap().line;
    let at = line.runs.iter().position(|r| r.is_leader()).unwrap();
    let dots = line.run_glyphs(&line.runs[at]).unwrap();
    let folio = line.run_glyphs(&line.runs[at + 1]).unwrap();
    assert_eq!(folio.len(), 3);
    let step = dots[1].origin.x - dots[0].origin.x;
    assert!(dots.last().unwrap().origin.x + step <= folio[0].origin.x + 0.01);
}

#[test]
fn a_vertical_part_row_fits_the_leader_between_title_and_full_folio() {
    use postext_engine::vdt::PartContent;
    let e = engine();
    for mode in ["vertical-rl", "vertical-lr"] {
        let mut axis = None;
        for token in ["{numberDecimal} {titleText}{leader}{pageNumber}", "{leader}{pageNumber}", "{leader}"] {
            let mut cfg = designed();
            cfg["layout"]["writingMode"] = json!(mode);
            cfg["page"]["pageNumbering"]["startAt"] = json!(12345);
            cfg["toc"]["parts"]["design"]["elements"][1]["content"] = json!(token);
            cfg["toc"]["leader"] = json!({"gap":px(18),"char":"."});
            let v = e.compose(&book(PART, cfg)).unwrap();
            let list = entries(&v);
            let row = list[0].first;
            let design = row.contents_design().unwrap();
            let PartContent::Text { leader: Some(leader), cut, .. } = &design.elements[1].content else {
                panic!("{mode} {token}: missing leader")
            };
            assert!(cut.is_none());
            assert!(leader.text.len() >= 3 && leader.text.chars().all(|c| c == '.'));
            let line = &design.lines[0].line;
            assert!(line.writing.vertical());
            assert!(!line.text.contains('.'));
            let at = line.runs.iter().position(|r| r.is_leader()).unwrap();
            let dots = line.run_glyphs(&line.runs[at]).unwrap();
            assert!(dots.iter().all(|g| g.cluster == g.cluster_end && g.source_start == g.source_end));
            let x = dots[0].origin.x;
            let with_title = *axis.get_or_insert(x);
            assert!((x - with_title).abs() < 0.01, "{mode} {token}: {x} vs {with_title}");
            let folio = row.contents_entry().unwrap().label.as_deref().unwrap();
            if token.contains("{pageNumber}") {
                assert!(folio.len() >= 5 && line.text.ends_with(folio), "{mode} {token} {:?}", line.text);
                let number = line.run_glyphs(&line.runs[at + 1]).unwrap();
                let last = dots.last().unwrap();
                assert!(last.pen + last.advance + 18. <= number[0].pen + 0.01, "{mode} {token}");
                assert!(last.origin.y + 18. <= number[0].origin.y + 0.01);
            }
            if token.contains("{titleText}") {
                assert!(line.text.starts_with("4 Upstream"));
            }
            assert!((line.advance - design.elements[1].bounds.height).abs() < 0.01);
        }
    }
}

#[test]
fn the_entire_folio_fits_a_one_em_setting_in_both_writing_directions() {
    let e = engine();
    for mode in ["horizontal-tb", "vertical-rl", "vertical-lr"] {
        let mut cfg = config();
        cfg["layout"]["writingMode"] = json!(mode);
        cfg["page"]["pageNumbering"]["startAt"] = json!(12345);
        cfg["toc"]["pageNumber"]["width"] = json!({"value":1,"unit":"em"});
        let v = e.compose(&book(":::toc\n\n# Beginning\n\nText.", cfg)).unwrap();
        let item = entries(&v)[0].first;
        let l = &item.lines.iter().find(|l| l.role == LineRole::Generated).unwrap().line;
        let dots = l.runs.iter().rposition(|r| r.is_leader()).unwrap();
        let glyphs: Vec<_> = l.runs[dots + 1..].iter().flat_map(|r| l.run_glyphs(r).unwrap()).collect();
        assert_eq!(glyphs.len(), 5);
        let end = glyphs.last().unwrap();
        assert!((end.pen + end.advance - l.measure).abs() < 0.01, "{mode}");
        let last = l.run_glyphs(&l.runs[dots]).unwrap().last().unwrap();
        assert!(last.pen + last.advance <= glyphs[0].pen + 0.01);
        assert!(l.accessible_text().contains("Beginning"));
        assert!(!l.accessible_text().contains('.'));
    }
}
