//! Observe generated digits on the public VDT without an exchange round trip.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{
    CONFIG_VERSION, Chapter, Document, Engine, FontDescriptor, FontLibrary, OpenOptions, Snapshot,
    vdt::{Decoration, DecorationSource, LineRole, Role},
};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::sync::Arc;
use timings::Recorder;

fn open(row: &Value) -> postext_engine::Result<Document> {
    let manifest = json!({"id":"paper","name":"Paper","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"sample.md","title":"Sample"}],"config":row["config"],"resources":row["resources"]});
    OpenOptions::default().from_parts(
        manifest,
        vec![Chapter::new("sample.md", "Sample", row["markdown"].as_str().unwrap())],
        Default::default(),
    )
}
fn project(doc: &Snapshot, breaks: bool) -> Value {
    let mut groups = json!({"pages":[],"heading":[],"list":[],"paragraph":[],"note":[],"caption":[],"marker":[],"sources":[],"geometry":[]});
    let mut add = |name: &str, item: Value| groups[name].as_array_mut().unwrap().push(item);
    for page in doc.pages() {
        let mut footer = String::new();
        for (d, src) in page.decorations.iter().zip(page.decoration_sources.iter()) {
            if let (Decoration::Text(l), DecorationSource::Footer(_)) = (d, src) {
                footer.push_str(l.text());
            }
        }
        let i = page.index;
        let axes = doc.styles().page.page_to_flow(page.trim);
        add("pages", json!([page.label.as_ref(), footer]));
        for f in page.fragments.iter() {
            let role = match f.role {
                Role::Heading(_) => "heading",
                Role::ListItem(_) => "list",
                Role::Note(_) => "note",
                Role::Figure => "caption",
                Role::Paragraph => "paragraph",
                _ => panic!("unexpected story {:?}", f.role),
            };
            let mut text = String::new();
            for l in f.lines.iter() {
                if l.role == LineRole::Marker && role == "list" {
                    add("marker", json!([i, l.text()]));
                    if let Some(first) = f.lines.iter().find(|l| l.role == LineRole::Body) {
                        // The native VDT is physical. The exchange VDT keeps
                        // the leading edge and the marker in flow coordinates.
                        let b = first.exchange_bounds(axes);
                        let marker = axes.bounds(l.bounds);
                        let size = l.line.runs.first().map_or(0., |r| r.size);
                        let mid = marker.y + l.exchange_baseline(doc.fonts()) - 0.3 * size;
                        add("geometry", json!([marker.x, mid, b.x, b.y, b.width, b.height]));
                    }
                } else {
                    text.push_str(&doc.exchange_line_text(f, l));
                }
            }
            add(role, json!([i, text]));
            if role != "caption" {
                let s = doc.fragment_source(f).unwrap().utf16();
                add("sources", json!([role, i, s.start, s.end]));
            }
        }
    }
    if breaks {
        groups["blanks"] = Value::Array(
            doc.pages()
                .map(|p| match p.blank_reason {
                    Some(postext_engine::vdt::BlankReason::Forced) => json!("force"),
                    Some(postext_engine::vdt::BlankReason::Parity) => json!("parity"),
                    None => Value::Null,
                })
                .collect(),
        );
    }
    groups
}

// Flip one edit and its inverse in the middle of the retained book.
// Verify the entire result against a fresh session outside the clock.
fn edits(engine: &Engine, row: &Value) -> postext_engine::Result<Value> {
    let source = row["markdown"].as_str().unwrap();
    let middle = source.find("# Heading 51\n").unwrap();
    let mut groups = json!({});
    for (name, old, new) in [
        ("body", "Text.", "Next."),
        ("heading", "Heading 51", "Chapter 51"),
        ("break", "\n\n:::pagebreak\n\nMore.", ""),
    ] {
        let start = middle + source[middle..].find(old).unwrap();
        let mut session = engine.session(open(row)?)?;
        let original = session.compose()?;
        let mut modified = row.clone();
        let mut value = source.to_string();
        value.replace_range(start..start + old.len(), new);
        modified["markdown"] = json!(value);
        let fresh = engine.compose(&open(&modified)?)?;
        let mut previous = original.clone();
        let mut sample = Recorder::default();
        let mut transitions = vec![];
        for i in 0..106 {
            if i == 5 {
                sample = Recorder::default();
            }
            for (key, from, to, target) in [("forward", old, new, &fresh), ("reverse", new, old, &original)] {
                let edit = postext_engine::Edit::new(&previous, 0, start..start + from.len(), to);
                let changed = sample.time(key, || session.edit(edit))?;
                let view = changed.snapshot;
                assert_eq!(view.page_count(), target.page_count(), "{name} {key}");
                assert!(view.pages().eq(target.pages()), "{name} {key} {i}");
                assert_eq!(view.diagnostics(), target.diagnostics());
                assert_eq!(view.page_number_restarts(), target.page_number_restarts());
                let transition = json!({"way":key,"flow":format!("{:?}",changed.reflow),
                   "damage":changed.damage.len(),"removed":changed.removed_pages.len(),
                   "pages":view.page_count()});
                if i == 0 {
                    transitions.push(transition);
                } else {
                    assert_eq!(transitions[usize::from(key == "reverse")], transition);
                }
                previous = view;
            }
        }
        groups[name] = json!({"transitions":transitions,"times":sample.samples,
            "requests":sample.requests,"bytes":sample.bytes});
    }
    Ok(groups)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let measure = std::env::args().any(|a| a == "--measure");
    let mut fonts = FontLibrary::new();
    for (weight, name) in [(400, "Regular"), (700, "Bold")] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../apps/web/public/presets/alf-layla/fonts")
            .join(format!("Amiri-{name}.ttf"));
        let data: Arc<[u8]> = std::fs::read(path)?.into();
        for family in ["Amiri", "EB Garamond", "Open Sans"] {
            fonts.register(FontDescriptor::new(family).style(weight, false), data.clone())?;
        }
    }
    let engine = Engine::with_fonts(fonts);
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line?)?;
        let mut session = engine.session(open(&row)?)?;
        let view = session.compose()?;
        let breaks = row["breaks"] == true;
        let observed = project(&view, breaks);
        let mut samples = Recorder::default();
        if measure && row["measure"] == true {
            for i in 0..106 {
                if i == 5 {
                    samples = Recorder::default();
                }
                let doc = samples.time("build", || engine.compose(&open(&row)?))?;
                let again = samples.time("retained", || session.compose())?;
                assert_eq!(project(&doc, breaks), observed);
                assert_eq!(project(&again, breaks), observed);
            }
        }
        let changes = if row["key"] == "book" && std::env::args().any(|a| a == "--edits") {
            edits(&engine, &row)?
        } else {
            Value::Null
        };
        let diagnostics: Vec<_> = view.diagnostics().iter().map(|d| d.code).collect();
        let missing: usize = view.pages().flat_map(|p| p.lines()).map(|(_, l)| l.line.missing_glyphs()).sum();
        println!(
            "{}",
            json!({"key":row["key"],"observed":observed,"missing":missing,"diagnostics":diagnostics,
            "edits":changes,"times":samples.samples,"requests":samples.requests,"bytes":samples.bytes})
        );
    }
    Ok(())
}
