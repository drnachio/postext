//! Independently measure an in-memory IDML package and emit the fields
//! used by the host differential. JSON is outside all operation timers.
#[cfg(feature = "publication")]
#[path = "support/timings.rs"]
mod timings;
#[cfg(feature = "publication")]
mod driver {
    use super::timings::Recorder;
    use postext_engine::{
        CancellationToken,
        publication::idml::{
            Document, Limits, Package,
            resources::{StyleKind, StyleResolver, Styles},
        },
    };
    use serde_json::{Value, json};
    use std::hint::black_box;
    use std::io::{self, Write};
    use std::path::PathBuf;

    fn families() -> [(&'static str, StyleKind); 5] {
        use StyleKind::*;
        [("paragraph", Paragraph), ("character", Character), ("object", Object), ("table", Table), ("cell", Cell)]
    }
    fn projection(styles: &Styles, resolver: &mut StyleResolver<'_>) -> Value {
        let mut result = json!({});
        for (name, kind) in families() {
            result[name] = Value::Array(
                styles
                    .family(kind)
                    .iter()
                    .map(|(key, style)| {
                        let chain: Vec<_> = styles.chain(kind, key).into_iter().map(|s| &s.id).collect();
                        json!({"key":key,"path":style.path(),"chain":chain,"props":resolver.computed(kind,key)})
                    })
                    .collect(),
            );
        }
        result
    }
    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let mut args = std::env::args_os().skip(1);
        let path = PathBuf::from(args.next().ok_or("missing input")?);
        let out = PathBuf::from(args.next().ok_or("missing output")?);
        let reps: usize = args.next().ok_or("missing iterations")?.to_string_lossy().parse()?;
        assert!(reps > 0);
        std::fs::create_dir(&out)?;
        let bytes = std::fs::read(path)?;
        let limits = Limits::default();
        let cancel = CancellationToken::new();
        let mut rec = Recorder::default();
        macro_rules! measure {
            ($name:literal,$expr:expr) => {{
                let mut last = None;
                for _ in 0..reps {
                    last = Some(rec.time($name, || $expr)?);
                }
                last.unwrap()
            }};
        }
        let model_only = args.next().is_some_and(|s| s == "--model-only");
        if !model_only {
            let pkg = measure!("open", Package::open(&bytes));
            let design = measure!("design", pkg.design_map(limits, &cancel));
            let (resources, mut warnings) = measure!("resources", pkg.resources(&design.parts, limits, &cancel));
            let (spreads, spread_warnings) =
                measure!("spreads", pkg.spreads(&design.parts, resources.preferences.facing_pages, limits, &cancel));
            warnings.extend(spread_warnings);
            let styles = &resources.styles;
            let mut resolver = StyleResolver::new(styles);
            for _ in 0..reps {
                rec.time("styles", || {
                    let mut views = Vec::new();
                    for (_, kind) in families() {
                        for (id, style) in styles.family(kind) {
                            black_box(resolver.computed(kind, id));
                            views.push((
                                style.path(),
                                styles.chain(kind, id).into_iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
                            ));
                        }
                    }
                    views
                });
            }
            for (i, name) in pkg.names().enumerate() {
                std::fs::write(out.join(format!("{i}.bin")), pkg.bytes(name)?.unwrap())?;
            }
            let names = pkg.names().collect::<Vec<_>>();
            std::fs::write(out.join("parts.json"), serde_json::to_vec(&names)?)?;
            std::fs::write(out.join("design.json"), serde_json::to_vec(&design)?)?;
            std::fs::write(out.join("resources.json"), serde_json::to_vec(&resources)?)?;
            std::fs::write(out.join("spreads.json"), serde_json::to_vec(&spreads)?)?;
            std::fs::write(out.join("warnings.json"), serde_json::to_vec(&warnings)?)?;
            std::fs::write(out.join("styles.json"), serde_json::to_vec(&projection(styles, &mut resolver))?)?;
        }
        let doc = measure!("read", Document::read_with(&bytes, limits, &cancel));
        println!("@resident");
        io::stdout().flush()?;
        io::stdin().read_line(&mut String::new())?;
        if !model_only {
            let text: Vec<_> = doc.stories.values().map(|s| s.plain_text()).collect();
            std::fs::write(out.join("text.json"), serde_json::to_vec(&text)?)?;
        }
        let mut writer = io::BufWriter::new(std::fs::File::create(out.join("model.json"))?);
        serde_json::to_writer(&mut writer, &doc)?;
        writer.flush()?;
        println!(
            "{}",
            json!({"backend":"rust","samples":rec.samples,"allocationRequests":rec.requests,"allocatedBytes":rec.bytes})
        );
        Ok(())
    }
}

#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    driver::run()
}
#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable publication to run the IDML probe");
}
