//! Reproduce the fields of the TypeScript numbering pass.
use postext_engine::{
    BlockId, BlockKind, Chapter, Document,
    math::numbering::{Kind, Numbering},
};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut rows = Vec::new();
    for line in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line?)?;
        let source = v["markdown"].as_str().unwrap();
        let config = v["config"].clone();
        let doc = Document::book("Statements", "en", vec![Chapter::new("one.md", "", source)], config.clone())?;
        let settings = doc.resolved_styles()?;
        let c = doc.parse(0)?;
        let result = Numbering::from_chapters([&c], &settings);
        let mut targets = json!({});
        for (key, t) in result.targets() {
            let kind = if t.kind == Kind::Equation { "equation" } else { "statement" };
            targets[key] = json!({"id":key,"kind":kind,"number":t.number,"label":t.label});
        }
        let mut callouts = vec![];
        let mut equations = vec![];
        for (index, b) in c.blocks().enumerate() {
            let id = BlockId { chapter: 0, index };
            if let BlockKind::Math(tex) = &b.kind {
                equations.push(json!({"index":index,"raw":&**tex,"tagged":result.tagged(id).unwrap_or(tex),"resolved":result.resolve(tex)}));
            }
            if let Some(h) = result.statement(id) {
                callouts.push(json!({"index":index,"head":h.head,"note":h.note}));
            }
        }
        writeln!(
            out,
            "{}",
            json!({"config":config,"markdown":source,"targets":targets,"callouts":callouts,"equations":equations})
        )?;
        rows.push((settings, c));
    }
    out.flush()?;
    let mut ms = Vec::new();
    for _ in 0..101 {
        let start = std::time::Instant::now();
        for (settings, c) in &rows {
            std::hint::black_box(Numbering::from_chapters([c], settings));
        }
        ms.push(start.elapsed().as_nanos() as f64 / 1e6);
    }
    eprintln!("{}", json!({"cases":rows.len(),"msPerPass":ms}));
    Ok(())
}
