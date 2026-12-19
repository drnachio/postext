//! Match physical pages in a whole publication to the existing book API.
mod support;
use postext_engine::{
    Engine, OpenOptions, PlacedLine, Rect, Snapshot,
    vdt::{Decoration, LineRole, Object},
};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::path::Path;
use support::px;
fn rect(b: Rect) -> [i64; 4] {
    [px(b.x), px(b.y), px(b.width), px(b.height)]
}
fn label(line: &PlacedLine) -> Value {
    let [x, y, w, h] = rect(line.bounds);
    json!([line.text(), x, y, w, h, px(line.baseline())])
}
fn project(book: &Snapshot) -> Value {
    let (mut pages, mut body, mut lines, mut objects, mut captions, mut cells, mut furniture) =
        (vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    let mut columns = vec![];
    for page in book.pages() {
        let p = page.index;
        let [x, y, w, h] = rect(page.content);
        pages.push(json!([p, page.label.as_ref(), px(page.bounds.width), px(page.bounds.height), x, y, w, h]));
        for col in page.columns.iter() {
            let [x, y, w, h] = rect(col.flow_bounds);
            columns.push(json!([p, col.index, x, y, w, h, px(col.used)]));
        }
        for decoration in page.decorations.iter() {
            match decoration {
                Decoration::Fill(b, _) => {
                    let [x, y, w, h] = rect(*b);
                    furniture.push(json!([p, "rule", x, y, w, h]));
                }
                Decoration::Text(l) if !l.text().is_empty() => {
                    furniture.push(json!([p, l.text(), px(l.origin().x), px(l.baseline()), px(l.line.natural)]))
                }
                _ => (),
            }
        }
        for f in page.fragments.iter() {
            let (c, i, col) = (f.block.chapter, f.block.index, f.column);
            let [x, y, w, h] = rect(f.bounds);
            if let Some(obj) = f.object.as_deref() {
                let bounds = match obj {
                    Object::Image(img) => img.bounds,
                    Object::Table(t) => {
                        for cell in t.cells.iter() {
                            let [x, y, w, h] = rect(cell.bounds);
                            cells.push(json!([
                                p,
                                cell.row,
                                cell.column,
                                cell.row_span,
                                cell.column_span,
                                cell.header,
                                x,
                                y,
                                w,
                                h,
                                f.lines[cell.lines.clone()].iter().map(label).collect::<Vec<_>>()
                            ]));
                        }
                        t.bounds
                    }
                    Object::Vector { bounds, .. } => *bounds,
                    _ => continue,
                };
                let [a, b, d, e] = rect(bounds);
                objects.push(json!([p, col, f.anchor.as_deref(), x, y, w, h, a, b, d, e]));
                for l in f.lines.iter().filter(|l| l.role == LineRole::Caption) {
                    let [x, y, w, h] = rect(l.bounds);
                    captions.push(json!([p, l.text(), x, y, w, h, px(l.baseline())]));
                }
            } else {
                body.push(json!([c, p, col, i, x, y, w, h]));
                for l in f.lines.iter().filter(|l| l.role != LineRole::Marker) {
                    let r = book.line_source(f, l).map(|s| s.utf16()).unwrap_or_default();
                    let [x, y, w, h] = rect(l.bounds);
                    lines.push(json!([
                        c,
                        p,
                        col,
                        i,
                        l.text(),
                        r.start,
                        r.end,
                        x,
                        y,
                        w,
                        h,
                        px(l.baseline()),
                        l.line.hyphenated
                    ]));
                }
            }
        }
    }
    json!({"pages":pages,"columns":columns,"body":body,"lines":lines,"objects":objects,"captions":captions,"cells":cells,"furniture":furniture})
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::with_fonts(support::fonts()?);
    let mut total = 0;
    for row in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&row?)?;
        let path = Path::new(v["file"].as_str().ok_or("missing path")?);
        let doc = if path.is_dir() {
            OpenOptions::default().from_directory(path)?
        } else {
            engine.open(std::fs::read(path)?)?
        };
        let native = engine.compose(&doc)?;
        let result = project(&native);
        let mut count = 0;
        for (name, expected) in v["reference"].as_object().ok_or("missing reference")? {
            let actual = &result[name];
            let n = actual.as_array().unwrap().len().max(expected.as_array().unwrap().len());
            for i in 0..n {
                if actual[i] != expected[i] {
                    println!(
                        "{}",
                        json!({"file":v["file"],"field":name,"index":i,"expected":expected[i],"native":actual[i]})
                    );
                    count += 1;
                }
            }
        }
        let codes: Vec<_> = native.diagnostics().iter().map(|d| d.code).collect();
        eprintln!(
            "{} · {} pages · {} lines · {count} differences · warnings {:?} vs {}",
            doc.name(),
            native.page_count(),
            result["lines"].as_array().unwrap().len(),
            codes,
            v["warnings"]
        );
        total += count;
    }
    if total > 0 {
        std::process::exit(1)
    }
    Ok(())
}
