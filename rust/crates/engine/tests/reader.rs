#![cfg(feature = "publication")]
#[path = "common/words.rs"]
mod words;
use postext_compress::unzip;
use postext_engine::{
    CancellationToken, Chapter, Document, Engine, Error, ExportOptions, Format, Metadata, Snapshot, Stage,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const BOOK: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const PNG: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");
const ALL: [Format; 4] = [Format::Html, Format::HtmlReflowable, Format::Epub, Format::EpubFixed];
fn compose(content: &[&str], config: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let chapters = content.iter().enumerate().map(|(i, &s)| Chapter::new(format!("{i}.md"), "", s)).collect();
    engine.compose(&Document::book("Test & <reader>", "en", chapters, config).unwrap()).unwrap()
}
fn sample() -> Snapshot {
    compose(
        &[
            "# A book\n\nA *word* and **mark**. [Read](https://example.net/?a=1&b=2). [Skip](javascript:alert).\n\n- Red\n- Blue\n\nA note.[^a] Again.[^a]\n\n[^a]: Its *source* is clear.",
            "# End\n\n1. Open a file\n2. Read a line\n\n| A | B |\n| --- | ---: |\n| x | 22 |\n\n:::pagebreak\n\n## Finally\n\nLast.",
        ],
        json!({"layout":{"layoutType":"single"}}),
    )
}
fn archive(s: &Snapshot, fmt: Format) -> BTreeMap<String, Vec<u8>> {
    let v = s.export(fmt).unwrap().bytes;
    assert_eq!(&v[..4], b"PK\x03\x04");
    assert_eq!(&v[8..10], &[0, 0]);
    assert_eq!(&v[30..58], b"mimetypeapplication/epub+zip");
    let entries = unzip(&v, 8_000_000).unwrap();
    assert_eq!(entries[0].name, b"mimetype");
    let len = entries.len();
    let map: BTreeMap<_, _> = entries.into_iter().map(|m| (String::from_utf8(m.name).unwrap(), m.data)).collect();
    assert_eq!(len, map.len());
    map
}
fn xml(data: &[u8]) -> roxmltree::Document<'_> {
    let s = std::str::from_utf8(data).unwrap();
    roxmltree::Document::parse(s.split_once("<!DOCTYPE html>").map_or(s, |(_, body)| body)).unwrap()
}
// Resolve actual relative destinations, including note backlinks on a later
// page than the first fragment, and require unique IDs within each file.
fn graph(files: &BTreeMap<String, Vec<u8>>, page_count: usize) {
    let mut ids = BTreeSet::new();
    let mut targets = Vec::new();
    let mut pages = 0;
    for (name, data) in files {
        if ![".xml", ".svg", ".xhtml", ".opf", ".ncx"].iter().any(|e| name.ends_with(e)) {
            continue;
        }
        let d = xml(data);
        for n in d.descendants().filter(|n| n.is_element()) {
            if let Some(id) = n.attribute("id") {
                assert!(ids.insert(format!("{name}#{id}")), "duplicate {name}#{id}");
            }
            if n.attribute("role") == Some("doc-pagebreak") {
                pages += 1;
            }
            for a in n.attributes().filter(|a| matches!(a.name(), "href" | "src" | "full-path")) {
                let val = a.value();
                if val.contains(':') {
                    continue;
                }
                let mut parts: Vec<_> = name.split('/').collect();
                if a.name() == "full-path" {
                    parts.clear();
                } else if !val.starts_with('#') {
                    parts.pop();
                }
                let (path, frag) = val.split_once('#').unwrap_or((val, ""));
                for part in path.split('/') {
                    match part {
                        ".." => {
                            assert!(parts.pop().is_some());
                        }
                        "" | "." => (),
                        _ => parts.push(part),
                    }
                }
                let path = parts.join("/");
                assert!(files.contains_key(&path), "{name} -> {path}");
                if !frag.is_empty() {
                    targets.push(format!("{path}#{frag}"));
                }
            }
        }
    }
    assert_eq!(pages, page_count);
    for dest in targets {
        assert!(ids.contains(&dest), "missing {dest}");
    }
}

