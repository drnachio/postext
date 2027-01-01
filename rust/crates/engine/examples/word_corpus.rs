//! Replay the exact bytes emitted by the opt-in Word corpus tests.
//! No JS, office application or temporary chapter file is involved in replay.
#[cfg(feature = "publication")]
#[path = "support/word.rs"]
mod shared;
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{
        CancellationToken, Document,
        publication::word::{BookReview, ReadOptions, WordDocument},
    };
    use serde_json::{Value, json};
    use std::{env, fs, path::PathBuf, time::Instant};

    fn check(
        original: &Document,
        change: Option<&Value>,
        bytes: Vec<u8>,
        policy: Option<&ReadOptions>,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        let oracle = if let Some(spec) = change {
            let i = spec["chapter"].as_u64().ok_or("chapter index")? as usize;
            let source = &original.chapter(i).ok_or("chapter")?.source;
            let at = source.at_utf16(spec["at"].as_u64().ok_or("offset")? as usize)?.utf8;
            let from = spec["word"].as_str().ok_or("original")?;
            if source.slice(at..at + from.len())? != from {
                return Err("bad source fixture".into());
            }
            original.replace(i, at..at + from.len(), spec["by"].as_str().ok_or("edited")?)?
        } else {
            original.clone()
        };
        let t = Instant::now();
        let cancel = CancellationToken::new();
        let (parsed, edit) = if let Some(options) = policy {
            let word = WordDocument::open_with(bytes, options, &cancel)?;
            (t.elapsed(), word.apply(original)?)
        } else {
            let word = BookReview::open(bytes, &cancel)?;
            (t.elapsed(), word.apply(original, &cancel)?)
        };
        let applied = t.elapsed() - parsed;
        let mut row = json!({"readUs":parsed.as_micros(),"applyUs":applied.as_micros()});
        if edit.recovered_code_ranges != 0 {
            row["recoveredCodeRanges"] = edit.recovered_code_ranges.into();
        }
        let mut diffs = vec![];
        for (i, c) in oracle.chapters().enumerate() {
            let Some(other) = edit.document.chapter(i) else {
                return Err("missing chapter".into());
            };
            if c.file != other.file || c.title != other.title || c.source.text() != other.source.text() {
                let a = c.source.text();
                let b = other.source.text();
                let pos = a.chars().zip(b.chars()).take_while(|(l, r)| l == r).count();
                let window = |s: &str| s.chars().skip(pos.saturating_sub(15)).take(40).collect::<String>();
                diffs.push(json!({"chapter":&*c.file,"char":pos,"expected":window(&a),"actual":window(&b)}));
            }
        }
        let changes = shared::edits(&edit);
        let empty = vec![];
        let baseline = change.and_then(|c| c["edits"].as_array()).unwrap_or(&empty);
        if &changes != baseline {
            row["edits"] = json!({"actual":changes,"expected":baseline});
        }
        if !diffs.is_empty() {
            row["diffs"] = Value::Array(diffs);
        }
        if !edit.diagnostics.is_empty() {
            row["findings"] = json!(edit.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>());
        }
        if !edit.comments.is_empty()
            || edit.changed() != change.is_some()
            || edit.document.chapter_count() != oracle.chapter_count()
        {
            row["error"] = "inconsistent book or change summary".into();
        }
        Ok(row)
    }
    let dir = PathBuf::from(env::args_os().nth(1).ok_or("recording directory")?);
    let prefix = env::args().nth(2).unwrap_or_default();
    let unchanged = env::args().skip(3).any(|s| s == "--unchanged");
    let mut policy = ReadOptions::default();
    if env::args().skip(3).any(|s| s == "--large") {
        // Historical comparison with the higher limits on every part.
        policy.limits.file_bytes = 512 << 20;
        policy.xml_nodes = 24_000_000;
    }
    let policy = (!env::args().skip(3).any(|s| s == "--review")).then_some(&policy);
    let mut manifests: Vec<_> = fs::read_dir(&dir)?
        .map(|e| e.map(|i| i.path()))
        .collect::<std::io::Result<Vec<_>>>()?
        .into_iter()
        .filter(|p| {
            p.extension().is_some_and(|ext| ext == "json")
                && p.file_stem().and_then(|v| v.to_str()).is_some_and(|id| id.starts_with(&prefix))
        })
        .collect();
    manifests.sort();
    if manifests.is_empty() {
        return Err("no matching Word corpus recordings".into());
    }
    let mut problems = 0;
    let mut total = 0;
    for file in manifests {
        let case: Value = serde_json::from_slice(&fs::read(&file)?)?;
        let chapters = case["chapters"].as_array().ok_or("chapters required")?;
        let project = shared::project(chapters)?;
        let stem = file.file_stem().unwrap().to_str().ok_or("invalid file name")?;
        for (index, change) in std::iter::once(None)
            .chain(case["changes"].as_array().ok_or("changes required")?.iter().map(Some))
            .take(if unchanged { 1 } else { usize::MAX })
            .enumerate()
        {
            let id = if index == 0 { stem.to_string() } else { format!("{stem}-{index}") };
            let bytes = fs::read(dir.join(format!("{id}.docx")))?;
            let n = bytes.len();
            let mut row = check(&project, change, bytes, policy).unwrap_or_else(|e| json!({"error":e.to_string()}));
            if ["edits", "diffs", "error", "findings"].iter().any(|k| !row[k].is_null()) {
                problems += 1;
            }
            row["id"] = id.into();
            row["bytes"] = n.into();
            row["book"] = case["name"].clone();
            row["chapters"] = chapters.len().into();
            row["review"] = index.into();
            println!("{row}");
            total += 1;
        }
    }
    eprintln!("{total} Word returns, {problems} discrepancies");
    if problems != 0 {
        return Err("corpus mismatch".into());
    }
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable publication for the Word review corpus");
}
