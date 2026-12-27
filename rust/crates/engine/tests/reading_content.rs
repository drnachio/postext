//! What the text of a page and of an EPUB says to a reader, a cause of the
//! comparison with 1.x in each test.
#![cfg(feature = "publication")]
#[path = "common/pages.rs"]
mod pages;

use pages::{STORY, px};
use postext_compress::unzip;
use postext_engine::{Chapter, Document, Format, Snapshot};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn files(view: &Snapshot, format: Format) -> BTreeMap<String, String> {
    let bytes = view.export(format).unwrap().bytes;
    let text = |data: Vec<u8>| String::from_utf8_lossy(&data).into_owned();
    if format == Format::Html {
        return [("page.html".into(), text(bytes))].into();
    }
    unzip(&bytes, 0).unwrap().into_iter().map(|m| (text(m.name), text(m.data))).collect()
}
/// The text layer of the pages, without their drawings.
fn copy(view: &Snapshot) -> String {
    let html = files(view, Format::Html).remove("page.html").unwrap();
    html.split("<div class=\"copy\">")
        .skip(1)
        .map(|s| s.split("<svg").next().unwrap().split("<script").next().unwrap())
        .collect()
}
/// The first chapter of the flowing edition.
fn chapter(view: &Snapshot) -> String {
    files(view, Format::Epub).remove("OEBPS/text/chapter-001.xhtml").unwrap()
}
/// The words between the tags.
fn words(html: &str) -> String {
    let mut out = String::new();
    for part in html.split('<') {
        out.push_str(part.split_once('>').map_or(part, |(_, text)| text));
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn has(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "{part}\n{text}");
    }
}
fn text(id: &str, content: &str) -> Value {
    json!({"kind":"text","id":id,"content":content,"fontFamily":"EB Garamond","fontSize":px(12.),
        "placement":{"anchor":{"to":"page","edge":"top-left"},"offset":{"x":px(60.),"y":px(20.)}}})
}
fn picture(id: &str, own: Value) -> Value {
    let mut r = json!({"id":id,"typeId":"figure","kind":"svg","createdAt":0,"updatedAt":0,
        "svg":{"fileId":"bee.svg","width":40,"height":20}});
    for (key, value) in own.as_object().unwrap() {
        r[key] = value.clone();
    }
    r
}

#[test]
fn the_heads_of_a_page_are_in_its_text() {
    let own = json!({"header":{"elements":[text("head", "Hive news {pageNumber}")]}});
    let view = pages::view(STORY, own, &[]);
    has(&words(&copy(&view)), &["Hive news 1", "The bees leave"]);
    let fixed = files(&view, Format::EpubFixed);
    has(&words(&fixed["OEBPS/pages/page-0001.xhtml"]), &["Hive news 1"]);
    assert!(!chapter(&view).contains("Hive news"));
}

#[test]
fn the_back_of_a_part_page_reads_its_design() {
    let odd = json!({"enabled":true,"parity":"odd"});
    let part = json!({"parts":{"breakAfter":odd,"design":{"elements":[text("front", "Part {titleText}")]},
        "versoDesign":{"elements":[text("back", "Back of {titleText}")]}}});
    let view = pages::view(&format!(":::part{{title=\"Garden\"}}\n:::\n\n# Hive\n\n{STORY}\n"), part, &[]);
    assert!(words(&copy(&view)).contains("Back of Garden"), "{}", words(&copy(&view)));
}

#[test]
fn a_page_has_the_name_of_the_project() {
    let view = pages::view("---\ntitle: The bees\n---\n# Hive\n", json!({}), &[]);
    assert!(files(&view, Format::Html)["page.html"].contains("<title>Hive</title>"));
}

#[test]
fn emphasis_and_languages_hold_whole_passages() {
    let view =
        pages::view("A *long passage in italics* and :rtl[\u{643}\u{62a}\u{627}\u{628}]{lang=ar}.\n", json!({}), &[]);
    let flow = chapter(&view);
    has(&flow, &["<em>long passage in italics</em>", "lang=\"ar\" xml:lang=\"ar\""]);
}

#[test]
fn a_picture_keeps_its_link_and_its_name() {
    let bee = picture("shop", json!({"altText":"A bee","link":"https://example.org/bee"}));
    let view = pages::view(&format!("{STORY}\n\n::resource{{id=\"shop\"}}\n"), json!({}), &[bee]);
    for text in [copy(&view), chapter(&view)] {
        has(&text, &["href=\"https://example.org/bee\"", "\"A bee\""]);
    }
}

#[test]
fn a_poem_has_a_line_for_each_line() {
    let view = pages::view(":::verse\nOne bee,\ntwo bees.\n:::\n", json!({}), &[]);
    let flow = chapter(&view);
    assert_eq!(flow.matches("class=\"pt-verse-line\"").count(), 2, "{flow}");
}

