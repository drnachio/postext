//! Running heads and folios that open an address, in every output.
#![cfg(feature = "publication")]
use postext_engine::{Document, Engine, Format, Point, Snapshot, vdt::RunningKind};
use serde_json::{Value, json};

fn view() -> Snapshot {
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    let text = |id: &str, content: &str, edge: &str, link: Value| {
        json!({"kind":"text","id":id,"content":content,"link":link,
            "placement":{"anchor":{"to":"container","edge":edge}}})
    };
    let mut boxed = text("title", "{chapterTitle}", "top-left", "#second".into());
    boxed["box"] = json!({"backgroundColor":{"hex":"#ddeeff"},"padding":{"left":{"value":4,"unit":"pt"}}});
    let config = json!({"layout":{"layoutType":"single"},"header":{"elements":[
        boxed,
        text("site", "The press", "top-right", "https://example.org/{pageNumber}".into()),
        text("none", "No link", "top", "javascript:x".into())]},"footer":{"elements":[]}});
    let book = "# First\n\nOne line.\n\n# Second {#second}\n\nAnother line.";
    engine.compose(&Document::markdown(book).with_config(config).unwrap()).unwrap()
}

#[test]
fn a_running_head_opens_its_address_in_every_output() {
    let view = view();
    let page = view.page(0).unwrap();
    let links: Vec<_> = page.running.iter().filter_map(|e| Some((e.kind, e.href.as_deref()?))).collect();
    // The panel of a text leaves the link to its words.
    assert_eq!(links, [(RunningKind::Text, "#second"), (RunningKind::Text, "https://example.org/1")]);
    let site = page.running.iter().find(|e| e.href.as_deref() == Some("https://example.org/1")).unwrap().bounds;
    let center = Point::new(site.x + site.width / 2., site.y + site.height / 2.);
    let hit = view.running_link_at(0, center).unwrap();
    assert_eq!((hit.href, hit.bounds), ("https://example.org/1", site));
    assert!(view.running_link_at(0, Point::new(site.x - 1., center.y)).is_none());

    let output = |format| String::from_utf8_lossy(&view.export(format).unwrap().bytes).into_owned();
    let svg = output(Format::Svg);
    assert!(svg.contains(r#"<a xlink:href="https://example.org/1" aria-label="The press">"#));
    assert!(!svg.contains("javascript:"));
    let html = output(Format::Html);
    assert!(html.contains(r#"<a href="https://example.org/2" aria-label="The press"><span aria-hidden="true" style="#));
    assert!(html.contains(r#"aria-label="First"><span aria-hidden="true" style="#));
}

#[cfg(feature = "pdf")]
#[test]
fn an_accessible_file_reaches_the_links_of_the_furniture() {
    use postext_engine::{CancellationToken, ExportOptions};
    let view = view();
    let plain = view.export(Format::Pdf).unwrap();
    let plain = String::from_utf8_lossy(&plain.bytes);
    assert_eq!(plain.matches("/Subtype /Link").count(), 6);
    let mut options = ExportOptions::default();
    options.metadata.title = "Harbours".into();
    options.metadata.language = "en".into();
    options.pdf.conformance = Some(vec!["pdfua-1".into()]);
    let tagged = view.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap();
    let tagged = String::from_utf8_lossy(&tagged.bytes);
    for item in ["/Type /OBJR", "/Subtype /Link", "/S /Link"] {
        assert_eq!(tagged.matches(item).count(), 6, "{item}");
    }
}
