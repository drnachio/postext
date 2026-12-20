//! Exercise the public IDML interface on a stream of externally captured
//! conversion requests. Only this test driver knows the filesystem.
#[cfg(feature = "publication")]
#[path = "support/idml_request.rs"]
mod request;
#[cfg(feature = "publication")]
mod driver {
    use super::request::{policy, resources};
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use postext_engine::publication::idml::{Archive, Document};
    use serde_json::{Value, json};
    use std::{error::Error, fs, io};

    fn convert(stage: &str, req: &Value) -> Result<Value, Box<dyn Error>> {
        let bytes = fs::read(req["path"].as_str().ok_or("missing path")?)?;
        let opt = policy(&req["policy"]);
        if stage == "project" {
            let doc = resources(&bytes, &opt, req)?.into_project()?;
            let saved = postext_engine::Document::from_bundle(&doc.to_bundle()?)?;
            let mut files = saved.files()?;
            if saved.manifest() != doc.manifest() || files != doc.files()? {
                return Err("project changed on reopening".into());
            }
            files.remove("preset.json").ok_or("missing preset")?;
            let files: std::collections::BTreeMap<_, _> =
                files.into_iter().map(|(k, data)| (k, STANDARD.encode(data))).collect();
            return Ok(json!({"manifest":saved.manifest(),"warnings":[],"files":files}));
        }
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
