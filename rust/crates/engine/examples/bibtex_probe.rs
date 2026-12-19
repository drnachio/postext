//! Validate reader output on the input column of bibtex-host.mjs.
use postext_engine::citations::parse_bibtex;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    time::Instant,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut inputs = Vec::<String>::new();
    let mut total = 0;
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line?)?;
        let source = row["source"].as_str().ok_or("missing source")?;
        let data = parse_bibtex(source)?;
        let issues: Vec<_> = data.issues.into_iter().map(|v| json!({"message":v.message,"at":v.at})).collect();
        total += data.items.len();
        writeln!(out, "{}", json!({"source":source,"items":data.items,"issues":issues}))?;
        inputs.push(source.into());
    }
    let mut ms = Vec::new();
    for _ in 0..101 {
        let now = Instant::now();
        let mut n = 0;
        for raw in &inputs {
            n += parse_bibtex(raw)?.items.len();
        }
        ms.push(now.elapsed().as_nanos() as f64 / 1e6);
        assert_eq!(n, total);
    }
    eprintln!("{}", json!({"inputs":inputs.len(),"items":total,"msPerPass":ms}));
    Ok(())
}
