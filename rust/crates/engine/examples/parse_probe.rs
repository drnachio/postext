//! Print a projection for differential tests only. No engine call needs JSON.
use postext_engine::{BlockKind, Inline, ParsedChapter, Parser, Source, SourceRange, markup::ListKind};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::time::Instant;

fn project(chapter: &ParsedChapter, index: usize) -> Value {
    let b = chapter.block(index).unwrap();
    let range = chapter.range(index).unwrap();
    let from = range.start.utf16 - chapter.front.body.utf16;
    let end = range.end.utf16 - chapter.front.body.utf16;
    let mut r = json!({"type":b.kind.name(),"text":&*b.text.value,"sourceStart":from,"sourceEnd":end});
    match &b.kind {
        BlockKind::Heading(n) => {
            r["level"] = json!(n);
            r["attrs"] = json!(&b.attrs);
        }
        BlockKind::Resource(id) => r["resourceId"] = json!(&**id),
        BlockKind::Math(tex) => r["tex"] = json!(&**tex),
        BlockKind::ListItem(kind, depth, start) => {
            r["listKind"] = json!(match kind {
                ListKind::Bullet => "unordered",
                ListKind::Ordered => "ordered",
                ListKind::Task(_) => "task",
            });
            r["depth"] = json!(depth);
            if let Some(n) = start {
                r["startNumber"] = json!(n);
            }
            if let ListKind::Task(checked) = kind {
                r["checked"] = json!(checked);
            }
        }
        BlockKind::Directive(name) => {
            r["directiveName"] = json!(&**name);
            r["directiveAttrs"] = json!(&b.attrs);
        }
        BlockKind::Begin(name) => {
            r["containerName"] = json!(&**name);
            r["containerAttrs"] = json!(&b.attrs);
        }
        BlockKind::End(name) => r["containerName"] = json!(&**name),
        _ => (),
    }
    if b.continues {
        r["continuesParagraph"] = json!(true);
    }
    if let Some(id) = &b.footnote {
        r["footnoteDef"] = json!(&**id);
    }
    if b.text.units() > 0 {
        let map = (0..b.text.units()).map(|i| from + b.text.original(i).unwrap()).collect::<Vec<_>>();
        r["sourceMap"] = json!(map);
        r["marks"] = json!(
            b.text
                .spans
                .iter()
                .map(|s| (s.range.end, s.marks.bold, s.marks.italic, s.marks.underline, s.marks.strike))
                .collect::<Vec<_>>()
        );
        r["inline"] = json!(b.text.spans.iter().flat_map(inline).collect::<Vec<_>>());
    }
    if !b.annotations.is_empty() {
        r["annotations"] =
            json!(b.annotations.iter().map(|a| json!([&*a.name, &*a.label, a.attrs])).collect::<Vec<_>>());
    }
    r
}

/// What a span says besides its words, as `[start, end, kind, value]`.
fn inline(s: &postext_engine::markup::Span) -> Vec<Value> {
    let mut out = vec![];
    let mut add = |kind: &str, value: &str| out.push(json!([s.range.start, s.range.end, kind, value]));
    match &s.role {
        Inline::Code => add("code", ""),
        Inline::Reference(id) => add("ref", id),
        Inline::Footnote(id) => add("note", id),
        Inline::Math(tex) => add("math", tex),
        Inline::Citation(raw) => add("cite", raw),
        Inline::Ruby(rt, _) => add("ruby", rt),
        // The field of an exercise is a chip in 1.x.
        Inline::Object(kind, label) if matches!(&**kind, "chip" | "gap" | "conum") => add("chip", label),
        Inline::Object(kind, _) => add(kind, s.attrs.get("color").map_or("", |c| c)),
        Inline::Mark(name) if matches!(&**name, "sub" | "sup") => add("script", name),
        _ => (),
    }
    if let Some(url) = s.hyperlink() {
        add("link", url);
    }
    if let Some(style) = &s.marks.character {
        add("style", style);
    }
    if s.marks.small_caps || matches!(&s.role, Inline::Mark(name) if &**name == "smallcaps") {
        add("smallcaps", "");
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut parser = Parser::new();
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut elapsed = 0.0;
    let (mut chapters, mut blocks, mut errors) = (0, 0, 0);
    for line in io::stdin().lock().lines() {
        let data: Value = serde_json::from_str(&line?)?;
        for (index, chapter) in data["chapters"].as_array().unwrap().iter().enumerate() {
            let src = Source::new(chapter["markdown"].as_str().unwrap());
            let mut row = json!({"file":data["file"],"request":data["request"],"chapter":chapter["file"]});
            let start = Instant::now();
            let result = parser.read(index, &src, &data["config"]);
            let ms = start.elapsed().as_secs_f64() * 1000.;
            elapsed += ms;
            chapters += 1;
            row["elapsed"] = ms.into();
            match result {
                Ok(parsed) => {
                    blocks += parsed.len();
                    row["contentOffset"] = parsed.front.body.utf16.into();
                    row["blocks"] = Value::Array((0..parsed.len()).map(|i| project(&parsed, i)).collect());
                    row["issues"] = json!(parsed.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>());
                    let body = parsed.front.body.utf16;
                    let place =
                        |r: &SourceRange| (r.start.utf16 as i64 - body as i64, r.end.utf16 as i64 - body as i64);
                    let places = parsed.diagnostics.iter().filter_map(|d| Some((d.code, place(d.source.as_ref()?))));
                    row["places"] = json!(places.map(|(code, (a, b))| json!([code, a, b])).collect::<Vec<_>>());
                }
                Err(e) => {
                    errors += 1;
                    row["error"] = json!(e.to_string());
                }
            }
            serde_json::to_writer(&mut output, &row)?;
            writeln!(output)?;
        }
    }
    output.flush()?;
    eprintln!(
        "{}",
        json!({"backend":"rust","chapters":chapters,"blocks":blocks,"errors":errors,"milliseconds":elapsed})
    );
    Ok(())
}
