//! Probe clicks in the trailing space of a ragged line independently
//! from physical object hits and unrestricted drag snapping.
use super::{Snapshot, Value, json, timings::Recorder};
use postext_engine::{Point, Target};

pub(super) fn project(doc: &Snapshot, req: &Value, samples: usize) -> Value {
    let point = |p: &Value| Point::new(p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
    let points = req["points"].as_array().unwrap();
    let mut placed = Vec::new();
    let mut drag = Vec::new();
    let mut objects = Vec::new();
    for xy in points {
        let p = point(xy);
        placed.push(doc.caret_at(0, p).map(|c| c.offset.utf16));
        drag.push(doc.nearest_caret(0, p).map(|c| c.offset.utf16));
        objects.push(doc.hit_test(0, p).map(|h| match h.target {
            Target::Text(caret) => json!(["text", caret.offset.utf16]),
            Target::Fragment => json!(["fragment"]),
            _ => json!(["other"]),
        }));
    }
    let mut cost = Recorder::default();
    if let Some(i) = req["benchmark"].as_u64() {
        let p = point(&points[i as usize]);
        for n in 0..samples + 5 {
            if n == 5 {
                cost = Recorder::default();
            }
            let at = cost.time("caret", || doc.caret_at(0, p));
            assert_eq!(at.map(|c| c.offset.utf16), placed[i as usize]);
            let nearest = cost.time("nearest", || doc.nearest_caret(0, p));
            assert_eq!(nearest.map(|c| c.offset.utf16), drag[i as usize]);
            let _ = cost.time("hit", || doc.hit_test(0, p));
        }
    }
    json!({"key":req["key"],"caret":placed,"drag":drag,"hit":objects,
        "times":cost.samples,"requests":cost.requests,"bytes":cost.bytes})
}
