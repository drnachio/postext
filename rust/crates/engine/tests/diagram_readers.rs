//! Diagrams in the outputs that are read on a screen: links over their
//! nodes, the steps of a sequence and the faces of their words.
#![cfg(all(feature = "raster", feature = "pdf", feature = "course"))]
#[path = "common/pages.rs"]
mod pages;
#[path = "common/words.rs"]
mod words;

use postext_compress::unzip;
use postext_engine::{
    CancellationToken, Chapter, Document, ExportOptions, Format, Snapshot, publication::course::CourseLayout,
    vdt::Object,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const GRAPH: &str = r#"# Start {#start}

```mermaid {#fig:flow}
flowchart LR
  A[Editor & co] --> B[Reader] --> C[Press] --> D[Shop]
  click A href "https://example.org/a?x=1&y=2" "Read \"more\"" _blank
  click B "\#start" "Back"
  click C href "guide.html"
  click D "\#nowhere"
```
"#;
const SEQUENCE: &str = "```mermaid {#fig:seq}
sequenceDiagram
  Ana->>Ben: Hello
  Ben->>Ana: Good morning
  Note over Ana: Thinks
```
";

fn book(text: &str, own: Value) -> Snapshot {
    pages::view(&text.replace("\\#", "#"), own, &[])
}

fn html(view: &Snapshot, format: Format) -> String {
    String::from_utf8(view.export(format).unwrap().bytes).unwrap()
}

fn members(bytes: &[u8]) -> BTreeMap<String, String> {
    let list = unzip(bytes, 0).unwrap();
    list.into_iter()
        .map(|m| (String::from_utf8(m.name).unwrap(), String::from_utf8_lossy(&m.data).into_owned()))
        .collect()
}

fn course(view: &Snapshot, layout: CourseLayout) -> BTreeMap<String, String> {
    let mut options = ExportOptions::default();
    options.course.layout = layout;
    members(&view.export_with(Format::Scorm, &options, &CancellationToken::new(), |_| {}).unwrap().bytes)
}

/// The links over the nodes, as their names and their other attributes.
fn links(text: &str) -> Vec<BTreeMap<String, String>> {
    let tags = text.split("<a class=\"pt-diagram-link\"").skip(1);
    tags.map(|rest| {
        let tag = format!("<a{}></a>", rest.split_once("></a>").unwrap().0);
        let tree = roxmltree::Document::parse(&tag).unwrap();
        tree.root_element().attributes().map(|a| (a.name().to_owned(), a.value().to_owned())).collect()
    })
    .collect()
}

/// Left, top, width and height in hundredths.
fn area(link: &BTreeMap<String, String>) -> [f64; 4] {
    let style = &link["style"];
    ["left", "top", "width", "height"].map(|name| {
        let value = style.split_once(&format!(";{name}:")).unwrap().1;
        value.split_once('%').unwrap().0.parse().unwrap()
    })
}

fn names(all: &[BTreeMap<String, String>]) -> Vec<(&str, &str)> {
    all.iter().map(|a| (&*a["aria-label"], &*a["href"])).collect()
}

#[test]
fn nodes_have_links_on_a_page_of_html() {
    let view = book(GRAPH, json!({}));
    let text = html(&view, Format::Html);
    let all = links(&text);
    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!((&*all[0]["aria-label"], &*all[0]["href"]), ("Editor & co", "https://example.org/a?x=1&y=2"));
    assert_eq!((&*all[0]["target"], &*all[0]["rel"]), ("_blank", "noopener noreferrer"));
    assert!(all[0].contains_key("title"));
    assert_eq!((&*all[1]["aria-label"], &*all[1]["title"]), ("Reader", "Back"));
    assert!(!all[1].contains_key("target") && !all[1].contains_key("rel"));
    let target = all[1]["href"].strip_prefix('#').unwrap();
    assert!(text.contains(&format!(" id=\"{target}\"><span class=\"line pt-line")), "{target}");
    assert_eq!(all[2]["href"], "guide.html");

    // The link lies over its node.
    let page = view.page(0).unwrap();
    let (map, image) = page
        .fragments
        .iter()
        .find_map(|f| match f.object.as_deref() {
            Some(Object::Image(i)) => Some((f.transform, i)),
            _ => None,
        })
        .unwrap();
    let (node, r) = (image.diagram.as_ref().unwrap().nodes[1].area, map.bounds(image.bounds));
    let [x, y, w, h] = area(&all[1]);
    let near = |a: f64, b: f64| assert!((a - b).abs() < 0.01, "{a} {b}");
    near(x, (r.x + node.x * r.width) / 6.);
    near(y, (r.y + node.y * r.height) / 4.6);
    near(w, node.width * r.width / 6.);
    near(h, node.height * r.height / 4.6);
}

#[test]
fn nodes_have_links_in_text_that_flows() {
    let text = html(&book(GRAPH, json!({})), Format::HtmlReflowable);
    let all = links(&text);
    assert_eq!(names(&all).len(), 3);
    assert_eq!(all[0]["target"], "_blank");
    assert!(all.iter().all(|a| area(a).iter().all(|v| (0. ..=100.).contains(v))));
    assert!(text.contains(r#"<span class="pt-diagram"><img "#) && text.contains(".pt-diagram{position:relative"));
}

#[test]
fn epubs_and_courses_have_links_and_no_steps() {
    let view = book(&format!("{GRAPH}\n{SEQUENCE}"), json!({"diagrams": {"stepReveal": true}}));
    let books = [
        members(&view.export(Format::Epub).unwrap().bytes),
        members(&view.export(Format::EpubFixed).unwrap().bytes),
        course(&view, CourseLayout::Fixed),
        course(&view, CourseLayout::Reflowable),
    ];
    for files in books {
        let mut all = vec![];
        for (name, text) in files.iter().filter(|(n, _)| n.ends_with(".xhtml")) {
            let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
            roxmltree::Document::parse_with_options(text, options).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(!text.contains("pt-dgs") && !text.contains("data-pt-step"), "{name}");
            all.extend(links(text));
        }
        // An address beside the page has no file in the package.
        assert_eq!(all.len(), 2, "{all:?}");
        assert!(all.iter().all(|a| !a.contains_key("target")));
        let (file, id) = all[1]["href"].split_once('#').unwrap();
        let target = files.iter().find(|(n, _)| n.ends_with(file)).unwrap().1;
        assert!(target.contains(&format!("id=\"{id}\"")));
        let css = files.iter().find(|(n, _)| n.ends_with("book.css")).unwrap().1;
        assert!(!css.contains("pt-dgs"));
    }
}

#[test]
fn a_sequence_is_shown_step_by_step_in_html_only() {
    let on = json!({"diagrams": {"stepReveal": true}});
    let view = book(SEQUENCE, on.clone());
    for format in [Format::Html, Format::HtmlReflowable] {
        let text = html(&view, format);
        assert_eq!(text.matches("<input type=\"radio\"").count(), 3, "{format:?}");
        assert_eq!(text.matches("checked=\"checked\"").count(), 1);
        assert!(text.contains(r#"role="group" aria-label="Steps of the diagram""#));
        assert!(text.contains(r#"aria-label="Step 3 of 3" checked="checked""#));
        assert_eq!(text.matches("<label class=\"pt-dgs-b\"").count(), 4);
        // Each button is for a step of the same diagram.
        for rest in text.split(" for=\"").skip(1) {
            let id = rest.split_once('"').unwrap().0;
            assert_eq!(text.matches(&format!("id=\"{id}\"")).count(), 1, "{id}");
        }
        // The drawing is there once, in groups, with outlines for its words.
        let body = text.split_once("<body>").unwrap().1;
        for n in 1..=3 {
            assert_eq!(body.matches(&format!("data-pt-step=\"{n}\"")).count(), 1);
        }
        assert!(!body.contains("<text") && !body.contains("<image") && !body.contains("<img"));
        assert!(text.contains(".pt-dgs-r1:checked~.pt-dgs-d [data-pt-step=\"2\"]{visibility:hidden}"));
        assert!(text.contains("@media print{.pt-dgs-bar{display:none}.pt-dgs-d [data-pt-step]{visibility:visible"));
    }
    // The fence decides before the book.
    let own = |text: &str, value: Value| html(&book(text, value), Format::Html).contains("<input type=\"radio\"");
    assert!(!own(&SEQUENCE.replace("{#fig:seq}", "{#fig:seq reveal=none}"), on));
    assert!(own(&SEQUENCE.replace("{#fig:seq}", "{#fig:seq reveal=steps}"), json!({})));
    assert!(!own(SEQUENCE, json!({})));
}

#[test]
fn steps_speak_the_language_of_the_book() {
    let text = SEQUENCE.replace("{#fig:seq}", "{#fig:seq reveal=steps}");
    let document = Document::book("Libro", "es", vec![Chapter::new("a.md", "", &*text)], pages::config(json!({})));
    let view = pages::engine().compose(&document.unwrap()).unwrap();
    let text = html(&view, Format::Html);
    assert!(text.contains("Pasos del diagrama") && text.contains("Paso 1 de 3") && text.contains("Paso siguiente"));
}

#[test]
fn a_drawing_through_the_page_is_whole_where_nothing_covers_it() {
    let view = book(SEQUENCE, json!({"diagrams": {"stepReveal": true}}));
    let svg = String::from_utf8(view.export(Format::Svg).unwrap().bytes).unwrap();
    assert!(svg.contains("<image ") && !svg.contains("pt-dgs"));
}

#[test]
fn the_words_of_a_diagram_are_in_the_faces_of_the_book() {
    let view = book(GRAPH, json!({}));
    // As text of the page in the PDF, with the face of the book.
    let pdf = view.export(Format::Pdf).unwrap();
    assert!(pdf.diagnostics.iter().all(|d| d.code != "pdfOutlinedSvgText"), "{:?}", pdf.diagnostics);
    let epub = members(&view.export(Format::Epub).unwrap().bytes);
    let drawing = epub.iter().find(|(n, _)| n.ends_with(".svg")).unwrap().1;
    assert!(!drawing.contains("<text") && drawing.contains("<path"));
    // Another face of the book gives another drawing in every output.
    let own = "%%{init: {\"themeVariables\": {\"fontFamily\": \"Open Sans\"}}}%%\nflowchart LR";
    let other = book(&GRAPH.replace("flowchart LR", own), json!({"diagrams": {"theme": "mermaid-default"}}));
    let usual = book(GRAPH, json!({"diagrams": {"theme": "mermaid-default"}}));
    for format in [Format::Png, Format::Epub, Format::EpubFixed, Format::Html, Format::Pdf] {
        let [a, b] = [&usual, &other].map(|view| view.export(format).unwrap().bytes);
        assert!(a != b, "{format:?}");
    }
}

/// A diagram of the catalog with its own place in the page.
fn placed(placement: Value, source: &str) -> Snapshot {
    let own = json!({"id":"fig:cat","typeId":"figure","kind":"diagram","createdAt":0,"updatedAt":0,
        "placement":placement,"diagram":{"source":source,"format":"mermaid"}});
    pages::view("# Start\n\n::resource{id=\"fig:cat\"}\n", json!({"diagrams":{"stepReveal":true}}), &[own])
}

#[test]
fn a_place_can_be_written_as_in_an_address() {
    let text = "# Mi capítulo {#mi-capítulo}\n\nSee [there](#mi-cap%C3%ADtulo).\n\n```mermaid {#fig:a}\nflowchart LR\n  \
        A[One] --> B[Two] --> C[Three] --> D[Four]\n  click A \"#mi-cap%C3%ADtulo\"\n  click B \"#mi-cap%C3\"\n  \
        click C \"#%zz%\"\n  click D \"https://example.org/?q=a b\"\n```\n";
    let view = pages::view(text, json!({}), &[]);
    for format in [Format::Html, Format::HtmlReflowable] {
        let text = html(&view, format);
        let all = links(&text);
        assert_eq!(names(&all)[1], ("Four", "https://example.org/?q=a%20b"));
        assert_eq!((all.len(), &*all[0]["aria-label"]), (2, "One"));
        let target = &all[0]["href"];
        // An address has the letters of the place in codes.
        let place = if format == Format::Html { "pt-a-mi-capítulo" } else { &target[1..] };
        assert!(text.contains(&format!(" id=\"{place}\"")), "{target}");
        assert_eq!(format == Format::Html, target == "#pt-a-mi-cap%C3%ADtulo");
        let text = words::joined(&text);
        assert!(text.contains(&format!("<a href=\"{target}\" class=\"pt-ref\">there")));
    }
}

#[test]
fn links_follow_a_drawing_that_is_turned_or_cut() {
    let graph = "flowchart LR\n  A[One] --> B[Two] --> C[Three]\n  click A \"https://example.org/1\"\n  \
        click B \"https://example.org/2\"";
    let sequence = "sequenceDiagram\n  A->>B: One\n  B->>A: Two";
    let turned = placed(json!({"rotate":"cw","size":"page"}), graph);
    let all = links(&html(&turned, Format::Html));
    let [a, b] = [area(&all[0]), area(&all[1])];
    assert!((a[0] - b[0]).abs() < 1. && b[1] > a[1] + a[3], "{a:?} {b:?}");
    let text = html(&placed(json!({"rotate":"cw","size":"page"}), sequence), Format::Html);
    assert!(text.contains(";transform:matrix(0,1,-1,0,0,0)") && text.contains("pt-dgs-r2"));

    // The page shows the middle of the drawing, and the first node is out.
    let cut = placed(json!({"plate":"bleed","size":"page"}), graph);
    let image = |view: &Snapshot| view.pages().any(|p| p.images().any(|i| i.crop.is_some()));
    assert!(image(&cut));
    for format in [Format::Html, Format::HtmlReflowable] {
        let all = links(&html(&cut, format));
        assert_eq!(names(&all), [("Two", "https://example.org/2")]);
        let [x, y, w, h] = area(&all[0]);
        assert!(x >= 0. && y >= 0. && x + w <= 100.01 && y + h <= 100.01);
        assert!(x < 50. && x + w > 50., "{x} {w}");
    }
    let whole = html(&placed(json!({"plate":"bleed","size":"page"}), sequence), Format::Html);
    assert!(!whole.contains("<input type=\"radio\"") && whole.contains("<image "));
}

#[test]
fn words_that_no_face_can_draw_are_text() {
    let graph = "```mermaid\nflowchart LR\n  A[Reader] --> B[漢字 & ☃]\n```\n";
    let sequence = "```mermaid\nsequenceDiagram\n  Ana->>Ben: Hello\n  Ben->>Ana: 漢字\n```\n";
    let steps = json!({"diagrams":{"stepReveal":true}});
    let plain = |s: &str| s.replace("&amp;", "&");
    let words = |s: &str| {
        let list = s.split("<text ").skip(1).map(|t| t.split_once('>').unwrap().1.split_once("</text>").unwrap().0);
        list.map(plain).collect::<Vec<_>>()
    };
    // The drawing of a page or of a chapter, wherever it is.
    let drawings = |text: &str| {
        let mut all = text.to_owned();
        for part in text.split("data:image/svg+xml;base64,").skip(1) {
            let data = part.split('"').next().unwrap();
            all += std::str::from_utf8(&decoded(data)).unwrap();
        }
        all
    };
    let view = book(graph, json!({}));
    for format in [Format::Html, Format::HtmlReflowable] {
        let all = drawings(&html(&view, format));
        assert_eq!(words(&all), ["漢字 & ☃"], "{format:?}");
        assert!(all.contains("font-family=\"'EB Garamond'\""));
    }
    for format in [Format::Epub, Format::EpubFixed] {
        let all = members(&view.export(format).unwrap().bytes);
        let found: Vec<_> = all.iter().filter(|(name, _)| name.ends_with(".svg")).flat_map(|(_, s)| words(s)).collect();
        assert_eq!(found, ["漢字 & ☃"], "{format:?}");
    }
    // The steps of a sequence stay in their groups.
    for format in [Format::Html, Format::HtmlReflowable] {
        let all = html(&book(sequence, steps.clone()), format);
        assert_eq!(words(&all), ["漢字"], "{format:?}");
        assert!(all.contains("data-pt-step=\"1\"") && all.contains("data-pt-step=\"2\""));
        assert!(!all.contains("id=\"line-"));
    }
    // With all their glyphs, the words are outlines as before.
    let all = drawings(&html(&book(&graph.replace("漢字 & ☃", "Press"), json!({})), Format::HtmlReflowable));
    assert!(words(&all).is_empty());
}

fn decoded(data: &str) -> Vec<u8> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.decode(data).unwrap()
}
