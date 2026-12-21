//! Measure UAX #9 in isolation, including the first use of a worker.
//! The caller owns the input and output buffers in every timed sample.
#[path = "support/timings.rs"]
mod timings;
use postext_bidi::{WorkBuf, class_code, line_levels, resolve_paragraph, visual_order};
use serde_json::json;
use std::hint::black_box;
use timings::Recorder;

fn run(key: &str, units: &[u16], base: i8, arabic: bool, repeat: usize) {
    let mut time = Recorder::default();
    let mut work = WorkBuf::new();
    let mut classes = Vec::new();
    let mut levels = Vec::new();
    let mut line = Vec::new();
    let mut order = Vec::new();
    let out = resolve_paragraph(units, base, &[], arabic, &mut work, &mut classes, &mut levels);
    line_levels(out, &levels, &classes, 0, units.len(), &mut line);
    visual_order(&line, 0, line.len(), &mut order);
    let reference = json!({"base":out,"classes":classes,"levels":levels,"line":line,"order":order});
    for i in 0..106 {
        if i == 5 {
            time = Recorder::default()
        }
        for fresh in [true, false] {
            let classify = if fresh { "fresh" } else { "warm" };
            time.time(classify, || {
                for _ in 0..repeat {
                    let mut new;
                    let buf = if fresh {
                        new = WorkBuf::new();
                        &mut new
                    } else {
                        &mut work
                    };
                    buf.classes_of(black_box(units), &mut classes);
                    black_box(&classes);
                }
            });
            assert_eq!(json!(classes), reference["classes"]);
            let resolve = if fresh { "resolve-new" } else { "resolve" };
            time.time(resolve, || {
                for _ in 0..repeat {
                    let mut new;
                    let buf = if fresh {
                        new = WorkBuf::new();
                        &mut new
                    } else {
                        &mut work
                    };
                    black_box(resolve_paragraph(black_box(units), base, &[], arabic, buf, &mut classes, &mut levels));
                }
            });
            assert_eq!(json!(classes), reference["classes"]);
            assert_eq!(json!(levels), reference["levels"]);
        }
        // Many callers ask about a single code unit while tokenizing.
        // On this path even a surrogate is an individual BMP value.
        time.time("scalar", || {
            for _ in 0..repeat {
                let sum = black_box(units).iter().fold(0u32, |n, &u| n + u32::from(class_code(u32::from(u))));
                black_box(sum);
            }
        });
    }
    println!(
        "{}",
        json!({"key":key,"units":units.len(),"repeat":repeat,"result":reference,
        "times":time.samples,"allocations":time.requests,"bytes":time.bytes})
    );
}

fn main() {
    for (key, s, dir, arabic, count) in [
        ("price", "Café\t12,50", 0, false, 1),
        ("isolate", "A\u{2067}السَّلَام ٢٧\u{2069} and (מים 12) 📚", 0, false, 1),
        ("arabic", "وثائق (أ) ٤٥٦ 12.50 \u{200f} שלום «abc» ", 1, true, 16),
        ("vertical", "「本」価格　٢٨ 円 — 〇一二 📚 שלום。", 0, false, 24),
        ("long", "English, café, naïve, a\u{301} and A to Z. ", 0, false, 64),
    ] {
        let units: Vec<_> = s.repeat(count).encode_utf16().collect();
        run(key, &units, dir, arabic, if count > 1 { 16 } else { 256 });
    }
    run(
        "unpaired",
        &[0xd800, 0x20, 0xdfff, 0x5d0, 0x2068, 0xd800, 0xdc00, 0x2069, 0x202e, 0x2066, 48, 0xdbff],
        -1,
        false,
        256,
    );
}
