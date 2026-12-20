//! Exercise the public IDML interface on a stream of externally captured
//! conversion requests. Only this test driver knows the filesystem.
#[cfg(feature = "publication")]
mod driver {
    use postext_engine::publication::idml::{
        Archive, Document,
        import::{Conditions, Layout, Options},
    };
    use serde_json::{Value, json};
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

    fn convert(stage: &str, req: &Value) -> Result<Value, Box<dyn Error>> {
        let bytes = fs::read(req["path"].as_str().ok_or("missing path")?)?;
        let doc = if let Some(member) = req["member"].as_str() {
            Document::read(&Archive::open(&bytes)?.document(member)?)?
        } else {
            Document::read(&bytes)?
        };
        let opt = policy(&req["policy"]);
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
