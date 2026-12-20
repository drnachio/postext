//! Inspect a directory of Word fixtures without converting or paginating.
//! Check the public reference before timing native inspection.
#[cfg(feature = "publication")]
#[path = "support/allocations.rs"]
mod allocations;
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::publication::word::{ImportOptions, WordDocument};
    use serde_json::{Value, json};
    use std::{
        env, fs,
        hint::black_box,
        io::{self, BufRead},
        path::PathBuf,
        time::Instant,
    };
    let root = PathBuf::from(env::args_os().nth(1).ok_or("expected an input directory")?);
    let bench = env::args_os().any(|a| a == "--bench");
    let (mut docs, mut diffs) = (0, 0);
    for line in io::stdin().lock().lines() {
        let expected: Value = serde_json::from_str(&line?)?;
        let id = expected["id"].as_str().ok_or("missing fixture name")?;
        if id.contains(['/', '\\', ':']) {
            return Err("invalid fixture name".into());
        }
        let doc = WordDocument::open(fs::read(root.join(format!("{id}.docx")))?)?;
        let options = ImportOptions {
            config: expected["config"].clone(),
            template: expected.get("template").cloned(),
            ..Default::default()
        };
        let result = doc.inspect(&options)?;
        let mut ok = true;
        for (field, observed) in [("report", result.report.to_value()), ("tracking", result.tracking.to_value())] {
            for (key, value) in observed.as_object().unwrap() {
                if expected[field].get(key) != Some(value) {
                    ok = false;
                    println!(
                        "{}",
                        json!({"id":id,"field":field,"key":key,"expected":expected[field][key],"observed":value})
                    );
                }
            }
            ok &= observed == expected[field];
        }
        docs += 1;
        if !ok {
            diffs += 1;
            continue;
        }
        if bench {
            let mut ms = Vec::with_capacity(101);
            let mut counts = Vec::with_capacity(101);
            let mut bytes = Vec::with_capacity(101);
            for i in 0..106 {
                let a = allocations::totals();
                let t = Instant::now();
                let next = black_box(doc.inspect(black_box(&options))?);
                let elapsed = t.elapsed().as_secs_f64() * 1000.;
                let b = allocations::totals();
                assert_eq!(next, result);
                if i >= 5 {
                    ms.push(elapsed);
                    counts.push(b.0 - a.0);
                    bytes.push(b.1 - a.1);
                }
            }
            ms.sort_by(f64::total_cmp);
            counts.sort_unstable();
            bytes.sort_unstable();
            println!(
                "{}",
                json!({"id":id,"n":101,"unit":"ms","p50":ms[50],"p95":ms[95],"p99":ms[99],
                "allocationsP50":counts[50],"allocatedBytesP50":bytes[50]})
            );
        }
    }
    eprintln!("{docs} documents, {diffs} differences");
    if docs == 0 || diffs != 0 {
        std::process::exit(1);
    }
    Ok(())
}

#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable publication for the Word inspection probe");
}
