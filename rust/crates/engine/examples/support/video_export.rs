//! Write independent artifacts only on an explicit comparison run. It is
//! possible for publication to succeed without a picture or a working link.
use postext_engine::{CancellationToken, ExportOptions, Format, Publication, Result, Snapshot};
use std::fs;
use std::path::{Component, Path};

fn save(dir: &Path, name: &str, book: Publication) {
    let output = dir.join(name);
    fs::create_dir(&output).unwrap();
    fs::write(output.join("book"), book.bytes).unwrap();
    for companion in book.files {
        let path = Path::new(&companion.name);
        assert!(path.components().all(|c| matches!(c, Component::Normal(_))));
        let target = output.join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        assert!(!target.exists());
        fs::write(target, companion.bytes).unwrap();
    }
}

pub(super) fn write(view: &Snapshot, key: &str, name: &str, format: Format) -> Result<()> {
    let Some(base) = std::env::var_os("POSTEXT_VIDEO_CAPTURE") else { return Ok(()) };
    assert!(key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    let dir = Path::new(&base).join(key);
    fs::create_dir_all(&dir).unwrap();
    let options = ExportOptions { page: super::artwork(view).0, ..Default::default() };
    let cancel = CancellationToken::new();
    save(&dir, name, view.export_with(format, &options, &cancel, |_| {})?);
    #[cfg(feature = "pdf")]
    if format == Format::Pdf {
        for (profile, standards) in [("ua1", ["pdfa-2u", "pdfua-1"]), ("ua2", ["pdfa-4", "pdfua-2"])] {
            let mut opts = options.clone();
            opts.pdf.conformance = Some(standards.map(String::from).to_vec());
            let book = view.export_with(Format::Pdf, &opts, &cancel, |_| {})?;
            fs::write(dir.join(format!("{profile}.pdf")), book.bytes).unwrap();
        }
    }
    Ok(())
}
