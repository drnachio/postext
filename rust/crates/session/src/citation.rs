//! Public CSL processing shares the book formatter, without opening a
//! document or retaining a second copy of the active book in the host.
use crate::{
    Reply,
    commands::{bad, flag, text},
};
use postext_engine::{
    Result,
    citations::csl::{Cluster, Options, Processor, Rich},
};
use serde_json::{Value, json};

pub(crate) fn format(v: &Value) -> Result<Reply> {
    let source = v.get("localeXml").map(|_| text(v, "localeXml")).transpose()?;
    let proc = Processor::with_locale(text(v, "style")?, text(v, "locale")?, source)?.with_options(Options {
        collapse_ranges: v.get("collapseRanges").map(|_| flag(v, "collapseRanges", false)).transpose()?,
        unnumbered_notes: flag(v, "unnumberedNotes", false)?,
    });
    let Some(clusters) = v.get("clusters") else {
        return Ok(Reply::json(json!({
            "kind": if proc.is_note() { "note" } else { "in-text" },
            "numeric": proc.is_numeric(),
            "terms": {"and": proc.term("and","",false), "etAl": proc.term("et-al","",false)}
        })));
    };
    let items = v["items"].as_array().ok_or_else(|| bad("items"))?;
    let mut groups = Vec::new();
    for group in clusters.as_array().ok_or_else(|| bad("clusters"))? {
        for item in group["items"].as_array().ok_or_else(|| bad("cluster items"))? {
            text(item, "id")?;
        }
        groups.push(Cluster::from_interchange(group));
    }
    let ids = if let Some(ids) = v.get("ids") {
        let list = ids.as_array().ok_or_else(|| bad("ids"))?;
        Some(list.iter().map(|x| x.as_str().map(str::to_owned).ok_or_else(|| bad("id"))).collect::<Result<Vec<_>>>()?)
    } else {
        None
    };
    let out = proc.process(items, &groups, ids.as_deref())?;
    let bib = out.bibliography;
    let entries = bib
        .entries
        .iter()
        .map(|entry| {
            let mut row = json!({"id":entry.id,"html":entry.html()});
            if !entry.label.is_empty() {
                row["label"] = Value::String(entry.label.html());
            }
            row
        })
        .collect::<Vec<_>>();
    Ok(Reply::json(json!({
        "citations": out.citations.iter().map(Rich::html).collect::<Vec<_>>(),
        "numbers": out.numbers,
        "bibliography": {"entries": entries, "labelColumn": bib.label_column,
            "hangingIndent": bib.hanging_indent, "entrySpacing": bib.entry_spacing},
    })))
}
