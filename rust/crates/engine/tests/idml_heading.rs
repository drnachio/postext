//! Designed page bands must stay editable separately from the body story.
#![cfg(feature = "publication")]
#[path = "../examples/support/title_fixture.rs"]
mod input;

use postext_engine::{
    CancellationToken, Result,
    publication::idml::{self, Layout, LineBreaks, TextMode},
};
use serde_json::json;

fn xml(bytes: &[u8]) -> String {
    let package = idml::Package::open(bytes).unwrap();
    let mut parts = String::new();
    for path in package.names().filter(|n| n.ends_with(".xml")) {
        let part = package.text(path).unwrap().unwrap();
        roxmltree::Document::parse(&part).unwrap();
        parts.push_str(&part);
    }
    parts
}

#[test]
fn bands_preserve_editable_labels_and_graphics_in_each_story_mode() -> Result<()> {
    for span in ["page", "column"] {
        let fixture = input::fixture();
        let (engine, document) = input::book(span, &fixture)?;
        let view = engine.compose(&document)?;
        let layout = Layout::from_snapshot(&view)?;
        let mut options = input::options(&fixture, "book.idml");
        for text in [TextMode::Thread, TextMode::Frames] {
            options.idml.text = text;
            for breaks in [LineBreaks::Keep, LineBreaks::Reflow] {
                options.idml.line_breaks = breaks;
                for linked in [false, true] {
                    options.idml.link_images = linked;
                    let file = layout.export(&options, &CancellationToken::new(), |_| {})?;
                    assert!(file.diagnostics.is_empty(), "{:?}", file.diagnostics);
                    let book = idml::Document::read(&file.bytes).unwrap();
                    assert!(book.warnings.is_empty(), "{:?}", book.warnings);
                    assert_eq!(book.layout.pages().count(), 2);
                    let stories = book.stories.values().map(|s| s.plain_text()).collect::<Vec<_>>();
                    for label in ["First light", "Cape Verde", "Navigation"] {
                        assert_eq!(stories.iter().filter(|s| s.trim() == label).count(), 1, "{stories:?}");
                    }
                    if text == TextMode::Thread {
                        assert_eq!(stories.len(), 4);
                        let body = stories.iter().find(|s| s.contains("Study the diagram.")).unwrap();
                        assert!(body.contains("A signal") && body.contains("Look back"));
                        assert!(!body.contains("Navigation"));
                    }
                    assert_eq!(file.files.len(), usize::from(linked));
                    if linked {
                        assert_eq!(file.files[0].name, "Links/lamp.png");
                        assert_eq!(
                            file.files[0].bytes,
                            include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png").as_slice()
                        );
                    }
                    let data = xml(&file.bytes);
                    assert_eq!(data.matches("<GraphicLine ").count(), 1);
                    assert_eq!(data.matches(r#"CustomAltText="Brass lantern""#).count(), 1);
                    assert!(data.contains(r#"DestinationPage="pg0""#));
                    assert!(data.contains(r#"DestinationPage="pg1""#));
                    assert!(data.contains(r#"DestinationURL="https://example.org/lantern""#));
                    assert_eq!(book.item_index().iter().filter(|(_, r)| r.item.graphic_crop().is_some()).count(), 1);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn plate_rule_and_panel_can_point_to_other_pages_or_urls() -> Result<()> {
    let mut f = input::fixture();
    f["resources"][0]["link"] = "https://example.org/plate".into();
    let elements = f["config"]["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"].as_array_mut().unwrap();
    elements[1]["box"] = json!({"backgroundColor":"#ccddee", "borderColor":"#336699",
        "borderWidth":{"value":1,"unit":"pt"}, "borderRadius":{"value":3,"unit":"pt"}});
    elements[4]["link"] = "#signal".into();
    let mut panel = elements[3].clone();
    panel["id"] = "panel".into();
    panel["kind"] = "box".into();
    panel["style"] = json!({"backgroundColor":"#ffddcc"});
    panel["link"] = "https://example.org/panel".into();
    panel.as_object_mut().unwrap().remove("resourceId");
    elements.insert(0, panel);
    let (engine, document) = input::book("page", &f)?;
    let view = engine.compose(&document)?;
    let layout = Layout::from_snapshot(&view)?;
    let file = layout.export(&input::options(&f, "book.idml"), &CancellationToken::new(), |_| {})?;
    let data = xml(&file.bytes);
    // The box of a text is the ground of its own frame.
    assert_eq!(data.matches("<Rectangle ").count(), 2);
    assert_eq!(data.matches(r#"FillColor="Color/R=204 G=221 B=238""#).count(), 1);
    assert_eq!(data.matches("<HyperlinkPageItemSource ").count(), 3);
    assert!(data.contains(r#"DestinationURL="https://example.org/plate""#));
    assert!(data.contains(r#"DestinationURL="https://example.org/panel""#));
    let package = idml::Package::open(&file.bytes).unwrap();
    let map = package.text("designmap.xml").unwrap().unwrap();
    let links = roxmltree::Document::parse(&map).unwrap();
    for item in links.descendants().filter(|n| n.has_tag_name("HyperlinkPageItemSource")) {
        let id = item.attribute("SourcePageItem").unwrap();
        assert_eq!(data.matches(&format!(r#" Self="{id}""#)).count(), 1);
    }
    Ok(())
}

#[test]
fn the_fill_of_a_label_does_not_cover_its_words_on_a_band() -> Result<()> {
    let mut f = input::fixture();
    let elements = f["config"]["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"].as_array_mut().unwrap();
    elements[2]["box"] = json!({"backgroundColor":"#ccddee", "borderRadius":{"value":3,"unit":"pt"}});
    elements.insert(
        0,
        json!({"id":"band","kind":"box","style":{"backgroundColor":"#effffe"},
        "placement":{"anchor":{"to":"container","edge":"top-left"},
        "size":{"width":"fill","height":{"value":60,"unit":"pt"}}}}),
    );
    let (engine, doc) = input::book("column", &f)?;
    let view = engine.compose(&doc)?;
    let mut opts = input::options(&f, "book.idml");
    opts.idml.text = TextMode::Thread;
    opts.idml.line_breaks = LineBreaks::Keep;
    let file = Layout::from_snapshot(&view)?.export(&opts, &CancellationToken::new(), |_| {})?;
    let package = idml::Package::open(&file.bytes).unwrap();
    let mut labels = 0;
    for name in package.names().filter(|n| n.starts_with("Stories/")) {
        let xml = package.text(name).unwrap().unwrap();
        let data = roxmltree::Document::parse(&xml).unwrap();
        for frame in data
            .descendants()
            .filter(|n| n.has_tag_name("TextFrame") && n.attribute("FillColor") == Some("Color/R=204 G=221 B=238"))
        {
            let id = frame.attribute("ParentStory").unwrap();
            let own = package.text(&format!("Stories/Story_{id}.xml")).unwrap().unwrap();
            assert!(own.contains("<Content>Navigation</Content>"), "{own}");
            labels += 1;
        }
    }
    assert_eq!(labels, 1);
    Ok(())
}
