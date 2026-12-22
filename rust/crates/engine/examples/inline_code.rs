//! Inspect real line, label, face and source geometry for inline code.
//! Read the controls from migration/composed/inline-code.mjs on stdin.
#[path = "support/editions.rs"]
mod editions;
#[path = "support/joint_edits.rs"]
mod joint_edits;
#[path = "support/line_directions.rs"]
mod line_directions;
pub mod support;
#[path = "support/timings.rs"]
mod timings;
#[path = "support/trimmed_ends.rs"]
mod trimmed_ends;
#[path = "support/word_cuts.rs"]
mod word_cuts;
use postext_engine::{Chapter, Color, Document, Engine, FontDescriptor, Result, Snapshot};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::path::Path;
use std::sync::Arc;

fn open(row: &Value, text: &str) -> Result<Document> {
    if let Some(resources) = row.get("resources") {
        use postext_engine::{CONFIG_VERSION, OpenOptions};
        let manifest = json!({"id":"prices","name":"Rivers","version":2,"locale":"en","configVersion":CONFIG_VERSION,
            "chapters":[{"file":"one.md","title":""}],"config":row["config"],"resources":resources});
        return OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", text)], Default::default());
    }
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
                let s = doc.exchange_line_source(f, l).unwrap().utf16();
                words.push(json!([page.index, doc.exchange_line_text(f, l)]));
                ranges.push([s.start, s.end]);
                ink.push([b.x, b.y, b.width, b.height, baseline]);
                let mut boxes = l.line.code_boxes().iter().enumerate().collect::<Vec<_>>();
                boxes.sort_by_key(|(_, r)| r.text.start);
                for (index, r) in boxes {
                    let c = &r.frame;
                    let label = &l.line.runs[r.runs.clone()];
                    let fg = label.first().filter(|_| color).and_then(|run| visible(run.color));
                    chips.push(json!([
                        i,
                        l.line.exchange_code_text(index).unwrap(),
                        c.advance(),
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
                    let runs = l
                        .line
                        .code_segments(index)
                        .map(|segment| {
                            let run = segment.run;
                            let d = doc.fonts().get(run.font).unwrap().descriptor();
                            json!([
                                segment.cased_text(),
                                d.family.as_ref(),
                                d.weight,
                                d.italic,
                                run.size,
                                segment.advance
                            ])
                        })
                        .collect::<Vec<_>>();
                    faces.push(json!([i, r.natural_start, runs]));
                }
            }
        }
    }
    json!({"words":words,"ranges":ranges,"ink":ink,"chips":chips,"faces":faces})
}
// Compare the display-list origin separately from each unadjusted
// advance in the logical segments. The two coincide only on a left-
// aligned line without additional tracking or word spacing.
fn placed(doc: &Snapshot) -> Value {
    let (mut labels, mut spacing, mut paint) = (vec![], vec![], vec![]);
    let warnings = doc.pages().flat_map(|p| p.ragged_lines().map(|(_, _, r)| r)).collect::<Vec<_>>();
    assert_eq!(doc.diagnostics().iter().filter(|d| d.code == "raggedLine").count(), warnings.len());
    for page in doc.pages() {
        let axes = doc.styles().page.page_to_flow(page.trim);
        for f in page.fragments.iter() {
            for l in f.lines.iter() {
                let i = labels.len();
                let b = l.exchange_bounds(axes);
                let baseline = b.y + l.exchange_baseline(doc.fonts());
                labels.push(json!([doc.exchange_line_text(f, l), b.x, b.y, b.width, b.height, baseline]));
                spacing.push(json!([l.line.space_ratio, l.line.ragged_space_ratio, l.line.tracking]));
                // The raw host display list stores coordinates before
                // turning each text item around its own center. Keep the
                // separate sheet-space check in line_directions.
                let x = if l.line.writing.vertical() {
                    let center = f.bounds.center();
                    center.x + (l.origin().y - center.y)
                } else {
                    l.origin().x
                };
                for code in l.line.code_boxes() {
                    paint.push(json!([i, "code", x + code.start, code.frame.width]));
                }
                for (j, run) in l.line.runs.iter().enumerate() {
                    if l.line.run_text(run) == Some("now") && !l.line.code_boxes().iter().any(|c| c.runs.contains(&j)) {
                        paint.push(json!([i, "now", x + run.start, run.advance]));
                    }
                }
            }
        }
    }
    json!({"labels":labels,"spacing":spacing,"paint":paint,"warnings":warnings})
}
fn forced_lines(doc: &Snapshot, joints: bool, segments: bool) -> Value {
    let mut links = vec![];
    let (mut words, mut ranges, mut boxes, mut paint, mut spacing) = (vec![], vec![], vec![], vec![], vec![]);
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
                boxes.push([b.x, b.y, b.width, b.height, baseline]);
                spacing.push(json!([l.line.space_ratio, l.line.ragged_space_ratio, l.line.tracking]));
                let mut record = |r: &postext_engine::GlyphRun, text: &str, start: f64, advance: f64| {
                    let x = l.origin().x + start;
                    paint.push(json!([i, text, x, advance]));
                    if joints && let Some(s) = r.hyperlink_span() {
                        let t = doc.resolved_text(f.block).unwrap();
                        let url = t.spans[s as usize].hyperlink().unwrap();
                        links.push(json!([i, text, x, advance, url]));
                    }
                };
                if segments {
                    for s in l.line.segments() {
                        record(s.run, s.text, s.start, s.advance);
                    }
                } else {
                    for r in l.line.runs.iter() {
                        record(r, l.line.run_text(r).unwrap(), r.start, r.advance);
                    }
                }
            }
        }
    }
    let mut out = json!({"words":words,"ranges":ranges,"boxes":boxes,"paint":paint,"spacing":spacing});
    if joints {
        out["links"] = json!(links);
    }
    out
}
fn hanging_lines(doc: &Snapshot, source: &str) -> Value {
    use postext_engine::{Affinity, Position, Selection};
    let mut out = forced_lines(doc, false, true);
    let mut stops = vec![];
    let mut hits = vec![];
    let mut highlights = vec![];
    for (i, s) in source.match_indices('\u{3000}') {
        let start = Position::new(0, i);
        let end = Position::new(0, i + s.len());
        for (at, affinity) in [(start, Affinity::Downstream), (end, Affinity::Upstream)] {
            let caret = doc.caret(at, affinity);
            stops.push(caret.map(|p| [p.center().x, p.center().y]));
            hits.push(
                caret
                    .and_then(|p| doc.caret_at(p.line.location.page, p.center()))
                    .map(|hit| doc.offset(hit.position()).unwrap().utf16),
            );
        }
        let boxes = doc.highlights(&[Selection::new(start, end)]).unwrap();
        highlights.push(
            boxes
                .iter()
                .map(|h| {
                    let b = h.bounds;
                    [b.x, b.y, b.width, b.height]
                })
                .collect::<Vec<_>>(),
        );
    }
    out["stops"] = json!(stops);
    out["hits"] = json!(hits);
    out["highlights"] = json!(highlights);
    out
}