#[test]
fn reproducible_without_script_and_host_font_redistribution() {
    let s = sample();
    assert_eq!(s.page_count(), 4);
    for format in ALL {
        let file = s.export(format).unwrap();
        assert_eq!(file.format, format);
        assert!(file.files.is_empty());
        assert!(file.bytes == s.export(format).unwrap().bytes, "{format:?}");
        if matches!(format, Format::Epub | Format::HtmlReflowable) {
            let warning = file.diagnostics.iter().find(|d| d.code == "font-withheld").unwrap();
            let details = warning.details.as_ref().unwrap();
            assert_eq!(details["family"], "EB Garamond");
            assert_eq!(details["weight"], 400);
        }
        if matches!(format, Format::Html | Format::HtmlReflowable) {
            let text = String::from_utf8(file.bytes).unwrap();
            assert!(text.contains("Test &amp; &lt;reader&gt;"));
            assert!(text.contains("https://example.net/?a=1&amp;b=2"));
            assert!(!text.contains("javascript:") && !text.contains("<script") && !text.contains("data:font/"));
            assert_eq!(text.matches("role=\"doc-noteref\"").count(), 2);
            assert_eq!(text.matches("role=\"doc-backlink\"").count(), 2);
            assert_eq!(text.matches("role=\"doc-pagebreak\"").count(), 4);
            if format == Format::HtmlReflowable {
                assert!(text.contains("Red</li><li ") && text.contains("Open a file</li><li "));
                assert!(text.contains("<em>source</em>") && text.contains("<strong>mark</strong>"));
                assert!(text.contains("<thead>") && text.contains("<th scope=\"col\""));
            } else {
                assert!(text.contains("class=\"copy\"") && text.contains("class=\"art\""));
                let ids: Vec<_> = text.split(" id=\"").skip(1).map(|p| p.split('"').next().unwrap()).collect();
                assert_eq!(ids.len(), ids.iter().collect::<BTreeSet<_>>().len());
                assert_eq!(text.matches("<svg ").count(), 4);
            }
        }
    }
}
#[test]
fn both_epubs_have_traversable_navigation_and_parity_blanks() {
    let s = sample();
    for format in [Format::Epub, Format::EpubFixed] {
        let map = archive(&s, format);
        graph(&map, s.page_count());
        assert!(map.keys().all(|n| !n.contains("/fonts/")));
        let opf = std::str::from_utf8(&map["OEBPS/content.opf"]).unwrap();
        assert!(opf.contains("1970-01-01T00:00:00Z"));
        assert_eq!(opf.contains("pre-paginated"), format == Format::EpubFixed);
        assert_eq!(opf.matches("<itemref ").count(), if format == Format::Epub { 2 } else { 4 });
    }
}
#[test]
fn split_call_points_back_to_its_physical_page() {
    let source = format!("{}The last one.[^x]\n\n[^x]: See above.", "Another line of prose. ".repeat(42));
    let s = compose(
        &[&source],
        json!({"page":{"width":{"value":8,"unit":"cm"},"height":{"value":10,"unit":"cm"}},"layout":{"layoutType":"single"}}),
    );
    assert!(s.page_count() > 1);
    for format in [Format::Epub, Format::EpubFixed] {
        let map = archive(&s, format);
        graph(&map, s.page_count());
        if format == Format::EpubFixed {
            assert!(!std::str::from_utf8(&map["OEBPS/pages/page-0001.xhtml"]).unwrap().contains("doc-noteref"));
            assert!(map.values().any(|raw| std::str::from_utf8(raw).is_ok_and(|s| s.contains("doc-backlink"))));
        }
    }
}
#[test]
fn project_uses_stable_id_authorized_fonts_figures_and_cross_references() {
    let e = Engine::new();
    let s = e.compose(&e.open(BOOK).unwrap()).unwrap();
    let map = archive(&s, Format::Epub);
    graph(&map, s.page_count());
    let opf = std::str::from_utf8(&map["OEBPS/content.opf"]).unwrap();
    assert!(opf.contains("urn:uuid:9c1e61e8-5c17-50d5-b58d-581ee1bf42e0"));
    assert!(opf.contains("alternativeText") && opf.contains("font/ttf"));
    let first = std::str::from_utf8(&map["OEBPS/text/chapter-001.xhtml"]).unwrap();
    assert!(first.contains("alt=\"The lantern by the door.\"") && first.contains("<figcaption>"));
    assert!(!first.contains("resources/"));
    let second = std::str::from_utf8(&map["OEBPS/text/chapter-002.xhtml"]).unwrap();
    assert!(
        second.contains("<table") && second.contains("Season") && second.contains("<strong>Tab.\u{a0}2.1</strong></a>")
    );
    graph(&archive(&s, Format::EpubFixed), s.page_count());
}
#[test]
fn validate_publication_date_no_partial_results_or_unsafe_covers() {
    let s = sample();
    let mut metadata = Metadata {
        modified: "2024-02-29T23:59:59Z".into(),
        identifier: "978-1-234-56789-7".into(),
        ..Default::default()
    };
    assert_eq!(metadata.resolve(&s).unwrap().identifier, "urn:isbn:9781234567897");
    for invalid in ["2025-02-29T00:00:00Z", "2024-01-01T24:00:00Z", "z", "2026-03-31T12:52:11+01:00"] {
        metadata.modified = invalid.to_owned();
        assert!(matches!(metadata.resolve(&s), Err(Error::Configuration(_))));
    }
    let cover = ExportOptions { cover: Some(b"<svg><script/></svg>".as_slice().into()), ..Default::default() };
    assert!(matches!(
        s.export_with(Format::Epub, &cover, &CancellationToken::new(), |_| {}),
        Err(Error::Unsupported(_))
    ));
    for format in ALL {
        let token = CancellationToken::new();
        let tiny = ExportOptions { max_bytes: 20, ..Default::default() };
        assert!(matches!(s.export_with(format, &tiny, &token, |_| {}), Err(Error::Limit(_))));
        let cancelled = s.export_with(format, &Default::default(), &token, |progress| {
            assert_ne!(progress.stage, Stage::Complete);
            if progress.completed == 1 {
                token.cancel();
            }
        });
        assert!(matches!(cancelled, Err(Error::Cancelled)));
    }
}

