//! Retain one original chapter and review independently edited Word files.
//! The caller supplies only the bytes. No expected text enters the engine.
#[cfg(all(feature = "publication", not(target_arch = "wasm32")))]
#[path = "support/allocations.rs"]
mod allocations;
#[cfg(feature = "publication")]
#[path = "support/word.rs"]
mod shared;
#[cfg(feature = "publication")]
use postext_engine::{
    Document,
    publication::word::{Revision, WordDocument},
};
#[cfg(feature = "publication")]
use serde_json::{Value, json};
#[cfg(feature = "publication")]
use std::sync::Arc;

#[cfg(feature = "publication")]
fn source() -> Document {
    let v: Value = serde_json::from_str(include_str!("../../../migration/openers/publication.json")).unwrap();
    shared::project(&[json!({"id":"body.md","markdown":v["markdown"]})]).unwrap()
}

#[cfg(feature = "publication")]
fn apply(bytes: &Arc<[u8]>, source: &Document) -> postext_engine::Result<Revision> {
    WordDocument::open(bytes.clone())?.apply(source)
}

#[cfg(feature = "publication")]
fn observed(r: &Revision) -> Value {
    let diagnostics = r.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>();
    json!({"markdown":r.document.chapter(0).unwrap().source.text(), "edits":shared::edits(r),
        "diagnostics":diagnostics,"changed":r.changed()})
}

#[cfg(all(feature = "publication", target_arch = "wasm32"))]
#[path = "support/review_wasm.rs"]
mod wasm;

#[cfg(any(not(feature = "publication"), target_arch = "wasm32"))]
fn main() {}

#[cfg(all(feature = "publication", not(target_arch = "wasm32")))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::{env, fs, path::PathBuf, time::Instant};
    let root = PathBuf::from(env::args_os().nth(1).ok_or("missing input directory")?);
    let smoke = env::args_os().any(|a| a == "--smoke");
    let source = source();
    let mut files = fs::read_dir(root)?.map(|p| p.map(|e| e.path())).collect::<std::io::Result<Vec<_>>>()?;
    files.sort();
    for file in files.iter().filter(|p| p.extension().is_some_and(|s| s == "docx")) {
        let bytes: Arc<[u8]> = fs::read(file)?.into();
        let data = observed(&apply(&bytes, &source)?);
        let mut row = json!({"id":file.file_stem().unwrap().to_string_lossy(),"result":data});
        if !smoke {
            let mut times = Vec::with_capacity(101);
            let mut requests = Vec::with_capacity(101);
            let mut sizes = Vec::with_capacity(101);
            for n in -4..101 {
                let (r, b) = allocations::totals();
                let t = Instant::now();
                let revision = apply(&bytes, &source)?;
                let ms = t.elapsed().as_secs_f64() * 1000.;
                let (end_r, end_b) = allocations::totals();
                if n >= 0 {
                    times.push(ms);
                    requests.push(end_r - r);
                    sizes.push(end_b - b);
                }
                assert_eq!(observed(&revision), data);
            }
            times.sort_by(f64::total_cmp);
            requests.sort_unstable();
            sizes.sort_unstable();
            row["ms"] = json!([times[50], times[95], times[99]]);
            row["allocations"] = requests[50].into();
            row["requestedBytes"] = sizes[50].into();
        }
        println!("{row}");
    }
    Ok(())
}
