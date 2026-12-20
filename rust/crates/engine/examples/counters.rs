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
fn project(doc: &Snapshot) -> Value {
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
    groups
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
        let observed = project(&view);
        let mut samples = Recorder::default();
        if measure && row["measure"] == true {
            for i in 0..106 {
                if i == 5 {
                    samples = Recorder::default();
                }
                let doc = samples.time("build", || engine.compose(&open(&row)?))?;
                let again = samples.time("retained", || session.compose())?;
                assert_eq!(project(&doc), observed);
                assert_eq!(project(&again), observed);
            }
        }
        let diagnostics: Vec<_> = view.diagnostics().iter().map(|d| d.code).collect();
        let missing: usize = view.pages().flat_map(|p| p.lines()).map(|(_, l)| l.line.missing_glyphs()).sum();
        println!(
            "{}",
            json!({"key":row["key"],"observed":observed,"missing":missing,"diagnostics":diagnostics,
            "times":samples.samples,"requests":samples.requests,"bytes":samples.bytes})
        );
    }
    Ok(())
}
