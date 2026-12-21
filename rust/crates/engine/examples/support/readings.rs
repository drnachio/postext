//! Probe attached ink independently from base geometry. No serialized
//! view is required by the library or included in composition timings.
use postext_engine::{RubyPosition, Snapshot};
use serde_json::{Value, json};

pub fn observe(doc: &Snapshot) -> Value {
    let mut trace = Vec::new();
    for page in doc.pages() {
        for (_, l) in page.lines() {
            for (i, r) in l.line.readings().iter().enumerate() {
                let pos = match r.position {
                    RubyPosition::Over => "over",
                    RubyPosition::Under => "under",
                    RubyPosition::Right => "right",
                };
                let glyphs: usize = r.runs.iter().map(|g| g.line.glyphs.len()).sum();
                let missing: usize = r.runs.iter().map(|g| g.line.missing_glyphs()).sum();
                let ink = l.reading_bounds(i);
                let mut runs = Vec::new();
                for g in r.runs.iter() {
                    let first = g.line.runs.first().expect("reading has visible glyphs");
                    let family = &doc.fonts().get(first.font).unwrap().descriptor().family;
                    let font = format!("{} {}px {family}", first.weight, first.size);
                    let color = first.color;
                    runs.push(json!({"text":g.line.text.as_ref(),"font":font,"dx":g.dx,"dy":g.dy,
                        "upright":g.upright,"color":format!("#{:02X}{:02X}{:02X}",color.r,color.g,color.b)}));
                }
                let base = l
                    .line
                    .text
                    .encode_utf16()
                    .skip(r.base.start - l.line.plain.start)
                    .take(r.base.len())
                    .collect::<Vec<_>>();
                let source = r.source.clone();
                let span = l
                    .line
                    .runs
                    .iter()
                    .filter(|g| {
                        l.line.run_glyphs(g).is_some_and(|gs| {
                            gs.iter().any(|g| {
                                let s = g.source();
                                s.start >= source.start && s.end <= source.end && !s.is_empty()
                            })
                        })
                    })
                    .map(|g| g.advance)
                    .sum::<f64>();
                trace.push(json!({"base":String::from_utf16(&base).unwrap(),"source":[source.start,source.end],
                    "at":r.base.start-l.line.plain.start,"start":r.start,"width":span,
                    "text":r.text.as_ref(),"id":r.id,"group":r.group,"jukugo":r.jukugo,"side":pos,
                    "baseWidth":r.exchange_base_width,"rtWidth":r.reading_width,"inset":r.inset,"tracking":r.tracking,"runs":runs,
                    "glyphs":glyphs,"missing":missing,"ink":ink.map(|b|[b.x,b.y,b.width,b.height])}));
            }
        }
    }
    Value::Array(trace)
}