#[test]
fn a_quote_of_the_text_is_read_once() {
    let quote = json!({"calloutStyles":[{"id":"pullquote","name":"Pull quote"}]});
    let text = format!("{STORY}\n\n:::callout{{type=\"pullquote\"}}\nthe gardener counts them one by one\n:::\n");
    let flow = chapter(&pages::view(&text, quote.clone(), &[]));
    has(&flow, &["role=\"doc-pullquote\"", "aria-hidden=\"true\""]);
    let text = format!("{STORY}\n\n:::callout{{type=\"pullquote\"}}\nNothing that the chapter says before.\n:::\n");
    let flow = chapter(&pages::view(&text, quote, &[]));
    assert!(flow.contains("epub:type=\"pullquote\"") && !flow.contains("doc-pullquote"), "{flow}");
}

#[test]
fn an_index_links_a_number_to_the_place_of_its_word() {
    let mut text = String::from("Then a :index[drone]drone comes.\n\n");
    for _ in 0..30 {
        text += &format!("{STORY}\n\n");
    }
    text += "The :index[drone]drone goes. Two :index[queen]queens stay.\n\n# Index\n\n:::index\n:::\n";
    let view = pages::view(&text, json!({}), &[]);
    let copy = copy(&view);
    let row = copy.rsplit_once(">drone<").unwrap().1.split("</p>").next().unwrap();
    // The comma after a number is not part of its link.
    assert_eq!(row.matches("class=\"pt-pageref\"").count(), 2, "{row}");
    for link in row.split("</a>").filter(|part| part.contains("pt-pageref")) {
        assert!(words(link).ends_with(|c: char| c.is_ascii_digit()), "{link}");
    }
}

#[test]
fn a_question_in_chinese_ends_with_a_space() {
    let set = |on: bool| json!({"cjk":{"spaceAfterQuestion":on}});
    for (on, words) in [(true, "\u{ff1f}\u{3000}\u{6709}"), (false, "\u{ff1f}\u{6709}")] {
        let flow = chapter(&pages::view(
            "---\nlang: zh-Hans\n---\n\u{4f60}\u{597d}\u{5417}\u{ff1f}\u{6709}\u{4e00}\u{53ea}\u{3002}\n",
            set(on),
            &[],
        ));
        assert!(flow.contains(words), "{on} {flow}");
    }
}

#[test]
fn a_line_to_write_on_is_a_blank() {
    let gaps = ":::exercise{type=gaps}\nComplete.\n\n1. A [[bee]] flies.\n:::\n";
    let flow = chapter(&pages::view(gaps, json!({"exercises":{"interactive":{"enabled":true}}}), &[]));
    has(&flow, &["role=\"img\" aria-label=\"blank\">_"]);
}

#[test]
fn a_table_names_the_cells_that_its_heads_are_for() {
    let table = "| Bee | Work |\n| --- | --- |\n| Queen | Eggs |\n";
    let view = pages::view(table, json!({}), &[]);
    for text in [copy(&view), chapter(&view)] {
        assert_eq!(text.matches("scope=\"col\"").count(), 2, "{text}");
        assert!(!text.contains("scope=\"row\""));
    }
}

#[test]
fn a_label_with_a_line_of_its_own_stays_apart_from_the_caption() {
    let types = json!({"resourceTypes":[{"id":"figure","name":"Figure","captionPrefix":"Figure","numberingTemplate":"{n}",
        "captionStyle":{"labelLine":"own"}}]});
    let bee = picture("one", json!({"altText":"A bee","caption":"The first bee"}));
    let flow = chapter(&pages::view(&format!("{STORY}\n\n::resource{{id=\"one\"}}\n"), types, &[bee]));
    assert!(words(&flow).contains("Figure 1 The first bee"), "{}", words(&flow));
}

#[test]
fn kana_beside_a_character_are_read_in_the_page() {
    let view = pages::view("\u{5b50}:kunten[\u{66f0}]{okuri=\"\u{30cf}\u{30af}\"}\u{3001}\n", json!({}), &[]);
    has(&copy(&view), &["<span class=\"pt-who\">\u{30cf}\u{30af}</span>"]);
    has(&chapter(&view), &["<span class=\"pt-okuri\">\u{30cf}\u{30af}</span>"]);
}

#[test]
fn a_chapter_without_heading_has_the_title_of_its_own() {
    let own = pages::config(json!({}));
    let chapters = vec![
        Chapter::new("a.md", "File one", format!("---\ntitle: The hive\n---\n{STORY}\n")),
        Chapter::new("b.md", "", "# Honey\n\nIt is sweet.\n"),
    ];
    let view = pages::engine().compose(&Document::book("Bees", "en", chapters, own).unwrap()).unwrap();
    let all = files(&view, Format::Epub);
    has(&all["OEBPS/text/chapter-001.xhtml"], &["<title>The hive</title>"]);
    // The contents have only the headings.
    let nav = all["OEBPS/nav.xhtml"].split("epub:type=\"toc\"").nth(1).unwrap().split("</nav>").next().unwrap();
    assert!(nav.contains(">Honey</a>") && nav.matches("<li>").count() == 1, "{nav}");
}

