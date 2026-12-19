//! cargo run -p postext-engine --example language_probe < host.ndjson
use postext_engine::{Hyphenation, Languages};
use serde_json::{Value, json};
use std::io::{self, BufRead};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rules = Hyphenation::default();
    let mut languages = Languages::new();
    let (mut n, mut failed, mut lists) = (0, 0, 0);
    for line in io::stdin().lock().lines() {
        let mut case: Value = serde_json::from_str(&line?)?;
        let word = case["text"].as_str().unwrap();
        let actual = match case["lang"].as_str() {
            Some(lang) => Value::String(languages.hyphenate(word, lang, &rules)?),
            None => {
                lists += 1;
                json!(languages.word_breaks(word)?.into_iter().map(|p| p.utf16).collect::<Vec<_>>())
            }
        };
        n += 1;
        if actual != case["result"] {
            failed += 1;
            case["native"] = actual;
            println!("{case}");
        }
    }
    eprintln!("{n} samples, {lists} dictionary segmentations, {failed} differences");
    if failed > 0 || n == 0 {
        std::process::exit(1)
    }
    Ok(())
}
