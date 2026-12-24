//! A small horizontal page with the bundled text faces and two pictures.
#![allow(dead_code)]
use postext_engine::{Chapter, Document, Engine, OpenOptions, Page, Snapshot, vdt::LineRole};
use serde_json::{Value, json};
use std::sync::Arc;

const TEXT: &[u8] = include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const SANS: &[u8] = include_bytes!("../../../../../packages/postext-cli/fonts/OpenSans-600.ttf");
const BEE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20" width="40" height="20"><path d="M0 0h40v20z"/></svg>"#;
pub const STORY: &str =
    "The bees leave the hive early and fly over the wide garden, and the gardener counts them one by one until noon.";

pub fn px(n: f64) -> Value {
    json!({"value":n,"unit":"px"})
}

/// Settings laid over a page of 600 by 460 with a line of 24.
pub fn config(own: Value) -> Value {
    let mut config = json!({
        "page":{"width":px(600.),"height":px(460.),"margins":{"top":px(60.),"bottom":px(60.),"left":px(60.),"right":px(60.)}},
        "layout":{"layoutType":"single"},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(18.),"lineHeight":px(24.),"fontWeight":400,
            "firstLineIndent":px(0.),"hyphenation":{"enabled":false}},
        "headings":{"fontFamily":"Open Sans","fontWeight":600},
        "header":{"elements":[]},"footer":{"elements":[]}});
    for (key, value) in own.as_object().unwrap() {
        config[key] = value.clone();
    }
    config
}

pub fn document(markdown: &str, own: Value, more: &[Value]) -> Document {
    let mut resources = vec![json!({"id":"bee","typeId":"figure","kind":"svg","createdAt":0,"updatedAt":0,
        "svg":{"fileId":"bee.svg","width":40,"height":20}})];
    resources.extend(more.iter().cloned());
    let manifest = json!({"name":"Hive","version":1,"id":"hive","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"en","markdown":"one.md","config":config(own),"resources":resources});
    OpenOptions::default()
        .from_parts(
            manifest,
            vec![Chapter::new("one.md", "", markdown)],
            [("bee.svg".to_string(), Arc::from(BEE.as_bytes()))].into(),
        )
        .unwrap()
}

pub fn engine() -> Engine {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", TEXT).unwrap();
    for family in ["Open Sans", "Source Code Pro"] {
        engine.register_font(postext_engine::FontDescriptor::new(family).style(600, false), SANS).unwrap();
    }
    engine
}

pub fn view(markdown: &str, own: Value, more: &[Value]) -> Snapshot {
    engine().compose(&document(markdown, own, more)).unwrap()
}

/// Left edge, baseline and words of every body line.
pub fn lines(page: &Page) -> Vec<(f64, f64, String)> {
    let body = |l: &&postext_engine::PlacedLine| matches!(l.role, LineRole::Body);
    page.fragments
        .iter()
        .flat_map(|f| f.lines.iter().filter(body))
        .map(|l| (l.origin().x, l.baseline(), l.line.accessible_text().into_owned()))
        .collect()
}
