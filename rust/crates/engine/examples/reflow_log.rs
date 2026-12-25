//! What composed pages changed to hold their content and the frames they
//! could not fit. `reflow_log IN OUT` reads one input a line;
//! `migration/composed/reflow-log.mjs` writes the same rows for 1.x.
use postext_engine::{CONFIG_VERSION, Chapter, Engine, FontDescriptor, FontLibrary, OpenOptions, Result};
use serde_json::{Value, json};
use std::{fs, path::Path};

/// The pinned faces of `migration/openers/faces.mjs`.
fn fonts() -> Result<FontLibrary> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let cache = std::env::var("POSTEXT_NAMED_FONTS").expect("POSTEXT_NAMED_FONTS");
    let list = |name: &str| -> Value {
        serde_json::from_slice(&fs::read(root.join("rust/migration").join(name)).unwrap()).unwrap()
    };
    let (named, public) = (list("composed/named-faces.json"), list("openers/public-faces.json"));
    let mut fonts = FontLibrary::new();
    for f in named["faces"].as_array().unwrap().iter().chain(public.as_array().unwrap()) {
        let file = f["file"].as_str().unwrap();
        let cli = root.join("packages/postext-cli/fonts").join(file);
        let path = if f["origin"] == "cli" { cli } else { Path::new(&cache).join(file) };
        let weight = f["weight"].as_u64().unwrap() as u16;
        let face = FontDescriptor::new(f["family"].as_str().unwrap()).style(weight, f["style"] == "italic");
        fonts.register(face, fs::read(path).unwrap())?;
    }
    Ok(fonts)
}

fn row(engine: &mut Engine, r: &Value) -> Result<Value> {
    let manifest = json!({"id":"reflow","name":"Reflow","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"one.md","title":"One"}],"config":r["config"],"resources":r["resources"]});
    let chapter = Chapter::new("one.md", "One", r["markdown"].as_str().unwrap_or_default());
    let doc = OpenOptions::default().from_parts(manifest, vec![chapter], Default::default())?;
    let view = engine.compose(&doc)?;
    let log = view.reflow().into_iter().map(|p| {
        let v = p.exchange();
        json!({"page":p.page,"template":v["template"],"fence":p.fence,"events":v["events"],"lines":p.lines})
    });
    let log = log.collect::<Vec<_>>();
    let short = view.findings().into_iter().filter(|f| f.kind() == "frameOverflow").map(|f| f.details);
    Ok(json!({"key":r["key"],"pages":view.pages().count(),"log":log,"short":short.collect::<Vec<_>>()}))
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let mut engine = Engine::with_fonts(fonts()?);
    let mut out = String::new();
    for line in fs::read_to_string(&args[1]).unwrap().lines().filter(|l| !l.is_empty()) {
        let r: Value = serde_json::from_str(line).unwrap();
        let row = row(&mut engine, &r).unwrap_or_else(|e| json!({"key":r["key"],"error":e.to_string()}));
        out += &row.to_string();
        out.push('\n');
    }
    fs::write(&args[2], out).unwrap();
    Ok(())
}
