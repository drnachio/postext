//! Check the public token stream, including its exact run boundaries.
//! Pipe the output of rust/migration/code-tokens.mjs into this probe.
use postext_engine::code::{Language, Token, TokenBuffer};
use serde_json::Value;
use std::{
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};

type Runs = Vec<Vec<(String, Option<String>)>>;

fn project(text: &str, tokens: &[Token]) -> Runs {
    let mut rows = vec![Vec::new()];
    let mut start = 0;
    for t in tokens {
        for (i, s) in text[start..t.end].split('\n').enumerate() {
            if i > 0 {
                rows.push(Vec::new());
            }
            if !s.is_empty() {
                rows.last_mut().unwrap().push((s.to_owned(), t.kind.name().map(str::to_owned)));
            }
        }
        start = t.end;
    }
    assert_eq!(start, text.len());
    rows
}

fn main() {
    let mut runs = Vec::new();
    let mut staging = TokenBuffer::default();
    let mut total = 0;
    let mut supported = 0;
    let mut corpus = Vec::new();
    for line in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let language = v["language"].as_str().unwrap();
        let code = v["code"].as_str().unwrap();
        let id = &v["id"];
        total += 1;
        let name = language.len();
        let data = format!("{language}{code}");
        let words = staging.classify(data.as_bytes(), name, data.len());
        let Some(lang) = Language::from_name(language) else {
            assert!(v["tokens"].is_null() && words.is_none(), "unexpected language at {}", id);
            continue;
        };
        supported += 1;
        lang.scan(code, &mut runs);
        assert_eq!(serde_json::to_value(project(code, &runs)).unwrap(), v["tokens"], "case {}", id);
        let words = words.unwrap();
        assert_eq!(words.len(), 1 + runs.len() * 2);
        assert_eq!(words[0] as usize, runs.len());
        let mut start = 0;
        let mut end = 0;
        for (&pair, t) in words[1..].as_chunks::<2>().0.iter().zip(&runs) {
            end += code[start..t.end].encode_utf16().count();
            assert_eq!(pair, [end as u32, t.kind as u32], "staging case {}", id);
            start = t.end;
        }
        if !corpus.iter().any(|(l, _)| *l == lang) {
            corpus.push((lang, code.repeat(16)));
        }
    }
    assert!(supported > 0);
    println!("Passed {total} controls ({supported} highlighted).");
    if std::env::args().any(|x| x == "--bench") {
        let mut times = Vec::new();
        let lines: usize = corpus.iter().map(|(_, code)| code.split('\n').count()).sum();
        let mut count = 0;
        for trial in 0..106 {
            count = 0;
            let now = Instant::now();
            for (lang, code) in &corpus {
                lang.scan(black_box(code), &mut runs);
                count += black_box(&runs).len();
            }
            if trial >= 5 {
                times.push(now.elapsed().as_secs_f64() * 1000.);
            }
        }
        times.sort_unstable_by(f64::total_cmp);
        eprintln!(
            "{}",
            serde_json::json!({"n":101,"warmup":5,"unit":"ms","lines":lines,"tokens":count,
            "p50":times[50],"p95":times[95],"p99":times[99]})
        );
    }
}
