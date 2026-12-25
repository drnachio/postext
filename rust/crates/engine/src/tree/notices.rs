//! The findings of a book under the names that 1.x gives them.
use super::Record;
use crate::{
    Snapshot, SourceRange,
    quality::{ColumnConcern, ContentChange, MediaChange},
};
use serde_json::Value;

fn notice(kind: &str, source: Option<SourceRange>, page: Option<usize>) -> Record {
    let mut out = Record::default();
    out.set("kind", kind);
    if let Some(source) = source {
        out.set("sourceStart", source.start.utf16).set("sourceEnd", source.end.utf16);
    }
    out.some("pageIndex", page);
    out
}

pub(super) fn write(book: &Snapshot) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for n in book.column_notices() {
        let mut item = notice(n.concern.code(), Some(n.source), n.page);
        match n.concern {
            ColumnConcern::UnknownFlow { value } => item.set("value", value.as_ref()),
            ColumnConcern::TooNarrow { columns, width_px } => item.set("columns", columns).set("widthPx", width_px),
        };
        out.push(item.into());
    }
    for n in book.content_notices() {
        let converted = |what: &str| {
            let mut item = notice("gfmConverted", Some(n.source), Some(n.page));
            item.set("construct", what);
            item
        };
        // The review of the media reports an empty caption.
        let item = match n.change {
            ContentChange::PipeTable => converted("table"),
            ContentChange::Image => converted("image"),
            ContentChange::EmptyCaption { .. } => continue,
        };
        out.push(item.into());
    }
    for n in book.media_notices() {
        let mut item = notice(n.change.code(), Some(n.source), n.page);
        item.set("resourceId", n.resource.as_ref());
        match n.change {
            MediaChange::VideoUrlInvalid { url } => {
                item.set("url", url.to_string());
            }
            MediaChange::EmptyCaption { label } => {
                item.set("label", label.to_string());
            }
            MediaChange::PictureBelowPrintSize { scale, print_width_px, width_px, page_width_px } => {
                item.set("scale", scale).set("printWidthPx", print_width_px);
                item.set("widthPx", width_px).set("pageWidthPx", page_width_px);
            }
            MediaChange::ResourceMoved { empty_px, empty_mm } => {
                item.set("emptyPx", empty_px).set("emptyMm", empty_mm);
            }
            _ => (),
        }
        out.push(item.into());
    }
    for n in book.markup_notices() {
        let mut item = notice(n.kind.code(), Some(n.source), n.page);
        item.set("name", n.name.as_ref());
        out.push(item.into());
    }
    for (i, d) in book.diagnostics().iter().enumerate() {
        let mut item = notice(d.code, d.source, d.page);
        if let Some(line) = book.diagnostic_line(i).and_then(|at| book.line(at)) {
            item.set("text", line.text());
            if d.code == "raggedLine" {
                item.some("ratio", line.line.ragged_space_ratio);
            }
        }
        if let Some(extra) = book.diagnostic_callout(i) {
            item.set("columnIndex", extra.column).set("overflowPx", extra.overflow_px);
        }
        out.push(item.into());
    }
    out
}
