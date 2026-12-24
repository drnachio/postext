//! Style sheet and text of reflowable publications, one JSON request a line.
//! `migration/reflow-styles.py` compares them with those of 1.x. With a
//! directory as argument it also writes each book there as EPUB.
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{CONFIG_VERSION, Chapter, Engine, Format, OpenOptions};
    use serde_json::{Value, json};
    let mut engine = Engine::new();
    let fonts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/postext-cli/fonts");
    for (family, prefix) in [("EB Garamond", "EBGaramond"), ("Open Sans", "OpenSans")] {
        for suffix in ["400", "400i", "700", "700i"] {
            engine.register_font(family, std::fs::read(fonts.join(format!("{prefix}-{suffix}.ttf")))?)?;
        }
    }
    for line in std::io::stdin().lines() {
        let v: Value = serde_json::from_str(&line?)?;
        let manifest = json!({"version":1,"id":"reflow","name":"Reflow","locale":v["locale"],
            "configVersion":CONFIG_VERSION,"markdown":"one.md","config":v["config"],"resources":v["resources"]});
        let files = v["files"].as_object().into_iter().flatten();
        let files = files.map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().as_bytes().into())).collect();
        let chapter = Chapter::new("one.md", "", v["markdown"].as_str().unwrap_or_default());
        let doc = OpenOptions::default().from_parts(manifest, vec![chapter], files)?;
        let view = engine.compose(&doc)?;
        if let Some(dir) = std::env::args().nth(1) {
            let name = v["key"].as_str().unwrap_or_default().replace(':', "-");
            std::fs::write(std::path::Path::new(&dir).join(name + ".epub"), view.export(Format::Epub)?.bytes)?;
        }
        let out = String::from_utf8(view.export(Format::HtmlReflowable)?.bytes)?;
        let between = |a: &str, b: &str| {
            let rest = out.split_once(a).map_or("", |(_, rest)| rest);
            rest.split_once(b).map_or(rest, |(text, _)| text).to_owned()
        };
        println!("{}", json!({"key":v["key"],"css":between("<style>","</style>"),"body":between("<main>","</main>")}));
    }
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {}
