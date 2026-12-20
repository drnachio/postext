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
