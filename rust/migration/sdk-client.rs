//! This is compiled by sdk-check.py against each distribution.
use api::{Affinity, Document, Edit, Engine, Format, Position, Selection, Snapshot};
use std::io::{self, Write};
use std::time::Instant;

const BOOK: &[u8] = include_bytes!(env!("POSTEXT_SAMPLE"));
fn inspect(w: &mut impl Write, view: &Snapshot) -> Result<(), Box<dyn std::error::Error>> {
    writeln!(w, "{:?} {:?}", view.diagnostics(), view.preflight()?)?;
    for page in view.pages() {
        writeln!(w, "{page:?}")?;
        for frag in page.fragments.iter() {
            let Some(source) = view.source(frag.block) else { continue };
            let pos = Position::new(frag.block.chapter, source.start.utf8);
            writeln!(
                w,
                "{source:?} {:?} {:?}",
                view.caret(pos, Affinity::Downstream),
                view.highlights(&[Selection::from(source)])?
            )?;
        }
    }
    for format in [
        Format::Pdf,
        Format::Svg,
        Format::Html,
        Format::HtmlReflowable,
        Format::Epub,
        Format::EpubFixed,
        Format::Png,
        Format::Jpeg,
        Format::WebP,
        Format::Scorm,
    ] {
        let artifact = view.export(format)?;
        writeln!(w, "{format:?} {} {:?}", artifact.bytes.len(), artifact.diagnostics)?;
        w.write_all(&artifact.bytes)?;
    }
    Ok(())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("--time") {
        let engine = Engine::new();
        let data = BOOK.to_vec();
        let mut runs = Vec::with_capacity(101);
        for _ in 0..101 {
            let start = Instant::now();
            let doc = engine.open(data.clone())?;
            let open = start.elapsed();
            let view = engine.compose(&doc)?;
            let layout = start.elapsed();
            let html = view.export(Format::Html)?;
            let total = start.elapsed();
            runs.push((
                total.as_secs_f64() * 1000.,
                html.bytes.len(),
                open.as_secs_f64() * 1000.,
                (layout - open).as_secs_f64() * 1000.,
                (total - layout).as_secs_f64() * 1000.,
            ));
        }
        for (total, len, read, flow, write) in runs {
            println!("{total} {len} {read} {flow} {write}")
        }
        return Ok(());
    }
    let engine = Engine::with_bundled_fonts()?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    let lantern = engine.compose(&engine.open(BOOK)?)?;
    inspect(&mut out, &lantern)?;
    let source = "# Reading\n\nAn office with a quiet corner, a window and a blue chair.\n\n:::exercise\nWhich one?\n\n- [x] One\n- [ ] Two\n:::\n\n:::pagebreak\n\nLast page.[^a]\n\n[^a]: Test note.";
    let mut session = engine.session(Document::markdown(source))?;
    let first = session.compose()?;
    inspect(&mut out, &first)?;
    let pos = source.find("blue").unwrap();
    let edit = Edit::new(&first, 0, pos..pos + 4, "red");
    writeln!(out, "{:?}", session.preview(edit.clone())?)?;
    let result = session.edit(edit)?;
    writeln!(out, "{:?} {:?}", result.reflow, result.damage)?;
    inspect(&mut out, &result.snapshot)?;
    out.flush()?;
    Ok(())
}
