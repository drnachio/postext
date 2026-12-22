//! Measure the chapter parser on the same inputs as the comic authoring API.
//! Keep parsing, the projection and NDJSON transport separate.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{BlockKind, Document, ParsedChapter};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use timings::Recorder;

#[path = "support/comic_split.rs"]
mod split;
use postext_engine::{
    Inline, Point,
    comics::{Kind, Placement, Properties, Role, Script, Utterance, Writing},
};
use std::ops::Range;

fn attrs(p: &Properties, base: usize, ranges: bool) -> Value {
    let mut sources = json!({});
    for (key, r) in &p.sources {
        sources[key] = json!(base + r.start..base + r.end);
    }
    let mut v = json!({"attrs":p.values,"attrSources":sources});
    if ranges && let Some(range) = &p.range {
        v["attrsStart"] = (base + range.start).into();
        v["attrsEnd"] = (base + range.end).into();
    }
    v
}

fn point(p: Point) -> Value {
    json!({"x":p.x,"y":p.y})
}

fn item(i: &Utterance, base: usize) -> Value {
    let mut v = attrs(&i.properties, base, true);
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
    v["key"] = json!(i.key);
    v["role"] = match i.role {
        Role::Speech => "speech",
        Role::Caption => "caption",
        Role::Note => "note",
        Role::Sound => "sfx",
    }
    .into();
    v["styleFlags"] = json!(i.styles);
    v["sourceStart"] = (base + i.source().start).into();
    v["sourceEnd"] = (base + i.source().end).into();
    v["keyStart"] = (base + i.label.start).into();
    v["keyEnd"] = (base + i.label.end).into();
    v["textStart"] = (base + i.content.start).into();
    v["textEnd"] = (base + i.content.end).into();
    v["text"] = i.text.value.as_ref().into();
    v["spans"] = spans.into();
    v["sourceMap"] = (0..i.text.units()).map(|n| Value::from(base + i.original(n).unwrap())).collect();
    if i.stray {
        v["stray"] = true.into();
    }
    if let Some(position) = i.placement() {
        match position {
            Placement::At(p) => v["at"] = point(p),
            Placement::Keyword(k) => v["atKeyword"] = k.into(),
        }
    }
    if let Some(p) = i.target() {
        v["to"] = point(p);
    }
    if let Some(w) = i.writing() {
        v["writingMode"] = if w == Writing::Vertical { "vertical" } else { "horizontal" }.into();
    }
    for (k, t) in [
        ("style", i.style()),
        ("speaker", i.speaker()),
        ("tail", i.tail()),
        ("color", i.properties.get("color")),
        ("font", i.properties.get("font")),
    ] {
        if let Some(t) = t.filter(|t| !t.is_empty()) {
            v[k] = t.into();
        }
    }
    for (k, n) in [("rotate", i.rotation()), ("skew", i.skew()), ("size", i.size())] {
        if let Some(n) = n {
            v[k] = n.into();
        }
    }
    for k in ["join", "break"] {
        if let Some(flag) = i.properties.flag(k) {
            v[k] = flag.into();
        }
    }
    v
}

fn fence(s: &Script, n: usize, base: usize) -> Value {
    let shift = |r: &Range<usize>| base + r.start..base + r.end;
    let mut v = attrs(&s.properties, base, true);
    v["kind"] = if s.kind == Kind::Page { "page" } else { "strip" }.into();
    v["fenceIndex"] = n.into();
    v["sourceStart"] = base.into();
    v["sourceEnd"] = (base + s.length.utf16).into();
    v["closed"] = s.closed.into();
    if let Some(x) = s.properties.values.get("split") {
        v["split"] = json!(x);
    }
    v["splitParse"] = split::parsed(&s.split, &|r| shift(&s.split_units(r)));
    v["stray"] = s.stray.iter().map(|r| json!(shift(r))).collect();
    v["panels"] = s
        .panels
        .iter()
        .enumerate()
        .map(|(index, p)| {
            let mut x = attrs(&p.properties, base, false);
            x["index"] = index.into();
            x["sourceStart"] = (base + p.source.start).into();
            x["sourceEnd"] = (base + p.source.end).into();
            x["lineStart"] = (base + p.header.start).into();
            x["lineEnd"] = (base + p.header.end).into();
            if let Some(text) = &p.text {
                x["text"] = json!(shift(text));
            }
            if p.header.is_empty() {
                x["implicit"] = true.into();
            }
            x["items"] = p.items.iter().map(|i| item(i, base)).collect();
            x
        })
        .collect();
    v
}
fn control(parsed: &ParsedChapter) -> Value {
    parsed
        .comics()
        .enumerate()
        .map(|(n, (index, script))| fence(script, n, parsed.range(index).unwrap().start.utf16))
        .collect()
}

fn blocks(parsed: &ParsedChapter) -> Value {
    let labels: Vec<_> = parsed
        .blocks()
        .map(|block| match &block.kind {
            BlockKind::Begin(n) | BlockKind::End(n) | BlockKind::Directive(n) => format!("{}/{}", block.kind.name(), n),
            _ => block.kind.name().to_owned(),
        })
        .collect();
    json!({"blocks":labels,"diagnostics":parsed.diagnostics.iter().map(|d|d.code).collect::<Vec<_>>()})
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let count = if std::env::args().any(|a| a == "--smoke") { 1 } else { 101 };
    for row in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&row?)?;
        let raw = v["text"].as_str().ok_or("missing Markdown")?;
        let doc = Document::markdown(raw);
        let mut parsed = doc.parse(0)?;
        for _ in 1..5 {
            parsed = doc.parse(0)?;
        }
        let expected = blocks(&parsed);
        let original = control(&parsed);
        let mut rec = Recorder::default();
        for _ in 0..count {
            let other = rec.time("chapter", || doc.parse(0))?;
            assert_eq!(other.len(), parsed.len());
            assert_eq!(other.diagnostics, parsed.diagnostics);
            parsed = other;
        }
        assert_eq!(blocks(&parsed), expected);
        assert_eq!(control(&parsed), original);
        let starts: Vec<_> = parsed.comics().map(|(index, _)| parsed.range(index).unwrap().start.utf8).collect();
        if !starts.is_empty() {
            let read =
                || starts.iter().map(|&at| Script::parse(&raw[at..])).collect::<postext_engine::Result<Vec<_>>>();
            for _ in 0..5 {
                std::hint::black_box(read()?);
            }
            for _ in 0..count {
                let fences = rec.time("fences", read)?;
                assert!(fences.iter().all(Option::is_some));
            }
        }
        println!(
            "{}",
            json!({"key":v["key"],"parsed":expected,"control":original,
            "ms":rec.samples,"requests":rec.requests,"bytes":rec.bytes})
        );
    }
    Ok(())
}
