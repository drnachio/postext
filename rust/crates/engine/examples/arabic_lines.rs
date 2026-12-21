//! Inspect Arabic line measures, placed glyphs, source ownership and
//! editor queries. Read the output of migration/composed/arabic-lines.mjs.
#[path = "support/editions.rs"]
mod editions;
#[path = "support/punctuation.rs"]
mod punctuation;
pub mod support;
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{Affinity, Chapter, Document, Engine, FontFallback, Position, Result, Selection, Snapshot};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::sync::Arc;

fn open(row: &Value, text: &str) -> Result<Document> {
    let config = &row["config"];
    Document::book("Atlas", config["locale"].as_str().unwrap(), vec![Chapter::new("one.md", "", text)], config.clone())
}

fn project(doc: &Snapshot, source: &str) -> Result<Value> {
    let (mut words, mut ranges, mut ink, mut spacing) = (vec![], vec![], vec![], vec![]);
    let (mut glyphs, mut origins, mut owners) = (vec![], vec![], vec![]);
    for page in doc.pages() {
        let axes = doc.styles().page.page_to_flow(page.trim);
        for f in page.fragments.iter() {
            for l in f.lines.iter() {
                let index = words.len();
                let range = doc.line_source(f, l).unwrap().utf16();
                let b = l.exchange_bounds(axes);
                words.push(doc.exchange_line_text(f, l));
                ranges.push([range.start, range.end]);
                ink.push([b.x, b.y, b.width, b.height, b.y + l.exchange_baseline(doc.fonts())]);
                spacing.push([l.line.space_ratio, l.line.ragged_space_ratio]);
                for r in l.line.runs.iter() {
                    if l.line.run_text(r).unwrap().trim().is_empty() {
                        continue;
                    }
                    for i in r.glyphs.clone() {
                        let g = &l.line.glyphs[i];
                        let pos = f.transform.apply(l.glyph_origin(i).unwrap());
                        glyphs.push([index, usize::from(g.id)]);
                        owners.push([g.source_start, g.source_end]);
                        origins.push([pos.x, pos.y]);
                    }
                }
            }
        }
    }
    let (mut stops, mut hits, mut highlights) = (vec![], vec![], vec![]);
    for word in source.split_whitespace() {
        let i = word.as_ptr() as usize - source.as_ptr() as usize;
        let start = Position::new(0, i);
        let end = Position::new(0, i + word.len());
        for (at, affinity) in [(start, Affinity::Downstream), (end, Affinity::Upstream)] {
            let caret = doc.caret(at, affinity);
            stops.push(caret.map(|p| [p.center().x, p.center().y]));
            let hit = caret.and_then(|c| {
                let page = c.line.location.page;
                let physical = doc.hit_test(page, c.center()).and_then(|hit| match hit.target {
                    postext_engine::Target::Text(t) => Some(t),
                    _ => None,
                });
                let answer = doc.caret_at(page, c.center());
                assert_eq!(answer, physical, "{at:?} {source}");
                answer
            });
            hits.push(hit.map(|h| h.offset.utf16));
        }
        let boxes = doc.highlights(&[Selection::new(start, end)])?;
        highlights.push(
            doc.flow_regions(&boxes)
                .map(|h| {
                    let b = h.bounds;
                    [b.x, b.y, b.width, b.height]
                })
                .collect::<Vec<_>>(),
        );
    }
    Ok(json!({"words":words,"ranges":ranges,"ink":ink,"spacing":spacing,"glyphs":glyphs,
        "owners":owners,"origins":origins,"stops":stops,"hits":hits,"highlights":highlights}))
}
// The timings change the first word. Independently exercise edits
// inside the mixed word, including changes to UTF-8 length, script
// eligibility and the set of possible line breaks.
fn edit_words(engine: &Engine, row: &Value, source: &str, reference: &Snapshot) -> Result<()> {
    let old = source.strip_prefix("CC ").unwrap().strip_suffix(" BY Novum").unwrap();
    let mut session = engine.session(open(row, source)?)?;
    let first = session.compose()?;
    let mut view = first.clone();
    let mut length = old.len();
    let key = &row["key"];
    for word in ["4.1", "Book–4.2", old] {
        let next = session.edit(postext_engine::Edit::new(&view, 0, 3..3 + length, word))?;
        let text = format!("CC {word} BY Novum");
        let fresh = engine.compose(&open(row, &text)?)?;
        view = next.snapshot;
        assert!(fresh.pages().eq(view.pages()), "pages {key} {word}");
        assert_eq!(fresh.diagnostics(), view.diagnostics(), "diagnostics {key} {word}");
        assert_eq!(project(&fresh, &text)?, project(&view, &text)?, "projection {key} {word}");
        length = word.len();
    }
    assert!(reference.pages().eq(first.pages()) && reference.pages().eq(view.pages()), "restore {key}");
    Ok(())
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let start = std::time::Instant::now();
    let mut fonts = support::fonts()?;
    let naskh: Arc<[u8]> = std::fs::read(std::env::args().nth(1).expect("path to verified Noto Naskh Arabic"))?.into();
    for family in ["Noto Naskh Arabic", "Aref Ruqaa", "Ruqʿa", "Diwani", "Dīwānī", "Nastaʿlīq", "Nasta'liq"] {
        fonts.register(family, naskh.clone())?;
    }
    fonts.register(
        "Plex Arabic",
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf")
            .as_slice(),
    )?;
    fonts.register(
        "Atlas substitution",
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
    )?;
    if std::env::args().any(|a| a == "--cells") {
        fonts.register(
            "Han controls",
            include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-sc-language.ttf")
                .as_slice(),
        )?;
    }
    fonts.set_fallback(FontFallback::Declared);
    let engine = Engine::with_fonts(fonts);
    if std::env::args().any(|a| a == "--punctuation") {
        punctuation::series(&engine, std::env::args().any(|a| a == "--smoke"))?;
        return Ok(());
    }
    let edit = std::env::args().any(|a| a == "--edit-words");
    let measure = std::env::args().any(|a| a == "--measure");
    let setup = start.elapsed().as_secs_f64() * 1000.;
    let cold = std::env::args().any(|a| a == "--cold");
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line?)?;
        let source = row["markdown"].as_str().unwrap();
        let before = std::time::Instant::now();
        let view = engine.compose(&open(&row, source)?)?;
        let elapsed = before.elapsed().as_secs_f64() * 1000.;
        let mut out = json!({"key":row["key"],"observed":project(&view,source)?,
            "issues":view.diagnostics().iter().map(|d|d.code).collect::<Vec<_>>()});
        if edit {
            edit_words(&engine, &row, source, &view)?;
        }
        if row["context"] == true {
            let levels = view
                .pages()
                .flat_map(|p| p.lines())
                .flat_map(|(_, l)| {
                    l.line
                        .runs
                        .iter()
                        .filter(|r| !l.line.run_text(r).unwrap().trim().is_empty())
                        .flat_map(|r| std::iter::repeat_n(r.level, r.glyphs.len()))
                })
                .collect::<Vec<_>>();
            out["observed"]["levels"] = json!(levels);
            let mut scripts = Vec::new();
            for (_, line) in view.pages().flat_map(|p| p.lines()) {
                for run in line.line.runs.iter() {
                    if line.line.run_text(run).unwrap().trim().is_empty() {
                        continue;
                    }
                    let hint = run.script_context.as_ref().map(|s| std::str::from_utf8(s).unwrap());
                    scripts.extend(std::iter::repeat_n(hint, run.glyphs.len()));
                }
            }
            out["scripts"] = json!(scripts);
        }
        if row["divisions"] == true {
            out["observed"]["breaks"] = json!(
                view.pages()
                    .flat_map(|p| p.fragments.iter())
                    .flat_map(|f| f.lines.iter())
                    .map(|l| [l.line.hyphenated, l.line.hard_hyphen])
                    .collect::<Vec<_>>()
            );
        }
        if row["edges"] == true {
            let sides = out["observed"]["stops"]
                .as_array()
                .unwrap()
                .iter()
                .map(|centre| {
                    let x = centre[0].as_f64().unwrap();
                    let y = centre[1].as_f64().unwrap();
                    [-1e-5, 1e-5].map(|dx| {
                        view.caret_at(0, postext_engine::Point::new(x + dx, y))
                            .map(|hit| view.offset(hit.position()).unwrap().utf16)
                    })
                })
                .collect::<Vec<_>>();
            out["observed"]["sides"] = json!(sides);
        }
        if cold {
            let key = if row["context"] == true { "naskh-context-atlas" } else { "named-first" };
            assert_eq!(row["key"], key);
            out["cold"] = json!([setup, elapsed]);
        }
        if measure && row["measure"] == true {
            let change = (source.split_whitespace().next().unwrap(), row["change"].as_str().unwrap_or("الشمال"));
            out["cost"] = editions::measure(&engine, &row, &view, 101, change, "edit")?;
            let points = out["observed"]["stops"]
                .as_array()
                .unwrap()
                .iter()
                .map(|centre| postext_engine::Point::new(centre[0].as_f64().unwrap(), centre[1].as_f64().unwrap()))
                .collect::<Vec<_>>();
            let mut query = timings::Recorder::default();
            for i in 0..106 {
                if i == 5 {
                    query = timings::Recorder::default();
                }
                let hits = query.time("batch", || {
                    points
                        .iter()
                        .map(|&point| view.caret_at(0, point).map(|hit| view.offset(hit.position()).unwrap().utf16))
                        .collect::<Vec<_>>()
                });
                assert_eq!(json!(hits), out["observed"]["hits"]);
            }
            out["cost"]["queries"] = json!({"time":query.samples["batch"],"requests":query.requests["batch"],
                "bytes":query.bytes["batch"], "count":points.len()});
        }
        println!("{out}");
    }
    Ok(())
}