fn number_lines(doc: &Snapshot) -> Value {
    let (mut words, mut ranges, mut ink, mut fields) = (vec![], vec![], vec![], vec![]);
    use postext_engine::ResourceField;
    let mut numbers = vec![];
    let mut warnings = vec![];
    for (i, d) in doc.diagnostics().iter().enumerate() {
        if d.code != "numberOverflow" {
            continue;
        }
        let id = doc.diagnostic_line(i).unwrap();
        let l = doc.line(id).unwrap();
        assert!(l.line.number_overflow);
        let source = d.source.unwrap().utf16();
        let target = doc.resource_target(id);
        let (part, row, col) = match target.as_ref().map(|t| t.field) {
            Some(ResourceField::Cell { row, column }) => (Some("cell"), Some(row), Some(column)),
            Some(ResourceField::Caption) => (Some("caption"), None, None),
            Some(ResourceField::Note) => (Some("note"), None, None),
            _ => (None, None, None),
        };
        warnings.push(json!([
            d.page,
            l.text(),
            source.start,
            source.end,
            target.as_ref().map(|t| t.id.as_ref()),
            part,
            row,
            col
        ]));
    }
    warnings.sort_by_cached_key(Value::to_string);
    for page in doc.pages() {
        for f in page.fragments.iter() {
            if let Some(postext_engine::vdt::Object::Table(table)) = f.object.as_deref() {
                for cell in table.cells.iter() {
                    let lines = f.lines[cell.lines.clone()]
                        .iter()
                        .map(|l| json!([l.text(), l.line.number_overflow]))
                        .collect::<Vec<_>>();
                    fields.push(json!([page.index, cell.row, cell.column, lines]));
                }
                continue;
            }
            for l in f.lines.iter() {
                let s = doc.line_source(f, l).unwrap().utf16();
                words.push(json!([page.index, doc.exchange_line_text(f, l)]));
                ranges.push([s.start, s.end]);
                if l.line.number_overflow {
                    numbers.push(json!([page.index, l.text()]));
                }
                ink.push(l.bounds.width);
            }
        }
    }
    json!({"words":words,"ranges":ranges,"ink":ink,"numbers":numbers,"fields":fields,"warnings":warnings})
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
    if std::env::args().any(|a| a == "--declared") {
        fonts.set_fallback(postext_engine::FontFallback::Declared);
    }
    let engine = Engine::with_fonts(fonts);
    let suffix = std::env::args().any(|a| a == "--suffix");
    let trimmed = std::env::args().any(|a| a == "--trimmed");
    let directions = std::env::args().any(|a| a == "--directions");
    let corrected = std::env::args().any(|a| a == "--corrected-labels");
    let hanging = std::env::args().any(|a| a == "--hanging");
    let cuts = std::env::args().any(|a| a == "--break-info");
    let change = if std::env::args().any(|a| a == "--divisions") { ("one", "print") } else { ("echo", "print") };
    let joints = std::env::args().any(|a| a == "--joints");
    let edit_joints = std::env::args().any(|a| a == "--edit-joints");
    let segments = std::env::args().any(|a| a == "--segments");
    let numbers = std::env::args().any(|a| a == "--numbers");
    let forced = std::env::args().any(|a| a == "--forced");
    let placement = std::env::args().any(|a| a == "--placement");
    let measure = std::env::args().any(|a| a == "--measure");
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line?)?;
        let view = engine.compose(&open(&row, row["markdown"].as_str().unwrap())?)?;
        let mut out = json!({"key":row["key"],"observed":if cuts{word_cuts::project(&view)}else if suffix{trimmed_ends::suffix(&view,row["markdown"].as_str().unwrap())}else if trimmed{trimmed_ends::project(&view,row["markdown"].as_str().unwrap())}else if directions{line_directions::project(&view,row["markdown"].as_str().unwrap(),corrected)}else if hanging{hanging_lines(&view,row["markdown"].as_str().unwrap())}else if numbers{number_lines(&view)}else if forced||joints{forced_lines(&view,joints,segments)}else if placement{placed(&view)}else{project(&view,&row)},
          "issues":view.diagnostics().iter().map(|d|d.code).collect::<Vec<_>>()});
        if edit_joints {
            joint_edits::check(&engine, &row, &view)?;
        }
        let host_timed = row["times"].as_array().is_some_and(|times| !times.is_empty());
        if measure && (row["measure"] == true || host_timed) {
            out["cost"] = editions::measure(&engine, &row, &view, 101, change, "edit")?;
        }
        println!("{out}");
    }
    Ok(())
}
