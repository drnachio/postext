//! Differential for the public preflight API. Use --bench for warm calls.
#[allow(dead_code)]
mod support;
use postext_engine::{
    CONFIG_VERSION, CancellationToken, Engine, OpenOptions, PreflightIssue, PreflightOptions,
    color::{ColorSpace, IccProfile, OutputTransform, TransformOptions},
    media::ImageInfo,
    preflight::PlacedImage,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    hint::black_box,
    io::{self, BufRead},
    sync::Arc,
    time::Instant,
};

fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, x)| b.get(k).is_some_and(|y| equal(x, y)))
        }
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| equal(x, y)),
        (Value::Number(a), Value::Number(b)) => {
            a.as_f64().zip(b.as_f64()).is_some_and(|(x, y)| x == (y * 1e5 + 0.5).floor() / 1e5)
        }
        _ => a == b,
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::with_fonts(support::fonts()?);
    let bytes = include_bytes!("../../../../packages/postext/icc/fogra39.icc");
    let transform = OutputTransform::new(IccProfile::parse(bytes.as_slice())?, TransformOptions::default())?;
    let bench = std::env::args().any(|a| a == "--bench");
    let mut measurements = vec![];
    let (mut docs, mut records, mut diffs) = (0, 0, 0);
    for line in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line?)?;
        let input = &v["input"];
        let resources: Vec<_> = input.get("picture").into_iter().collect();
        let data = json!({"name":"Test","version":2,"id":"doc","configVersion":CONFIG_VERSION,"locale":"en",
            "config":v["config"],"resources":resources,"chapters":[{"file":"x.md","title":"Chapter"}]});
        let mut files = BTreeMap::<String, Arc<[u8]>>::new();
        files.insert("preset.json".into(), serde_json::to_vec(&data)?.into());
        files.insert("x.md".into(), Arc::from(v["markdown"].as_str().ok_or("no Markdown")?.as_bytes()));
        let view = engine.compose(&OpenOptions::default().from_provider(Arc::new(files))?)?;
        let info = ImageInfo {
            pixels: input["actual"].as_array().map(|a| (a[0].as_u64().unwrap() as u32, a[1].as_u64().unwrap() as u32)),
            space: match input["space"].as_str() {
                Some("rgb") => Some(ColorSpace::Rgb),
                Some("cmyk") => Some(ColorSpace::Cmyk),
                _ => None,
            },
            ..Default::default()
        };
        let probe = |_: &str| Some(info.clone());
        let opts = PreflightOptions {
            transform: (input["transform"] == true).then_some(&transform),
            image: Some(&probe),
            read_files: false,
            ..Default::default()
        };
        let check = || view.preflight_with(&opts, &CancellationToken::new(), |_| {});
        let report = check()?;
        let result = json!({"issues":report.issues.iter().map(PreflightIssue::to_value).collect::<Vec<_>>(),
             "images":report.images.iter().map(PlacedImage::to_value).collect::<Vec<_>>()});
        docs += 1;
        for key in ["issues", "images"] {
            let expected = v["reference"][key].as_array().ok_or("no reference")?;
            let actual = result[key].as_array().unwrap();
            for index in 0..expected.len().max(actual.len()) {
                records += 1;
                if !expected.get(index).zip(actual.get(index)).is_some_and(|(a, b)| equal(a, b)) {
                    eprintln!(
                        "{}",
                        json!({"id":v["id"],"field":key,"index":index,"expected":expected.get(index),"native":actual.get(index)})
                    );
                    diffs += 1
                }
            }
        }
        if bench {
            for _ in 0..5 {
                assert_eq!(check()?, report)
            }
            let mut ms = Vec::with_capacity(101);
            for _ in 0..101 {
                let t = Instant::now();
                let out = check()?;
                ms.push(t.elapsed().as_secs_f64() * 1000.);
                black_box(out);
            }
            ms.sort_by(f64::total_cmp);
            measurements.push(json!({"id":v["id"],"pages":view.page_count(),"issues":report.issues.len(),"p50":ms[50],"p95":ms[95],"p99":ms[99]}));
        }
    }
    eprintln!("{docs} documents, {records} records, {diffs} differences");
    if docs == 0 || diffs != 0 {
        std::process::exit(1)
    }
    if bench {
        println!(
            "{}",
            serde_json::to_string_pretty(
                &json!({"engine":"rust","unit":"ms","n":101,"warmup":5,"measurements":measurements})
            )?
        )
    }
    Ok(())
}
