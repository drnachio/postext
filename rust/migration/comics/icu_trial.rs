// Optional comparison only, outside the engine dependency graph.
// Compile in a fresh Cargo package using the versions in BENCHMARKS.md.
use icu_segmenter::WordSegmenter;
use std::io::{self, BufRead};

fn main() {
    let words = WordSegmenter::new_dictionary(Default::default());
    for line in io::stdin().lock().lines() {
        let s: String = serde_json::from_str(&line.unwrap()).unwrap();
        let v = s.encode_utf16().collect::<Vec<_>>();
        let x: Vec<_> = words
            .segment_utf16(&v)
            .iter_with_word_type()
            .skip(1)
            .map(|(i, ty)| (i, ty.is_word_like()))
            .collect();
        println!("{}", serde_json::to_string(&x).unwrap());
    }
}
