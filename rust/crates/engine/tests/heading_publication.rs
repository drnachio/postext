//! Inspect publication independently of the layout projection.
#![cfg(all(feature = "pdf", feature = "raster"))]
#[path = "../examples/support/title_fixture.rs"]
mod input;
use postext_engine::{CancellationToken, Format, Result};

#[test]
fn the_placed_title_and_its_content_illustration_can_be_published() -> Result<()> {
    for span in ["page", "column"] {
        let fixture = input::fixture();
        let (e, doc) = input::book(span, &fixture)?;
        let view = e.compose(&doc)?;
        let p = view.page(0).unwrap();
        let band = p.heading_band(0).unwrap();
        assert_eq!(band.elements.len(), 5);
        assert_eq!(p.fragments[0].lines[1].text(), "Cape Verde");
        let page = view.export(Format::Svg)?;
        assert!(std::str::from_utf8(&page.bytes).unwrap().contains("Brass lantern"));
        for profile in ["ua1.pdf", "ua2.pdf"] {
            let book =
                view.export_with(Format::Pdf, &input::options(&fixture, profile), &CancellationToken::new(), |_| {})?;
            assert!(book.bytes.starts_with(b"%PDF-"));
            assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        }
    }
    Ok(())
}
