//! Only the SDK may turn Word bookmarks into edits. Output paths come
//! from the locally opened book, never from the returned XML or its map.
mod resources;
mod save;
mod words;
use super::diff;
use crate::{
    Args, Failure, Report, Result,
    input::{self, Book},
    terminal,
};
use postext::engine::ResourceTarget;
use postext::engine::publication::word::{BookReview, ChangeKind, ChangeStatus, Revision, WordVariant};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Write},
    time::Instant,
};

struct Locations<'a> {
    lines: BTreeMap<&'a str, (&'a str, Vec<usize>)>,
}
impl<'a> Locations<'a> {
    fn new(book: &'a Book, r: &Revision) -> Self {
        let mut lines = BTreeSet::new();
        for name in r.changes.iter().map(|e| &e.chapter).chain(r.comments.iter().map(|c| &c.chapter)) {
            lines.insert(name.as_str());
        }
        let lines = book
            .doc
            .chapters()
            .enumerate()
            .filter(|(_, c)| lines.contains(c.file.as_ref()))
            .map(|(i, c)| {
                let path = book.sources.get(i).map_or(c.file.as_ref(), String::as_str);
                let ends =
                    c.source.text().encode_utf16().enumerate().filter_map(|(i, u)| (u == 10).then_some(i)).collect();
                (c.file.as_ref(), (path, ends))
            })
            .collect();
        Self { lines }
    }
    fn at(&self, id: &str, offset: usize, resource: Option<&ResourceTarget>, v: &mut Value) -> String {
        if let Some(t) = resource {
            v["resourceId"] = t.id.as_ref().into();
            v["field"] = t.field.to_string().into();
            return format!("resource {} {}", t.id, t.field);
        }
        v["chapter"] = id.into();
        self.lines.get(id).map_or_else(
            || id.to_owned(),
            |(path, ends)| format!("{path}:{}", ends.partition_point(|&i| i < offset) + 1),
        )
    }
}

fn describe(book: &Book, result: &Revision, file: &str, report: &mut Report) {
    let (variant, writer) = match result.variant {
        WordVariant::Semantic => ("semantic", "semantic"),
        WordVariant::Formatted => ("formatted", "semantic"),
        WordVariant::Facsimile => ("facsimile", "formatted"),
    };
    report.data["variant"] = variant.into();
    report.data["writer"] = writer.into();
    report.data["exportId"] = json!(result.export_id);
    for note in &result.notes {
        let (warns, message) = words::note(note, file);
        if warns {
            report.warn(json!({"kind":format!("docx.{}", note.code()),"severity":"warning","message":message}));
        } else {
            report.info(&terminal::dim(&message));
        }
    }
    if !result.notes.is_empty() {
        report.data["notes"] = result.notes.iter().map(|note| note.to_value()).collect();
    }
    report.diagnostics(&result.diagnostics);
    let locations = Locations::new(book, result);
    let mut counts = [0usize; 3];
    let mut edits = Vec::with_capacity(result.changes.len());
    for e in &result.changes {
        let kind = match e.kind {
            ChangeKind::Text => "text",
            ChangeKind::Tracked => "tracked",
            ChangeKind::Format => "format",
            ChangeKind::Paragraph => "paragraph",
        };
        let (index, status) = match e.status {
            ChangeStatus::Applied => (0, "applied"),
            ChangeStatus::Conflict => (1, "conflict"),
            ChangeStatus::Rejected => (2, "rejected"),
        };
        counts[index] += 1;
        let mut v = json!({"kind":kind,"status":status,"start":e.start.utf16,"end":e.end.utf16,
            "before":e.before,"after":e.after});
        let at = locations.at(&e.chapter, e.start.utf16, e.resource.as_ref(), &mut v);
        v["at"] = at.as_str().into();
        if let Some(reason) = e.reason {
            v["reason"] = reason.into();
        }
        let reason = e.reason.map_or_else(String::new, |s| terminal::dim(&format!("  ({})", words::reason(s))));
        let mark = match e.status {
            ChangeStatus::Applied => terminal::green(status),
            ChangeStatus::Conflict => terminal::yellow(status),
            ChangeStatus::Rejected => terminal::red(status),
        };
        report.info(&format!("  {mark} {at} {kind}: {}{reason}", words::change(&e.before, &e.after)));
        edits.push(v);
    }
    report.data["edits"] = Value::Array(edits);
    let mut told = vec![];
    report.data["comments"] = Value::Array(
        result
            .comments
            .iter()
            .map(|c| {
                let mut v = json!({"start":c.start.utf16,"end":c.end.utf16,"text":c.text});
                let at = locations.at(&c.chapter, c.start.utf16, c.resource.as_ref(), &mut v);
                v["at"] = at.as_str().into();
                if let Some(author) = &c.author {
                    v["author"] = author.as_str().into();
                }
                let author = c.author.as_ref().map(|name| format!(" {name}")).unwrap_or_default();
                told.push(format!("  {} {at}{author}: {}", terminal::cyan("comment"), words::clip(&c.text)));
                v
            })
            .collect(),
    );
    let [accepted, conflicts, rejected] = counts;
    report.unresolved_edits = conflicts + rejected != 0
        || result
            .diagnostics
            .iter()
            .any(|d| matches!(d.code, "docxLostBookmarks" | "docxResourceReview" | "docxGeneratedReview"));
    told.iter().for_each(|line| report.info(line));
    let comments = match result.comments.len() {
        0 => String::new(),
        n => format!(", {n} comments"),
    };
    report.info(&format!(
        "{file} ({variant}): {accepted} applied, {conflicts} in conflict, {rejected} rejected{comments}"
    ));
}

