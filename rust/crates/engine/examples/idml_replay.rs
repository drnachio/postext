//! Exercise the public IDML interface on a stream of externally captured
//! conversion requests. Only this test driver knows the filesystem.
#[cfg(feature = "publication")]
mod driver {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use postext_engine::CancellationToken;
    use postext_engine::publication::idml::{
        Archive, Document, Limits,
        import::{Assets, Book, Conditions, FontFile, Layout, Options},
    };
    use serde_json::{Value, json};
    use std::{collections::HashMap, sync::Arc};
    use std::{error::Error, fs, io};

    fn policy(p: &Value) -> Options {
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

    fn resources(bytes: &[u8], opt: &Options, req: &Value) -> Result<Book, Box<dyn Error>> {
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

    fn convert(stage: &str, req: &Value) -> Result<Value, Box<dyn Error>> {
        let bytes = fs::read(req["path"].as_str().ok_or("missing path")?)?;
        let opt = policy(&req["policy"]);
        if stage == "book" {
            let mut book = resources(&bytes, &opt, req)?;
            let files = std::mem::take(&mut book.files);
            let mut result = serde_json::to_value(book)?;
            result["files"] =
                Value::Array(files.into_iter().map(|(k, data)| json!([k, STANDARD.encode(data)])).collect());
            return Ok(result);
        }
        let doc = if let Some(member) = req["member"].as_str() {
            Document::read(&Archive::open(&bytes)?.document(member)?)?
        } else {
            Document::read(&bytes)?
        };
        match stage {
            "styles" => {
                let plan = doc.plan_import(&opt)?;
                let styles = plan.styles(&postext_engine::CancellationToken::new())?;
                Ok(json!({"config":styles.config,"styles":styles.styles,"findings":styles.findings}))
            }
            "setup" => {
                let plan = doc.plan_import(&opt)?;
                let setup = plan.setup();
                Ok(json!({"config": setup.config, "findings": setup.findings()}))
            }
            "plan" => {
                let plan = doc.plan_import(&opt)?;
                Ok(json!({"layout": plan.layout, "reason": plan.reason, "findings": plan.findings()}))
            }
            _ => Err("unknown stage".into()),
        }
    }

    pub fn run() -> Result<(), Box<dyn Error>> {
        let stage = std::env::args().nth(1).ok_or("expected stage")?;
        for line in io::stdin().lines() {
            let req: Value = serde_json::from_str(&line?)?;
            let result = convert(&stage, &req).unwrap_or_else(|e| json!({"error": e.to_string()}));
            println!("{}", json!([req["key"], result]));
        }
        Ok(())
    }
}

#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    driver::run()
}
#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable the publication feature");
}
