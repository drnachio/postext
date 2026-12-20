//! Measure a page protocol request without host parsing, IPC or rendering.
//! Feed the pinned spreads inputs over standard input.
use postext_session::{Host, JSON};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::time::Instant;

const FONT: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn setup(h: &mut Host, op: Value, raw: &[u8]) -> Value {
    let mut command = serde_json::to_vec(&op).unwrap();
    let split = command.len();
    command.extend_from_slice(raw);
    let response = h.call(&command, split);
    let data: Value = serde_json::from_slice(&response.bytes).unwrap();
    assert_eq!(response.status, JSON, "{data}");
    data
}
fn query(h: &mut Host, page: usize, key: &str, glyphs: bool) {
    let op = json!({"op":"page","page":page,"glyphs":glyphs});
    let command = serde_json::to_vec(&op).unwrap();
    let mut times = Vec::with_capacity(101);
    let first = h.call(&command, command.len());
    assert_eq!(first.status, JSON);
    let value: Value = serde_json::from_slice(&first.bytes).unwrap();
    for i in 0..106 {
        let now = Instant::now();
        let reply = h.call(&command, command.len());
        let ms = now.elapsed().as_secs_f64() * 1000.;
        assert_eq!(first.bytes, reply.bytes);
        if i >= 5 {
            times.push(ms);
        }
    }
    let frames = value["composed"]["frames"].as_array().map(Vec::len);
    let fragments = value["fragments"].as_array().unwrap().len();
    println!(
        "{}",
        json!({"key":key,"page":page,"glyphs":glyphs,"frames":frames,
        "fragments":fragments,"bytes":first.bytes.len(),"ms":times})
    );
}
fn main() {
    let mut cases = 0;
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let key = input["key"].as_str().unwrap();
        if !matches!(key, "center" | "cards" | "shrink") {
            continue;
        }
        let mut host = Host::default();
        setup(&mut host, json!({"op":"font","family":"EB Garamond"}), FONT);
        setup(&mut host, json!({"op":"open","config":input["config"]}), input["markdown"].as_str().unwrap().as_bytes());
        let summary = setup(&mut host, json!({"op":"compose"}), &[]);
        assert_eq!(summary["pages"], 3);
        for page in [1, 2] {
            for glyphs in [false, true] {
                query(&mut host, page, key, glyphs);
            }
        }
        cases += 1;
    }
    assert_eq!(cases, 3);
}