struct Update {
    name: String,
    before: String,
    after: String,
}
fn updates(book: &Book, result: &Revision) -> Result<Vec<Update>> {
    let modified: BTreeSet<_> =
        result.changes.iter().filter(|e| e.status == ChangeStatus::Applied).map(|e| e.chapter.as_str()).collect();
    let after = &result.document;
    let mut changes = Vec::new();
    let mut seen = BTreeMap::new();
    for (i, (a, b)) in book.doc.chapters().zip(after.chapters()).enumerate() {
        let name = book.sources.get(i).map_or(a.file.as_ref(), String::as_str);
        if a.file != b.file || seen.insert(name, i).is_some() {
            return Err(Failure::new(format!("Ambiguous review target {name:?}")));
        }
        if !modified.contains(a.file.as_ref()) {
            continue;
        }
        let before = a.source.text();
        let next = b.source.text();
        if before != next {
            let raw = book.doc.file(&a.file)?;
            let bom = if raw.starts_with(b"\xef\xbb\xbf") { "\u{feff}" } else { "" };
            if &raw[bom.len()..] != before.as_bytes() {
                return Err(Failure::new("Inconsistent source for Word review"));
            }
            changes.push(Update {
                name: name.to_owned(),
                before: format!("{bom}{before}"),
                after: format!("{bom}{next}"),
            });
        }
    }
    Ok(changes)
}

pub(super) fn apply(word: &mut BookReview, args: &Args, report: &mut Report) -> Result<()> {
    let start = Instant::now();
    let cancel = postext::engine::CancellationToken::new();
    let lost = word.map_lost();
    if word.export_id().is_none() && !lost {
        return Err(Failure::new(
            "This file has no usable Postext export map. To convert a Word document, omit the original book.",
        ));
    }
    let mut project = args.clone();
    project.command = "docx".into();
    project.inputs.remove(0);
    let (book, archive) = input::open_original(&project, Some(report))?;
    report.time("book", start);
    if lost {
        let start = Instant::now();
        // The file was written with its scores drawn, so they are drawn again.
        let engraved = input::engraved(&project, &book.doc, report)?;
        if word.recover(engraved.as_ref().unwrap_or(&book.doc), &cancel)?.is_none() {
            return Err(Failure::new(format!(
                "{}: comes from a postext export, but its export map is gone and cannot be written again from this book: none of its text is in the book, or it is a page facsimile, which needs the file as it was exported",
                args.inputs[0]
            )));
        }
        report.time("map", start);
    }
    let start = Instant::now();
    let result = word.apply(&book.doc, &cancel)?;
    let mut changes = updates(&book, &result)?;
    if let Some(item) = resources::plan(args, &book, &result)? {
        if changes.iter().any(|change| change.name == item.name) {
            return Err(Failure::new("Resource catalog aliases a chapter"));
        }
        changes.push(item);
    }
    describe(&book, &result, &args.inputs[0], report);
    report.data["files"] = Value::Array(changes.iter().map(|change| json!(change.name)).collect());
    report.time("edits", start);
    if args.flag("dry-run") {
        let mut text = String::new();
        for item in &changes {
            diff::append(&mut text, &item.name, &item.before, &item.after);
        }
        if args.flag("json") {
            report.data["diff"] = text.into();
        } else {
            io::stdout().lock().write_all(text.as_bytes())?;
        }
        report.info(&match changes.len() {
            0 => "dry run: nothing would change".into(),
            n => format!("dry run: {} would change", terminal::count(n, "file")),
        });
    } else if !changes.is_empty() {
        save::write(&project.inputs[0], &book, archive, &changes, report)?;
    }
    Ok(())
}
