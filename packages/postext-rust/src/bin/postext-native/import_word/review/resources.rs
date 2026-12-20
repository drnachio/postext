//! Project edits already resolved the owning locale. A loose manuscript
//! saves only changed fields of its original external resource catalog.
use super::Update;
use crate::{Args, Failure, Result, input::Book, output};
use postext::engine::{
    Limits,
    publication::word::{ChangeStatus, Revision},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

fn similar(original: &str, value: &Value) -> Result<String> {
    let indent = original
        .lines()
        .skip(1)
        .find_map(|line| {
            let text = line.trim_start_matches([' ', '\t']);
            let n = line.len() - text.len();
            (n > 0 && text.starts_with('"')).then(|| &line[..n.min(10)])
        })
        .unwrap_or("  ");
    let pretty = serde_json::to_string_pretty(value)?;
    let mut out = String::new();
    if original.starts_with('\u{feff}') {
        out.push('\u{feff}');
    }
    for line in pretty.lines() {
        let text = line.trim_start_matches(' ');
        let count = (line.len() - text.len()) / 2;
        for _ in 0..count {
            out.push_str(indent);
        }
        out.push_str(text);
        out.push('\n');
        if out.len() > Limits::default().manifest_bytes {
            return Err(Failure::new("Updated resource manifest exceeds size limit"));
        }
    }
    if !original.ends_with('\n') {
        out.pop();
    }
    Ok(out)
}

pub(super) fn plan(args: &Args, book: &Book, r: &Revision) -> Result<Option<Update>> {
    let fields: BTreeSet<_> =
        r.changes.iter().filter(|e| e.status == ChangeStatus::Applied).filter_map(|e| e.resource.as_ref()).collect();
    if fields.is_empty() {
        return Ok(None);
    }
    let invalid = || Failure::new("Cannot identify the original resource declaration");
    let (name, original) = if book.kind == "markdown" {
        let root = args.get("resources").ok_or_else(invalid)?;
        let path = output::child(Path::new(root), "resources.json")?;
        (path.to_str().ok_or_else(invalid)?.to_owned(), book.doc.file("resources/resources.json")?)
    } else {
        ("preset.json".to_owned(), book.doc.file("preset.json")?)
    };
    let before = std::str::from_utf8(&original).map_err(|_| invalid())?;
    let after = if book.kind == "markdown" {
        let mut document: Value = serde_json::from_str(before.trim_start_matches('\u{feff}'))?;
        let specs = document.as_array_mut().ok_or_else(invalid)?;
        let mut rows = BTreeMap::new();
        for (i, spec) in specs.iter().enumerate() {
            let id = spec["id"].as_str().ok_or_else(invalid)?;
            if rows.insert(id.to_owned(), i).is_some() {
                return Err(invalid());
            }
        }
        for target in fields {
            let &row = rows.get(target.id.as_ref()).ok_or_else(invalid)?;
            target.field.set(&mut specs[row], target.text(&r.document).ok_or_else(invalid)?)?;
        }
        similar(before, &document)?
    } else {
        similar(before, r.document.manifest())?
    };
    Ok((after != before).then(|| Update { name, before: before.into(), after }))
}
