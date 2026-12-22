//! Project the in-memory results to the pinned 1.x lettering transcript.
use postext_engine::{
    Document, Result,
    comics::lettering::{
        Baseline, BreakPoint, BreakPolicy, Breaker, CjkLineBreakLevel, LetterText, Marks, Orientation, Preparer,
        TextPolicy,
    },
};
use serde_json::{Value, json};

pub(super) fn candidates(points: &[BreakPoint]) -> Value {
    points
        .iter()
        .map(|b| {
            let mut v = json!({"end":b.end,"next":b.next,"penalty":b.penalty,"forced":b.forced});
            if b.in_word {
                v["inWord"] = true.into();
            }
            v
        })
        .collect()
}

fn mark(m: &Marks) -> Value {
    let mut v = json!({"bold":m.bold,"italic":m.italic});
    if let Some(b) = m.baseline {
        v["script"] = if b == Baseline::Super { "sup" } else { "sub" }.into();
    }
    if let Some(orientation) = m.orientation {
        let token = match orientation {
            Orientation::Upright => "upright",
            Orientation::Sideways => "sideways",
            Orientation::Combined(id) => {
                v["orientId"] = id.into();
                "tcy"
            }
        };
        v["orient"] = token.into();
    }
    if let Some(r) = &m.ruby {
        v["ruby"] = json!({"id":r.id,"text":r.text.as_ref(),"group":r.group});
    }
    v
}

pub(super) fn show(t: &LetterText, base: usize) -> Value {
    let spans: Value = t.runs().iter().flat_map(|run| std::iter::repeat_n(mark(&run.marks), run.units.len())).collect();
    let source: Value = t.sources().iter().map(|n| Value::from(base + n)).collect();
    json!({"text":t.text(),"style":spans,"source":source})
}

pub(super) trait Timer {
    /// Call with false to prepare outside the sample, then true in the timed region.
    fn transition<T: PartialEq + std::fmt::Debug>(
        &mut self,
        key: &'static str,
        run: impl FnMut(bool) -> Result<T>,
    ) -> Result<T>;
    fn sample<T: PartialEq + std::fmt::Debug>(&mut self, key: &'static str, f: impl FnMut() -> Result<T>) -> Result<T>;
}

#[cfg(target_arch = "wasm32")]
impl Timer for () {
    fn transition<T: PartialEq + std::fmt::Debug>(
        &mut self,
        _: &'static str,
        mut run: impl FnMut(bool) -> Result<T>,
    ) -> Result<T> {
        run(false)?;
        run(true)
    }
    fn sample<T: PartialEq + std::fmt::Debug>(
        &mut self,
        _: &'static str,
        mut f: impl FnMut() -> Result<T>,
    ) -> Result<T> {
        f()
    }
}

pub(super) fn project(row: &Value, rec: &mut impl Timer) -> Result<Value> {
    let doc = Document::markdown(row["text"].as_str().unwrap());
    let chapter = doc.parse(0)?;
    let mut items = Vec::new();
    for (index, script) in chapter.comics() {
        let base = chapter.range(index).unwrap().start.utf16;
        for panel in &script.panels {
            items.extend(panel.items.iter().map(|item| (base, item)));
        }
    }
    let bases: Vec<usize>;
    let raw = if let Some(spans) = row["spans"].as_array() {
        let parts: Vec<_> = spans
            .iter()
            .map(|s| {
                (
                    s["text"].as_str().unwrap(),
                    Marks {
                        bold: s["bold"].as_bool().unwrap(),
                        italic: s["italic"].as_bool().unwrap(),
                        ..Default::default()
                    },
                )
            })
            .collect();
        let source: Vec<usize> = serde_json::from_value(row["sourceMap"].clone()).unwrap();
        bases = vec![0];
        rec.sample("read", || {
            let mut item = LetterText::default();
            let mut at = 0;
            for (s, m) in &parts {
                let end = at + s.encode_utf16().count();
                item.append(s, m, &source[at..end])?;
                at = end;
            }
            Ok(vec![item])
        })?
    } else {
        bases = items.iter().map(|r| r.0).collect();
        rec.sample("read", || items.iter().map(|&(_, item)| LetterText::read(item)).collect::<Result<Vec<_>>>())?
    };
    let locale = row["locale"].as_str().unwrap();
    let vertical = row["vertical"].as_bool().unwrap();
    let policies = [
        TextPolicy { locale, vertical, ..Default::default() },
        TextPolicy {
            locale,
            vertical: !vertical,
            uppercase: true,
            double_dash: true,
            drop_final_stop: Some(false),
            preserve_emphasis: true,
            ..Default::default()
        },
    ];
    let values = rec.sample("prepare", || {
        let mut prep = Preparer::default();
        Ok(policies.map(|policy| raw.iter().map(|text| prep.prepare(text, policy)).collect::<Vec<_>>()))
    })?;
    let japanese = locale.split(['-', '_']).next() == Some("ja");
    let levels = if japanese {
        [CjkLineBreakLevel::JaStrict, CjkLineBreakLevel::JaVeryStrict]
    } else {
        [CjkLineBreakLevel::Gb, CjkLineBreakLevel::Strict]
    };
    let extract = |word_hints| {
        let mut breaker = Breaker::default();
        Ok(std::array::from_fn::<_, 2, _>(|i| {
            let policy = BreakPolicy { level: levels[i], japanese, word_hints, ..Default::default() };
            values[i].iter().map(|x| breaker.breaks(x, policy)).collect::<Vec<_>>()
        }))
    };
    let breaks = rec.sample("breaks", || extract(true))?;
    let simple = rec.sample("simple", || extract(false))?;
    let markup = rec.sample("markup", || {
        values
            .iter()
            .map(|rows| rows.iter().map(|v| v.markup(0..v.sources().len())).collect::<Result<Vec<_>>>())
            .collect::<Result<Vec<_>>>()
    })?;
    let read: Value = raw.iter().zip(&bases).map(|(item, base)| show(item, *base)).collect();
    let controls: Value = values
        .iter()
        .enumerate()
        .map(|(i, group)| {
            group
                .iter()
                .enumerate()
                .map(|(j, item)| {
                    json!({
                        "prepared":show(item,bases[j]),
                        "marked":item.has_marks(0..item.sources().len()),
                        "markup":markup[i][j],"breaks":candidates(&breaks[i][j]),"simple":candidates(&simple[i][j])
                    })
                })
                .collect::<Value>()
        })
        .collect();
    Ok(json!({"read":read,"controls":controls}))
}
