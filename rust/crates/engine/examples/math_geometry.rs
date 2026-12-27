//! Independent native measurements, with path expansion timed separately.
//! Reads migration/math-cases.py JSONL. Does not read reference metrics.
#[path = "support/allocations.rs"]
mod allocations;
use postext_engine::{
    Point,
    math::{Formula, MathFill, MathOptions},
    paint::PathElement,
};
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::io::{self, BufRead, Write};
use std::time::Instant;

fn path(elements: &[PathElement]) -> String {
    let mut d = String::new();
    let point = |s: &mut String, p: Point| write!(s, "{} {}", p.x, p.y).unwrap();
    for item in elements {
        match *item {
            PathElement::Move(p) => {
                d.push('M');
                point(&mut d, p);
            }
            PathElement::Line(p) => {
                d.push('L');
                point(&mut d, p);
            }
            PathElement::Quad(p, q) => {
                d.push('Q');
                point(&mut d, p);
                d.push(' ');
                point(&mut d, q);
            }
            PathElement::Cubic(p, q, r) => {
                d.push('C');
                point(&mut d, p);
                d.push(' ');
                point(&mut d, q);
                d.push(' ');
                point(&mut d, r);
            }
            PathElement::Close => d.push('Z'),
        }
    }
    d
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let mut v: Value = serde_json::from_str(&line?)?;
        let options = MathOptions {
            em: v["em"].as_f64().unwrap_or(16.),
            line_height: Some(v["lineBoxPx"].as_f64().unwrap_or(20.)),
            measure: Some(v["containerWidthPx"].as_f64().unwrap_or(480.)),
        };
        let tex = v["tex"].as_str().ok_or("missing tex")?;
        let display = v["display"] == true;
        let alloc = allocations::totals();
        let start = Instant::now();
        let result = Formula::inspect(tex, display).and_then(|formula| formula.layout(options));
        let layout_ms = start.elapsed().as_secs_f64() * 1000.;
        let mid = allocations::totals();
        let mut paths = Vec::new();
        match result {
            Ok(b) => {
                let t = Instant::now();
                b.paths(|fill, e| {
                    let fill = match fill {
                        MathFill::Error => "red".into(),
                        MathFill::Rgb([r, g, b]) => format!("#{r:02x}{g:02x}{b:02x}"),
                        _ => "currentColor".into(),
                    };
                    paths.push(json!({"d":path(e),"fill":fill}));
                });
                let end = Instant::now();
                v["pathsMs"] = json!(end.duration_since(t).as_secs_f64() * 1000.);
                v["coldMs"] = json!(end.duration_since(start).as_secs_f64() * 1000.);
                v["widthPx"] = json!(b.width);
                v["heightPx"] = json!(b.height());
                v["ascentPx"] = json!(b.ascent);
                v["depthPx"] = json!(b.depth);
                v["scale"] = json!(b.scale);
                v["viewBox"] = json!({"minX":b.view_box.x,"minY":b.view_box.y,"width":b.view_box.width,"height":b.view_box.height});
            }
            Err(e) => v["error"] = json!(e.to_string()),
        }
        v["paths"] = Value::Array(paths);
        v["layoutMs"] = json!(layout_ms);
        v["requests"] = json!(mid.0 - alloc.0);
        v["bytes"] = json!(mid.1 - alloc.1);
        writeln!(out, "{v}")?;
    }
    Ok(())
}
