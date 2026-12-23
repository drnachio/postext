use super::*;

// Read actual XHTML text. The gap belongs to the note in the VDT
// and is distinct from a digit at the start of the manuscript.
#[test]
fn the_resolved_note_marker_is_printed_once_even_when_the_first_digit_matches() {
    for (settings, label, gap, raised) in [
        (json!({}), "1", "\u{2002}", true),
        (json!({"noteNumberPosition":"inline"}), "1", "\u{2002}", false),
        (json!({"numberGap":"em","markerTemplate":"({n})"}), "(1)", "\u{2003}", true),
        (json!({"numberFormat":"symbols","symbols":["†"],"markerPosition":"inline"}), "†", "\u{2002}", false),
        (json!({"numberFormat":"lower-roman"}), "i", "\u{2002}", true),
    ] {
        let v = compose(
            &["One[^a] and again[^a].\n\n[^a]: 1 *litre* of [water](https://example.net/water)."],
            json!({"footnotes":settings,"layout":{"layoutType":"single"}}),
        );
        let note = v.reading_order().find(|r| matches!(r.first.role, postext_engine::vdt::Role::Note(_))).unwrap();
        let wanted = format!("{label}{gap}1 litre of water.");
        assert_eq!(&*note.text.unwrap().value, wanted);
        let html = String::from_utf8(v.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
        let body = html.split_once("role=\"doc-footnote\"").unwrap().1.split_once("</aside>").unwrap().0;
        assert_eq!(body.matches("<sup>").count(), usize::from(raised), "{body}");
        assert_eq!(body.matches("role=\"doc-backlink\"").count(), 2);
        let epub = archive(&v, Format::Epub);
        graph(&epub, v.page_count());
        let chapter = epub.iter().find(|(k, _)| k.contains("/text/") && k.ends_with(".xhtml")).unwrap();
        let root = xml(chapter.1);
        let aside = root.descendants().find(|n| n.attribute("role") == Some("doc-footnote")).unwrap();
        let text: String = aside.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
        assert_eq!(text, format!("{wanted} ↩︎ ↩︎"));
        assert_eq!(aside.descendants().filter(|n| n.attribute("href") == Some("https://example.net/water")).count(), 1);
        assert!(aside.descendants().any(|n| n.has_tag_name("em") && n.text() == Some("litre")));
        graph(&archive(&v, Format::EpubFixed), v.page_count());
    }
}

#[test]
fn horizontal_spread_notes_export_the_same_reading_graph_as_explicit_column_notes() {
    let source = "One[^a].\n\n:::pagebreak\n\nShore[^b].\n\n:::pagebreak\n\nAfter.\n\n[^a]: First.\n\n[^b]: Second.";
    let build = |settings| compose(&[source], json!({"footnotes":settings,"layout":{"layoutType":"single"}}));
    let fallback = build(json!({"placement":"spread"}));
    let columns = build(json!({"placement":"column","numbering":"page"}));
    for fmt in [Format::Html, Format::HtmlReflowable, Format::Epub, Format::EpubFixed] {
        let a = fallback.export(fmt).unwrap();
        let b = columns.export(fmt).unwrap();
        assert!(a.bytes == b.bytes, "{fmt:?}");
    }
    for fmt in [Format::Epub, Format::EpubFixed] {
        graph(&archive(&fallback, fmt), 3);
    }
    let html = String::from_utf8(fallback.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    for role in ["doc-noteref", "doc-footnote", "doc-backlink"] {
        assert_eq!(html.matches(&format!("role=\"{role}\"")).count(), 2);
    }
}
