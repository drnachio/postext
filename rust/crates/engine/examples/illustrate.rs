//! Render a project with embedded fonts. Pass the bundle and output directory.
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{CancellationToken, Engine, ExportOptions, Format};
    let mut args = std::env::args_os().skip(1);
    let source = std::fs::read(args.next().ok_or("expected an input path")?)?;
    let out = std::path::PathBuf::from(args.next().ok_or("expected an output directory")?);
    let engine = Engine::new();
    let book = engine.compose(&engine.open(source)?)?;
    let cancel = CancellationToken::new();
    std::fs::create_dir_all(&out)?;
    for page in book.pages() {
        let opts = ExportOptions { page: page.index, ..Default::default() };
        let write = |format, suffix: &str| -> Result<(), Box<dyn std::error::Error>> {
            let file = book.export_with(format, &opts, &cancel, |_| {})?;
            std::fs::write(out.join(format!("page-{}.{}", page.index + 1, suffix)), file.bytes)?;
            Ok(())
        };
        write(Format::Svg, "svg")?;
        #[cfg(feature = "raster")]
        write(Format::Png, "png")?;
    }
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable the publication feature")
}
