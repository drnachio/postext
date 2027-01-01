//! Import a returned Word file against an open project without replacing
//! the session's source or composed pages. Transfer only the changed texts.
use crate::{Reply, commands::bad};
use postext_engine::{
    CancellationToken, Document, Error, ResourceField, ResourceTarget, Result,
    publication::word::{Change, ChangeKind, ChangeStatus, Comment, ReadOptions, WordDocument, WordVariant},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(crate) fn status(bytes: &[u8]) -> Result<Reply> {
    use postext_engine::publication::word::ReviewStatus;
    let status = WordDocument::review_status(bytes, &ReadOptions::default(), &CancellationToken::new())?;
    Ok(Reply::json(
        match status {
            ReviewStatus::Embedded => "embedded",
            ReviewStatus::Lost => "lost",
            ReviewStatus::Absent => "absent",
        }
        .into(),
    ))
}

fn edit(e: &Change) -> Value {
    let absent =
        e.chapter.is_empty() && e.resource.is_none() || matches!(e.reason, Some("resource-removed" | "table-row"));
    let kind = match e.kind {
        _ if e.reason == Some("bookmarks-lost") => "text",
        ChangeKind::Text => "text",
        ChangeKind::Format => "format",
        ChangeKind::Paragraph => "paragraph",
        ChangeKind::Tracked => "tracked",
    };
    let status = match e.status {
        ChangeStatus::Applied => "applied",
        ChangeStatus::Conflict => "conflict",
        ChangeStatus::Rejected => "rejected",
    };
    let mut result = json!({
        "start":if absent {-1} else {e.start.utf16 as i64},
        "end":if absent {-1} else {e.end.utf16 as i64},
        "before":e.before,"after":e.after,"status":status,"kind":kind
    });
    if let Some(t) = &e.resource {
        result["resourceId"] = t.id.as_ref().into();
        result["field"] = t.field.to_string().into();
    } else if !e.chapter.is_empty() {
        result["chapter"] = e.chapter.as_str().into();
    }
    if let Some(key) = &e.citation {
        result["citation"] = key.as_str().into();
    }
    if let Some(part) = e.citation_part {
        result["citationPart"] = part.into();
    }
    if let Some(reason) = e.reason {
        result["reason"] = reason.into();
    }
    result
}

fn comment(c: &Comment) -> Value {
    let mut result = json!({"start":c.start.utf16,"end":c.end.utf16,"text":c.text});
    if let Some(t) = &c.resource {
        result["resourceId"] = t.id.as_ref().into();
    } else if !c.chapter.is_empty() {
        result["chapter"] = c.chapter.as_str().into();
    }
    if let Some(author) = c.author.as_deref().filter(|s| !s.is_empty()) {
        result["author"] = author.into();
    }
    result
}

fn update(target: &ResourceTarget, doc: &Document) -> Result<Value> {
    let mut value = json!({"kind":"resource","resourceId":target.id,
        "text":target.text(doc).ok_or(Error::InvalidPosition)?});
    if let ResourceField::Cell { row, column } = target.field {
        value["field"] = "cell".into();
        value["row"] = row.into();
        value["col"] = column.into();
    } else {
        value["field"] = target.field.to_string().into();
    }
    Ok(value)
}

pub(crate) fn review(current: &Document, req: &Value, bytes: &[u8]) -> Result<Reply> {
    let ids = req["ids"]
        .as_array()
        .ok_or_else(|| bad("ids"))?
        .iter()
        .map(|s| s.as_str().ok_or_else(|| bad("chapter id")))
        .collect::<Result<Vec<_>>>()?;
    let cancel = CancellationToken::new();
    let mut word = WordDocument::open_with(bytes, &ReadOptions::default(), &cancel)?;
    let rebuilt = req["rebuilt"] == true
        && word.export_id().is_none()
        && word.restore_review(&current.file("review/rebuilt.json")?, &cancel)?;
    let revision = word.apply_named(current, ids.iter().copied(), &cancel)?;
    let (variant, writer) = match revision.variant {
        WordVariant::Semantic => ("semantic", "semantic"),
        WordVariant::Formatted => ("formatted", "semantic"),
        WordVariant::Facsimile => ("facsimile", "formatted"),
    };
    let mut updates = vec![];
    let mut chapters = BTreeSet::new();
    let mut fields = BTreeSet::new();
    for change in revision.changes.iter().filter(|e| e.status == ChangeStatus::Applied) {
        if let Some(t) = &change.resource {
            fields.insert(t);
        } else {
            chapters.insert(change.chapter.as_str());
        }
    }
    for (i, id) in ids.iter().enumerate() {
        if chapters.contains(id) {
            let chapter = revision.document.chapter(i).ok_or(Error::InvalidPosition)?;
            updates.push(json!({"kind":"markdown","chapter":i,"text":chapter.source.text()}));
        }
    }
    for target in fields {
        updates.push(update(target, &revision.document)?);
    }
    let mut result = json!({
        "variant":variant,"writer":writer,"exportId":revision.export_id,
        "changed":revision.changed(),"updates":updates,
        "edits":revision.changes.iter().map(edit).collect::<Vec<_>>(),
        "comments":revision.comments.iter().map(comment).collect::<Vec<_>>(),
    });
    if rebuilt {
        result["rebuilt"] = true.into();
    }
    if let Some(design) = word.export_design() {
        result["design"] = design.into();
    }
    Ok(Reply::json(result))
}
