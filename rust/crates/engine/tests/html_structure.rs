//! What styles and scripts find in a page of HTML: the names that 1.x gives
//! to pages, blocks, lines, words, destinations and files.
#![cfg(feature = "pdf")]
use postext_engine::{
    CONFIG_VERSION, CancellationToken, Engine, ExportOptions, FontDescriptor, Format, OpenOptions, Snapshot,
    publication::{HtmlVersion, Publication},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const LAMP: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");
const DOT: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 8 8\"><path d=\"M0 0h8v8z\"/></svg>";
const FONT: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const ONE: &str = "# The port {#port}\n\nThe old light of the port, in [chapter two](#two), :ref{id=\"lamp\"} and \
    [the web](https://example.org).[^n]\n\n::resource{id=\"lamp\"}\n\n:::when{paper}\nOnly on paper.\n:::\n\n\
    :::when{screen}\nOnly on a screen.\n\n::resource{id=\"dot\"}\n:::\n\n```js\nconst boat = 1;\n```\n\n[^n]: A short note.\n";
const TWO: &str = "# Two {#two}\n\n- A place :anchor{#inside} here.\n- [It](#inside).\n";

fn views() -> [Snapshot; 2] {
    let config = json!({"conditions":{"axes":{"edition":{"values":["paper","screen"]}},
        "variants":{"paper":{"edition":"paper"},"screen":{"edition":"screen"}}}});
    let picture = |id: &str, kind: &str, file: &str| {
        json!({"id":id,"kind":kind,"typeId":"figure","altText":"A drawing",
        "file":file,"width":64,"height":64,"placement":{}})
    };
    let manifest = json!({"version":2,"id":"t","name":"T","locale":"en","configVersion":CONFIG_VERSION,"config":config,
        "chapters":[{"title":"One","file":"1.md"},{"title":"Two","file":"2.md"}],
        "resources":[picture("lamp","bitmap","art/a lamp.png"),picture("dot","svg","dot.svg")]})
    .to_string();
    let files: BTreeMap<String, Arc<[u8]>> = [
        ("1.md", ONE.as_bytes()),
        ("2.md", TWO.as_bytes()),
        ("art/a lamp.png", LAMP),
        ("dot.svg", DOT),
        ("preset.json", manifest.as_bytes()),
    ]
    .into_iter()
    .map(|(name, bytes)| (name.to_owned(), bytes.into()))
    .collect();
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let mut engine = Engine::new();
    let mut face = FontDescriptor::new("EB Garamond");
    face.redistributable = true;
    engine.register_font(face, FONT).unwrap();
    ["paper", "screen"].map(|name| engine.compose(&doc.with_variant(name).unwrap()).unwrap())
}
fn publish(views: &[Snapshot; 2]) -> Publication {
    let [a, b] = views;
    let all = [("paper", "On \"paper\"", a), ("screen", "Reader's screen", b)].map(|(name, label, view)| HtmlVersion {
        name,
        label,
        view,
    });
    let (options, cancel) = (ExportOptions::default(), CancellationToken::new());
    HtmlVersion::publish(&all, None, Format::Html, &options, &cancel, |_| {}).unwrap()
}
fn text(page: &Publication) -> String {
    String::from_utf8(page.bytes.clone()).unwrap()
}
/// The values of an attribute, outside of the drawings.
fn values<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!(" {name}=\"");
    let parts = html.split("<svg").enumerate();
    let own = parts.map(|(i, s)| if i == 0 { s } else { s.split_once("</svg>").unwrap().1 });
    own.flat_map(|s| s.split(&open).skip(1).map(|v| v.split('"').next().unwrap()).collect::<Vec<_>>()).collect()
}

#[test]
fn the_parts_of_a_page_have_the_names_of_1x() {
    let html = text(&views()[0].export(Format::Html).unwrap());
    let body = html.split_once("<body>").unwrap().1;
    assert!(body.starts_with("<main class=\"postext-book\"><details>"), "{}", &body[..200]);
    assert_eq!(body.matches("<div class=\"pt-doc\" lang=\"en\" data-mode=\"single\">").count(), 2);
    let pages = body.matches("<div class=\"pt-page sheet\" id=\"pt-p-").count();
    assert_eq!(pages, body.matches("data-page-label=").count());
    // The numbers of the pages start again in each chapter.
    let numbers = values(body, "data-page");
    assert_eq!(numbers.iter().filter(|n| **n == "0").count(), 2, "{numbers:?}");

    let blocks = values(body, "data-block-id");
    for name in ["block-0", "block-1", "float-lamp", "fn-n", "block-3"] {
        assert!(blocks.contains(&name), "no {name} in {blocks:?}");
    }
    // The frame of a listing has the name of the block, and its text one inside.
    let framed = blocks.iter().find_map(|name| name.strip_suffix("-c0")).unwrap();
    assert!(blocks.contains(&framed) && values(body, "data-block").contains(&&*format!("{framed}-c0")));
    assert!(body.contains("class=\"line pt-bullet"));

    let ids = values(body, "id");
    let unique: BTreeSet<_> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len());
    for id in ["pt-a-port", "pt-a-two", "pt-a-inside", "pt-res-lamp", "pt-fn-n", "page-1"] {
        assert!(ids.contains(&id), "no {id} in {ids:?}");
    }
    let links = values(body, "href");
    for link in ["#pt-a-two", "#pt-a-inside", "#pt-res-lamp", "#pt-fn-n", "https://example.org"] {
        assert!(links.contains(&link), "no {link} in {links:?}");
    }
    assert!(links.iter().filter_map(|l| l.strip_prefix('#')).all(|id| ids.contains(&id)), "{links:?}");
    assert!(body.contains("href=\"https://example.org\" rel=\"noopener noreferrer\""));
}

