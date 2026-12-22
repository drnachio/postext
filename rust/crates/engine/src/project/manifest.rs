use super::files::path;
use super::{FontVariant, Resource};
use crate::{Diagnostic, Error, Result};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn array(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn nonempty(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.is_empty())
}

fn require(condition: bool, key: &str) -> Result<()> {
    condition.then_some(()).ok_or_else(|| Error::Manifest(key.to_owned()))
}

fn check_path(v: &Value) -> Result<()> {
    path(v.as_str().ok_or_else(|| Error::Manifest("expected file name".into()))?)?;
    Ok(())
}

fn check_content(value: &Value, v1: bool, design: bool) -> Result<()> {
    if v1 {
        return check_path(value);
    }
    require(value.is_array() && (design || !array(value).is_empty()), "chapters")?;
    for chapter in array(value) {
        require(chapter["title"].is_string(), "chapter title")?;
        check_path(&chapter["file"])?;
    }
    Ok(())
}

fn check_layer(v: &Value, outer: bool) -> Result<()> {
    require(v.is_object(), "layer")?;
    for key in ["name", "description", "identifier"] {
        require(v.get(key).is_none_or(Value::is_string), key)?;
    }
    for key in ["config", "view", "start"] {
        require(v.get(key).is_none_or(Value::is_object), key)?;
    }
    if let Some(scope) = v["view"].get("canvasScope") {
        require(scope == "book" || scope == "chapter", "view.canvasScope")?;
    }
    if let Some(file) = v.get("coverMarkdown") {
        check_path(file)?;
    }
    if let Some(resources) = v.get("resources") {
        require(resources.is_array(), "resources")?;
        for spec in array(resources) {
            require(nonempty(&spec["id"]) && (!outer || nonempty(&spec["typeId"])), "resource id or typeId")?;
            for key in ["file", "poster", "pdfFile", "printFile"] {
                if let Some(file) = spec.get(key) {
                    check_path(file)?;
                }
            }
        }
    }
    Ok(())
}

pub(super) fn validate(v: &Value) -> Result<u64> {
    let v1 = match v["version"].as_u64() {
        Some(1) => true,
        Some(2) => false,
        _ => return Err(Error::Version(format!("manifest {}", v["version"]))),
    };
    require(nonempty(&v["id"]) && nonempty(&v["name"]), "id or name")?;
    check_layer(v, true)?;
    for key in ["locale", "thumbnail", "openLocale", "license", "credits"] {
        require(v.get(key).is_none_or(Value::is_string), key)?;
    }
    for key in ["tags", "locales"] {
        if let Some(list) = v.get(key) {
            require(list.is_array() && array(list).iter().all(nonempty), key)?;
        }
    }
    if let Some(design) = v.get("design") {
        require(design["parts"].is_array() && array(&design["parts"]).iter().all(nonempty), "design.parts")?;
    }
    if let Some(localized) = v.get("localized") {
        require(localized.is_object(), "localized")?;
        for layer in localized.as_object().unwrap().values() {
            check_layer(layer, false)?;
        }
    }
    let chapters = if v1 { &v["markdown"] } else { &v["chapters"] };
    if let Some(map) = chapters.as_object() {
        require(!map.is_empty(), "empty edition list")?;
        for values in map.values() {
            check_content(values, v1, false)?;
        }
    } else {
        check_content(chapters, v1, v.get("design").is_some())?;
    }
    if let Some(fonts) = v.get("fonts") {
        require(fonts.is_array(), "fonts")?;
        for font in array(fonts) {
            require(nonempty(&font["name"]) && font["variants"].is_array(), "font family")?;
            require(font.get("fallback").is_none_or(nonempty), "font fallback")?;
            for variant in array(&font["variants"]) {
                require(variant["weight"].as_u64().is_some_and(|n| (1..=1000).contains(&n)), "font weight")?;
                check_path(&variant["file"])?;
            }
        }
    }
    match v.get("configVersion") {
        None => Ok(0),
        Some(rule) => rule.as_u64().ok_or_else(|| Error::Manifest("configVersion".into())),
    }
}

