//! Compare the complete byte-mode matrix at every change of version.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::media::qr::{Correction, Symbol};
use serde_json::{Value, json};
use std::io::{self, BufRead};

fn main() {
    let count = if std::env::args().any(|a| a == "--smoke") { 1 } else { 101 };
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let text = input["text"].as_str().unwrap();
        let level = Correction::parse(input["ecl"].as_str().unwrap()).unwrap();
        let expected = Symbol::encode(text, level);
        let mut rec = timings::Recorder::default();
        for i in 0..count + 5 {
            let symbol = rec.time("encode", || Symbol::encode(text, level));
            assert_eq!(symbol, expected);
            if i == 4 {
                rec = timings::Recorder::default();
            }
        }
        let matrix = expected.map(|symbol| {
            let n = symbol.size();
            let rows = (0..n)
                .map(|y| (0..n).map(|x| if symbol.dark(x, y) { '1' } else { '0' }).collect::<String>())
                .collect::<Vec<_>>();
            json!({"size":n,"rows":rows})
        });
        println!(
            "{}",
            json!({"key":input["key"],"matrix":matrix,"ms":rec.samples["encode"],"requests":rec.requests["encode"],"bytes":rec.bytes["encode"]})
        );
    }
}
