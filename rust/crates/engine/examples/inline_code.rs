//! Inspect real line, label, face and source geometry for inline code.
//! Read the controls from migration/composed/inline-code.mjs on stdin.
#[path = "support/editions.rs"]
mod editions;
pub mod support;
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{Chapter, Color, Document, Engine, FontDescriptor, Result, Snapshot};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::path::Path;
use std::sync::Arc;

fn open(row: &Value, text: &str) -> Result<Document> {
    Document::book("Rivers", "en", vec![Chapter::new("one.md", "", text)], row["config"].clone())
}
fn visible(c: Color) -> Option<String> {
    (c.a != 0).then(|| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b))
}
fn project(doc: &Snapshot, row: &Value) -> Value {
    let (mut words, mut ranges, mut ink, mut chips, mut faces) = (vec![], vec![], vec![], vec![], vec![]);
    let color = row["config"]["codeStyle"]["inline"].get("color").is_some();
    for page in doc.pages() {
        let axes = doc.styles().page.page_to_flow(page.trim);
        for f in page.fragments.iter() {
            for l in f.lines.iter() {
                let i = words.len();
                let b = l.exchange_bounds(axes);
                let baseline = b.y + l.exchange_baseline(doc.fonts());
                let s = doc.line_source(f, l).unwrap().utf16();
                words.push(json!([page.index, doc.exchange_line_text(f, l)]));
                ranges.push([s.start, s.end]);
                ink.push([b.x, b.y, b.width, b.height, baseline]);
                let mut boxes = l
                    .line
                    .runs
                    .iter()
                    .filter_map(|r| {
                        let c = r.chip.as_deref()?;
                        (c.style.as_ref() == "__postext-code").then_some((r, c))
                    })
                    .collect::<Vec<_>>();
                boxes.sort_by_key(|(r, _)| r.text.start);
                for (r, c) in boxes {
                    let label = c.label.as_ref().unwrap();
                    let fg = label.line.runs.first().filter(|_| color).and_then(|run| visible(run.color));
                    chips.push(json!([
                        i,
                        c.text(),
                        r.advance,
                        c.width,
                        c.ascent,
                        c.descent,
                        c.padding,
                        c.border,
                        c.radius,
                        visible(c.background),
                        visible(c.stroke),
                        fg
                    ]));
                    let runs = label
                        .line
                        .runs
                        .iter()
                        .map(|run| {
                            let d = doc.fonts().get(run.font).unwrap().descriptor();
                            json!([
                                &label.text()[run.text.clone()],
                                d.family.as_ref(),
                                d.weight,
                                d.italic,
                                run.size,
                                run.advance
                            ])
                        })
                        .collect::<Vec<_>>();
                    faces.push(json!([i, r.start, runs]));
                }
            }
        }
    }
    json!({"words":words,"ranges":ranges,"ink":ink,"chips":chips,"faces":faces})
}
fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut fonts = support::fonts()?;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/postext-pdf/src/__tests__/fixtures");
    for (name, path) in [
        ("Plex Arabic", "bidi/IBMPlexSansArabic-Regular.ttf"),
        ("Plex Hebrew", "bidi/IBMPlexSansHebrew-Regular.ttf"),
        ("Noto Serif JP", "cjk/noto-serif-jp-vertical.ttf"),
    ] {
        let data: Arc<[u8]> = std::fs::read(fixtures.join(path))?.into();
        for weight in [400, 700] {
            for italic in [false, true] {
                fonts.register(FontDescriptor::new(name).style(weight, italic), data.clone())?;
            }
        }
    }
    let engine = Engine::with_fonts(fonts);
    let measure = std::env::args().any(|a| a == "--measure");
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line?)?;
        let view = engine.compose(&open(&row, row["markdown"].as_str().unwrap())?)?;
        let mut out = json!({"key":row["key"],"observed":project(&view,&row),
          "issues":view.diagnostics().iter().map(|d|d.code).collect::<Vec<_>>()});
        if measure && row["measure"] == true {
            out["cost"] = editions::measure(&engine, &row, &view, 101, ("echo", "print"), "edit")?;
        }
        println!("{out}");
    }
    Ok(())
}
