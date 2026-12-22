//! Pronunciations keep their own glyph indices and their own shaped
//! lines. A base remains addressable in both source coordinate systems.
use super::{Fragment, PlacedLine, Snapshot, lettering::lettering, mode, point, rect, source};
use postext_engine::{Line, Point, Rect, RubyPosition};
use serde_json::{Value, json};

pub(super) fn project(line: &Line, placed: Option<(&Snapshot, &Fragment, &PlacedLine)>, scale: f64) -> Value {
    Value::Array(
        line.readings()
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let span = placed.and_then(|(view, f, row)| view.reading_source(f, row, i));
                let position = match r.position {
                    RubyPosition::Over => "over",
                    RubyPosition::Under => "under",
                    RubyPosition::Right => "right",
                };
                let ink = r
                    .ink_bounds()
                    .map(|b| rect(Rect::new(b.x * scale, b.y * scale, b.width * scale, b.height * scale)));
                let mut item = json!({
                    "text":r.text.as_ref(),"language":r.language.as_ref(),"id":r.id,
                    "base":[r.base.start,r.base.end],"source":span.map(source),
                    "group":r.group,"jukugo":r.jukugo,"position":position,
                    "start":r.start*scale,"width":r.width*scale,"baseWidth":r.base_width*scale,
                    "exchangeBaseWidth":r.exchange_base_width*scale,"readingWidth":r.reading_width*scale,
                    "inset":r.inset*scale,"tracking":r.tracking*scale,"ink":ink
                });
                item["parts"] = Value::Array(
                    r.runs
                        .iter()
                        .map(|part| {
                            let l = &part.line;
                            let mut value = json!({
                                "text": l.text.as_ref(),
                                "origin": point(Point::new(part.origin.x * scale, part.origin.y * scale)),
                                "dx": part.dx * scale, "dy": part.dy * scale, "upright": part.upright,
                                "writing": mode(l.writing), "rtl": l.rtl, "advance": l.advance * scale,
                                "baseline": l.baseline * scale, "height": l.height * scale
                            });
                            lettering(&mut value, l, scale);
                            value
                        })
                        .collect(),
                );
                item
            })
            .collect(),
    )
}
