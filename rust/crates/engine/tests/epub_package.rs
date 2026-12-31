//! What an EPUB declares of its parts, and where the marks of the pages go.
#![cfg(feature = "publication")]
use postext_compress::unzip;
use postext_engine::{CONFIG_VERSION, Chapter, Engine, Format, OpenOptions, Snapshot};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const JP: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
const LATIN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const XHTML: &str = "http://www.w3.org/1999/xhtml";

fn view(locale: &str, chapters: &[&str], own: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", LATIN).unwrap();
    engine.register_font("Noto Serif JP", JP).unwrap();
    let pt = |v: i32| json!({"value":v,"unit":"pt"});
    let mut config = json!({"layout":{"layoutType":"single"},"page":{"width":pt(150),"height":pt(150),
        "margins":{"left":pt(20),"top":pt(20),"right":pt(20),"bottom":pt(20)}},"header":{"elements":[]},"footer":{"elements":[]}});
    for (key, value) in own.as_object().unwrap() {
        config[key] = value.clone();
    }
    let names: Vec<_> = (0..chapters.len()).map(|n| json!({"file":format!("{n}.md"),"title":""})).collect();
    let manifest = json!({"version":2,"id":"parts","name":"Parts","locale":locale,"configVersion":CONFIG_VERSION,
        "chapters":names,"config":config});
    let chapters = chapters.iter().enumerate().map(|(n, text)| Chapter::new(format!("{n}.md"), "", *text)).collect();
    engine.compose(&OpenOptions::default().from_parts(manifest, chapters, BTreeMap::new()).unwrap()).unwrap()
}
fn files(view: &Snapshot, format: Format) -> BTreeMap<String, String> {
    unpack(view.export(format).unwrap().bytes)
}
fn unpack(bytes: Vec<u8>) -> BTreeMap<String, String> {
    let text = |data: Vec<u8>| String::from_utf8_lossy(&data).into_owned();
    unzip(&bytes, 0).unwrap().into_iter().map(|m| (text(m.name), text(m.data))).collect()
}
fn parse(text: &str) -> roxmltree::Document<'_> {
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    roxmltree::Document::parse_with_options(text, options).unwrap()
}
/// What each document declares and what it has.
fn check_properties(files: &BTreeMap<String, String>) -> BTreeSet<String> {
    let opf = parse(&files["OEBPS/content.opf"]);
    let mut all = BTreeSet::new();
    for item in opf.descendants().filter(|n| n.attribute("media-type") == Some("application/xhtml+xml")) {
        let declared: BTreeSet<_> = item.attribute("properties").unwrap_or("").split_whitespace().collect();
        let text = &files[&format!("OEBPS/{}", item.attribute("href").unwrap())];
        let tree = parse(text);
        let has = |name: &str| tree.descendants().any(|n| n.tag_name().name() == name);
        for (name, property) in [("svg", "svg"), ("math", "mathml"), ("script", "scripted")] {
            assert_eq!(has(name), declared.contains(property), "{name} in {:?}", item.attribute("href"));
        }
        all.extend(declared.into_iter().map(str::to_owned));
    }
    all
}

#[test]
fn a_chapter_declares_the_drawings_and_the_programs_it_has() {
    let practice = json!({"exercises":{"interactive":{"enabled":true}}});
    let search = ":::exercise{type=wordsearch size=8}\nLook for them.\n\n- bee\n- hive\n:::\n";
    let plain = "# One\n\nThe words `<svg>` and <math> say nothing.\n";
    for own in [json!({}), practice] {
        let all = check_properties(&files(&view("en", &[plain, search], own), Format::Epub));
        assert!(all.contains("svg") || !all.contains("scripted"), "{all:?}");
    }
    let tasks = "- [ ] a box\n- [x] and another\n\nA formula $x^2$.\n";
    let all = check_properties(&files(&view("en", &[plain, tasks], json!({})), Format::Epub));
    assert!(all.contains("svg"), "{all:?}");
    check_properties(&files(&view("en", &[plain, search], json!({})), Format::EpubFixed));
}

