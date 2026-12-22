//! Compare the logical baseline and the physical origin of the first A
//! in a sideways word. See migration/composed/vertical-axis.mjs.
#[path = "support/editions.rs"]
mod editions;
pub mod support;
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{Chapter, Command, Document, Engine, FontDescriptor, Point, Result, Snapshot, Transform};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::path::Path;

fn open(row: &Value, text: &str) -> Result<Document> {
    Document::book(
        "Rivers",
        row["config"]["locale"].as_str().unwrap(),
        vec![Chapter::new("one.md", "", text)],
        row["config"].clone(),
    )
}

fn project(doc: &Snapshot, upright: bool) -> Value {
    let (mut marks, mut cells) = (vec![], vec![]);
    let (mut text, mut ranges, mut boxes, mut baselines, mut origins) = (vec![], vec![], vec![], vec![], vec![]);
    let mut missing = 0;
    for page in doc.pages() {
        let axes = doc.styles().page.page_to_flow(page.trim);
        for f in page.fragments.iter() {
            for l in f.lines.iter() {
                let b = l.exchange_bounds(axes);
                let source = doc.line_source(f, l).unwrap().utf16();
                text.push(json!([page.index, doc.exchange_line_text(f, l)]));
                ranges.push([source.start, source.end]);
                boxes.push([b.x, b.y, b.width, b.height]);
                baselines.push(b.y + l.exchange_baseline(doc.fonts()));
            }
        }
        let mut transforms = vec![];
        let mut transform = Transform::IDENTITY;
        for cmd in doc.display_list(page.index).unwrap().commands {
            match cmd {
                Command::Push(group) => {
                    transforms.push(transform);
                    transform = group.transform.then(transform);
                }
                Command::Pop => transform = transforms.pop().unwrap(),
                Command::Glyphs(letters) => {
                    missing += letters.glyphs.iter().filter(|g| g.id == 0).count();
                    if upright {
                        for g in letters.glyphs {
                            let pt = letters.placement(g).then(transform).apply(Point::ZERO);
                            cells.push(json!([
                                pt.x,
                                pt.y,
                                letters.run.rotation,
                                letters.run.scale.x,
                                g.id,
                                g.source_start,
                                g.source_end,
                                g.advance
                            ]));
                        }
                    }
                    if letters.text.contains(['—', '―']) {
                        let base = letters.glyphs[0].cluster;
                        for glyph in letters.glyphs {
                            let Some(ch @ (0x2014 | 0x2015)) =
                                letters.text.encode_utf16().nth((glyph.cluster - base) as usize)
                            else {
                                continue;
                            };
                            let pt = letters.placement(glyph).then(transform).apply(Point::new(0., 0.));
                            marks.push(json!([
                                ch,
                                pt.x,
                                pt.y,
                                letters.run.rotation,
                                letters.run.scale.x,
                                glyph.source_start,
                                glyph.source_end,
                                glyph.advance
                            ]));
                        }
                    }
                    if letters.text.contains('A') {
                        let glyph = letters.glyphs.first().unwrap();
                        let n = letters.text.split_once('A').unwrap().0.encode_utf16().count() as u32;
                        let a = letters.glyphs.iter().find(|g| g.cluster == glyph.cluster + n).unwrap();
                        let placement = letters.placement(a).then(transform);
                        let pt = placement.apply(Point::new(0., 0.));
                        let tip = placement.apply(Point::new(100., 0.));
                        origins.push(json!([page.index, pt.x, pt.y, tip.y > pt.y]));
                    }
                }
                _ => {}
            }
        }
        assert!(transforms.is_empty());
    }
    assert_eq!(origins.len(), 1);
    let mut out = json!({"observed":{"text":text,"ranges":ranges,"boxes":boxes,"baselines":baselines,"origins":origins},"missing":missing});
    if upright {
        out["cells"] = Value::Array(cells);
    }
    if !marks.is_empty() {
        out["marks"] = Value::Array(marks)
    }
    out
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut fonts = support::fonts()?;
    let cache = std::env::args().nth(1).expect("font directory");
    let upright = std::env::args().any(|a| a == "--upright");
    let dashes = std::env::args().any(|a| a == "--dashes");
    let mut faces = vec![
        ("Klee One", "klee-one", 400),
        ("Klee One", "klee-one", 600),
        ("Zen Maru Gothic", "zen-maru-gothic", 400),
        ("Zen Maru Gothic", "zen-maru-gothic", 700),
    ];
    if dashes || upright {
        faces.push(("Noto Sans KR", "noto-sans-kr", 400));
        for weight in [400, 700] {
            faces.push(("Noto Serif JP", "noto-serif-jp", weight));
            faces.push(("Noto Serif SC", "noto-serif-sc", weight));
        }
    }
    for (family, dir, weight) in faces {
        let data = std::fs::read(Path::new(&cache).join(dir).join(format!("{weight}-normal.ttf")))?;
        let mut desc = FontDescriptor::new(family).style(weight, false);
        desc.redistributable = true;
        fonts.register(desc, data)?;
    }
    let engine = Engine::with_fonts(fonts);
    let measure = std::env::args().any(|a| a == "--measure");
    #[cfg(feature = "pdf")]
    let output = std::env::args().skip_while(|a| a != "--pdf").nth(1);
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line?)?;
        let view = engine.compose(&open(&row, row["markdown"].as_str().unwrap())?)?;
        let mut result = project(&view, upright);
        result["key"] = row["key"].clone();
        if measure && row["measure"] == true {
            let change = if upright {
                ("の", "と")
            } else if dashes {
                if row["markdown"].as_str().unwrap().contains('—') { ("——", "—") } else { ("――", "―") }
            } else {
                ("ABC", "ADC")
            };
            result["cost"] = editions::measure(&engine, &row, &view, 101, change, "edit")?;
        }
        #[cfg(feature = "pdf")]
        if let Some(dir) = &output {
            use postext_engine::{CancellationToken, ExportOptions, Format};
            let options = ExportOptions { embed_fonts: true, ..Default::default() };
            let pdf = view.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {})?;
            let key = row["key"].as_str().unwrap();
            assert!(key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
            std::fs::write(Path::new(dir).join(format!("{key}.pdf")), pdf.bytes)?;
        }
        println!("{result}");
    }
    Ok(())
}
