//! Verify the offline catalog against the original licensed CSL sources.
//! Use --write only for an intentional catalog update.
use postext_compress::{ZipEntryInput, zip};
use std::path::Path;
fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let base = root.join("../../../packages/postext-citeproc");
    let mut inputs = vec![];
    for (folder, ext) in [("styles", "csl"), ("locales", "xml")] {
        for entry in std::fs::read_dir(base.join("csl").join(folder)).unwrap() {
            let file = entry.unwrap().path();
            if file.extension().is_some_and(|v| v == ext) {
                let name = format!("{folder}/{}", file.file_name().unwrap().to_str().unwrap());
                inputs.push((name, std::fs::read(file).unwrap()));
            }
        }
    }
    inputs.push(("THIRD_PARTY_LICENSES.md".to_string(), std::fs::read(base.join("THIRD_PARTY_LICENSES.md")).unwrap()));
    inputs.sort_by(|a, b| a.0.cmp(&b.0));
    let members = inputs
        .iter()
        .map(|(name, data)| ZipEntryInput { name: name.as_bytes(), data, level: 9, dos_date: 33, dos_time: 0 })
        .collect::<Vec<_>>();
    let data = zip(&members);
    let dst = root.join("data/csl.bin");
    if std::env::args().skip(1).any(|s| s == "--write") {
        std::fs::write(&dst, &data).unwrap();
    }
    let expected = std::fs::read(&dst).unwrap();
    assert!(data == expected, "catalog mismatch, review upstream XML and licenses");
    println!("{} members, {} bytes", members.len(), data.len());
}
