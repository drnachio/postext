//! Time of the document tree of 1.x for a composed book, as the values of
//! the engine and as the bytes that a session returns.
//!
//!     tree_cost SECTIONS [ROUNDS] [bytes]
//!
//! `bytes` leaves the values out, for a profiler.
use postext_engine::{CONFIG_VERSION, Chapter, Engine, FontDescriptor, OpenOptions};
use serde_json::json;
use std::time::Instant;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/");

fn best<T>(rounds: usize, mut run: impl FnMut() -> T) -> (f64, T) {
    let mut least = f64::INFINITY;
    let mut out = None;
    for _ in 0..rounds {
        let start = Instant::now();
        out = Some(run());
        least = least.min(start.elapsed().as_secs_f64() * 1000.);
    }
    (least, out.unwrap())
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let sections: usize = args.get(1).map_or(600, |n| n.parse().unwrap());
    let rounds: usize = args.get(2).map_or(10, |n| n.parse().unwrap());
    let mut engine = Engine::new();
    for (family, file, faces) in
        [("EB Garamond", "EBGaramond", ["400", "400i", "700"]), ("Open Sans", "OpenSans", ["400", "600", "700"])]
    {
        for face in faces {
            let weight = face.trim_end_matches('i').parse().unwrap();
            let bytes = std::fs::read(format!("{ROOT}{file}-{face}.ttf")).unwrap();
            engine.register_font(FontDescriptor::new(family).style(weight, face.ends_with('i')), bytes).unwrap();
        }
    }
    let words = "The bees leave the hive early and fly over the wide garden while the *gardener* counts them **one by one** until noon. ".repeat(5);
    let section = |n| format!("## Section {n}\n\n{words}\n\n{words}\n\n- One row\n- Another row\n");
    let text = (1..=sections).map(section).collect::<Vec<_>>().join("\n");
    let manifest = json!({"id":"cost","name":"Cost","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"a.md","title":"A"}],"resources":[],
        "config":{"layout":{"layoutType":"double"},"bodyText":{"fontFamily":"EB Garamond"}}});
    let doc =
        OpenOptions::default().from_parts(manifest, vec![Chapter::new("a.md", "A", text)], Default::default()).unwrap();
    let (compose, book) = best(3, || engine.compose(&doc).unwrap());
    let frames = args.get(3).is_some_and(|a| a == "bytes");
    let (values, _) = best(if frames { 1 } else { rounds }, || book.document_tree());
    let (bytes, frame) = best(rounds, || book.document_frame().unwrap());
    let (page, _) = best(rounds, || book.page_frame(book.page_count() / 2).unwrap());
    println!(
        "{}",
        json!({"pages":book.page_count(),"composeMs":compose,"valuesMs":values,"bytesMs":bytes,"pageMs":page,"size":frame.len()})
    );
}
