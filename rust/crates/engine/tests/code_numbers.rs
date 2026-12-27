//! A number of a listing in the text leads to its line, wherever it stands.
use postext_engine::{Chapter, Document, Engine};
use serde_json::json;
const FONT: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
#[test]
fn a_number_in_a_link_or_a_note_leads_to_its_line() {
    let text = "```js {#lst:sum callouts=\"yes\"}\na(); // <1>\nb(); // <2>\n```\n\n\
        Look [see :conum[1] now](https://example.org) here.[^n]\n\n\
        [^n]: See :conum[1], :conum[2]{of=lst:sum} and :conum[9].\n";
    let mut engine = Engine::new();
    for family in ["EB Garamond", "Fira Code"] {
        engine.register_font(family, FONT).unwrap();
    }
    let doc = Document::book("Book", "en-us", vec![Chapter::new("source.md", "", text)], json!({})).unwrap();
    let v = engine.compose(&doc).unwrap();
    let mut links = vec![];
    for f in v.page(0).unwrap().fragments.iter() {
        for l in f.lines.iter() {
            let Some(text) = v.line_text(f, l.role) else { continue };
            links.extend(l.line.runs.iter().filter_map(|r| r.hyperlink(text)).map(str::to_owned));
        }
    }
    links.dedup();
    let web = "https://example.org";
    assert_eq!(links, [web, "#lst:sum-1", web, "#lst:sum-1", "#lst:sum-2"]);
}