#[test]
fn a_word_has_an_element_at_its_place_and_the_face_of_its_ink() {
    let html = text(&views()[0].export(Format::Html).unwrap());
    let line = html.split_once("data-block=\"block-1\"").unwrap().1;
    // The letters lie over their ink, and not at the top of the line.
    let tall = line.split_once("line-height:").unwrap().1.split_once("em;").unwrap().0;
    assert!((1. ..3.).contains(&tall.parse::<f64>().unwrap()), "{tall}");
    let line = &line[line.find('>').unwrap()..line.find("\n").unwrap()];
    assert!(line.starts_with("><span style=\"left:"), "{line}");
    let words: Vec<_> = line.split("<span style=\"left:").skip(1).take(4).collect();
    let place = |s: &str| s.split('%').next().unwrap().parse::<f64>().unwrap();
    let read = |s: &str| s.split_once('>').unwrap().1.split_once("</span>").unwrap().0.to_owned();
    assert_eq!(words.iter().map(|w| read(w)).collect::<Vec<_>>(), ["The", "old", "light", "of"]);
    assert!(words.windows(2).all(|w| place(w[0]) < place(w[1])));
    // The spaces are between them, so that the text is copied as it reads.
    assert!(words[..3].iter().all(|w| w.ends_with("</span> ")), "{words:?}");

    let face = "@font-face{font-family:\"EB Garamond\";font-weight:400;font-style:normal;font-display:block;src:url(\"";
    assert_eq!(html.matches(face).count(), 1);
    assert!(html.contains(".copy .pt-f0{font-family:\"EB Garamond\";font-weight:400;font-style:normal}"));
    // Only the letters of the book.
    let data = html.split_once(face).unwrap().1.split('"').next().unwrap();
    assert!(data.starts_with("data:font/ttf;base64,") && data.len() * 3 / 4 < FONT.len() / 8, "{}", data.len());
    let options = ExportOptions { embed_fonts: false, ..ExportOptions::default() };
    let bare = views()[0].export_with(Format::Html, &options, &CancellationToken::new(), |_| {}).unwrap();
    assert!(!text(&bare).contains("@font-face"));
}

#[test]
fn a_picture_is_an_element_and_not_in_the_drawing() {
    let html = text(&views()[1].export(Format::Html).unwrap());
    for (id, mime) in [("lamp", "png"), ("dot", "svg+xml")] {
        let figure = html.split_once(&format!("id=\"pt-res-{id}\"")).unwrap().1;
        assert!(figure.starts_with(&format!("><img src=\"data:image/{mime};base64,")), "{}", &figure[..80]);
        assert!(
            figure[..figure.find("</figure>").unwrap()].contains("alt=\"A drawing\" style=\"position:absolute;left:")
        );
        assert_eq!(html.matches(&format!("data:image/{mime};")).count(), 1);
    }
    assert!(!html.contains("<image"));
}

