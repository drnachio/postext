//! Differential for citing versus explicit floats, including closing
//! chapters, content geometry and the note that shares the final page.
#[path = "support/composition.rs"]
mod composition;
mod support;
use postext_engine::{
    CONFIG_VERSION, Engine, OpenOptions, Snapshot,
    vdt::{Object, Role},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{self, BufRead};
use std::sync::Arc;
use support::px;
fn project(doc: &Snapshot) -> Value {
    let mut pages = vec![];
    for page in doc.pages() {
        let mut blocks = vec![];
        let mut floats = vec![];
        let mut lines = vec![];
        for f in page.fragments.iter() {
            let b = f.bounds;
            if let Some(Object::Image(img)) = f.object.as_deref()
                && f.floating
            {
                let r = img.bounds;
                floats.push(json!([
                    img.id.as_ref(),
                    px(b.x),
                    px(b.y),
                    px(b.width),
                    px(b.height),
                    px(r.x - b.x),
                    px(r.y - b.y),
                    px(r.width),
                    px(r.height)
                ]));
            } else {
                let kind =
                    if matches!(f.role, Role::Note(_)) { "paragraph" } else { doc.block(f.block).unwrap().kind.name() };
                blocks.push(json!([kind, px(b.x), px(b.y), px(b.width), px(b.height)]));
                for l in f.lines.iter() {
                    lines.push(json!([l.text(), px(l.baseline())]));
                }
            }
        }
        pages.push(json!({"blocks":blocks,"floats":floats,"lines":lines}));
    }
    Value::Array(pages)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::with_fonts(support::fonts()?);
    let mut docs = 0;
    let mut diffs = 0;
    let mut records = 0;
    for input in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&input?)?;
        let data = json!({"name":"Test","version":2,"id":"doc","configVersion":CONFIG_VERSION,"locale":"en",
            "config":v["config"],"resources":v["resources"],"chapters":[{"file":"x.md","title":"Chapter"}]});
        let mut files = BTreeMap::<String, Arc<[u8]>>::new();
        files.insert("preset.json".into(), serde_json::to_vec(&data)?.into());
        files.insert("x.md".into(), Arc::from(v["markdown"].as_str().ok_or("no Markdown")?.as_bytes()));
        let doc = OpenOptions::default().from_provider(Arc::new(files))?;
        let view = engine.compose(&doc)?;
        let result = project(&view);
        docs += 1;
        let before = diffs;
        for i in 0..view.page_count().max(v["reference"].as_array().unwrap().len()) {
            for field in ["blocks", "floats", "lines"] {
                let reference = &v["reference"][i][field];
                let native = &result[i][field];
                records += reference.as_array().map_or(0, Vec::len);
                if reference != native {
                    diffs += 1;
                    println!("{}", json!({"id":v["id"],"index":i,"field":field,"expected":reference,"native":native}));
                }
            }
        }
        if before == diffs {
            composition::measure(&engine, &doc, &v["id"])?;
        }
    }
    eprintln!("{docs} documents, {records} records, {diffs} differences");
    if docs == 0 || diffs > 0 {
        std::process::exit(1);
    }
    Ok(())
}
