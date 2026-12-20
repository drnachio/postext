//! Load the authored and captured Adobe controls. File paths belong to the test harness.
use postext_engine::CancellationToken;
use postext_engine::publication::idml::{
    Archive, Document, Limits,
    import::{Assets, Book, Conditions, FontFile, Layout, Options},
};
use serde_json::Value;
use std::{collections::HashMap, sync::Arc};
use std::{error::Error, fs};

pub fn policy(p: &Value) -> Options {
    Options {
        layout: match p["layout"].as_str() {
            Some("pages") => Some(Layout::Pages),
            Some("flow") => Some(Layout::Flow),
            _ => None,
        },
        name: p["name"].as_str().map(str::to_owned),
        locale: p["locale"].as_str().map(str::to_owned),
        hidden_layers: p["hiddenLayers"] == "include",
        hidden_objects: p["hiddenObjects"] == "include",
        pasteboard: p["pasteboard"] == "include",
        non_printing: p["nonPrinting"] == "include",
        conditions: match p["conditions"].as_str() {
            Some("all") => Conditions::All,
            Some("visible") => Conditions::Visible,
            _ => Conditions::When,
        },
        reject_changes: p["trackedChanges"] == "reject",
        master_items: p["masterItems"] != false,
    }
}

pub fn resources(bytes: &[u8], opt: &Options, req: &Value) -> Result<Book, Box<dyn Error>> {
    let cancel = CancellationToken::new();
    if let Some(path) = req["member"].as_str() {
        return Ok(Archive::open(bytes)?.import_document(path, opt, Limits::default(), &cancel)?);
    }
    let doc = Document::read(bytes)?;
    let mut files = HashMap::new();
    let mut fonts = Vec::new();
    for row in req["links"].as_array().into_iter().flatten() {
        let name = row[0].as_str().ok_or("missing link name")?;
        let uri = row[1].as_str().ok_or("missing uri")?;
        let data = fs::read(row[2].as_str().ok_or("missing link bytes")?)?;
        files.insert((name, uri), Arc::<[u8]>::from(data));
    }
    for row in req["fonts"].as_array().into_iter().flatten() {
        let name = row[0].as_str().ok_or("missing font name")?.to_owned();
        let bytes = Arc::from(fs::read(row[1].as_str().ok_or("missing font bytes")?)?);
        fonts.push(FontFile { name, bytes });
    }
    let lookup = |name: &str, uri: &str| Ok(files.get(&(name, uri)).or_else(|| files.get(&(name, ""))).cloned());
    let assets = Assets { links: Some(&lookup), fonts: &fonts };
    Ok(doc.import_with(opt, assets, &cancel)?)
}
