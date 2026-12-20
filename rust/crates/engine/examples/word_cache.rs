//! Measure cold word-cache growth and validate every cached advance.
#[path = "support/allocations.rs"]
mod allocations;
use postext_measure::{FaceSlot, FontSpec, WordMeasureCache};
use postext_shaping::ShaperRegistry;
use serde_json::json;
use std::time::Instant;

fn main() {
    let mut reg = ShaperRegistry::new();
    let data = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    let id = reg.create_face(data.to_vec(), 0);
    let font_id = reg.create_font(id);
    reg.destroy_face(id);
    let face = FaceSlot { font_id, upem: reg.font_upem(font_id), feat_id: 0 };
    let spec = FontSpec::new(&[face], 16., 0);
    for n in [1, 32, 128, 1000, 5000] {
        let words: Vec<Vec<u16>> = (0..n).map(|i| format!("word{i}").encode_utf16().collect()).collect();
        let mut times = Vec::new();
        let mut counts = Vec::new();
        let mut bytes = Vec::new();
        let mut signature = Vec::with_capacity(n);
        for trial in 0..106 {
            signature.clear();
            let start = allocations::totals();
            let now = Instant::now();
            let mut cache = WordMeasureCache::new();
            for w in &words {
                let m = cache.measure(&mut reg, &spec, w, false, true).unwrap();
                signature.push([m.advance.to_bits(), m.ascent.to_bits(), m.descent.to_bits()]);
            }
            let elapsed = now.elapsed().as_secs_f64() * 1e6;
            let end = allocations::totals();
            for (w, exact) in words.iter().zip(&signature).rev() {
                let m = cache.measure(&mut reg, &spec, w, false, true).unwrap();
                assert_eq!([m.advance.to_bits(), m.ascent.to_bits(), m.descent.to_bits()], *exact);
            }
            if trial >= 5 {
                times.push(elapsed);
                counts.push(end.0 - start.0);
                bytes.push(end.1 - start.1);
            }
        }
        times.sort_unstable_by(f64::total_cmp);
        counts.sort_unstable();
        bytes.sort_unstable();
        let check = signature.iter().flatten().fold(0u64, |acc, &v| acc.rotate_left(7) ^ v);
        println!(
            "{}",
            json!({"words":n,"signature":format!("{check:016x}"),"n":101,"unit":"us",
            "p50":times[50],"p95":times[95],"p99":times[99],"allocationsP50":counts[50],"allocatedBytesP50":bytes[50]})
        );
    }
}