#[test]
fn the_date_of_the_front_matter_is_one_that_programs_read() {
    for (written, date) in [
        ("Wednesday 14 October 2026", Some("2026-10-14")),
        ("2026-10", Some("2026-10")),
        ("الخميس ١ أكتوبر ٢٠٢٦", None),
    ] {
        let text = format!("---\ntitle: Paper\npublishDate: {written}\n---\n\nWords.\n");
        for format in [Format::Epub, Format::EpubFixed] {
            let all = files(&view("en", &[&text], json!({})), format);
            let opf = &all["OEBPS/content.opf"];
            let found = opf.split_once("<dc:date>").map(|(_, rest)| rest.split_once('<').unwrap().0);
            assert_eq!(found, date);
        }
    }
}

#[test]
fn an_empty_book_has_its_page() {
    for texts in [&[""][..], &["---\ntitle: Nothing\n---\n"], &["", ""]] {
        let view = view("en", texts, json!({}));
        for (format, part) in [(Format::Epub, "text/chapter-001.xhtml"), (Format::EpubFixed, "pages/page-0001.xhtml")] {
            let all = files(&view, format);
            assert!(all[&format!("OEBPS/{part}")].contains("id=\"page-1\" role=\"doc-pagebreak\""), "{all:?}");
            let nav = &all["OEBPS/nav.xhtml"];
            assert!(nav.contains(&format!("<ol><li><a href=\"{part}\">")), "{nav}");
            assert!(nav.contains(&format!("<a href=\"{part}#page-1\">1</a>")), "{nav}");
            assert!(all["OEBPS/toc.ncx"].contains(&format!("<content src=\"{part}\"/>")));
        }
        for format in [Format::Html, Format::HtmlReflowable] {
            let page = String::from_utf8(view.export(format).unwrap().bytes).unwrap();
            assert!(page.contains("id=\"page-1\"") && page.contains("<a href=\"#page-1\">"));
        }
    }
}

#[test]
fn the_contents_have_only_the_words_of_a_heading() {
    let text = "# The area $x^2$ of :chip[a] hive\n\nWords.\n\n## $y$\n\nMore words.\n\n## Last\n";
    for format in [Format::Epub, Format::EpubFixed] {
        let all = files(&view("en", &[text], json!({})), format);
        let nav = &all["OEBPS/nav.xhtml"];
        assert!(nav.contains(">The area of hive</a>") && nav.contains(">Last</a>"), "{nav}");
        assert!(!nav.contains('\u{fffc}') && !all["OEBPS/toc.ncx"].contains('\u{fffc}'));
    }
}

#[test]
fn the_calls_of_notes_in_cells_do_not_repeat_a_name() {
    let text = "Words[^n].\n\n| A[^n] | B |\n| - | - |\n| one[^n] | two[^n] |\n| one[^n] | b |\n\n[^n]: A note.\n";
    for format in [Format::Epub, Format::EpubFixed] {
        let all = files(&view("en", &[text], json!({})), format);
        for (_, page) in all.iter().filter(|(name, _)| name.contains("/text/") || name.contains("/pages/")) {
            let tree = parse(page);
            let mut names = BTreeSet::new();
            assert!(tree.descendants().filter_map(|n| n.attribute("id")).all(|id| names.insert(id)), "{page}");
        }
        assert!(all.values().any(|page| page.contains("id=\"ref-0-1\"")));
    }
}

