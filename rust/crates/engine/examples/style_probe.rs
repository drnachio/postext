//! Validate all host-selected editions without building a syntax tree.
use postext_engine::Styles;
use serde_json::{Value, json};
use std::io::{self, BufRead};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut n, mut failed) = (0, 0);
    for line in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line?)?;
        n += 1;
        if let Err(e) = Styles::resolve(&v["config"], v["locale"].as_str().unwrap_or("en")) {
            failed += 1;
            println!("{}", json!({"file":v["file"],"locale":v["locale"],"error":e.to_string()}));
        }
    }
    eprintln!("{n} editions, {failed} invalid layouts");
    if failed > 0 || n == 0 {
        std::process::exit(1)
    }
    Ok(())
}
