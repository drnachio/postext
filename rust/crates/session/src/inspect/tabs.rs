//! Aligned fields in reading order. Visual coordinates refer to the
//! same physical line space as positioned glyphs and runs.
use super::{Fragment, PlacedLine, Snapshot, source};
use postext_engine::{Line, TabLeaderKind};
use serde_json::{Value, json};

pub(super) fn project(line: &Line, placed: Option<(&Snapshot, &Fragment, &PlacedLine)>, scale: f64) -> Value {
    Value::Array(
        line.tabs()
            .iter()
            .enumerate()
            .map(|(i, tab)| {
                let span = placed.and_then(|(view, f, row)| view.tab_source(f, row, i));
                let leader = tab.leader.as_ref().map(|l| {
                    let (kind, text) = match &l.kind {
                        TabLeaderKind::Rule => ("rule", ""),
                        TabLeaderKind::Text(s) => ("text", s.as_ref()),
                    };
                    json!({"kind":kind,"text":text,"start":l.start*scale,"width":l.width*scale,"x":l.x*scale})
                });
                json!({
                    "offset":tab.offset,"at":tab.at*scale,"align":tab.align.as_str(),
                    "start":tab.start*scale,"end":tab.end*scale,"x":tab.x*scale,
                    "source":span.map(source),"leader":leader
                })
            })
            .collect(),
    )
}
