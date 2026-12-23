//! Review independent Word files against the supplied current chapters.
//! No expected changes or results enter the engine.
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
fn apply(bytes: &Arc<[u8]>, source: &Document) -> postext_engine::Result<Revision> {
    WordDocument::open(bytes.clone())?.apply(source)
}

#[cfg(feature = "publication")]
fn observed(result: &postext_engine::Result<Revision>) -> Value {
    // Preserve an individual refusal as evidence without losing the
    // remaining controls. Comparators still fail on unexpected refusals.
    let r = match result {
        Ok(revision) => revision,
        Err(e) => return json!({"error":e.to_string()}),
    };
    let diagnostics = r.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>();
    let mut result = json!({"markdown":r.document.chapter(0).unwrap().source.text(), "edits":shared::edits(r),
        "diagnostics":diagnostics,"changed":r.changed()});
    if let Some(art) = r.document.resource("lamp") {
        result["fields"] = json!([art.metadata()["caption"], art.metadata()["note"], art.metadata()["altText"]]);
    }
    result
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
    let requests = fs::read_to_string(root.join("requests"))?;
    for line in requests.lines() {
        let req: Value = serde_json::from_str(line)?;
        let id = req["id"].as_str().ok_or("missing id")?;
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')) {
            return Err("invalid review id".into());
        }
        let source = shared::project(req["chapters"].as_array().ok_or("missing chapters")?)?;
        let bytes: Arc<[u8]> = fs::read(root.join(format!("{id}.docx")))?.into();
        let data = observed(&apply(&bytes, &source));
        let mut row = json!({"id":id,"result":data});
        if !smoke {
            let mut times = Vec::with_capacity(101);
            let mut requests = Vec::with_capacity(101);
            let mut sizes = Vec::with_capacity(101);
            for n in -4..101 {
                let (r, b) = allocations::totals();
                let t = Instant::now();
                let revision = apply(&bytes, &source);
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
