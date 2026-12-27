//! What the text of a book sets by itself, in editable Word files: listings,
//! tables and images in Markdown, diagrams, scores and thematic breaks.
#![cfg(feature = "publication")]
use postext_compress::{ZipEntryInput, unzip, zip};
use postext_engine::{Chapter, Document, FontLibrary, Format, Publication, publication::word::WordDocument};
#[cfg(feature = "raster")]
use postext_engine::{EngravedSystem, Engraving, OpenOptions};
use serde_json::{Value, json};
#[cfg(feature = "raster")]
use std::{collections::BTreeMap, sync::Arc};

fn book(source: &str, config: Value) -> Document {
    Document::book("Book", "en", vec![Chapter::new("one.md", "First", source)], config).unwrap()
}
fn part(file: &Publication, name: &str) -> String {
    let parts = unzip(&file.bytes, 16 << 20).unwrap();
    String::from_utf8(parts.into_iter().find(|e| e.name == name.as_bytes()).unwrap().data).unwrap()
}
/// The formatted file. Both files come back without an edit.
fn file(book: &Document, fonts: Option<&FontLibrary>) -> Publication {
    let read = |format| {
        let mut manuscript = book.manuscript().unwrap();
        if let Some(fonts) = fonts {
            manuscript = manuscript.with_fonts(fonts);
        }
        let file = manuscript.export(format).unwrap();
        let revision = WordDocument::open(file.bytes.clone()).unwrap().apply(book).unwrap();
        assert!(!revision.changed() && revision.diagnostics.is_empty(), "{:?}", revision.changes);
        file
    };
    read(Format::DocxSemantic);
    read(Format::Docx)
}
/// The source after a change of the story of its Word file.
fn edited(book: &Document, from: &str, to: &str) -> String {
    let file = file(book, None);
    let mut entries = unzip(&file.bytes, 16 << 20).unwrap();
    for e in entries.iter_mut().filter(|e| e.name == b"word/document.xml") {
        let xml = String::from_utf8(std::mem::take(&mut e.data)).unwrap();
        assert!(xml.contains(from), "no {from}");
        e.data = xml.replacen(from, to, 1).into_bytes();
    }
    let entries: Vec<_> = entries
        .iter()
        .map(|e| ZipEntryInput { name: &e.name, data: &e.data, level: 0, dos_time: 0, dos_date: 0 })
        .collect();
    let revision = WordDocument::open(zip(&entries)).unwrap().apply(book).unwrap();
    revision.document.chapter(0).unwrap().source.text().into_owned()
}
/// The paragraphs of the story.
fn lines(file: &Publication) -> Vec<String> {
    let xml = part(file, "word/document.xml");
    let tree = roxmltree::Document::parse(&xml).unwrap();
    let words = |p: roxmltree::Node<'_, '_>| -> String {
        let runs = p.descendants().filter(|n| n.is_element());
        runs.filter_map(|n| match n.tag_name().name() {
            "t" => n.text(),
            "tab" if n.parent().is_some_and(|p| p.tag_name().name() == "r") => Some("\t"),
            _ => None,
        })
        .collect()
    };
    let paragraphs = tree.descendants().filter(|n| n.tag_name().name() == "p").map(words);
    paragraphs.filter(|line| !line.trim().is_empty()).collect()
}

const CODE: &str = "Before.\n\n```js {title=\"chapter.js\" lineNumbers highlight=\"2\" start=9}\nconst a = 1;\nconst b = 2;\n\nexport { a };\n```\n\nAfter.\n";