#[test]
fn task_labels_keep_their_state_in_fixed_and_reflowable_content() {
    let cfg = json!({"layout":{"layoutType":"single"},"unorderedLists":{
        "fontWeight":700,"taskCompletedColor":{"model":"hex","hex":"#356883"}
    }});
    let v = compose(&["- [ ] Open\n- [x] Close", "Credit."], cfg);
    let book = archive(&v, Format::Epub);
    let package = xml(&book["OEBPS/content.opf"]);
    let requiring_svg: Vec<_> = package
        .descendants()
        .filter(|n| n.attribute("properties").is_some_and(|p| p.split_whitespace().any(|v| v == "svg")))
        .map(|n| n.attribute("href").unwrap())
        .collect();
    assert_eq!(requiring_svg, ["text/chapter-001.xhtml"]);
    let flow = std::str::from_utf8(&book["OEBPS/text/chapter-001.xhtml"]).unwrap();
    let xhtml = xml(flow.as_bytes());
    assert_eq!(xhtml.descendants().filter(|n| n.has_tag_name("li")).count(), 2);
    let fixed = archive(&v, Format::EpubFixed);
    let art = &fixed["OEBPS/art/page-1.svg"];
    let overlay = std::str::from_utf8(&fixed["OEBPS/pages/page-0001.xhtml"]).unwrap();
    let html = String::from_utf8(v.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    let pages = String::from_utf8(v.export(Format::Html).unwrap().bytes).unwrap();
    let svg = String::from_utf8(v.export(Format::Svg).unwrap().bytes).unwrap();
    for doc in [flow, &html] {
        assert_eq!(doc.matches("class=\"pt-lbl\" role=\"img\"").count(), 2);
        assert!(doc.contains(r#"width="0.6em" height="0.6em" aria-hidden="true""#));
        assert!(doc.contains("text-decoration:line-through;color:#356883;"));
    }
    for doc in [flow, &html, &pages, &svg, std::str::from_utf8(art).unwrap()] {
        assert_eq!(doc.matches("aria-label=\"☐\"").count(), 1);
        assert_eq!(doc.matches("aria-label=\"☑\"").count(), 1);
        assert!(doc.find("☐").unwrap() < doc.find("☑").unwrap());
        assert_eq!(doc.matches("stroke-linecap=\"round\" stroke-linejoin=\"round\"").count(), 1);
    }
    for doc in [overlay, &pages] {
        assert_eq!(doc.matches(">☐</span>").count(), 1);
        assert_eq!(doc.matches(">☑</span>").count(), 1);
    }
    let custom = compose(
        &["- [ ] First\n- [x] Second"],
        json!({"unorderedLists":{
            "taskCheckboxChar":"<o>","taskCheckedChar":"&x","taskCompletedStrikethrough":false
        }}),
    );
    let book = archive(&custom, Format::Epub);
    let doc = std::str::from_utf8(&book["OEBPS/text/chapter-001.xhtml"]).unwrap();
    assert!(doc.contains("&lt;o&gt;</span> ") && doc.contains("&amp;x</span> "));
    assert!(!doc.contains("<svg") && !doc.contains("line-through"));
    assert!(!xml(&book["OEBPS/content.opf"]).descendants().any(|n| n.attribute("properties") == Some("svg")));
}

#[test]
fn two_lists_keep_their_own_ids_and_link_to_the_same_heads_across_chapters() {
    let v = compose(
        &[
            ":::toc{levels=\"1,2\"}\n\n:::pagebreak\n\n:::toc{levels=\"1\"}",
            "# The *first* trip\n\n## A bridge\n\n:::pagebreak\n\n# Dusk",
        ],
        json!({"layout":{"layoutType":"single"},"toc":{"levels":[{"level":1},{"level":2}]}}),
    );
    let expected = ["c2b1", "c2b2", "c2b4", "c2b1", "c2b4"];
    for fmt in [Format::Epub, Format::EpubFixed] {
        let files = archive(&v, fmt);
        graph(&files, v.page_count());
        let mut found = vec![];
        for (path, bytes) in &files {
            if !path.ends_with(".xhtml") || path.ends_with("nav.xhtml") {
                continue;
            }
            let d = xml(bytes);
            for link in d.descendants().filter(|n| n.attribute("class") == Some("pt-toc-link")) {
                assert!(link.has_tag_name("a"));
                assert!(!link.ancestors().skip(1).any(|n| n.has_tag_name("a")));
                assert!(!link.descendants().any(|n| n.is_text() && n.text().unwrap().contains("...")));
                found.push(link.attribute("href").unwrap().split_once('#').unwrap().1.to_string());
            }
        }
        assert_eq!(found, expected);
    }
    for fmt in [Format::Html, Format::HtmlReflowable] {
        let data = String::from_utf8(v.export(fmt).unwrap().bytes).unwrap();
        let body = data.split_once("<main").unwrap().1;
        let found = body
            .split(r##"class="pt-toc-link" href="#"##)
            .skip(1)
            .map(|s| s.split_once('"').unwrap().0)
            .collect::<Vec<_>>();
        assert_eq!(found, expected);
        if matches!(fmt, Format::HtmlReflowable) {
            assert_eq!(body.matches(r#"<nav role="doc-toc" class="pt-toc">"#).count(), 2);
            assert!(body.contains("The <em>first</em> trip"));
        }
    }
}

#[test]
fn the_detached_letter_and_its_body_reconstitute_the_manuscript_once() {
    let extra = " near the river. We waited at the gate for a train. ".repeat(24);
    for (first, expected, mode) in [
        ("[Riverside](https://example.net/) was", "Riverside was", "hang"),
        ("A small child stood", "A small child stood", "with-cap"),
        ("A\u{00a0}red flag waved", "A\u{00a0}red flag waved", "with-cap"),
        ("«Inside the cover was", "«Inside the cover was", "text"),
        ("“Open the door,” he said", "“Open the door,” he said", "hang"),
        ("«A young child was", "«A young child was", "text"),
        ("A\u{301}lvaro waited", "A\u{301}lvaro waited", "with-cap"),
        ("天地玄黄", "天地玄黄", "with-cap"),
    ] {
        let config = json!({"layout":{"layoutType":"single"},
            "paragraphStyles":[{"id":"intro","fontFamily":"EB Garamond",
              "dropCap":{"lines":3,"sink":2,"punctuation":mode,"italic":true,"color":{"hex":"#852315"}}}],
            "page":{"width":{"value":255,"unit":"pt"},"height":{"value":315,"unit":"pt"}},
            "bodyText":{"textAlign":"left","hyphenation":{"enabled":false}}});
        let v = compose(&[&format!(":::paragraphs{{style=intro}}\n{first}{extra}\n:::")], config);
        assert!(v.page_count() > 1);
        for fmt in [Format::Epub, Format::EpubFixed] {
            let content = archive(&v, fmt);
            let mut styled = 0;
            let mut encoded = 0;
            for (file, bytes) in &content {
                if !file.ends_with(".xhtml") || file.ends_with("nav.xhtml") {
                    continue;
                }
                let doc = xml(bytes);
                for p in doc.descendants().filter(|x| x.has_tag_name("p")) {
                    let text = p.descendants().filter(|x| x.is_text()).filter_map(|x| x.text()).collect::<String>();
                    if text.starts_with(expected) {
                        encoded += 1;
                    }
                    for tag in p.descendants().filter(|x| x.attribute("class") == Some("pt-dropcap pt-dropcap-3-2")) {
                        styled += 1;
                        let style = tag.attribute("style").unwrap();
                        assert!(style.contains("font-style:italic") && style.to_lowercase().contains("#852315"));
                    }
                    if first.starts_with('[') && text.starts_with(expected) {
                        let link = p
                            .descendants()
                            .filter(|x| x.attribute("href") == Some("https://example.net/"))
                            .flat_map(|x| x.descendants())
                            .filter(|x| x.is_text())
                            .filter_map(|x| x.text())
                            .collect::<String>();
                        assert_eq!(link, "Riverside");
                    }
                }
            }
            assert_eq!(encoded, 1, "{fmt:?}, {first}");
            assert_eq!(styled, usize::from(fmt == Format::Epub));
        }
    }
}

#[test]
fn an_unavailable_initial_never_changes_the_reader_stylesheet() {
    let v = compose(
        &[":::paragraphs{style=intro}\nA\n:::"],
        json!({
        "paragraphStyles":[{"id":"intro","dropCap":{"lines":3}}]}),
    );
    let bytes = v.export(Format::HtmlReflowable).unwrap().bytes;
    assert!(!String::from_utf8(bytes).unwrap().contains("pt-dropcap"));
}

#[path = "reader/fields.rs"]
mod fields;

#[path = "reader/notes.rs"]
mod notes;

#[path = "reader/objects.rs"]
mod objects;

#[test]
fn a_part_groups_chapters_across_files_in_the_publication_outline() {
    let v = compose(
        &[
            "# Preface",
            ":::part{number=\"I\" title=\"Headwaters\"}\n:::",
            "# Warm springs\n\n## Rivers",
            "# From the hills",
            ":::part{number=\"II\" title=\"Estuary\"}\n:::\n\n# Tides",
        ],
        json!({"layout":{"layoutType":"single"}}),
    );
    for format in [Format::Epub, Format::EpubFixed] {
        let files = archive(&v, format);
        graph(&files, v.page_count());
        let doc = xml(&files["OEBPS/nav.xhtml"]);
        let toc = doc.descendants().find(|n| n.attribute("id") == Some("toc")).unwrap();
        let levels: Vec<_> = toc
            .descendants()
            .filter(|n| n.has_tag_name("a"))
            .map(|n| {
                let depth = n.ancestors().filter(|a| a.has_tag_name("ol")).count();
                (depth, n.text().unwrap())
            })
            .collect();
        assert_eq!(
            levels,
            [
                (1, "Preface"),
                (1, "I Headwaters"),
                (2, "Warm springs"),
                (3, "Rivers"),
                (2, "From the hills"),
                (1, "II Estuary"),
                (2, "Tides"),
            ]
        );
    }
}
fn reading_flow(source: &str) -> Snapshot {
    compose(
        &[source],
        json!({
            "page":{"dpi":72,"width":280,"height":224,
                "margins":{"top":20,"bottom":20,"left":20,"right":20}},
            "layout":{"layoutType":"single"},
            "header":{"elements":[]},"footer":{"elements":[]},
            "bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":10,"unit":"pt"},
            "lineHeight":{"value":15,"unit":"pt"},"hyphenation":{"enabled":false}},
            "calloutStyles":[{"id":"verse","title":"","keepTogether":false}]
        }),
    )
}

#[test]
fn reflow_binds_verse_numbers_to_the_author_line_across_parallel_columns() {
    let source = (1..=64).map(|i| format!("Verse {i}.")).collect::<Vec<_>>().join("\n");
    let book = compose(
        &[&format!(":::verse{{align=start}}\n{source}\n:::")],
        json!({"page":{"dpi":72,"width":340,"height":248,
                     "margins":{"top":32,"bottom":32,"left":32,"right":32}},
               "layout":{"layoutType":"double"},
               "lineNumbers":{"enabled":true,"interval":2,"position":"left"},
               "bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":10,"unit":"pt"}}}),
    );
    assert!(book.page_count() > 1);
    let epub = archive(&book, Format::Epub);
    let chapter = std::str::from_utf8(&epub["OEBPS/text/chapter-001.xhtml"]).unwrap();
    let web = String::from_utf8(book.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    for content in [chapter, web.as_str()] {
        let lines: Vec<_> = content.split("class=\"pt-verse-line\"").skip(1).collect();
        assert_eq!(lines.len(), 64);
        for (index, line) in lines.into_iter().enumerate() {
            let n = index + 1;
            assert!(line.contains(&format!("Verse {n}.")), "{line}");
            assert_eq!(line.contains("class=\"pt-line-number\""), n % 2 == 0);
            if n % 2 == 0 {
                assert!(line.contains(&format!(r#"class="pt-line-number" aria-hidden="true">{n}</span>"#)), "{line}");
            }
        }
    }
}

#[test]
fn reflow_uses_the_author_break_and_keeps_all_paper_anchors() {
    let lines = ["Sea."; 32].join("\\\n");
    let s = reading_flow(&format!(
        ":::space\n\nDawn.\n\n:::space{{lines=3}}\n\n:::pagebreak\n\n:::space{{lines=١.٥}}\n\n{lines}\n\nSunset.\n\n:::space"
    ));
    assert!(s.page_count() >= 4);
    let book = archive(&s, Format::Epub);
    graph(&book, s.page_count());
    let chapter = std::str::from_utf8(&book["OEBPS/text/chapter-001.xhtml"]).unwrap();
    let css = std::str::from_utf8(&book["OEBPS/styles/book.css"]).unwrap();
    let web = String::from_utf8(s.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    for content in [chapter, web.as_str()] {
        assert_eq!(content.matches("role=\"doc-pagebreak\"").count(), s.page_count());
        assert_eq!(content.matches("class=\"pt-break-before pt-space-2\"").count(), 1);
        assert!(!content.contains("class=\"page-break\""));
    }
    for style in [css, web.as_str()] {
        assert!(style.contains(".chapter .pt-space-2{margin-block-start:3rem}"));
        assert!(!style.contains(".pt-space-1") && !style.contains(".pt-space-3"));
        assert!(
            style.contains(
                ".chapter .pt-break-before{page-break-before:always;break-before:page;margin-block-start:3rem}"
            )
        );
    }
}

#[test]
fn a_callout_carries_its_first_boundary_without_duplicating_internal_space() {
    for gap in [
        ":::space{lines=2}\n\n:::callout{type=\"verse\" title=\"Sea\"}\n",
        ":::callout{type=\"verse\" title=\"Sea\"}\n:::space{lines=2}\n\n",
    ] {
        let s = reading_flow(&format!(
            "Morning.\n\n{gap}Dawn.\n\n:::space{{lines=2}}\n\n:::space{{lines=۰.۵}}\n\nDay.\n:::"
        ));
        let book = archive(&s, Format::Epub);
        graph(&book, s.page_count());
        let doc = xml(&book["OEBPS/text/chapter-001.xhtml"]);
        let items: Vec<_> = doc
            .descendants()
            .filter_map(|n| {
                let space = n.attribute("class")?.split(' ').find(|c| c.starts_with("pt-space"))?;
                Some((n.tag_name().name(), space))
            })
            .collect();
        assert_eq!(items, [("aside", "pt-space-2"), ("p", "pt-space-3")]);
        let css = std::str::from_utf8(&book["OEBPS/styles/book.css"]).unwrap();
        assert!(css.contains(".pt-space-3{margin-block-start:4.5rem}"));
        assert!(!css.contains("pt-break-before"));
    }
}

#[test]
fn a_list_takes_the_author_space_without_forcing_implicit_page_breaks() {
    let lines = ["Sea."; 12].join("\\\n");
    let s = reading_flow(&format!("{lines}\n\nNext.\n\n:::space\n\n- North\n- South"));
    assert!(s.page_count() >= 2);
    let [edge] = s.chapter(0).unwrap().authored_boundaries() else { panic!("list boundary") };
    assert_eq!(edge.space_lines, 1.);
    let book = archive(&s, Format::Epub);
    graph(&book, s.page_count());
    let css = std::str::from_utf8(&book["OEBPS/styles/book.css"]).unwrap();
    assert!(css.contains(".pt-space-1{margin-block-start:1.5rem}") && !css.contains("pt-break-before"));
    let doc = xml(&book["OEBPS/text/chapter-001.xhtml"]);
    let items = doc.descendants().filter(|n| n.has_tag_name("li")).map(|n| n.attribute("class")).collect::<Vec<_>>();
    assert_eq!(items, [Some("pt-space-1"), None]);
    assert!(!css.contains(".page-break{"));
    assert!(css.contains(".chapter+.chapter{break-before:page}"));
}
#[test]
fn the_first_child_on_the_sheet_carries_the_callout_milestone() {
    let s =
        reading_flow("Prelude.\n\n:::pagebreak\n\n:::callout{type=\"verse\" title=\"Sea\"}\nMorning.\n\nEvening.\n:::");
    let book = archive(&s, Format::Epub);
    graph(&book, s.page_count());
    let src = &book["OEBPS/text/chapter-001.xhtml"];
    let doc = xml(src);
    let note = doc.descendants().find(|n| n.has_tag_name("aside")).unwrap();
    assert!(note.attribute("class").unwrap().split(' ').any(|c| c == "pt-break-before"));
    let mut paragraphs = note.children().filter(|n| n.has_tag_name("p"));
    let title = paragraphs.next().unwrap();
    let first = paragraphs.next().unwrap();
    let anchor = note.descendants().find(|n| n.attribute("id") == Some("page-2")).unwrap();
    assert_eq!(anchor.parent(), Some(first));
    assert_eq!(title.next_sibling().unwrap().text(), Some("\n"));
}
#[test]
fn the_reading_rank_resets_per_chapter_and_never_replaces_the_author_level() {
    let s = compose(
        &[
            "## Opening\n\n:::space{lines=2}\n\n##### East {style=\"kicker\"}\n\n##### North\n\n# Bay\n\n#### West",
            "#### Dawn\n\n##### Ocean\n\n## Sea",
        ],
        json!({"layout":{"layoutType":"single"},
        "bodyText":{"fontSize":{"value":10,"unit":"pt"}},
        "headings":{"levels":[{"level":5,"fontSize":{"value":15,"unit":"pt"},"fontWeight":700,
          "marginTop":{"value":12,"unit":"pt"},"marginBottom":{"value":6,"unit":"pt"}}]},
        "headingStyles":[{"id":"kicker","name":"Overline","fontWeight":400,"color":{"model":"hex","hex":"#733220"}}]}),
    );
    let book = archive(&s, Format::Epub);
    graph(&book, s.page_count());
    for (n, tags) in [vec!["h1", "h2", "h3", "h1", "h2"], vec!["h1", "h2", "h2"]].iter().enumerate() {
        let path = format!("OEBPS/text/chapter-{:03}.xhtml", n + 1);
        let doc = xml(&book[&path]);
        let actual: Vec<_> = doc
            .descendants()
            .filter(|n| n.is_element() && matches!(n.tag_name().name(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6"))
            .collect();
        assert_eq!(actual.iter().map(|n| n.tag_name().name()).collect::<Vec<_>>(), *tags);
        if n == 0 {
            assert_eq!(actual[0].attribute("class"), Some("pt-hl-2"));
            assert_eq!(actual[1].attribute("class"), Some("pt-hl-5 hs-kicker pt-space-2"));
        } else {
            assert_eq!(actual[0].attribute("class"), Some("pt-hl-4"));
            assert_eq!(actual[2].attribute("class"), None);
        }
    }
    let css = std::str::from_utf8(&book["OEBPS/styles/book.css"]).unwrap();
    let class = css.lines().find(|line| line.starts_with(".pt-hl-5{")).unwrap();
    assert!(class.contains("font-size:1.5em;") && class.contains("font-weight:700;"));
    assert!(class.contains("margin:0.8em 0 0.4em;"));
    assert!(css.find(".hs-kicker{").unwrap() > css.find(".pt-hl-5{").unwrap());
    assert!(!css.contains(".pt-hl-6{"));
    let html = String::from_utf8(s.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    assert!(html.contains("class=\"pt-hl-5 hs-kicker pt-space-2\""));
    let fixed = archive(&s, Format::EpubFixed);
    graph(&fixed, s.page_count());
    let original: Vec<_> = s
        .reading_order()
        .filter_map(|r| match r.first.role {
            postext_engine::vdt::Role::Heading(n) => Some(n),
            _ => None,
        })
        .collect();
    assert_eq!(original, [2, 5, 5, 1, 4, 4, 5, 2]);
}

#[test]
fn the_reading_index_respects_the_configured_depth_and_named_exclusions() {
    let source = "## Opening\n\n##### A\n\n###### B\n\n## C {style=\"hidden\"}\n\n### D";
    for depth in [3u8, 5, 6] {
        let s = compose(
            &[source],
            json!({"toc":{"levels":[{"level":depth}]},
           "headingStyles":[{"id":"hidden","name":"Omitted from index","toc":false}]}),
        );
        let book = archive(&s, Format::Epub);
        graph(&book, s.page_count());
        let doc = xml(&book["OEBPS/nav.xhtml"]);
        let nav = doc.descendants().find(|n| n.attribute("id") == Some("toc")).unwrap();
        let actual: Vec<_> = nav.descendants().filter(|n| n.has_tag_name("a")).map(|n| n.text().unwrap()).collect();
        let expected = match depth {
            3 => vec!["Opening", "D"],
            5 => vec!["Opening", "A", "D"],
            _ => vec!["Opening", "A", "B", "D"],
        };
        assert_eq!(actual, expected);
    }
    let s = compose(&["###### Deep"], json!({}));
    let book = archive(&s, Format::Epub);
    graph(&book, s.page_count());
    let nav = xml(&book["OEBPS/nav.xhtml"]);
    let link = nav.descendants().find(|n| n.has_tag_name("a")).unwrap();
    assert_eq!(link.attribute("href"), Some("text/chapter-001.xhtml"));
    assert_eq!(link.text(), Some("Test & <reader>"));
}

#[test]
fn title_ink_remains_visible_when_flow_drops_the_print_background() {
    let s = compose(
        &["#### Light"],
        json!({
            "page":{"backgroundColor":{"model":"hex","hex":"#141020"}},
            "headings":{"color":{"model":"hex","hex":"#ffffff"},"levels":[{"level":4,
            "color":{"model":"hex","hex":"#fff7d1"},"textTransform":"uppercase",
            "letterSpacing":{"value":0.05,"unit":"em"}}]},
            "bodyText":{"color":{"model":"hex","hex":"#ffffff"}}
        }),
    );
    let book = archive(&s, Format::Epub);
    graph(&book, s.page_count());
    let css = std::str::from_utf8(&book["OEBPS/styles/book.css"]).unwrap();
    let class = css.lines().find(|line| line.starts_with(".pt-hl-4{")).unwrap();
    assert!(class.contains("color:#141020;"), "{class}");
    assert!(class.contains("text-transform:uppercase;") && class.contains("letter-spacing:0.05em;"));
    assert!(class.contains("'liga' 1,'clig' 1"));
}

#[test]
fn reading_styles_escape_xml_and_css_and_name_the_base_face() {
    let source = "##### Red {style=\"é</style>\"}\n\n#### Blue\n\n### Green\n\n## Black";
    let config = json!({
        "headings":{"levels":[
        {"level":5,"fontFamily":"\"Noto Sans, Test@onum+tnum+wght=611.3\", Last","fontSize":{"value":2,"unit":"em"},"indent":{"value":2,"unit":"em"}},
        {"level":4,"fontFamily":"Literary@book"},
        {"level":3,"fontFamily":"Mono@#Regular+wdth=-1.25"},
        {"level":2,"fontFamily":"Face</style><script>attack</script>"}]},
        "headingStyles":[{"id":"é</style>","name":"Reading","italic":true}]
    });
    let s = compose(&[source], config.clone());
    let book = archive(&s, Format::Epub);
    graph(&book, s.page_count());
    let css = std::str::from_utf8(&book["OEBPS/styles/book.css"]).unwrap();
    let html = String::from_utf8(s.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    assert!(css.contains(".hs-_e9_3c_2fstyle_3e{font-style:italic;"), "{css}");
    assert!(html.contains("class=\"pt-hl-5 hs-_e9_3c_2fstyle_3e\""));
    assert!(!html.contains("<script>attack") && !css.contains("</style>"));
    assert!(css.contains(r#"font-family:"Noto Sans, Test","#) && css.contains(",sans-serif;"));
    assert!(css.contains("margin-inline-start:1em;"));
    assert!(css.contains(r#"font-family:"Literary@book","#));
    assert!(css.contains(r#"font-family:"Mono","#) && css.contains(",monospace;"));
    let plain = compose(&["Plain text."], config);
    let css = String::from_utf8(archive(&plain, Format::Epub).remove("OEBPS/styles/book.css").unwrap()).unwrap();
    assert!(!css.contains(".hs-") && !css.contains("font-family:\"Noto Sans, Test\""));
}

#[test]
fn fixed_readers_keep_authored_dashes_and_omit_discretionary_hyphens_from_copy() {
    let source = ":::callout{type=\"card\" title=\"A considerably longer coast\"}\nInside. Much more text follows. This is the last line.\n:::\n\nA long-distance coastal path.";
    let mut cfg = json!({
        "page":{"dpi":72,"width":{"value":158,"unit":"pt"},"height":{"value":480,"unit":"pt"},
        "margins":{"top":{"value":20,"unit":"pt"},"bottom":{"value":20,"unit":"pt"},
            "left":{"value":20,"unit":"pt"},"right":{"value":20,"unit":"pt"}}},
        "layout":{"layoutType":"single"},
        "calloutStyles":[{"id":"card","numbering":{"placement":"runIn","label":"Lemma"}}]
    });
    cfg["bodyText"] = json!({"hyphenation":{"enabled":true,"locale":"en-us"},
        "fontFamily":"EB Garamond","fontSize":{"value":11,"unit":"pt"},"lineHeight":{"value":15,"unit":"pt"}});
    let view = compose(&[source], cfg);
    let mut count = 0;
    for line in view.pages().flat_map(|p| p.fragments.iter()).flat_map(|f| f.lines.iter()) {
        if line.line.inserted_hyphen {
            count += 1;
            assert!(line.line.hyphenated && line.text().ends_with('-') && !line.line.hard_hyphen);
        }
    }
    assert!(count > 0);
    let book = archive(&view, Format::EpubFixed);
    let page = xml(&book["OEBPS/pages/page-0001.xhtml"]);
    let copy = page.descendants().find(|node| node.attribute("class") == Some("copy")).unwrap();
    let text = copy.descendants().filter(|n| n.is_text()).map(|n| n.text().unwrap()).collect::<String>();
    for word in ["considerably", "Inside.", "follows.", "long-distance"] {
        assert!(text.contains(word), "{word} in {text:?}");
    }
    let html = String::from_utf8(view.export(Format::Html).unwrap().bytes).unwrap();
    let (_, copy) = html.split_once("<div class=\"copy\">").unwrap();
    assert!(!copy.contains("consid-</span>"));
    assert!(copy.contains("long-distance") || copy.contains("long-</span><span"));
}

/// Two pages that show the same picture and one without any.
#[test]
fn the_pages_of_a_fixed_book_share_the_files_of_their_pictures() {
    let list = ["a", "b"].map(|id| {
        json!({"id":id,"kind":"bitmap","typeId":"figure","altText":id,"file":format!("{id}.png"),
            "width":64,"height":84,"placement":{}})
    });
    let manifest = json!({"version":2,"id":"t","name":"T","locale":"en","configVersion":postext_engine::CONFIG_VERSION,
        "config":{"layout":{"layoutType":"single"}},"chapters":[{"title":"One","file":"1.md"}],"resources":list});
    let shown = |id: &str| format!("Text.\n\n::resource{{id=\"{id}\"}}\n\n:::pagebreak\n\n");
    let text = format!("{}{}Last.\n", shown("a"), shown("b"));
    let files =
        [("1.md", text.as_bytes()), ("a.png", PNG), ("b.png", PNG), ("preset.json", manifest.to_string().as_bytes())]
            .map(|(name, s)| (name.to_owned(), Arc::<[u8]>::from(s)));
    let files = BTreeMap::from(files);
    let doc = postext_engine::OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let view = engine.compose(&doc).unwrap();
    assert_eq!(view.page_count(), 3);
    let book = archive(&view, Format::EpubFixed);
    let pictures: Vec<_> = book.keys().filter(|k| k.starts_with("OEBPS/images/")).collect();
    let [file] = pictures[..] else { panic!("{pictures:?}") };
    assert_eq!(book[file], PNG);
    let picture = file.strip_prefix("OEBPS/").unwrap();
    let drawings: Vec<_> = book.keys().filter(|k| k.starts_with("OEBPS/art/")).collect();
    assert_eq!(drawings, ["OEBPS/art/page-3.svg"]);
    let package = std::str::from_utf8(&book["OEBPS/content.opf"]).unwrap();
    assert!(package.contains(&format!("href=\"{picture}\" media-type=\"image/png\"")));
    for n in 1..=3 {
        let page = std::str::from_utf8(&book[&format!("OEBPS/pages/page-000{n}.xhtml")]).unwrap();
        xml(page.as_bytes());
        assert_eq!(page.matches(&format!("xlink:href=\"../{picture}\"")).count(), usize::from(n < 3));
        let item = format!("href=\"pages/page-000{n}.xhtml\" media-type=\"application/xhtml+xml\"");
        assert!(package.contains(&if n < 3 { format!("{item} properties=\"svg\"/>") } else { format!("{item}/>") }));
        assert!(!page.contains("data:image"));
    }
}

#[test]
fn the_author_break_moves_with_the_reading_block_and_its_caption() {
    // The title of a listing belongs after the break. Neither the title
    // nor a picture's note should receive a second copy of the space.
    for (body, tag, base) in [
        ("- North\n- South", "li", ""),
        ("3. North\n4. South", "li", ""),
        ("> Said.", "blockquote", ""),
        ("$$E=mc^2$$", "div", ""),
        ("```rust {title=\"Sample\"}\nlet a = 1;\n```", "div", "pt-code-box"),
        ("| A | B |\n| --- | --- |\n| C | D |", "div", "pt-wide"),
    ] {
        let s = reading_flow(&format!("First.\n\n:::pagebreak\n\n:::space{{lines=3}}\n\n{body}\n\nLast."));
        assert_boundary_on(&s, tag, base, body);
    }
    for position in ["here", "top"] {
        let data = json!({"version":2,"id":"t","name":"T","locale":"en","configVersion":postext_engine::CONFIG_VERSION,
            "config":{"layout":{"layoutType":"single"}},"chapters":[{"title":"One","file":"1.md"}],
            "resources":[{"id":"a","kind":"bitmap","typeId":"figure","altText":"Road","file":"a.png",
                "note":"From the atlas.","width":64,"height":84,"placement":{"position":position}}]});
        let text = "First.\n\n:::pagebreak\n\n:::space{lines=3}\n\n::resource{id=\"a\"}\n\nLast.";
        let files = [("1.md", text.as_bytes()), ("a.png", PNG), ("preset.json", data.to_string().as_bytes())]
            .map(|(name, s)| (name.to_owned(), Arc::<[u8]>::from(s)));
        let doc = postext_engine::OpenOptions::default().from_provider(Arc::new(BTreeMap::from(files))).unwrap();
        let mut engine = Engine::new();
        engine.register_font("EB Garamond", ROMAN).unwrap();
        let s = engine.compose(&doc).unwrap();
        assert_boundary_on(&s, "figure", "", position);
    }
}

fn assert_boundary_on(s: &Snapshot, tag: &str, base: &str, label: &str) {
    let book = archive(s, Format::Epub);
    graph(&book, s.page_count());
    let doc = xml(&book["OEBPS/text/chapter-001.xhtml"]);
    let mut marked = doc
        .descendants()
        .filter(|n| n.attribute("class").is_some_and(|s| s.contains("pt-break-before") || s.contains("pt-space-")));
    let n = marked.next().unwrap_or_else(|| panic!("missing boundary before {label}"));
    assert_eq!(n.tag_name().name(), tag, "{label}");
    assert!(marked.next().is_none(), "{label}");
    let classes = n.attribute("class").unwrap();
    assert!(classes.contains(base) && classes.contains("pt-break-before pt-space-3"), "{label}: {classes}");
    let web = String::from_utf8(s.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    assert_eq!(web.matches(&format!("class=\"{classes}\"")).count(), 1, "{label}");
}
