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
