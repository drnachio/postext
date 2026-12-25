//! The findings of a book under the names that 1.x gives them.
use super::Record;
use crate::{
    Snapshot, SourceRange,
    paragraph::number,
    quality::{
        ColumnConcern, ContentChange, FrameEdge, LineFault, MediaChange, NameProblem, Overlap, OverlapChange, Written,
    },
    vdt::{LineRole, ReferenceKind},
};
use serde_json::{Value, json};

fn notice(kind: &str, source: Option<SourceRange>, page: Option<usize>) -> Record {
    let mut out = Record::default();
    out.set("kind", kind);
    if let Some(source) = source {
        out.set("sourceStart", source.start.utf16).set("sourceEnd", source.end.utf16);
    }
    out.some("pageIndex", page);
    out
}

/// The figure or table whose words have the fault.
fn object(item: &mut Record, name: &str, role: LineRole) {
    let part = match role {
        LineRole::Caption => "caption",
        LineRole::ResourceNote => "note",
        LineRole::Cell(row, column) => {
            item.set("cell", json!({"row":row,"col":column}));
            "cell"
        }
        _ => return,
    };
    item.set("resourceId", name).set("part", part);
}

fn lines(book: &Snapshot) -> impl Iterator<Item = Value> {
    book.line_notices().into_iter().map(|n| {
        let mut item = notice(n.fault.code(), n.source, Some(n.page));
        let edge = |start: bool| if start { "start" } else { "end" };
        let mut lines = Value::from(n.lines);
        match n.fault {
            LineFault::Stack { start, text } | LineFault::OperatorBreak { start, text } => {
                item.set("edge", edge(start)).set("text", text);
            }
            LineFault::CitationBreak { text } | LineFault::WordTie { text } => {
                item.set("text", text);
            }
            LineFault::HyphenLadder { most } => {
                let count = lines.as_array().map_or(0, Vec::len);
                item.set("max", most).set("text", lines);
                lines = count.into();
            }
            LineFault::LastWordDivided { word } => {
                item.set("word", word);
                lines = Value::Null;
            }
        }
        if !lines.is_null() {
            item.set("lines", lines);
        }
        if let Some((name, role)) = n.object {
            object(&mut item, &name, role);
        }
        item.into()
    })
}

/// The names that lead nowhere.
fn names(book: &Snapshot) -> impl Iterator<Item = Value> {
    book.name_notices().into_iter().map(|n| {
        use NameProblem::*;
        let mut item = notice(n.problem.code(), Some(n.source), n.page);
        let key = match n.problem {
            UnknownEmbed | UnknownReference | HereNotEmbedded | ListCaptionMissing | ListCaptionLonger => "resourceId",
            UndefinedNote | UnusedNote => "id",
            _ => "style",
        };
        item.set(key, n.name.as_ref()).some("inResource", n.within.as_deref());
        match n.problem {
            UnknownReference => _ = item.set("usage", "ref"),
            UnknownEmbed => _ = item.set("usage", if n.within.is_some() { "cellImage" } else { "embed" }),
            UnknownHeadingStyle(level) => _ = item.set("level", level),
            // The place where it is only cited is in the text, not on a page.
            HereNotEmbedded => _ = item.0.remove("pageIndex"),
            ListCaptionMissing | ListCaptionLonger => {
                if let Some(ReferenceKind::Resource(kind)) = book.reference_target(&n.name).map(|t| &t.kind) {
                    item.set("typeId", kind.as_ref());
                }
            }
            _ => (),
        }
        item.into()
    })
}

/// Forms of Markdown set in another way, and listings with their marks.
fn written(book: &Snapshot) -> impl Iterator<Item = Value> {
    book.written_notices().into_iter().map(|n| {
        let problem = n.form.problem();
        let code = if problem.is_some() { "codeCallout" } else { "gfmConverted" };
        let mut item = notice(code, Some(n.source), n.page);
        item.some("problem", problem).some("lang", n.language.as_deref());
        match n.form {
            Written::SectionBreak => _ = item.set("construct", "break"),
            Written::Autolink => _ = item.set("construct", "autolink"),
            Written::ReferenceLink => _ = item.set("construct", "referenceLink"),
            Written::MarkWithoutItem(n) | Written::ItemWithoutMark(n) | Written::MarkOutOfOrder(n) => {
                item.set("number", n);
            }
            Written::MarkPastEnd(line) => _ = item.set("line", line),
            _ => (),
        }
        item.into()
    })
}

