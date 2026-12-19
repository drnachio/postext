use postext_engine::{CONFIG_VERSION, Document, OpenOptions};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};
pub fn fixture(name: &str) -> Document {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    if name == "lantern" {
        return Document::from_bundle(&std::fs::read(base.join("docs/examples/open-bundle/lantern.postext")).unwrap())
            .unwrap();
    }
    let base = base.join("packages/postext/src/jats/__fixtures__");
    let read = |file: &str| std::fs::read(base.join(file)).unwrap();
    let value = |file: &str| serde_json::from_slice::<Value>(&read(file)).unwrap();
    let (paths, config) = match name {
        "article" => (vec!["article.md"], json!({"locale":"en"})),
        "book" => (
            vec!["book/00-front.md", "book/01-water.md", "book/02-air.md", "book/03-back.md"],
            value("book/config.json"),
        ),
        _ => panic!("unknown fixture"),
    };
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    let mut chapters = vec![];
    for path in paths {
        chapters.push(json!({"file":path,"title":path}));
        files.insert(path.into(), read(path).into());
    }
    let mut resources = value("resources/resources.json");
    for r in resources.as_array_mut().unwrap() {
        if let Some(file) = r["file"].as_str() {
            let name = format!("resources/{file}");
            files.insert(name.clone(), read(&name).into());
            r.as_object_mut().unwrap().remove("file");
            r["svg"] = json!({"fileId":name,"width":200,"height":100});
        }
    }
    let preset = json!({"name":name,"id":name,"locale":"en","version":2,"configVersion":CONFIG_VERSION,
        "chapters":chapters,"config":config,"resources":resources});
    files.insert("preset.json".into(), serde_json::to_vec(&preset).unwrap().into());
    OpenOptions::default().from_provider(Arc::new(files)).unwrap()
}
