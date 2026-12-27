//! What the command tells of a book beyond its pages.
#![cfg(feature = "publication")]
#[path = "common/pages.rs"]
mod pages;
use serde_json::json;

fn notes(config: serde_json::Value, text: &str) -> Vec<(String, &'static str, String)> {
    pages::view(text, config, &[]).unmet_conditions().into_iter().map(|n| (n.path, n.condition, n.attribute)).collect()
}

#[test]
fn a_page_fence_meets_the_condition_that_names_its_attribute() {
    let element = |extra: serde_json::Value| {
        let mut e = json!({"kind": "box", "id": "a", "placement": {"anchor": {"to": "page"}}});
        e.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        e
    };
    let config = json!({"pageTemplates": [{"id": "shell", "frames": [{"name": "text", "flow": true}],
        "decoration": {"elements": [element(json!({"when": "folio"})), element(json!({"unless": "appendix"})),
            element(json!({"when": "off"}))]}}]});
    let text = "::::page{template=\"shell\" folio off=\"false\"}\nBody.\n::::\n";
    assert_eq!(
        notes(config, text),
        [
            ("pageTemplates[0].decoration.elements[1].unless".into(), "unless", "appendix".into()),
            ("pageTemplates[0].decoration.elements[2].when".into(), "when", "off".into()),
        ]
    );
}

#[test]
fn a_heading_sets_the_words_of_a_running_foot() {
    let text = |content: &str| json!({"kind": "text", "id": "t", "content": content});
    let config = json!({"footer": {"elements": [text("{attr.foot} {attr.unit}"), text("{attr.}")]}});
    let found = notes(config, "# One {unit=\"Unit 1\"}\n\nText.\n");
    assert_eq!(found, [("footer.elements[0].content".into(), "attr", "foot".into())]);
}

#[test]
fn a_selection_without_the_first_chapter_is_still_that_book() {
    let bundle = json!({"version": 2, "id": "b", "name": "B", "locale": "en",
        "chapters": [{"title": "One", "file": "chapters/1.md"}, {"title": "Two", "file": "chapters/2.md"}]});
    let files = [
        ("preset.json", bundle.to_string()),
        ("chapters/1.md", "---\nisbn: 978-0-00-000000-2\n---\n# One\n".into()),
        ("chapters/2.md", "# Two\n".into()),
    ];
    let files: std::collections::BTreeMap<String, std::sync::Arc<[u8]>> =
        files.into_iter().map(|(name, text): (&str, String)| (name.into(), text.into_bytes().into())).collect();
    let book = postext_engine::OpenOptions::default().from_provider(std::sync::Arc::new(files)).unwrap();
    let one = book.select_chapters(&[1]).unwrap();
    assert_eq!(one.metadata()["identifier"], "978-0-00-000000-2");
    assert_eq!(book.metadata()["identifier"], serde_json::Value::Null);
}

#[test]
fn numbers_in_front_matter_are_words() {
    let book = pages::document("---\nisbn: 9780306406157\ntitle: 1984\n---\nText.\n", json!({}), &[]);
    let view = pages::engine().compose(&book).unwrap();
    let about = postext_engine::publication::Metadata::default().resolve(&view).unwrap();
    assert_eq!((about.identifier.as_str(), about.title.as_str()), ("urn:isbn:9780306406157", "1984"));
}
