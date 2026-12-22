//! Preserve the authoring API's span boundaries in the differential probes.
use postext_engine::{Inline, comics::Utterance};
use serde_json::{Value, json};
pub(super) fn spans(i: &Utterance) -> Vec<Value> {
    let mut spans: Vec<Value> = vec![];
    let mut ruby = 0;
    let mut strike = 0;
    let mut previous = None;
    let mut start = 0;
    for (s, text) in i.text.runs() {
        let plain = matches!(s.role, Inline::Text | Inline::Link(_));
        let style = (s.marks.bold, s.marks.italic);
        if plain && previous == Some(style) {
            let span = spans.last_mut().unwrap();
            let Value::String(out) = &mut span["text"] else { unreachable!() };
            out.push_str(text);
        } else {
            start = s.range.start;
            let mut span = json!({"text":text,"bold":s.marks.bold,"italic":s.marks.italic});
            match &s.role {
                Inline::Ruby(t, group) => {
                    ruby += 1;
                    span["ruby"] = json!({"text":t.as_ref(),"id":ruby});
                    if *group {
                        span["ruby"]["group"] = true.into();
                    }
                }
                Inline::Mark(name) if name.as_ref() == "tcy" => span["combineUpright"] = true.into(),
                Inline::Math(t) => {
                    let r = s.replacement.as_ref().unwrap();
                    span["math"] = json!({"tex":t.as_ref(),"sourceStart":r.start,"sourceEnd":r.end});
                }
                _ => {}
            }
            spans.push(span);
        }
        previous = plain.then_some(style);
        if s.hyperlink().is_some() || s.marks.strike {
            let span = spans.last_mut().unwrap();
            let mut link =
                json!({"start":s.range.start-start,"end":s.range.end-start,"href":s.hyperlink().unwrap_or_default()});
            if s.marks.strike {
                link["strike"] = json!({"id":strike});
                strike += 1;
            }
            if span["links"].is_null() {
                span["links"] = json!([]);
            }
            span["links"].as_array_mut().unwrap().push(link);
        }
    }
    spans
}
