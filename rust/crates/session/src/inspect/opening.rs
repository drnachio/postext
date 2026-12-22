//! An opening describes a single paragraph decision. Placed entries
//! refer to lines already in the VDT. Predictions own unplaced metrics.
use super::{Fragment, LineRole, Snapshot, source};
use postext_engine::{InitialNotice, Line, Opening};
use serde_json::{Value, json};
type Prediction<'a> = Option<(&'a Snapshot, &'a postext_engine::markup::Text)>;

pub(crate) fn preview_line(line: &Line, detail: Prediction<'_>) -> Value {
    let mut value = json!({"text":line.text.as_ref(),"offset":line.offset,"advance":line.advance,
        "height":line.height,"baseline":line.baseline,"rtl":line.rtl,"hyphenated":line.hyphenated});
    super::findings::word_fields(&mut value, line);
    if !line.readings().is_empty() {
        value["readings"] = super::readings::project(line, None, 1.);
    }
    if !line.tabs().is_empty() {
        value["tabs"] = super::tabs::project(line, None, 1.);
    }
    if let Some((view, text)) = detail {
        value["alignment"] = json!(line.alignment);
        value["writing"] = json!(super::mode(line.writing));
        super::lettering::detail(&mut value, view, None, Some(text), line, postext_engine::Point::ZERO, 1.);
    }
    value
}

fn project(opening: &Opening, placed: Option<(&Snapshot, &Fragment)>, detail: Prediction<'_>) -> Value {
    let notice = opening.notice.map(|n| {
        let lines = if let InitialNotice::Shrink(lines) = n { Some(lines) } else { None };
        json!({"reason":n.reason(),"handling":n.handling(),"lines":lines})
    });
    let initial = opening.initial.as_ref().map(|cap| {
        let reference = |line: &Line, role| match placed {
            Some((_, f)) => json!(f.lines.iter().position(|l| l.role == role)),
            None => preview_line(line, detail),
        };
        let consumed = placed.and_then(|(view, f)| view.source_units(f.block, cap.exchange_source.clone()));
        json!({
            "letter":reference(&cap.letter,LineRole::Initial),
            "hanging":cap.hanging.as_ref().map(|l|reference(l,LineRole::Hanging)),
            "source":consumed.map(source),"plain":[cap.exchange_plain.start,cap.exchange_plain.end],
            "lines":cap.lines,"sink":cap.sink,"reserve":cap.reserve,"room":cap.room,"rise":cap.rise,
            "word":cap.word.as_ref(),"wordRest":cap.word_rest,"unavailableFamily":cap.unavailable_family.as_deref()
        })
    });
    json!({"initial":initial,"notice":notice})
}

pub(super) fn placed(view: &Snapshot, f: &Fragment) -> Value {
    f.opening.as_deref().map_or(Value::Null, |o| project(o, Some((view, f)), None))
}

pub(crate) fn preview(opening: &Opening, detail: Prediction<'_>) -> Value {
    project(opening, None, detail)
}
