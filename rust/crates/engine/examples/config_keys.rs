//! Read public configuration-check controls and compare placement after a text edit.
#[path = "support/key_types.rs"]
mod key_types;
mod support;
#[path = "support/timings.rs"]
mod timings;
#[path = "../src/config/vocabulary.rs"]
mod vocabulary;
use postext_engine::{Chapter, Document, Edit, Engine, Result, Snapshot};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use timings::Recorder;

fn project(view: &Snapshot) -> Value {
    let findings = view
        .diagnostics()
        .iter()
        .filter(|d| d.code == "unknownConfigKey")
        .map(|d| d.message.as_str())
        .collect::<Vec<_>>();
    let pages = view
        .pages()
        .map(|page| {
            let lines = page
                .lines()
                .map(|(_, l)| json!([l.text(), l.origin().x, l.origin().y, l.line.advance]))
                .collect::<Vec<_>>();
            json!({"pageCentipixels":[support::px(page.bounds.width),support::px(page.bounds.height)],"lines":lines})
        })
        .collect::<Vec<_>>();
    json!({"warnings":findings,"pages":pages})
}

fn run(engine: &Engine, input: &Value) -> Result<Value> {
    let book =
        |text: &str| Document::book("Sample", "en", vec![Chapter::new("one.md", "", text)], input["config"].clone());
    let control = book("Sample.")?;
    let keys = postext_engine::config::unknown_keys(&input["config"]);
    assert_eq!(control.unknown_config_keys(), keys.as_slice(), "{}", input["name"]);
    let fields = keys.iter().map(|k| (&k.path, &k.key, &k.suggestion)).collect::<Vec<_>>();
    let alternative = book("sample.")?;
    let original = engine.compose(&control)?;
    let edited = engine.compose(&alternative)?;
    let before = project(&original);
    let after = project(&edited);
    let mut time = Recorder::default();
    let mut retained = 0;
    let timed = input["timed"] == true && !std::env::args().any(|a| a == "--smoke");
    let samples = if timed { 101 } else { 1 };
    let warm_only = std::env::args().any(|a| a == "--warm-only");
    for i in 0..samples + 5 {
        if i == 5 {
            time = Recorder::default();
        }
        if !warm_only {
            let reviewed = time.time("review", || postext_engine::config::unknown_keys(&input["config"]));
            assert_eq!(reviewed, keys);
            let fresh = time.time("open", || book("Sample."))?;
            let _resolved = time.time("cold", || engine.session(fresh))?;
        }
        let mut session = time.time("session", || engine.session(control.clone()))?;
        let first = time.time("compose", || session.compose())?;
        let change = time.time("edit", || session.edit(Edit::new(&first, 0, 0..1, "s")))?;
        if i >= 5 && change.reflow == postext_engine::Reflow::Paragraph {
            retained += 1;
        }
        assert_eq!(project(&first), before);
        assert_eq!(project(&change.snapshot), after);
        assert_eq!(first.diagnostics(), original.diagnostics());
        assert_eq!(change.snapshot.diagnostics(), edited.diagnostics());
        assert!(change.snapshot.pages().eq(edited.pages()));
    }
    let mut row = json!({"name":input["name"],"initial":before,"edited":after,"fields":fields,"local":retained});
    if timed {
        row["cost"] = json!({"times":time.samples,"requests":time.requests,"bytes":time.bytes});
    }
    Ok(row)
}

fn main() -> Result<()> {
    if std::env::args().any(|a| a == "--typescript") {
        key_types::write();
        return Ok(());
    }
    if std::env::args().any(|a| a == "--review") {
        for line in io::stdin().lock().lines() {
            let req: Value = serde_json::from_str(&line.unwrap()).unwrap();
            let keys = postext_engine::config::unknown_keys(&req["config"]);
            let fields = keys.iter().map(|k| (&k.path, &k.key, &k.suggestion, k.to_string())).collect::<Vec<_>>();
            println!("{}", json!({"key":req["key"],"fields":fields}));
        }
        return Ok(());
    }
    let engine = Engine::with_fonts(support::fonts()?);
    for line in io::stdin().lock().lines() {
        let req: Value = serde_json::from_str(&line.unwrap()).unwrap();
        println!("{}", run(&engine, &req)?);
    }
    Ok(())
}
