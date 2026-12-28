//! Time of one format, written several times from one open session.
//! `migration/export-repeats.py` runs it in new processes and reads the
//! largest resident memory.
//!
//!     export_repeat BOOK FORMAT [TIMES]
//!
//! BOOK is a folder with a `preset.json`, or a `.postext` archive. The first
//! time finds no font or picture prepared for the format, and the next ones
//! use what the session kept. The composition is not part of the times. Every
//! file has to be the same as the first.
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{CancellationToken, Engine, ExportOptions, Format, OpenOptions};
    use std::time::Instant;

    let args: Vec<_> = std::env::args().skip(1).collect();
    let [book, name, ..] = &args[..] else { return Err("name a book and a format".into()) };
    let format = match name.as_str() {
        "pdf" => Format::Pdf,
        "html" => Format::Html,
        "html-reflowable" => Format::HtmlReflowable,
        "epub" => Format::Epub,
        "epub-fixed" => Format::EpubFixed,
        "docx" => Format::Docx,
        "idml" => Format::Idml,
        "jats" => Format::Jats,
        "bits" => Format::Bits,
        "scorm" => Format::Scorm,
        "brf" => Format::Brf,
        "pef" => Format::Pef,
        _ => return Err("unknown format".into()),
    };
    let times = args.get(2).map_or(Ok(6), |n| n.parse())?;
    let options = OpenOptions::default();
    let document = if std::path::Path::new(book).is_dir() {
        options.from_directory(book)?
    } else {
        options.open(std::fs::read(book)?.into())?
    };
    let mut session = Engine::new().session(document)?;
    let cancel = CancellationToken::new();
    let view = session.compose_with(&cancel, |_| {})?;
    let mut first = None;
    let mut took = vec![];
    for _ in 0..times {
        let start = Instant::now();
        let file = view.export_with(format, &ExportOptions::default(), &cancel, |_| {})?;
        took.push(start.elapsed().as_secs_f64() * 1e3);
        if first.get_or_insert_with(|| file.bytes.clone()) != &file.bytes {
            return Err("the same view gave another file".into());
        }
    }
    let bytes = first.map_or(0, |f| f.len());
    println!("{}", serde_json::json!({"pages": view.page_count(), "ms": took, "bytes": bytes}));
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable publication");
}
