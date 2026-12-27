//! What the package and the navigation of an EPUB say, a cause of the
//! comparison with 1.x in each test.
#![cfg(feature = "publication")]
#[path = "common/pages.rs"]
mod pages;

use pages::STORY;
use postext_compress::unzip;
use postext_engine::{Chapter, Engine, Format, OpenOptions, Snapshot};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

const PNG: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");

fn compose(engine: &mut Engine, markdown: &str, config: Value, own: Value) -> Snapshot {
    let mut manifest = json!({"name":"Hive","version":1,"id":"hive","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"en","markdown":"one.md","config":pages::config(config),"resources":[
            {"id":"bee","typeId":"figure","kind":"svg","createdAt":0,"updatedAt":0,"altText":"A bee","caption":"One bee",
             "svg":{"fileId":"bee.svg","width":40,"height":20}}]});
    for (key, value) in own.as_object().unwrap() {
        manifest[key] = value.clone();
    }
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><path d="M0 0h40v20z"/></svg>"#;
    let files = [("bee.svg".to_string(), Arc::from(svg.as_bytes())), ("cover.png".to_string(), Arc::from(PNG))];
    let doc =
        OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", markdown)], files.into()).unwrap();
    engine.compose(&doc).unwrap()
}
fn files(view: &Snapshot, format: Format) -> BTreeMap<String, String> {
    let bytes = view.export(format).unwrap().bytes;
    let text = |data: Vec<u8>| String::from_utf8_lossy(&data).into_owned();
    unzip(&bytes, 0).unwrap().into_iter().map(|m| (text(m.name), text(m.data))).collect()
}
fn both(view: &Snapshot) -> [BTreeMap<String, String>; 2] {
    [files(view, Format::Epub), files(view, Format::EpubFixed)]
}
/// The part of the navigation of one kind.
fn nav<'a>(files: &'a BTreeMap<String, String>, kind: &str) -> &'a str {
    let all = &files["OEBPS/nav.xhtml"];
    let start = all.find(&format!("<nav epub:type=\"{kind}\"")).unwrap_or_else(|| panic!("{kind} {all}"));
    all[start..].split("</nav>").next().unwrap()
}
fn has(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "{part}\n{text}");
    }
}

#[test]
fn the_cover_is_a_page_and_a_landmark() {
    let view = compose(&mut pages::engine(), "# Hive\n\nText.\n", json!({}), json!({"thumbnail":"cover.png"}));
    for (files, page) in both(&view).iter().zip(["text/cover.xhtml", "pages/cover.xhtml"]) {
        has(&files[&format!("OEBPS/{page}")], &["epub:type=\"cover\"", "role=\"doc-cover\"", "alt=\"Hive\""]);
        has(nav(files, "landmarks"), &["epub:type=\"cover\"", page, "epub:type=\"bodymatter\""]);
        let opf = &files["OEBPS/content.opf"];
        let first = opf.split("<itemref").nth(1).unwrap();
        assert!(first.contains("idref=\"cover"), "{first}");
    }
}

#[test]
fn the_navigation_speaks_the_language_of_the_book() {
    for (locale, names) in [("es", ["Índice", "Páginas"]), ("de", ["Inhalt", "Seiten"]), ("ja", ["目次", "ページ"])]
    {
        let view = compose(&mut pages::engine(), "# Hive\n\nText.\n", json!({}), json!({"locale":locale}));
        for files in both(&view) {
            has(&files["OEBPS/nav.xhtml"], &names);
        }
    }
}

#[test]
fn the_old_navigation_lists_the_pages_too() {
    let view = compose(
        &mut pages::engine(),
        &format!("# Hive\n\n{}", format!("{STORY}\n\n").repeat(12)),
        json!({}),
        json!({}),
    );
    let pages = view.page_count();
    assert!(pages > 1);
    for files in both(&view) {
        assert_eq!(files["OEBPS/toc.ncx"].matches("<pageTarget ").count(), pages);
        assert_eq!(nav(&files, "page-list").matches("<li>").count(), pages);
    }
}

#[test]
fn the_list_of_figures_has_only_its_figures() {
    let text = format!(":::toc{{of=\"figure\"}}\n\n# Hive\n\n{STORY}\n\n::resource{{id=\"bee\"}}\n");
    let view = compose(&mut pages::engine(), &text, json!({}), json!({}));
    for files in both(&view) {
        let list = nav(&files, "loi");
        assert_eq!(list.matches("<li>").count(), 1, "{list}");
        has(list, &["One bee"]);
    }
}

#[test]
fn an_article_names_its_authors() {
    let text = "---\narticle:\n  title: On bees\n  authors:\n    - name: {given: Ada, family: Lovelace}\n    - name: Curie, Marie\n---\n# Bees\n\nText.\n";
    let view = compose(&mut pages::engine(), text, json!({}), json!({"description":"A sample for the shelf"}));
    for files in both(&view) {
        let opf = &files["OEBPS/content.opf"];
        has(opf, &[">Ada Lovelace</dc:creator>", ">Marie Curie</dc:creator>"]);
        // What a shelf says of the project is not in the book.
        assert!(!opf.contains("A sample for the shelf"), "{opf}");
    }
}

