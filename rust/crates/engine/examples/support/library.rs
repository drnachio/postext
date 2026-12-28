//! The pinned faces of the published books, found in `POSTEXT_NAMED_FONTS`.
use postext_engine::{Engine, FontDescriptor};
use serde_json::Value;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../");

pub fn face(engine: &mut Engine, face: &Value, path: &str) {
    let descriptor = FontDescriptor::new(face["family"].as_str().unwrap())
        .style(face["weight"].as_u64().unwrap() as u16, face["style"] == "italic" || face["italic"] == true);
    engine.register_font(descriptor, std::fs::read(path).unwrap()).unwrap();
}

/// The faces of the published books.
#[allow(dead_code, reason = "case_pages takes only some of them")]
pub fn library() -> Engine {
    faces_of(|_| true)
}

/// Those of the families that `wanted` accepts.
pub fn faces_of(wanted: impl Fn(&str) -> bool) -> Engine {
    let mut engine = Engine::new();
    let fonts = std::env::var("POSTEXT_NAMED_FONTS").expect("POSTEXT_NAMED_FONTS names the folder of the pinned faces");
    let list = |file: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}rust/migration/{file}")).unwrap()).unwrap()
    };
    let (named, public) = (list("composed/named-faces.json"), list("openers/public-faces.json"));
    let (recipes, comics) = (list("openers/recipe-faces.json"), list("openers/comic-faces.json"));
    let own: Vec<Value> = std::env::var("POSTEXT_BOOK_FACES")
        .map(|file| serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap())
        .unwrap_or_default();
    for item in &own {
        // A path is absolute, or from the root of the repository.
        let file = std::path::Path::new(ROOT).join(item["file"].as_str().unwrap());
        face(&mut engine, item, file.to_str().unwrap());
    }
    for item in [&named["faces"], &public, &recipes].into_iter().flat_map(|l| l.as_array().unwrap()) {
        if own.iter().any(|o| o["family"] == item["family"]) || !wanted(item["family"].as_str().unwrap()) {
            continue;
        }
        let folder = if item["origin"] == "cli" { format!("{ROOT}packages/postext-cli/fonts") } else { fonts.clone() };
        face(&mut engine, item, &format!("{folder}/{}", item["file"].as_str().unwrap()));
    }
    for item in comics.as_array().unwrap().iter().filter(|f| wanted(f["family"].as_str().unwrap())) {
        face(&mut engine, item, &format!("{ROOT}{}", item["file"].as_str().unwrap()));
    }
    engine
}