/// The diagnostics that 1.x reports under the same name.
const KINDS: &[&str] = &[
    "continueTargetMissing",
    "diagram",
    "dieCutUnknown",
    "dropCap",
    "duplicatePageId",
    "duplicatePageLabel",
    "figureWordsShared",
    "frameContinuationLimit",
    "glossaryMarginUnplaced",
    "glyphFallback",
    "hyphenationFallback",
    "indexRangeUnclosed",
    "indexReadingMissing",
    "indexSeeUnknown",
    "labelAnchorUnknown",
    "lineNumberOverlap",
    "lookUnknown",
    "moduleAsPage",
    "moduleNameRejected",
    "moduleNested",
    "moduleUnknown",
    "numberOverflow",
    "pageLabelOutOfSequence",
    "paperAttributeInvalid",
    "paragraphCitedInNote",
    "raggedLine",
    "repeatOverflow",
    "shortListSplit",
    "slotEmpty",
    "slotUnknown",
    "spreadMismatch",
    "tabInVerticalText",
    "templateUnknown",
    "textWrap",
    "unbreakableWordOverflow",
    "unknownCalloutType",
    "wordDividedByCharacter",
    "wordDividedBySyllable",
];

/// The designs of a page, with the template that a decoration belongs to.
fn designs(page: &Value) -> impl Iterator<Item = (&Value, Option<&Value>)> {
    let columns = page["columns"].as_array().into_iter().flatten();
    let blocks = columns.flat_map(|c| c["blocks"].as_array()).chain(page["floats"].as_array()).flatten();
    let composed = page.get("composed");
    [(&page["header"], None), (&page["openerBand"], None)]
        .into_iter()
        .chain(composed.map(|c| (&c["decoration"], Some(c))))
        .chain(blocks.map(|b| (&b["designOverlay"], None)))
        .chain([(&page["footer"], None)])
}

/// What the designs of the pages show: pictures whose insets do not fit and
/// words that had to be divided.
fn drawn(pages: &[Value], out: &mut Vec<Value>) {
    let mut seen = std::collections::BTreeSet::new();
    for page in pages {
        for (design, composed) in designs(page) {
            for item in design["blocks"].as_array().into_iter().flatten() {
                if let Some(clamped) = item.get("sliceClamped") {
                    let name = item.get("elementId").unwrap_or(&item["fileId"]);
                    if seen.insert(format!("{} {name} {}", page["index"], item["configPath"])) {
                        let mut row = Record::default();
                        row.set("kind", "imageSliceClamped").set("element", name.clone());
                        row.some("elementPath", item.get("configPath").cloned());
                        row.0.extend(clamped.as_object().cloned().unwrap_or_default());
                        for key in ["template", "fenceIndex"] {
                            row.some(key, composed.and_then(|c| c.get(key)).cloned());
                        }
                        row.set("pageIndex", page["index"].clone());
                        out.push(row.into());
                    }
                }
                for line in item["lines"].as_array().into_iter().flatten() {
                    let kind = match line["wordDivided"].as_str() {
                        Some("character") => "wordDividedByCharacter",
                        Some(_) => "wordDividedBySyllable",
                        None => continue,
                    };
                    if composed.is_none() && seen.insert(format!("{kind} {}", line["text"])) {
                        let mut row = Record::default();
                        row.set("kind", kind).set("text", line["text"].clone());
                        for key in ["sourceStart", "sourceEnd"] {
                            row.some(key, item.get(key).cloned());
                        }
                        row.set("pageIndex", page["index"].clone());
                        out.push(row.into());
                    }
                }
            }
        }
    }
}

/// What meets on a composed page.
fn overlaps(book: &Snapshot) -> impl Iterator<Item = Value> {
    let notices = book.overlap_notices();
    notices.into_iter().map(|n| {
        let mut item = notice(n.code(), n.source, Some(n.page));
        item.set("template", n.template.as_ref()).set("fenceIndex", n.fence);
        item.some("frame", n.frame.as_deref()).some("configPath", n.path.as_deref());
        let proposed = matches!(n.overlap, Overlap::Covered { .. } | Overlap::Outside { .. });
        match n.overlap {
            Overlap::Covered { by, by_path, area, text, picture } => {
                item.set("coveredBy", by.as_ref()).set("coveredByPath", by_path.as_ref()).set("overlapMm2", area);
                item.some("text", text).some("picture", picture.as_deref());
            }
            Overlap::Outside { past, excess, sides } => {
                let (past, target) = match past {
                    FrameEdge::Trim => ("trim", None),
                    FrameEdge::Bleed => ("bleed", None),
                    FrameEdge::Frame(name) => ("frame", Some(name)),
                    FrameEdge::Group(name) => ("group", Some(name)),
                };
                item.set("past", past).some("target", target.as_deref()).set("excessMm", excess);
                let mut each = Record::default();
                for (name, side) in ["top", "right", "bottom", "left"].into_iter().zip(sides) {
                    each.some(name, side);
                }
                item.set("sides", each);
            }
            Overlap::Decoration { element, element_path, words, text, area } => {
                item.set("element", element.as_ref()).set("elementPath", element_path);
                item.set("decorationText", words).some("text", text).set("overlapMm2", area);
            }
            Overlap::Elements { element, element_path, other, other_path, area, direction, distance, distance_pt } => {
                item.set("element", element.as_ref()).set("elementPath", element_path);
                item.set("withElement", other.as_ref()).set("withElementPath", other_path).set("overlapMm2", area);
                item.set("displacementMm", distance).set("displacementPt", distance_pt).set("direction", direction);
            }
        }
        if proposed {
            item.set("proposals", n.changes.iter().map(change).collect::<Vec<_>>());
        }
        item.into()
    })
}

