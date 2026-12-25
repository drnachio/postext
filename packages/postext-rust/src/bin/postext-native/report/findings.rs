//! The findings of the composition, as the command of 1.x reports them.
use super::{Book, Report, Snapshot, quality::Sources};
use crate::selection;
use postext::engine::quality::Finding;
use serde_json::{Map, Value, json};

/// The values that go with a finding for the programs that read the report.
/// The other kinds say all in their message.
fn data(finding: &Finding) -> Option<Value> {
    const LOCALE: &[&str] = &["locale"];
    let (always, given): (&[&str], &[&str]) = match finding.kind() {
        "gfmConverted" => (&["construct"], &["resourceId"]),
        "resourceMoved" => (&["resourceId", "emptyMm"], &[]),
        "folioMissing" => (&["template", "elementId", "slot", "folio", "side", "drawnOn", "siblings"], &[]),
        "frameOverflow" => (
            &["template", "frame", "fenceIndex", "locale", "overflowMm", "configPath", "stepsTried", "scale"],
            &["imageScale", "proposals"],
        ),
        "continueTargetMissing" => {
            (&["template", "frame", "fenceIndex", "target"], &["before", "fromChapter", "configPath"])
        }
        "frameContinuationLimit" => (&["template", "frame", "fenceIndex", "pages", "overflowMm", "configPath"], &[]),
        "duplicatePageId" => (&["id", "firstPageIndex"], &[]),
        "duplicatePageLabel" => (&["label", "firstPageIndex"], &[]),
        "pageLabelOutOfSequence" => (&["label", "previousLabel", "expectedLabel"], &[]),
        "labelAnchorUnknown" if finding.details.get("connector").is_some() => {
            (&["resourceId", "anchor", "known", "connector", "frame"], LOCALE)
        }
        "labelAnchorUnknown" => (&["resourceId", "anchor", "known"], LOCALE),
        "anchorUnlabelled" => (&["resourceId", "anchor", "style"], LOCALE),
        "labelOverflow" => (&["resourceId", "text", "anchor", "widthPct", "scale"], LOCALE),
        "labelOverlap" => (&["resourceId", "text", "anchor", "with", "withAnchor", "withSymbol", "count"], LOCALE),
        "frameCovered" | "frameOutsideArea" | "decorationOverlap" | "diagram" => {
            let mut rest = finding.details.as_object()?.clone();
            for place in ["kind", "sourceStart", "sourceEnd", "pageIndex"] {
                rest.shift_remove(place);
            }
            return Some(rest.into());
        }
        "glyphFallbackAt" => {
            let d = &finding.details;
            let mut out = json!({
                "requested":{"family":d["family"],"weight":d["weight"],"style":d["style"]},"characters":d["characters"]
            });
            if let Some(name) = d.get("supplier") {
                out["resolved"] = json!({"family":name});
            }
            return Some(out);
        }
        _ => return None,
    };
    let fields = always.iter().chain(given);
    let fields: Map<_, _> =
        fields.filter_map(|&name| Some((name.to_owned(), finding.details.get(name)?.clone()))).collect();
    Some(fields.into())
}

impl Report {
    /// Reports what the composition found, chapter by chapter.
    pub(super) fn findings(&mut self, view: &Snapshot, book: &Book) {
        let mut places = Sources::new(view, book);
        let chapters: Vec<_> = selection::pages(view).iter().map(|page| page.chapter - 1).collect();
        let mut list = view.findings();
        let of = |f: &Finding| f.chapter.or_else(|| chapters.get(f.page()?).copied()).unwrap_or(usize::MAX);
        list.sort_by_key(of);
        for finding in list {
            let kind = finding.kind();
            // The report of the fonts has each face once.
            if kind == "glyphFallback" {
                continue;
            }
            let severity = if finding.is_note() { "info" } else { "warning" };
            let mut record = json!({"kind":kind,"severity":severity,"message":finding.message()});
            let start = finding.details["sourceStart"].as_u64().and_then(|n| usize::try_from(n).ok());
            if let (Some(chapter), Some(start)) = (finding.chapter, start)
                && let Some(at) = places.line(chapter, start)
            {
                record["at"] = at.into();
            }
            if let Some(page) = finding.page().and_then(|n| view.page(n)) {
                record["page"] = page.label.as_ref().into();
            }
            if let Some(data) = data(&finding) {
                record["data"] = data;
            }
            self.warn(record);
        }
    }
}
