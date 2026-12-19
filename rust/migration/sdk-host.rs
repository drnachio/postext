//! Pre-migration API timing. Run from a copy of packages/postext-rust
//! against an explicit compatible binary. The timed calls include the
//! original client's temporary file handling and process startup.
use std::{env, fs, time::Instant};

fn main() -> postext::Result<()> {
    let source = fs::read(env::args_os().nth(1).expect("path to the book")).expect("read book");
    let client = postext::Postext::with_binary(env::var_os("POSTEXT_BIN").expect("explicit CLI")).offline(true);
    let mut runs = vec![];
    for _ in 0..101 {
        let start = Instant::now();
        let data = client.html(source.clone()).bytes()?;
        let ms = start.elapsed().as_secs_f64() * 1000.;
        assert!(data.starts_with(b"<!") || data.starts_with(b"<html"));
        runs.push((ms, data.len()));
    }
    println!("{}", serde_json::json!({"version":postext::VERSION,"columns":["ms","bytes"],"samples":runs}));
    Ok(())
}