#[test]
fn a_listing_with_numbers_is_a_paragraph_for_each_line() {
    let doc = book(CODE, json!({}));
    let out = file(&doc, None);
    assert_eq!(
        lines(&out),
        ["Before.", "chapter.js", " 9\tconst a = 1;", "10\tconst b = 2;", "11\t", "12\texport { a };", "After."]
    );
    let story = part(&out, "word/document.xml");
    assert_eq!(story.matches(r#"w:fill="FFF4C2""#).count(), 1);
    // The words are in the colours of their syntax.
    assert!(story.contains(r#"<w:color w:val="8B2C8F"/></w:rPr><w:t xml:space="preserve">const</w:t>"#), "{story}");
    assert_eq!(edited(&doc, "chapter.js", "page.js"), CODE.replace("chapter.js", "page.js"));
    // A quote would end the title.
    assert_eq!(edited(&doc, "chapter.js", "a &quot;b&quot;"), CODE);
    assert_eq!(edited(&doc, ">export<", ">import<"), CODE.replace("export", "import"));
}

#[test]
fn a_plain_listing_has_the_look_of_the_design() {
    let config = json!({"codeStyle":{"background":{"hex":"#102030"},"color":{"hex":"#eeeeee"},"fontWeight":700}});
    let out = file(&book("```\none\n\ntwo\n```", config), None);
    assert_eq!(lines(&out), ["onetwo"]);
    let styles = part(&out, "word/styles.xml");
    let at = styles.find(r#"w:styleId="PostextCode""#).unwrap();
    let style = &styles[at..at + styles[at..].find("</w:style>").unwrap()];
    assert!(style.contains(r#"w:fill="102030""#) && style.contains(r#"w:val="EEEEEE""#), "{style}");
}

const TABLE: &str =
    "Lead.\n\nTable: At *home* {#hours}\n\n| Time | Place |\n| :--- | ---: |\n| 8 | **Home** |\n| 10 | 8 |\n\nClose.";

#[test]
fn a_table_in_markdown_is_a_table_and_its_cells_can_be_edited() {
    let doc = book(TABLE, json!({}));
    let out = file(&doc, None);
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let found = lines(&out);
    for line in ["Time", "Place", "8", "Home", "10", "Close."] {
        assert!(found.iter().any(|l| l == line), "{found:?}");
    }
    assert!(found.iter().any(|l| l.ends_with("At home")) && !found.iter().any(|l| l.contains('|')), "{found:?}");
    assert_eq!(edited(&doc, ">Home<", ">Shop<"), TABLE.replace("Home", "Shop"));
    assert_eq!(edited(&doc, ">At <", ">Not at <"), TABLE.replace("At *", "Not at *"));
    assert_eq!(edited(&doc, ">10<", ">11<"), TABLE.replace("10", "11"));
    // A bar in the words would be another cell.
    assert_eq!(edited(&doc, ">Place<", ">Place | room<"), TABLE.replace("Place", "Place \\| room"));
}

#[test]
fn a_cell_that_is_not_written_as_it_reads_leaves_the_table_as_source() {
    let out = file(&book("| A | B |\n| --- | --- |\n| x \\| y | z |", json!({})), None);
    assert!(out.diagnostics.iter().any(|d| d.code == "docxPipeTable") || lines(&out).contains(&"x | y".to_owned()));
}

#[test]
fn a_thematic_break_is_what_the_design_prints() {
    let source = "One.\n\n---\n\nTwo.";
    let own = json!({"bodyText":{"sectionBreak":{"design":"ornament","ornament":"⁂"}}});
    assert_eq!(lines(&file(&book(source, own), None)), ["One.", "⁂", "Two."]);
    assert_eq!(lines(&file(&book(source, json!({})), None)), ["One.", "Two."]);
}

#[cfg(feature = "raster")]
#[test]
fn a_diagram_is_drawn_when_there_are_fonts() {
    let source = "See :ref{id=\"way\"}.\n\n```mermaid {#way caption=\"The way home\"}\nflowchart LR\n  A[Start] --> B[End]\n```\n\nClose.";
    let doc = book(source, json!({}));
    let mut fonts = FontLibrary::new();
    let face: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    fonts.register("EB Garamond", face).unwrap();
    let out = file(&doc, Some(&fonts));
    let found = lines(&out);
    assert!(found.iter().any(|l| l.ends_with("The way home")) && !found.iter().any(|l| l.contains("flowchart")));
    let story = part(&out, "word/document.xml");
    assert_eq!((story.matches("<w:drawing>").count(), story.contains("ptx:figure:way")), (1, true));
    // Without them the source is there to be read.
    let out = file(&doc, None);
    assert!(out.diagnostics.iter().any(|d| d.code == "docxDiagram"));
    assert!(lines(&out).iter().any(|l| l.contains("flowchart")));
}

#[cfg(feature = "raster")]
#[test]
fn a_score_is_its_systems_once_it_is_engraved() {
    let tune = "X:1\nK:C\nCDEF|";
    let doc = book(&format!("One.\n\n```abc {{alt=\"A tune\"}}\n{tune}\n```\n\nTwo."), json!({}));
    assert!(lines(&file(&doc, None)).iter().any(|l| l.contains("CDEF")));
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="50"><path d="M0 0h480"/></svg>"#;
    let system = EngravedSystem { width: 480., height: 50., svg: svg.into() };
    let engraving = Engraving {
        format: "abc".into(),
        source: tune.into(),
        width: 480.,
        staff_size: 20.,
        systems: vec![system; 2],
        ..Default::default()
    };
    let out = file(&doc.with_engravings(vec![engraving]), None);
    assert_eq!(lines(&out), ["One.", "Two."]);
    let story = part(&out, "word/document.xml");
    assert_eq!((story.matches("<w:drawing>").count(), story.matches("A tune").count()), (2, 1));
}

#[test]
fn callout_numbers_have_the_shape_of_the_design() {
    let source = "```js {#c}\nlet a; // <1>\nlet b; // <2>\n```\n1. First\n2. Second\n\nSee :conum[2] and more.";
    let set =
        |glyph: &str| json!({"codeStyle": {"callouts": {"enabled": true, "glyph": glyph, "list": {"glyph": glyph}}}});
    let runs = |glyph: &str| {
        let out = file(&book(source, set(glyph)), None);
        (lines(&out), part(&out, "word/document.xml"))
    };
    let (found, story) = runs("circledFilled");
    assert!(found[0].ends_with("❶") && found.last().unwrap().contains("See ❷ and"), "{found:?}");
    assert!(story.contains(r#"<w:color w:val="3A3F47"/>"#));
    let (found, story) = runs("squareFilled");
    assert!(found.last().unwrap().contains("See \u{a0}2\u{a0} and"), "{found:?}");
    assert!(story.contains(r#"w:fill="3A3F47"/>"#));
    assert!(runs("parenthesised").0.last().unwrap().contains("See (2) and"));
}

#[cfg(feature = "raster")]
#[test]
fn a_drawing_with_letters_needs_the_faces_of_the_book() {
    let manifest = json!({"name": "Pictures", "id": "pics", "version": 2,
        "configVersion": postext_engine::CONFIG_VERSION, "config": {},
        "resources": [{"id": "map", "kind": "svg", "typeId": "figure", "file": "resources/map.svg", "width": 200, "height": 100}],
        "chapters": [{"file": "p.md", "title": "Test"}]});
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><text x="9" y="50">North</text></svg>"#;
    let files: BTreeMap<String, Arc<[u8]>> = [
        ("preset.json", manifest.to_string()),
        ("p.md", "![The map](map.svg)".to_owned()),
        ("resources/map.svg", svg.to_owned()),
    ]
    .map(|(name, text)| (name.to_owned(), text.into_bytes().into()))
    .into();
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let manuscript = doc.manuscript().unwrap();
    assert!(
        manuscript.has_lettered_pictures() && !book("Words.", json!({})).manuscript().unwrap().has_lettered_pictures()
    );
    let drawings = |file: &Publication| part(file, "word/document.xml").matches("<w:drawing>").count();
    let bare = manuscript.export(Format::Docx).unwrap();
    assert_eq!((drawings(&bare), bare.diagnostics.iter().any(|d| d.code == "svgWithoutFallback")), (0, true));
    let mut fonts = FontLibrary::new();
    let face: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    fonts.register("EB Garamond", face).unwrap();
    let out = file(&doc, Some(&fonts));
    // The face draws the picture, but its licence does not let the file have it.
    let told: Vec<_> = out.diagnostics.iter().map(|d| d.code).collect();
    assert_eq!((drawings(&out), &*told), (1, &["font-withheld"][..]));
}

#[cfg(feature = "raster")]
#[test]
fn drawings_are_the_same_for_any_number_of_workers_and_drawn_once() {
    let names = ["a", "b", "c", "d", "e"];
    let resource = |n: &&str| json!({"id": n, "kind": "svg", "typeId": "figure", "file": format!("resources/{n}.svg"), "width": 200, "height": 100});
    let manifest = json!({"name": "Pictures", "id": "pics", "version": 2,
        "configVersion": postext_engine::CONFIG_VERSION, "config": {},
        "resources": names.iter().map(resource).collect::<Vec<_>>(),
        "chapters": [{"file": "p.md", "title": "Test"}]});
    let mut files: BTreeMap<String, Arc<[u8]>> = BTreeMap::new();
    let mut text = String::new();
    for (i, n) in names.iter().chain(["a"].iter()).enumerate() {
        text += &format!("![Picture {n}]({n}.svg)\n\nWords.\n\n");
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><path d="M0 0h{}v50z"/></svg>"#,
            20 * (i % 5 + 1)
        );
        files.insert(format!("resources/{n}.svg"), svg.into_bytes().into());
    }
    files.insert("p.md".into(), text.into_bytes().into());
    files.insert("preset.json".into(), manifest.to_string().into_bytes().into());
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let made = [1, 4].map(|workers| {
        postext_engine::set_worker_limit(workers);
        doc.manuscript().unwrap().export(Format::Docx).unwrap()
    });
    postext_engine::set_worker_limit(0);
    assert_eq!(made[0].bytes, made[1].bytes);
    let parts = unzip(&made[0].bytes, 16 << 20).unwrap();
    let previews: Vec<_> = parts.iter().filter(|e| e.name.ends_with(b".png")).collect();
    assert!(previews.len() == 5 && previews.iter().all(|e| e.data.starts_with(b"\x89PNG")));
    assert_eq!(part(&made[0], "word/document.xml").matches("<w:drawing>").count(), 6);
}

#[test]
fn the_first_paragraph_is_flush_where_the_pages_set_it_so() {
    let source = "# One\n\nAlpha.\n\nBeta.\n\n:::space\n\nGamma.\n\n:::callout{type=\"note\"}\nDelta.\n\nEpsilon.\n:::";
    let flush = |body: Value| {
        let out = file(&book(source, json!({"bodyText": body})), None);
        let story = part(&out, "word/document.xml");
        let tree = roxmltree::Document::parse(&story).unwrap();
        let named = |n: &roxmltree::Node<'_, '_>, name| n.tag_name().name() == name;
        let paragraphs = tree.descendants().filter(|n| named(n, "p"));
        let zero =
            paragraphs.filter(|p| p.children().any(|n| named(&n, "pPr") && n.children().any(|n| named(&n, "ind"))));
        let words = zero.filter_map(|p| p.descendants().find(|n| named(n, "t"))?.text().map(str::to_owned));
        words.filter(|w| w.ends_with('.')).collect::<Vec<_>>()
    };
    let indent = json!({"value": 5, "unit": "mm"});
    assert!(flush(json!({"firstLineIndent": indent})).is_empty());
    assert_eq!(flush(json!({"firstLineIndent": indent, "indentAfterHeading": false})), ["Alpha.", "Gamma.", "Delta."]);
    let boxes = json!({"firstLineIndent": indent, "indentFirstInBox": false});
    assert_eq!(flush(boxes), ["Delta."]);
}

#[test]
fn a_poem_has_a_paragraph_for_each_line() {
    let source =
        "Before.\n\n:::verse\nOne bright line\n    and its second\nthird\n\nNew stanza\nends here\n:::\n\nAfter.";
    let doc = book(source, json!({}));
    let out = file(&doc, None);
    let found = lines(&out);
    assert_eq!(
        found,
        ["Before.", "One bright line", "and its second", "third", "New stanza", "ends here", "After."],
        "{found:?}"
    );
    let story = part(&out, "word/document.xml");
    let left = |words: &str| -> i64 {
        let before = &story[..story.find(words).unwrap()];
        let at = before.rfind("w:left=\"").unwrap() + 8;
        before[at..].split('"').next().unwrap().parse().unwrap()
    };
    assert!(left("and its second") > left("One bright line"));
    assert_eq!(left("third"), left("One bright line"));
    // The spaces of the second line are still there.
    assert_eq!(edited(&doc, "its second", "our second"), source.replace("its second", "our second"));
    let parted = r#"One </w:t></w:r></w:p><w:p><w:r><w:t>bright"#;
    assert_eq!(edited(&doc, "One bright", parted), source.replace("One bright", "One\nbright"));
}

#[test]
fn the_lines_of_a_hanging_paragraph_hang() {
    let config = json!({"bodyText": {"firstLineIndent": {"value": 1, "unit": "in"}, "hangingIndent": true}});
    let styles = part(&file(&book("Alpha.", config), None), "word/styles.xml");
    assert!(styles.contains(r#"<w:ind w:left="1440" w:hanging="1440"/>"#));
}

#[test]
fn named_styles_and_highlights_of_the_text_have_their_look() {
    let source = "A :span[loud]{style=\"loud\"} word, a :mark[lit] one, a :span[both]{style=\"both\"} one and a **:span[bold]{style=\"loud\"}** one.";
    let config = json!({
    "markStyles": [{"id": "yellow", "background": {"hex": "#ffee00"}, "opacity": 50}],
    "characterStyles": [
        {"id": "loud", "name": "Loud words", "fontWeight": 700, "color": {"hex": "#cc0000"}, "textTransform": "uppercase"},
        {"id": "both", "italic": true, "mark": "yellow"}
    ]});
    let doc = book(source, config);
    let out = file(&doc, None);
    let (story, styles) = (part(&out, "word/document.xml"), part(&out, "word/styles.xml"));
    assert!(story.contains(r#"<w:rStyle w:val="PostextCharStyleloud"/></w:rPr><w:t xml:space="preserve">loud"#));
    assert!(story.contains(r#"<w:rStyle w:val="PostextMark"/></w:rPr><w:t xml:space="preserve">lit"#), "{story}");
    let shade = r#"<w:shd w:val="clear" w:color="auto" w:fill="FFF67F"/>"#;
    assert!(story.contains(&format!(r#"<w:rStyle w:val="PostextCharStyleboth"/>{shade}</w:rPr>"#)), "{story}");
    assert!(styles.contains(r#"w:val="Postext Style: Loud words""#) && styles.contains(shade));
    assert!(styles.contains(r#"<w:b/><w:bCs/><w:caps/><w:color w:val="CC0000"/>"#), "{styles}");
    // Bold words of a style keep its ink.
    assert!(story.contains(r#"loud"/><w:b/><w:bCs/><w:color w:val="CC0000"/>"#));
    assert_eq!(edited(&doc, ">loud<", ">proud<"), source.replace("[loud]", "[proud]"));
}