fn change(c: &OverlapChange) -> Value {
    let mm = |value: &f64| json!({"value":value,"unit":"mm"});
    match c {
        OverlapChange::Layer { path, value } => json!({"kind":"layer","path":path,"value":value}),
        OverlapChange::Push { path } => json!({"kind":"exclude","path":path,"value":"push"}),
        OverlapChange::Move { frame, dx, dy } => json!({"kind":"move","frame":frame.as_ref(),"dxMm":dx,"dyMm":dy}),
        OverlapChange::MaxHeight { path, value } => json!({"kind":"maxHeight","path":path,"value":mm(value)}),
        OverlapChange::ContinueNextPage { path } => {
            json!({"kind":"continueNextPage","path":path,"value":"next-page"})
        }
        OverlapChange::MinHeight { path, value, frame } => {
            json!({"kind":"minHeight","path":path,"value":mm(value),"frame":frame.as_ref()})
        }
    }
}

pub(super) fn write(book: &Snapshot, pages: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    drawn(pages, &mut out);
    out.extend(overlaps(book));
    for n in book.furniture_notices() {
        let mut item = notice(n.code(), n.source, Some(n.page));
        item.set("template", n.template.as_ref()).set("elementId", n.element.as_ref()).set("slot", n.slot);
        item.set("folio", n.folio).set("side", if n.recto { "recto" } else { "verso" });
        item.set("drawnOn", n.drawn_on).set("siblings", n.siblings);
        out.push(item.into());
    }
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
            item.set("construct", what).set("resourceId", n.resource.as_ref());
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
    out.extend(lines(book));
    out.extend(names(book));
    out.extend(written(book));
    for n in book.contents_notices() {
        let mut item = notice("tocGroupSplit", Some(n.source), Some(n.page));
        item.set("title", n.title.as_ref()).set("columns", n.columns);
        out.push(item.into());
    }
    for n in book.markup_notices() {
        let mut item = notice(n.kind.code(), Some(n.source), n.page);
        item.set("name", n.name.as_ref());
        out.push(item.into());
    }
    for (i, d) in book.diagnostics().iter().enumerate() {
        let problem = match d.code {
            "glossaryUndefinedTerm" => "undefinedTerm",
            "glossarySeeUnknown" => "seeUnknown",
            _ => "",
        };
        if !problem.is_empty() {
            // An entry is defined in a list, not at a place of its own.
            let source = d.source.filter(|_| problem == "undefinedTerm");
            let page = source.and_then(|s| {
                let at = crate::Position { chapter: s.chapter, byte: s.start.utf8 };
                book.page_with(book.block_at(at)?, s.start.utf16)
            });
            let mut item = notice("glossary", source, page);
            item.set("problem", problem);
            item.0.extend(d.details.iter().flat_map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone()))));
            out.push(item.into());
            continue;
        }
        // The other findings have no name in 1.x, or one of the lists
        // above has them with more to say.
        if !KINDS.contains(&d.code) {
            continue;
        }
        let page = d.page.or_else(|| {
            let source = d.source?;
            let at = crate::Position { chapter: source.chapter, byte: source.start.utf8 };
            book.page_with(book.block_at(at)?, source.start.utf16)
        });
        let mut item = notice(d.code, d.source, page);
        if let Some(at) = book.diagnostic_line(i)
            && let Some((f, line)) = book.fragment(at.location).zip(book.line(at))
        {
            let text = matches!(line.role, LineRole::Body | LineRole::Generated);
            // The words of a drawn title are among the designs above.
            if d.code.starts_with("wordDivided")
                && out
                    .iter()
                    .any(|v| v["kind"] == d.code && v["text"] == line.text() && v["pageIndex"] == at.location.page)
            {
                continue;
            }
            if d.code == "numberOverflow" {
                item.set("text", number::overflowing(line.text()));
                object(&mut item, f.anchor.as_deref().unwrap_or_default(), line.role);
            } else if text {
                item.set("text", line.text());
            } else {
                // Only a number is reported in the words of a table.
                continue;
            }
            if let Some(source) = book.exchange_line_source(f, line).filter(|_| text) {
                item.set("sourceStart", source.start.utf16).set("sourceEnd", source.end.utf16);
            }
            if d.code == "raggedLine" {
                item.some("ratio", line.line.ragged_space_ratio);
            }
        }
        item.0.extend(d.details.iter().flat_map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone()))));
        out.push(item.into());
    }
    out
}

/// Settings not used as written, then texts the design holds instead of the
/// Markdown.
pub(super) fn settings(book: &Snapshot) -> Vec<Value> {
    let texts = book.content_in_config().iter().map(crate::config::ContentInConfig::exchange);
    book.setting_notices().iter().map(crate::config::SettingNotice::exchange).chain(texts).collect()
}
