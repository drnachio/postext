//! Compare interactions at sampled author positions, including wraps,
//! in the exact reference geometries of layout_probe.
mod support;
use postext_engine::{Affinity, Chapter, Document, Engine, Motion, Point, Position, Selection};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use support::px;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let e = Engine::with_fonts(support::fonts()?);
    let (mut docs, mut edges, mut ranges, mut diffs) = (0, 0, 0, 0);
    for line in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line?)?;
        let source = v["markdown"].as_str().unwrap();
        let book = Document::book(
            "Untitled",
            v["config"]["locale"].as_str().unwrap_or("en"),
            vec![Chapter::new("x.md", "", source)],
            v["config"].clone(),
        )?;
        let view = e.compose(&book)?;
        let position = |value: &Value| {
            Position::new(0, book.chapter(0).unwrap().source.at_utf16(value.as_u64().unwrap() as usize).unwrap().utf8)
        };
        let mut check = |offset: &Value, field: &str, reference: &Value, native: Value| {
            if reference != &native {
                diffs += 1;
                println!(
                    "{}",
                    json!({"id":v["id"],"offset":offset,"field":field,"expected":reference,"native":native})
                );
            }
        };
        let reference = &v["reference"]["interaction"];
        for (i, edge) in reference["edges"].as_array().unwrap().iter().enumerate() {
            let at = position(&edge[0]);
            let side = if edge[1] == "upstream" { Affinity::Upstream } else { Affinity::Downstream };
            let caret = view.caret(at, side);
            let shape =
                caret.map(|c| [c.line.location.page as i64, px(c.start.x), px(c.start.y), px(c.end.x), px(c.end.y)]);
            check(&edge[0], "caret", &edge[2], json!(shape));
            let hit = edge[2].as_array().and_then(|b| {
                let raw = &reference["points"][i];
                let point = Point::new(raw[0].as_f64().unwrap(), raw[1].as_f64().unwrap());
                view.caret_at(b[0].as_u64().unwrap() as usize, point).map(|p| p.offset.utf16)
            });
            check(&edge[0], "hit", &edge[3], json!(hit));
            for (field, index, motion) in [("previous", 4, Motion::Previous), ("next", 5, Motion::Next)] {
                let target = caret.map(|c| view.move_caret(c, motion).unwrap().caret.offset.utf16);
                check(&edge[0], field, &edge[index], json!(target));
            }
            edges += 1;
        }
        for r in reference["ranges"].as_array().unwrap() {
            let selection = Selection::new(position(&r[0]), position(&r[1]));
            let boxes = view
                .highlights(&[selection])?
                .into_iter()
                .map(|h| {
                    let b = h.bounds;
                    json!([h.location.page, px(b.x), px(b.y), px(b.width), px(b.height)])
                })
                .collect::<Vec<_>>();
            check(&r[0], "range", &r[2], json!(boxes));
            ranges += 1;
        }
        docs += 1;
    }
    eprintln!("{docs} documents, {edges} edges and hits, {ranges} selections, {diffs} differences");
    if docs == 0 || diffs > 0 {
        std::process::exit(1)
    }
    Ok(())
}
