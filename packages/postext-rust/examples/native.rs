//! Run with the publication and bundled-fonts features, without the
//! download feature. All input, layout and output stay in memory.
#[cfg(all(feature = "publication", feature = "bundled-fonts"))]
fn main() -> postext::engine::Result<()> {
    use postext::engine::{Affinity, Command, Position, Selection, Stage};
    use postext::{CancellationToken, Edit, Engine, Format};
    let engine = Engine::with_bundled_fonts()?;
    let markdown = "# The lighthouse\n\nA calm sea surrounded the island.";
    let document = engine.open(markdown.as_bytes())?;
    // Save and reopen the same project in application-owned memory.
    let project = document.to_bundle()?;
    let mut session = engine.session(engine.open(project)?)?;
    let cancel = CancellationToken::new();
    let first = session.compose_with(&cancel, |event| {
        if event.stage == Stage::Page
            && let Some(page) = event.page
        {
            println!("Provisional page {} is ready", page.label)
        }
    })?;
    let at = markdown.find("calm").unwrap();
    let caret = first.caret(Position::new(0, at), Affinity::Downstream).unwrap();
    assert!(first.caret_at(caret.line.location.page, caret.start).is_some());
    let edit = Edit::new(&first, 0, at..at + 4, "blue");
    let preview = session.preview(edit.clone())?;
    let change = session.edit_with(edit, &cancel, |_| {})?;
    let view = &change.snapshot;
    let selection = Selection::from(change.after);
    assert_eq!(view.selected_source(selection, "\n")?, "blue");
    assert_eq!(first.document().chapter(0).unwrap().source.slice(at..at + 4)?, "calm");
    let mut glyphs = 0;
    view.paint(0, None, |cmd| {
        if let Command::Glyphs(run) = cmd {
            glyphs += run.glyphs.len()
        }
        Ok(())
    })?;
    let highlights = view.visible_highlights(&[selection], 0..1)?;
    let preflight = view.preflight()?;
    for issue in &preflight.issues {
        println!("{} on page {} for {}", issue.severity.as_str(), issue.page + 1, issue.kind());
    }
    #[cfg(feature = "pdf")]
    {
        let mut options = postext::ExportOptions::default();
        options.pdf.viewer_actions = Some(false);
        options.pdf.conformance = Some(vec!["pdfa-2u".into(), "pdfua-1".into()]);
        let pdf = view.export_with(Format::Pdf, &options, &cancel, |_| {})?;
        assert!(pdf.bytes.starts_with(b"%PDF-1.7"));
        assert!(pdf.bytes.ends_with(b"%%EOF\n"));
        println!("{} PDF bytes, {} export findings", pdf.bytes.len(), pdf.diagnostics.len());
    }
    let epub = view.export(Format::Epub)?;
    let svg = view.export(Format::Svg)?;
    assert!(epub.bytes.starts_with(b"PK") && svg.bytes.starts_with(b"<svg"));
    println!(
        "{} pages, {} glyphs on page one, {} highlights, {} changed regions, preview {}, {} print findings, {} EPUB bytes",
        view.page_count(),
        glyphs,
        highlights.len(),
        change.damage.len(),
        preview.is_some(),
        preflight.issues.len(),
        epub.bytes.len()
    );
    Ok(())
}
#[cfg(not(all(feature = "publication", feature = "bundled-fonts")))]
fn main() {
    eprintln!("Enable publication and bundled-fonts to run this example")
}
