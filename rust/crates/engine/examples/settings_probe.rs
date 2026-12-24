//! Resolved settings that a change of one setting moves. Reads the lines of
//! migration/follow-settings.mjs and writes its own differences.
use postext_engine::Styles;
use serde_json::{Map, Value};
use std::io::{BufRead, Write};

fn flat(v: &Value, at: &str, out: &mut Map<String, Value>) {
    match v {
        Value::Object(o) if o.get("hex").is_some_and(Value::is_string) => {
            out.insert(at.into(), o["hex"].as_str().unwrap().to_lowercase().into());
        }
        Value::Object(o) if o.contains_key("value") && o.contains_key("unit") => {
            out.insert(at.into(), format!("{}{}", o["value"], o["unit"].as_str().unwrap_or("")).into());
        }
        Value::Object(o) => {
            o.iter().for_each(|(k, v)| flat(v, &if at.is_empty() { k.clone() } else { format!("{at}.{k}") }, out))
        }
        Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| flat(v, &format!("{at}[{i}]"), out)),
        _ => _ = out.insert(at.into(), v.clone()),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let read = |config: &Value| -> Result<Map<String, Value>, String> {
        let mut out = Map::new();
        flat(&Styles::resolve(config, "en-us").map_err(|e| e.to_string())?.settings, "", &mut out);
        Ok(out)
    };
    let base = read(&serde_json::json!({}))?;
    let mut out = std::io::stdout().lock();
    writeln!(out, "{}", serde_json::json!({ "base": base }))?;
    for line in std::io::stdin().lock().lines() {
        let request: Value = serde_json::from_str(&line?)?;
        let answer = match read(&request["config"]) {
            Ok(now) => {
                let keys: std::collections::BTreeSet<_> = base.keys().chain(now.keys()).collect();
                let mut diff = Map::new();
                for k in keys.into_iter().filter(|k| base.get(*k) != now.get(*k)) {
                    diff.insert(k.clone(), now.get(k).cloned().unwrap_or(Value::Null));
                }
                serde_json::json!({ "diff": diff })
            }
            Err(e) => serde_json::json!({ "error": e }),
        };
        writeln!(out, "{answer}")?;
    }
    Ok(())
}