#[test]
fn versions_share_their_files_under_the_names_of_the_project() {
    let mut page = publish(&views());
    let html = text(&page);
    assert!(html.contains("role=\"group\" aria-labelledby=\"pt-version-label\" hidden>"));
    assert!(html.contains("<option value=\"paper\" selected>On &quot;paper&quot;</option>"));
    assert!(html.contains("<option value=\"screen\">Reader's screen</option>"));
    let (first, other) = html.split_once("</main><template data-pt-version=\"screen\">").unwrap();
    assert!(first.contains("#pt-asset-0\"") && !first.contains("\"pt-asset:"));
    // The second picture is not in the first version.
    assert!(other.contains("=\"pt-asset:0\"") && other.contains("=\"pt-asset:1\""));
    let data = |html: &str| -> Value {
        let data = html.split_once("id=\"pt-versions-data\">").unwrap().1;
        serde_json::from_str(&data[..data.find("</script>").unwrap()]).unwrap()
    };
    let assets = data(&html)["assets"].clone();
    assert_eq!(assets.as_object().unwrap().len(), 1);
    assert!(assets["1"].as_str().unwrap().starts_with("data:image/svg+xml;"));
    // The template has the inside of the main element.
    assert!(other.starts_with("<details>") && other.contains("</div></template>"));
    assert_eq!(html.matches("@font-face{").count(), 1);

    page.detach("assets").unwrap();
    let html = text(&page);
    let names: Vec<_> = page.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["assets/fonts/EB_Garamond-400.ttf", "assets/art_a_lamp.png", "assets/dot.svg"]);
    assert_eq!(html.matches("<img src=\"assets/art_a_lamp.png\"").count(), 2);
    assert_eq!(html.matches("<img src=\"assets/dot.svg\"").count(), 1);
    assert!(html.contains("src:url(\"assets/fonts/EB_Garamond-400.ttf\")"));
    let marked = html.split("<script").next().unwrap();
    assert!(!marked.contains("pt-asset") && data(&html)["assets"] == json!({}));
}

/// The HTML of one chapter with some settings.
fn page(source: &str, config: Value) -> String {
    let manifest = json!({"version":2,"id":"t","name":"T","locale":"en","configVersion":CONFIG_VERSION,"config":config,
        "chapters":[{"title":"One","file":"1.md"}]})
    .to_string();
    let files: BTreeMap<String, Arc<[u8]>> =
        [("1.md", source), ("preset.json", &manifest)].map(|(n, t)| (n.to_owned(), t.as_bytes().into())).into();
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let mut engine = Engine::new();
    engine.register_font(FontDescriptor::new("EB Garamond"), FONT).unwrap();
    text(&engine.compose(&doc).unwrap().export(Format::Html).unwrap())
}

#[test]
fn what_a_cut_leaves_of_a_box_or_a_table_is_another_block() {
    let rows: String = (0..90).map(|i| format!("| row {i} | {i} |\n")).collect();
    let text = format!(
        ":::callout{{type=\"note\"}}\nOne.\n\n:::callout{{type=\"tip\"}}\nTwo.\n:::\n\nThree.\n:::\n\nAfter.\n\n\
         | a | b |\n|---|---|\n{rows}\nThe end.\n"
    );
    let html = page(&text, json!({}));
    let blocks = values(&html, "data-block-id");
    // The things of a box in a box count with those of the outer one.
    let start = ["block-0", "block-0-c0", "block-0-c1", "block-0-c2", "block-0-c3", "block-1", "block-2", "block-3"];
    assert_eq!(blocks[..start.len()], start, "{blocks:?}");
    let last = format!("block-{}", blocks.iter().filter(|b| !b.contains("-c")).count() - 1);
    assert!(blocks.last() == Some(&&*last) && blocks.iter().all(|b| !b.contains("cont")), "{blocks:?}");
}

#[test]
fn notes_after_the_chapter_are_blocks_in_the_order_of_their_calls() {
    let text = "First[^z] then[^a].\n\n[^a]: Note a.\n[^z]: Note z.\n\nThe end.\n";
    let config = json!({"footnotes":{"placement":"chapterEnd"}});
    let html = page(text, config);
    let name = |id: &str| {
        let tag = html.split(&format!("id=\"{id}\"")).next().unwrap().rsplit('<').next().unwrap();
        tag.split("data-block-id=\"").nth(1).unwrap().split('"').next().unwrap()
    };
    assert_eq!([name("pt-fn-z"), name("pt-fn-a")], ["block-2", "block-3"]);
    assert!(values(&page(text, json!({})), "data-block-id").contains(&"fn-z"));
}

#[test]
fn the_lines_of_a_contents_list_name_their_block() {
    let html = page("# One\n\n:::toc\n:::\n", json!({}));
    let entry = html.split_once("id=\"pt-a-toc\"").unwrap().1;
    let entry = &entry[..entry.find("</p>").unwrap()];
    assert!(entry.contains("pt-line") && entry.contains("data-block=\"block-1\""), "{entry}");
}

#[test]
fn a_vertical_line_is_as_high_as_its_box() {
    let html = page("Text on a line.", json!({"layout":{"writingMode":"vertical-rl"}}));
    let line = html.split_once("data-block=\"block-0\"").unwrap().1.split('>').next().unwrap();
    assert!(line.contains("writing-mode:vertical-rl;"), "{line}");
    let number =
        |key: &str, end: &str| -> f64 { line.split_once(key).unwrap().1.split_once(end).unwrap().0.parse().unwrap() };
    let (wide, size) = (number(";width:", "%"), number("font-size:", "cqw"));
    assert!((number("line-height:", "em") - wide / size).abs() < 0.01, "{line}");
}