pub(super) fn extend(v: &mut Value, layer: &Value) {
    if let (Some(v), Some(layer)) = (v.as_object_mut(), layer.as_object()) {
        for (k, item) in layer {
            v.insert(k.clone(), item.clone());
        }
    }
}

pub(super) fn resources(manifest: &Value, wording: &Value, diagnostics: &mut Vec<Diagnostic>) -> Vec<Resource> {
    let overrides: BTreeMap<_, _> =
        array(&wording["resources"]).iter().map(|r| (r["id"].as_str().unwrap(), r)).collect();
    let specs = array(&manifest["resources"]);
    let mut taken: BTreeSet<String> = specs.iter().map(|s| s["id"].as_str().unwrap().to_owned()).collect();
    let mut first: BTreeMap<String, usize> = BTreeMap::new();
    let mut next = BTreeMap::new();
    let mut out: Vec<Resource> = Vec::new();
    for spec in specs {
        let id = spec["id"].as_str().unwrap();
        let mut localized = spec.clone();
        if let Some(wording) = overrides.get(id) {
            extend(&mut localized, wording);
            if ["file", "poster"].iter().any(|key| nonempty(&wording[key]) && wording[key] != spec[key]) {
                for key in ["width", "height", "pdfFile", "printFile", "fileResolution"] {
                    if wording.get(key).is_none() {
                        localized.as_object_mut().unwrap().shift_remove(key);
                    }
                }
            }
        }
        if let Some(&i) = first.get(id) {
            if out[i].spec == localized {
                diagnostics.push(Diagnostic::warning(
                    "duplicate-resource",
                    format!("{id} is an exact duplicate and was omitted"),
                ));
                continue;
            }
            let n = next.entry(id).or_insert(2);
            let name = loop {
                let name = format!("{id}-{n}");
                *n += 1;
                if taken.insert(name.clone()) {
                    break name;
                }
            };
            diagnostics.push(Diagnostic::warning(
                "renamed-resource",
                format!("{id} is also used by {name}. References keep the first resource"),
            ));
            localized["id"] = Value::String(name);
        } else {
            first.insert(id.to_owned(), out.len());
        }
        let codes = localized["video"]["url"].is_string().then(Default::default);
        out.push(Resource { spec: localized, codes });
    }
    out
}

pub(super) fn fonts(manifest: &Value, config: &mut Value, diagnostics: &mut Vec<Diagnostic>) -> Vec<FontVariant> {
    let mut fonts = Vec::new();
    let mut custom = array(&manifest["config"]["customFonts"]).to_vec();
    for family in array(&manifest["fonts"]) {
        let name = family["name"].as_str().unwrap();
        let fallback = family["fallback"]
            .as_str()
            .map(str::trim)
            .filter(|f| !f.is_empty() && !f.eq_ignore_ascii_case(name.trim()));
        let mut variants = Vec::new();
        for v in array(&family["variants"]) {
            let file = v["file"].as_str().unwrap();
            let ext = file.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(), "ttf" | "otf" | "woff2") {
                diagnostics.push(Diagnostic::warning("unsupported-font", format!("Unsupported font file {file}")));
                continue;
            }
            let weight = v["weight"].as_u64().unwrap() as u16;
            let italic = v["style"] == "italic";
            let style = if italic { "italic" } else { "normal" };
            variants.push(
                json!({"weight":weight,"style":style,"fileId":file,"fileName":file.rsplit('/').next(),"format":ext}),
            );
            fonts.push(FontVariant {
                family: name.to_owned(),
                weight,
                italic,
                file: file.to_owned(),
                redistributable: family["redistributable"] != false,
                fallback: fallback.map(str::to_owned),
            });
        }
        if !variants.is_empty() || fallback.is_some() {
            let mut item = json!({"name":name, "variants":variants});
            if family["redistributable"] == false {
                item["redistributable"] = false.into();
            }
            if let Some(f) = fallback {
                item["fallback"] = f.into();
            }
            custom.push(item);
        }
    }
    if !custom.is_empty() {
        config["customFonts"] = Value::Array(custom);
    }
    fonts
}