#[test]
fn a_part_without_a_page_is_found_from_the_contents() {
    let own = json!({"parts":{"page":false}});
    let text = format!(":::toc\n\n:::part{{number=\"I\" title=\"Garden\"}}\n:::\n\n# Hive\n\n{STORY}\n");
    let flow = chapter(&pages::view(&text, own, &[]));
    assert!(flow.contains("pt-toc-link"), "{flow}");
    let row = flow.split("class=\"pt-toc-link\" href=\"").find(|s| words(s).contains("Garden")).unwrap();
    let id = row.split('"').next().unwrap().rsplit_once('#').unwrap().1;
    has(&flow, &[&format!("<h1 id=\"{id}\" class=\"pt-part-title\">")]);
}

#[test]
fn a_part_without_words_is_no_heading() {
    // With a page of its own and without it.
    for page in [true, false] {
        let text = format!(":::part{{number=\" \" title=\"\"}}\n:::\n\n# Hive\n\n{STORY}\n");
        let view = pages::view(&text, json!({"parts":{"page":page}}), &[]);
        let flow = chapter(&view);
        let heads: Vec<_> = flow.split("<h1").skip(1).map(|s| words(&format!("<h1{s}"))).collect();
        assert!(heads.len() == 1 && heads[0].starts_with("Hive"), "{flow}");
        let nav = files(&view, Format::Epub).remove("OEBPS/nav.xhtml").unwrap();
        assert!(!nav.contains("\"></a>"), "{nav}");
        assert!(!copy(&view).contains("></h1>"));
    }
}

#[test]
fn a_file_without_a_name_has_the_title_of_the_book() {
    for (locale, name) in [("es", "Abejas"), ("en", "Chapter 1")] {
        let chapters = vec![Chapter::new("a.md", "Chapter 1", STORY)];
        let book = Document::book("Abejas", locale, chapters, pages::config(json!({}))).unwrap();
        has(&chapter(&pages::engine().compose(&book).unwrap()), &[&format!("<title>{name}</title>")]);
    }
}

#[test]
fn a_number_is_read_from_left_to_right_in_arabic() {
    let text = "---\nlang: ar\n---\n:::exercise{type=arithmetic}\n\u{627}\u{62d}\u{633}\u{628}\n\n1. 864 + 216\n:::\n";
    let flow = chapter(&pages::view(text, json!({"locale":"ar"}), &[]));
    let read: String = flow.split("class=\"pt-cell\"").skip(1).map(|s| words(&format!("<a{s}"))).collect();
    let digits: String = read
        .chars()
        .filter_map(|c| {
            c.to_digit(10).or(match c {
                '\u{660}'..='\u{669}' => Some(c as u32 - 0x660),
                _ => None,
            })
        })
        .map(|n| n.to_string())
        .collect();
    assert!(digits.contains("864") && digits.contains("216"), "{digits} {read}");
}

#[test]
fn an_exercise_box_says_its_title_in_the_page_and_in_the_flow() {
    let text = "---\nlang: es\n---\n:::exercise{type=choice title=\"Colmena\"}\n\u{bf}Cu\u{e1}ntas?\n\n- [x] Una\n- [ ] Dos\n:::\n";
    let view = pages::view(text, json!({"locale":"es"}), &[]);
    let flow = chapter(&view);
    for html in [copy(&view).as_str(), flow.split("<script type").next().unwrap()] {
        assert_eq!(words(html).matches("Colmena").count(), 1, "{html}");
    }
}

#[test]
fn the_words_of_an_arabic_label_keep_their_order() {
    let text = "---\nlang: ar\n---\n:::exercise{type=choice}\n\u{645}\u{627}\n\n- [x] \u{646}\u{639}\u{645}\n:::\n";
    let view = pages::view(text, json!({"locale":"ar"}), &[]);
    let page: String = words(&copy(&view)).split_whitespace().collect();
    let flow: String = words(&chapter(&view)).split_whitespace().collect();
    has(&page, &["\u{645}\u{627}", "\u{646}\u{639}\u{645}"]);
    has(&flow, &["\u{645}\u{627}", "\u{646}\u{639}\u{645}"]);
}

#[test]
fn the_pinyin_over_a_blank_is_read_in_the_page() {
    let text = "---\nlang: zh\n---\n:::exercise{type=gaps}\n\u{770b}\u{62fc}\u{97f3}\n\n[[{\u{6625}\u{5929}|ch\u{16b}n ti\u{101}n}]]\n:::\n";
    let view = pages::view(text, json!({"locale":"zh"}), &[]);
    let page = copy(&view);
    has(&page, &["<span class=\"pt-who\">ch\u{16b}n ti\u{101}n</span>"]);
    assert!(!page.contains('\u{6625}'), "{page}");
}
