//! Exercise actual replacement spans and link ownership in consecutive
//! revisions, including the suffix of a chapter with changing offsets.
use super::{CancellationToken, Edit, Error, Position, Reflow, Snapshot, Stage, book, compare, engine};
use postext_engine::{BlockId, Chapter, Document, Point, Selection};
use serde_json::json;
use std::sync::Arc;

fn links(v: &Snapshot, id: BlockId) -> Vec<&str> {
    let f = v.fragment(v.locations(id)[0]).unwrap();
    f.lines
        .iter()
        .flat_map(|l| {
            let text = v.line_text(f, l.role).unwrap();
            l.line.runs.iter().filter_map(|run| run.hyperlink(text))
        })
        .collect()
}

#[test]
fn repeated_field_updates_keep_geometry_sources_and_later_pages() {
    let slot = r#":chip[52.5]{style="field" field="row.price" format="currency"}"#;
    let gap = "\r\n\r\n:::pagebreak\r\n\r\n";
    let row = format!("Café {slot} and {slot}. See [prices](https://example.org/cafe).");
    let mut source = format!("{row}{gap}{row}{gap}{row}");
    let at = row.len() + gap.len() + row.find("52.5").unwrap();
    let mut e = engine();
    e.register_font("Open Sans", super::ROMAN).unwrap();
    let doc = Document::book(
        "Test",
        "en",
        vec![Chapter::new("one.md", "", source.as_str())],
        json!({"bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":15,"unit":"px"}},
            "chipStyles":[{"id":"field","minWidth":{"value":70,"unit":"px"}}]}),
    )
    .unwrap();
    let mut session = e.session(doc).unwrap();
    let original = session.compose().unwrap();
    assert_eq!(original.page_count(), 3);
    let id = original.block_at(Position::new(0, at)).unwrap();
    let last = original.block_at(Position::new(0, source.len() - 1)).unwrap();
    let final_page = original.retain_page(2).unwrap();
    let mut current = original.clone();
    let mut prev = "52.5";
    for next in ["104", "5", "été", " ", "1,234", "52.5"] {
        let edit = Edit::new(&current, 0, at..at + prev.len(), next);
        let (p, text) = session.preview_with_text(edit.clone()).unwrap().expect(next);
        assert!(p.preserves_flow);
        let u = session.edit(edit).unwrap();
        source.replace_range(at..at + prev.len(), next);
        assert_eq!(u.reflow, Reflow::Paragraph);
        let revised = &u.snapshot;
        assert_eq!(&text, revised.resolved_text(id).unwrap());
        assert_eq!(revised.statistics().parsed_blocks, 1);
        assert_eq!(revised.statistics().measured, 1);
        assert_eq!(revised.statistics().reused_pages, 2);
        assert!(Arc::ptr_eq(&final_page, &revised.retain_page(2).unwrap()));
        assert_eq!(u.damage.len(), 1);
        assert_eq!(u.damage[0].page, 1);
        for view in [&current, revised] {
            let f = view.fragment(view.locations(id)[0]).unwrap();
            let rect = f.paint_bounds();
            assert!(u.damage[0].bounds.contains(rect.origin()));
            assert!(u.damage[0].bounds.contains(Point::new(rect.right(), rect.bottom())));
        }
        let f = revised.fragment(revised.locations(id)[0]).unwrap();
        let chips: Vec<_> = f.lines.iter().flat_map(|l| l.line.runs.iter().filter_map(|r| r.chip.as_ref())).collect();
        assert_eq!(chips.len(), 2);
        assert_eq!(chips[0].text(), next.trim());
        assert_eq!(chips[1].text(), "52.5");
        assert_eq!(chips[0].form_field().unwrap().name, "row.price");
        assert_eq!(links(revised, id)[0], "https://example.org/cafe");
        let end = source[at..].find('}').unwrap() + at + 1;
        let selection = Selection::new(Position::new(0, at - 6), Position::new(0, end));
        assert!(!revised.highlights(&[selection]).unwrap().is_empty());
        let anchor = revised.source(last).unwrap();
        assert_eq!(anchor.start.utf8, source.len() - row.len());
        assert_eq!(anchor.start.utf16, source[..anchor.start.utf8].encode_utf16().count());
        assert_eq!(revised.document().chapter(0).unwrap().source.text(), source);
        compare(&e, revised);
        current = u.snapshot;
        prev = next;
    }
    assert!(original.pages().eq(current.pages()));
}

#[test]
fn source_only_link_changes_still_invalidate_the_affected_page() {
    let e = engine();
    for target in ["https://example.net/café", "mailto:editor@example.org", "#other", "book.md"] {
        let raw = "Open [Café](https://example.org/old), then [maps](https://example.org/map).\n\nOther.";
        let mut s = e.session(book(raw)).unwrap();
        let old = s.compose().unwrap();
        let start = raw.find("https://").unwrap();
        let end = raw.find(')').unwrap();
        let edit = Edit::utf16(&old, 0, raw[..start].encode_utf16().count()..raw[..end].encode_utf16().count(), target)
            .unwrap();
        let (preview, text) = s.preview_with_text(edit.clone()).unwrap().unwrap();
        let run = preview.paragraph.lines[0].runs.iter().find(|r| r.hyperlink_span().is_some()).unwrap();
        assert_eq!(run.hyperlink(&text), Some(target));
        assert!(preview.preserves_flow);
        assert_eq!(links(&old, preview.block)[0], "https://example.org/old");
        let cancel = CancellationToken::new();
        let r = s.edit_with(edit.clone(), &cancel, |event| {
            if event.stage == Stage::Page {
                cancel.cancel()
            }
        });
        assert_eq!(r.unwrap_err(), Error::Cancelled);
        assert_eq!(s.snapshot().unwrap().revision(), old.revision());
        assert_eq!(links(s.snapshot().unwrap(), preview.block)[0], "https://example.org/old");
        let u = s.edit(edit.clone()).unwrap();
        assert_eq!(u.reflow, Reflow::Paragraph);
        assert_eq!(u.damage[0].block, Some(preview.block));
        let current = links(&u.snapshot, preview.block);
        assert_eq!(current[0], target);
        assert_eq!(current.last().copied(), Some("https://example.org/map"));
        assert_eq!(u.snapshot.reference_issues(), e.compose(u.snapshot.document()).unwrap().reference_issues());
        assert_eq!(s.preview_with_text(edit).unwrap_err(), Error::StaleRevision);
        compare(&e, &u.snapshot);
    }
}

