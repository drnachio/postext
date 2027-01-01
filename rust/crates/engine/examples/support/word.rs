//! Project ingestion and the legacy edit projection shared by the probes.
use postext_engine::{
    Chapter, Document,
    publication::word::{ChangeKind, ChangeStatus, Revision},
};
use serde_json::{Value, json};
pub fn edits(r: &Revision) -> Vec<Value> {
    r.changes
        .iter()
        .map(|e| {
            let kind = match e.kind {
                ChangeKind::Text => "text",
                ChangeKind::Tracked => "tracked",
                ChangeKind::Format => "format",
                ChangeKind::Paragraph => "paragraph",
            };
            let status = match e.status {
                ChangeStatus::Applied => "applied",
                ChangeStatus::Conflict => "conflict",
                ChangeStatus::Rejected => "rejected",
            };
            let mut item = json!({
                "start":e.start.utf16, "end":e.end.utf16,
                "before":e.before, "after":e.after,
                "kind":kind, "status":status
            });
            if let Some(target) = &e.resource {
                item["resourceId"] = target.id.as_ref().into();
                item["field"] = target.field.to_string().into();
            } else {
                item["chapter"] = e.chapter.as_str().into();
            }
            if let Some(key) = &e.citation {
                item["citation"] = key.as_str().into();
            }
            if let Some(part) = e.citation_part {
                item["citationPart"] = part.into();
            }
            if let Some(reason) = e.reason {
                item["reason"] = reason.into();
            }
            item
        })
        .collect()
}

pub fn project(rows: &[Value]) -> Result<Document, Box<dyn std::error::Error>> {
    let mut chapters = vec![];
    for c in rows {
        chapters.push(Chapter::new(
            c["id"].as_str().ok_or("chapter id")?,
            c["title"].as_str().unwrap_or(""),
            c["markdown"].as_str().ok_or("source")?,
        ));
    }
    if let Some(resources) = rows.first().and_then(|r| r.get("resources")) {
        let manifest = json!({"name":"Review","version":1,"id":"review","locale":"en",
            "configVersion":postext_engine::CONFIG_VERSION, "markdown":rows[0]["id"],"config":{},"resources":resources});
        return Ok(postext_engine::OpenOptions::default().from_parts(manifest, chapters, Default::default())?);
    }
    Ok(Document::book("Review", "en", chapters, json!({}))?)
}