#[test]
fn the_right_to_mine_the_text_is_reserved() {
    let text = "---\ntdm:\n  reservation: 1\n  policy: https://example.org/tdm\n---\n# Bees\n\nText.\n";
    for files in both(&compose(&mut pages::engine(), text, json!({}), json!({}))) {
        has(
            &files["OEBPS/content.opf"],
            &["prefix=\"tdm: http://www.w3.org/ns/tdmrep#\"", "tdm:reservation", "https://example.org/tdm"],
        );
    }
    let files = files(&compose(&mut pages::engine(), "# Bees\n", json!({}), json!({})), Format::Epub);
    assert!(!files["OEBPS/content.opf"].contains("tdm:"));
}

#[test]
fn a_page_shows_the_finished_sheet() {
    let bleed = json!({"page":{"width":pages::px(600.),"height":pages::px(460.),"dpi":96,"cutLines":{"enabled":true,
        "bleed":pages::px(20.),"markLength":pages::px(10.),"markOffset":pages::px(4.)},
        "margins":{"top":pages::px(60.),"bottom":pages::px(60.),"left":pages::px(60.),"right":pages::px(60.)}}});
    let view = compose(&mut pages::engine(), "# Bees\n\nText.\n", bleed, json!({}));
    let page = &files(&view, Format::EpubFixed)["OEBPS/pages/page-0001.xhtml"];
    has(page, &["content=\"width=600, height=460\""]);
}

#[test]
fn a_heading_after_a_part_starts_the_text() {
    let text = format!("# Contents\n\n:::toc\n:::\n\n:::part{{title=\"Garden\"}}\n\n# Hive\n\n{STORY}\n:::\n");
    let view = compose(&mut pages::engine(), &text, json!({}), json!({}));
    for files in both(&view) {
        let marks = nav(&files, "landmarks");
        let body = marks.split("epub:type=\"bodymatter\"").nth(1).unwrap_or_else(|| panic!("{marks}"));
        let toc = marks.split("epub:type=\"toc\"").nth(1).unwrap();
        let href = |s: &str| s.split("href=\"").nth(1).map(|s| s.split('"').next().unwrap().to_owned());
        assert_ne!(href(body), href(toc), "{marks}");
    }
}

#[test]
fn the_outline_of_printed_pages_has_headings_and_parts_only() {
    // A plate set as a heading is left out, and so is a chapter without a heading.
    let own = json!({"headingStyles":[{"id":"plate","runningChapter":false,"toc":false}]});
    let text = "# Lamp {style=\"plate\"}\n\n# Bees\n\nText.\n";
    let manifest = json!({"name":"Hive","version":2,"id":"hive","configVersion":postext_engine::CONFIG_VERSION,"locale":"en",
        "chapters":[{"file":"a.md","title":"Imprint"},{"file":"b.md","title":""}],"config":pages::config(own),"resources":[]});
    let chapters = vec![Chapter::new("a.md", "Imprint", "Printed in Spain."), Chapter::new("b.md", "", text)];
    let doc = OpenOptions::default().from_parts(manifest, chapters, Default::default()).unwrap();
    let view = pages::engine().compose(&doc).unwrap();
    let files = files(&view, Format::EpubFixed);
    let toc = nav(&files, "toc");
    assert!(toc.contains("Bees") && !toc.contains("Imprint") && !toc.contains("Lamp"), "{toc}");
    assert_eq!(toc.matches("<li").count(), 1, "{toc}");
}

#[test]
fn the_films_of_a_book_stay_apart_and_are_no_pages() {
    let film = |id: &str, file: &str| {
        json!({"id":id,"typeId":"video","kind":"video","altText":"A bee","createdAt":0,"updatedAt":0,
            "video":{"source":"file","fileId":file,"mimeType":"video/mp4","width":160,"height":90}})
    };
    let manifest = json!({"name":"Hive","version":1,"id":"hive","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"en","markdown":"one.md","config":pages::config(json!({})),
        "resources":[film("one", "a b.mp4"), film("two", "a-b.mp4")]});
    let text = "# Hive\n\n::resource{id=\"one\"}\n\n::resource{id=\"two\"}\n";
    let bytes = |n: u8| Arc::from([0, 0, 0, 12, b'f', b't', b'y', b'p', b'm', b'p', b'4', n]);
    let media = [("a b.mp4".to_string(), bytes(1)), ("a-b.mp4".to_string(), bytes(2))];
    let doc =
        OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", text)], media.into()).unwrap();
    let view = pages::engine().compose(&doc).unwrap();
    for files in both(&view) {
        let films: Vec<_> = files.iter().filter(|(name, _)| name.starts_with("OEBPS/media/")).collect();
        assert!(films.len() == 2 && films[0].1 != films[1].1, "{films:?}");
        assert_eq!(files["OEBPS/content.opf"].matches("media-type=\"video/mp4\"").count(), 2);
        let pages: String = files.iter().filter(|(n, _)| n.ends_with(".xhtml")).map(|(_, s)| s.as_str()).collect();
        assert_eq!(pages.matches("<video src=\"../media/").count(), 2);
        assert!(!pages.contains("<a href=\"../media/"), "{pages}");
    }
}