#[test]
fn direct_markup_is_checked_in_both_revisions() {
    let e = engine();
    let local = "Café :chip[Test] and [paper](https://example.org/a).";
    for different in [
        "Café :chip[Test] and [paper][guide].",
        "Café :chip[Test] and [paper](https://example.org/a",
        "Café :chip[Test] and [paper]{#anchor}.",
        "Café :chip[Test] and [@paper].",
        "Café :chip[Test] and [^end].",
        "Café :chip[Test] | Table",
        "Café :chip[Test]{id=target} and more.",
        "Café :chip[Test] and :ref{id=figure}.",
        "Café :chip[Test] and :index[entry].",
        "Café :chip[Test] and [book](https://example.org/a(b)).",
        "Café :chip[Test] and [**label**](https://example.org/b).",
        "Café :chip[Test] and [a].\n\n[a]: https://example.org/a",
        "Café :chip[Test\n\nA new paragraph.",
    ] {
        for (old, new) in [(local, different), (different, local)] {
            let mut s = e.session(book(old)).unwrap();
            let v = s.compose().unwrap();
            let edit = Edit::new(&v, 0, 0..old.len(), new);
            assert!(s.preview(edit.clone()).unwrap().is_none(), "{old} -> {new}");
            let u = s.edit(edit).unwrap();
            assert_ne!(u.reflow, Reflow::Paragraph, "{old} -> {new}");
            compare(&e, &u.snapshot);
        }
    }
}

#[test]
fn arbitrary_insertions_and_a_long_link_use_actual_reflow() {
    let e = engine();
    let original = "Middle :chip[tag] and :swatch{color=#18ac size=8pt} here.";
    let mut source = original.to_string();
    let mut s = e.session(book(original)).unwrap();
    let mut v = s.compose().unwrap();
    for new in [
        ":chip[ ]{field=empty} :chip[été] a :swatch{color=#222}.",
        "A :swatch{color=#1234} :chip[Open] :swatch{color=#adceff} here.",
        "[Read](https://example.org/) [more](https://example.org/next).",
        "A [short](https://example.org/s) title.",
        "No more fields.",
    ] {
        let edit = Edit::new(&v, 0, 0..source.len(), new);
        let p = s.preview(edit.clone()).unwrap().unwrap_or_else(|| panic!("{source} -> {new}"));
        let u = s.edit(edit).unwrap();
        assert_eq!(p.preserves_flow, u.reflow == Reflow::Paragraph);
        compare(&e, &u.snapshot);
        source = new.to_string();
        v = u.snapshot;
    }
    let long = format!("[{}](https://example.org/long)", "much longer text ".repeat(600));
    let edit = Edit::new(&v, 0, 0..source.len(), &long);
    assert!(!s.preview(edit.clone()).unwrap().unwrap().preserves_flow);
    let u = s.edit(edit).unwrap();
    assert_eq!(u.reflow, Reflow::Publication);
    assert!(u.snapshot.page_count() > 1);
    compare(&e, &u.snapshot);
}

#[test]
fn edits_at_every_boundary_of_an_inline_control_match_the_chapter_parser() {
    let e = engine();
    for row in [
        "É :chip[azúl]{style=field field=a} x.",
        "A :swatch{color=#18ac size=8pt} B.",
        "«[été](https://a.fr/é)» and more.",
    ] {
        let prefix = "First.\n\n";
        let input = format!("{prefix}{row}\n\nLast.");
        let mut s = e.session(book(&input)).unwrap();
        let initial = s.compose().unwrap();
        let mut v = initial.clone();
        let inserts = [" ", "á", "[", "]", "{", "}", "|", "(", ")", "\\", "**", "😀"];
        for (i, (byte, ch)) in row.char_indices().enumerate() {
            let at = prefix.len() + byte;
            let old = &row[byte..byte + ch.len_utf8()];
            let new = inserts[i % inserts.len()];
            if old == new {
                continue;
            }
            for (prev, next) in [(old, new), (new, old)] {
                let edit = Edit::new(&v, 0, at..at + prev.len(), next);
                let candidate = s.preview_with_text(edit.clone()).unwrap();
                let update = s.edit(edit).unwrap();
                if let Some((p, text)) = candidate {
                    assert_eq!(update.snapshot.block(p.block).unwrap().text, text);
                    if p.preserves_flow {
                        assert_eq!(update.reflow, Reflow::Paragraph);
                    }
                }
                compare(&e, &update.snapshot);
                v = update.snapshot;
            }
            assert!(initial.pages().eq(v.pages()));
            assert_eq!(v.document().chapter(0).unwrap().source.text(), input);
        }
    }
}
