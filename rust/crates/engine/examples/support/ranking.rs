//! Compare rankings with original measurements supplied out of band.
//! Keep JSON and host interaction outside every measured operation.
use super::dialogue::Timer;
use postext_engine::{
    Error, Result,
    comics::lettering::{BreakPoint, LineChoice, LineSearch, LineSettings},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn candidates(choices: &[LineChoice]) -> Value {
    choices.iter().map(|c|{
        let breaks:Value=c.lines.iter().map(|l|Value::from(l.boundary+1)).collect();
        let lines:Value=c.lines.iter().map(|l|json!({"start":l.units.start,"end":l.units.end,"width":l.width})).collect();
        json!({"lines":lines,"breaks":breaks,"aspect":c.aspect,"score":c.score,"wordCuts":c.word_cuts,"breakCost":c.break_cost})
    }).collect()
}

pub(super) fn project(row: &Value, rec: &mut impl Timer) -> Result<Value> {
    let num = |n: &Value| n.as_u64().unwrap() as usize;
    let text = row["prepared"]["text"].as_str().unwrap();
    let pts = row["pts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| BreakPoint {
            end: num(&p["end"]),
            next: num(&p["next"]),
            penalty: p["penalty"].as_f64().unwrap(),
            forced: p["forced"].as_bool().unwrap(),
            in_word: p["inWord"].as_bool().unwrap_or_default(),
        })
        .collect::<Vec<_>>();
    let style = &row["style"];
    let em = style["fontSizePx"].as_f64().unwrap();
    let settings = LineSettings {
        em,
        pitch: em * style["lineHeight"].as_f64().unwrap(),
        vertical: row["opts"]["vertical"].as_bool().unwrap(),
        japanese: row["japanese"].as_bool().unwrap(),
        max_column_chars: num(&style["maxColumnChars"]),
    };
    let widths: BTreeMap<_, _> =
        row["widths"].as_array().unwrap().iter().map(|w| ((num(&w[0]), num(&w[1])), w[2].as_f64().unwrap())).collect();
    let trial = |i: usize| {
        let v = &row["trials"][i];
        (v[0].as_f64().unwrap(), v[1].as_f64())
    };
    let search = || {
        LineSearch::new(text, &pts, settings, |r| widths.get(&(r.start, r.end)).copied().ok_or(Error::InvalidPosition))
    };
    let (a, w) = trial(0);
    let first = rec.sample("search", || {
        let mut s = search()?;
        s.rank(a, w)?;
        Ok(s.into_ranked())
    })?;
    let mut shared = search()?;
    assert_eq!(shared.rank(a, w)?, &first);
    let (a, w) = trial(1);
    let other = rec.sample("aspect", || Ok(shared.rank(a, w)?.to_vec()))?;
    let (a, w) = trial(2);
    let narrow = rec.sample("narrow", || Ok(shared.rank(a, w)?.to_vec()))?;
    Ok(json!([candidates(&first), candidates(&other), candidates(&narrow)]))
}