/// Every page has its mark, in a place where one can be.
fn check_marks(view: &Snapshot) {
    let all = files(view, Format::Epub);
    let mut pages = BTreeSet::new();
    for (_, text) in all.iter().filter(|(name, _)| name.contains("/text/")) {
        let tree = parse(text);
        for ruby in tree.descendants().filter(|n| n.has_tag_name((XHTML, "ruby"))) {
            let last = ruby.children().next_back().unwrap();
            assert!(last.has_tag_name((XHTML, "rt")), "{}", &text[ruby.range()]);
        }
        for mark in tree.descendants().filter(|n| n.attribute("role") == Some("doc-pagebreak")) {
            assert!(pages.insert(mark.attribute("id").unwrap().to_owned()));
            assert!(mark.ancestors().all(|n| !matches!(n.tag_name().name(), "ruby" | "rt")));
            let out = mark.parent().unwrap().tag_name().name();
            assert!(!matches!(out, "ul" | "ol" | "dl" | "table" | "thead" | "tbody" | "tr" | "figure"), "{out}");
        }
    }
    assert_eq!(pages.len(), view.page_count());
    assert!(pages.len() > 2, "{}", pages.len());
}

#[test]
fn a_page_break_goes_after_a_word_with_its_reading() {
    let words = "{中山|なか|やま}と{一人|ひとり}{百姓家|ひゃく|しょう|や}".repeat(40);
    let own = json!({"bodyText":{"fontFamily":"Noto Serif JP"}});
    for text in [words.clone(), format!("[{words}](https://a.org)"), format!("=={words}=="), format!("- {words}")] {
        let view = view("ja", &[&text], own.clone());
        check_marks(&view);
        // Nothing of the words is lost or written twice.
        let all = files(&view, Format::Epub);
        let page = all.iter().find(|(name, _)| name.contains("/text/")).unwrap().1;
        assert_eq!(page.matches("百").count(), 40);
        assert_eq!(page.matches("しょう").count(), 40);
        assert_eq!(page.matches("ひとり").count(), 40);
    }
}

#[test]
fn page_breaks_stand_where_the_lists_and_the_tables_let_them() {
    let row = "| One and two | three and four |\n";
    let list =
        "- One of the bees\n  1. in the hive\n  2. or out of it\n- **another** [of them](https://a.org)\n".repeat(5);
    let text = format!(
        "# Start\n\n{list}\n| A | B |\n| - | - |\n{}\n> A quotation that is long enough to go on in the next page of the book, \
         *word for word*, and a little more than that.\n\n```rust\n{}```\n\n:::toc\n",
        row.repeat(20),
        "let bee = hive.next();\n".repeat(12)
    );
    check_marks(&view("en", &[&text, &text], json!({})));
}

#[test]
fn the_shelf_picture_of_page_one_does_not_repeat_the_page_in_a_fixed_book() {
    use postext_engine::{CancellationToken, ExportOptions};
    let book = view("en", &["# Title\n\nFirst.\n\n:::pagebreak\n\nSecond."], json!({}));
    let cover =
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="120"><rect width="100" height="120"/></svg>"#;
    for format in [Format::Epub, Format::EpubFixed] {
        for same in [false, true] {
            let options = ExportOptions {
                cover: Some(cover.as_slice().into()),
                cover_shows_first_page: same,
                ..Default::default()
            };
            let files = unpack(book.export_with(format, &options, &CancellationToken::new(), |_| {}).unwrap().bytes);
            assert_eq!(files["OEBPS/images/cover.svg"].as_bytes(), cover);
            let fixed = format == Format::EpubFixed;
            let separate = !fixed || !same;
            let path = if fixed { "pages/cover.xhtml" } else { "text/cover.xhtml" };
            assert_eq!(files.contains_key(&format!("OEBPS/{path}")), separate);
            let opf = parse(&files["OEBPS/content.opf"]);
            assert!(opf.descendants().any(|n| n.attribute("properties") == Some("cover-image")));
            assert_eq!(opf.descendants().any(|n| n.attribute("id") == Some("cover")), separate);
            let spine: Vec<_> = opf.descendants().filter_map(|n| n.attribute("idref")).collect();
            assert_eq!(spine[0], if separate { "cover" } else { "s0" });
            assert_eq!(spine.len(), if fixed { book.pages().count() } else { 1 } + usize::from(separate));
            let nav = &files["OEBPS/nav.xhtml"];
            let target = if separate { path } else { "pages/page-0001.xhtml" };
            assert!(nav.contains(&format!(r#"epub:type="cover" href="{target}""#)));
        }
    }
}
