//! Measure publication from a retained view, without writing the output
//! or counting file I/O. Use migration/measure-publication.py for RSS.
#[cfg(feature = "publication")]
#[path = "support/allocations.rs"]
mod allocations;
#[cfg(feature = "publication")]
#[path = "support/material.rs"]
mod sample;
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{CancellationToken, Chapter, Document, Engine, ExportOptions, FontDescriptor, Format};
    use serde_json::json;
    use std::{
        io::{self, Write},
        time::Instant,
    };
    let args: Vec<_> = std::env::args().skip(1).collect();
    let pages = args[0].parse::<usize>()?;
    let format = match args[1].as_str() {
        "fixed" => Format::EpubFixed,
        "flow" => Format::Epub,
        "html" => Format::Html,
        "text" => Format::HtmlReflowable,
        _ => return Err("unknown format".into()),
    };
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", std::fs::read("../packages/postext-cli/fonts/EBGaramond-400.ttf")?)?;
    engine.register_font(
        FontDescriptor::new("Open Sans").style(600, false),
        std::fs::read("../packages/postext-cli/fonts/OpenSans-600.ttf")?,
    )?;
    let config = json!({"layout":{"layoutType":"single"},"bodyText":{"fontFamily":"EB Garamond","hyphenation":{"enabled":false}}});
    let view = engine.compose(&Document::book(
        "Untitled",
        "en",
        vec![Chapter::new("x.md", "", sample::material(pages))],
        config,
    )?)?;
    assert_eq!(view.page_count(), pages);
    let options = ExportOptions { embed_fonts: false, ..Default::default() };
    let cancel = CancellationToken::new();
    println!("@composed");
    io::stdout().flush()?;
    io::stdin().read_line(&mut String::new())?;
    let start = allocations::totals();
    let time = Instant::now();
    let output = view.export_with(format, &options, &cancel, |_| {})?;
    let elapsed = time.elapsed().as_secs_f64() * 1000.;
    let end = allocations::totals();
    println!("@exported");
    io::stdout().flush()?;
    io::stdin().read_line(&mut String::new())?;
    let mut bytes = output.bytes.len();
    let mut checksum = postext_compress::crc32(&output.bytes);
    for f in output.files {
        bytes += f.bytes.len();
        checksum ^= postext_compress::crc32(&f.bytes);
    }
    let report = json!({"format":args[1],"pages":pages,"ms":elapsed,"bytes":bytes,
        "crc32":checksum,"allocations":end.0-start.0,"allocatedBytes":end.1-start.1});
    println!("{report}");
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable publication")
}
