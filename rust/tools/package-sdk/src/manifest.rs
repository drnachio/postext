//! Reconstruct the dependency and feature tables from Cargo itself.
//! Fail on a new dependency shape rather than silently dropping a condition.
use crate::{PUBLISHED, Packages, Result};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

fn dependency(d: &Value) -> Result<String> {
    let published = d["source"].is_null() && d["name"].as_str().is_some_and(|name| PUBLISHED.contains(&name));
    if !published && d["source"].as_str() != Some("registry+https://github.com/rust-lang/crates.io-index")
        || !d["target"].is_null()
        || !d["rename"].is_null()
        || !d["registry"].is_null()
    {
        return Err(format!("unsupported registry dependency: {d}").into());
    }
    Ok(format!(
        "{{ version = {}, optional = {}, default-features = {}, features = {} }}",
        d["req"], d["optional"], d["uses_default_features"], d["features"]
    ))
}

pub fn render(original: &str, sdk: &Value, packages: &Packages) -> Result<String> {
    let mut out = original.split_once("[features]").ok_or("missing SDK features")?.0.to_owned();
    let mut deps = BTreeMap::new();
    let mut dev = BTreeMap::new();
    for package in std::iter::once(sdk).chain(packages.values()) {
        for d in package["dependencies"].as_array().ok_or("missing dependencies")? {
            let key = d["name"].as_str().ok_or("missing dependency name")?;
            if !d["path"].is_null() && !PUBLISHED.contains(&key) {
                if !packages.contains_key(key) {
                    return Err(format!("unresolved workspace dependency {key}").into());
                }
                continue;
            }
            let table = match d["kind"].as_str() {
                None => &mut deps,
                Some("dev") if package["name"] == "postext" => &mut dev,
                Some("dev") => continue,
                _ => return Err(format!("unsupported dependency kind: {d}").into()),
            };
            let spec = dependency(d)?;
            if let Some(old) = table.insert(key, spec.clone())
                && old != spec
            {
                return Err(format!("conflicting dependencies for {key}").into());
            }
        }
    }
    out.push_str("[features]\n");
    let core = packages["postext-engine"]["features"].as_object().ok_or("engine features")?;
    let features = sdk["features"].as_object().ok_or("SDK features")?;
    let mut forwarded = BTreeSet::new();
    for (name, items) in features {
        let mut expanded = BTreeSet::new();
        for item in items.as_array().ok_or("feature array")? {
            let feature = item.as_str().ok_or("feature name")?;
            if let Some(f) = feature.strip_prefix("postext-engine/") {
                let list = core.get(f).and_then(|v| v.as_array()).ok_or("unrecognized engine feature")?;
                forwarded.insert(f);
                for link in list {
                    expanded.insert(link.as_str().ok_or("feature link")?);
                }
            } else {
                expanded.insert(feature);
            }
        }
        writeln!(out, "{name} = {}", serde_json::to_string(&expanded)?)?;
    }
    for key in core.keys() {
        if key != "default" && !forwarded.contains(key.as_str()) {
            return Err(format!("engine feature {key} is missing from SDK").into());
        }
    }
    for (kind, items) in [("dependencies", deps), ("dev-dependencies", dev)] {
        writeln!(out, "\n[{kind}]")?;
        for (name, spec) in items {
            writeln!(out, "{name} = {spec}")?;
        }
    }
    // Forward Cargo's documentation settings. New tables require explicit
    // handling so targets and their requirements cannot change unnoticed.
    for section in original.split("\n[").skip(1) {
        let key = section.split_once(']').ok_or("manifest table")?.0;
        match key {
            "package" | "features" | "dependencies" | "dev-dependencies" => (),
            "package.metadata.docs.rs" | "[bin" | "[example" => write!(out, "\n[{section}")?,
            _ => return Err(format!("unhandled SDK manifest table {key}").into()),
        }
    }
    Ok(out)
}
