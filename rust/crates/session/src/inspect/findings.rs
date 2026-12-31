//! Cheap projections for a status bar, a focused item and the full report.
use super::source;
use postext_engine::{Diagnostic, Line, Result, Severity, Snapshot, WordDivision};
use serde_json::{Value, json};

fn diagnostic(d: &Diagnostic) -> Value {
    let severity = match d.severity {
        Severity::Info => "info",
        Severity::Warning => "warning",
        Severity::Error => "error",
    };
    let mut out =
        json!({"code":d.code,"severity":severity,"message":d.message,"source":d.source.map(source),"page":d.page});
    if let Some(details) = &d.details {
        out["details"] = Value::Object(details.as_ref().clone());
    }
    out
}

pub(super) fn markup(view: &Snapshot) -> Value {
    Value::Array(
        view.markup_notices()
            .into_iter()
            .map(|n| json!({"kind":n.kind.code(),"name":n.name,"source":source(n.source),"page":n.page}))
            .collect(),
    )
}

/// Faults between the lines of a paragraph.
pub(super) fn lines(view: &Snapshot) -> Value {
    use postext_engine::{quality::LineFault, vdt::LineRole};
    let item = |n: postext_engine::quality::LineNotice| {
        let mut item = json!({"kind":n.fault.code(),"lines":n.lines,"source":n.source.map(source),"page":n.page});
        match n.fault {
            LineFault::Stack { start, text } | LineFault::OperatorBreak { start, text } => {
                item["edge"] = if start { "start" } else { "end" }.into();
                item["text"] = text.into();
            }
            LineFault::CitationBreak { text } | LineFault::WordTie { text } => item["text"] = text.into(),
            LineFault::HyphenLadder { most } => item["max"] = most.into(),
            LineFault::LastWordDivided { word } => item["word"] = word.into(),
            _ => (),
        }
        if let Some((id, role)) = n.object {
            item["resourceId"] = id.as_ref().into();
            item["part"] = match role {
                LineRole::Caption => "caption".into(),
                LineRole::ResourceNote => "note".into(),
                LineRole::Cell(row, column) => json!({"row":row,"column":column}),
                _ => Value::Null,
            };
        }
        item
    };
    view.line_notices().into_iter().map(item).collect()
}

/// Names that the book does not have, and notes and captions out of place.
pub(super) fn names(view: &Snapshot) -> Value {
    let item = |n: postext_engine::quality::NameNotice| {
        json!({"kind":n.problem.code(),"name":n.name.as_ref(),"within":n.within.as_deref(),
            "source":source(n.source),"page":n.page})
    };
    view.name_notices().into_iter().map(item).collect()
}

/// Forms that were converted and marks of listings without their item.
pub(super) fn written(view: &Snapshot) -> Value {
    use postext_engine::quality::Written;
    let item = |n: postext_engine::quality::WrittenNotice| {
        let kind = match n.form {
            Written::SectionBreak => "sectionBreak",
            Written::Autolink => "autolink",
            Written::ReferenceLink => "referenceLink",
            ref other => other.problem().unwrap_or("other"),
        };
        let mut item = json!({"kind":kind,"language":n.language.as_deref(),"source":source(n.source),"page":n.page});
        match n.form {
            Written::MarkWithoutItem(n) | Written::ItemWithoutMark(n) | Written::MarkOutOfOrder(n) => {
                item["number"] = n.into();
            }
            Written::MarkPastEnd(line) => item["line"] = line.into(),
            _ => (),
        }
        item
    };
    view.written_notices().into_iter().map(item).collect()
}

/// Groups of the contents that a column parts.
pub(super) fn contents(view: &Snapshot) -> Value {
    let item = |n: postext_engine::quality::ContentsNotice| json!({"title":n.title.as_ref(),"columns":n.columns,"source":source(n.source),"page":n.page});
    view.contents_notices().into_iter().map(item).collect()
}

/// Settings that the layout reads in another way, or not at all.
pub(super) fn settings(view: &Snapshot) -> Value {
    view.setting_notices().iter().map(postext_engine::config::SettingNotice::exchange).collect()
}

pub(super) fn columns(view: &Snapshot) -> Value {
    use postext_engine::quality::ColumnConcern;
    Value::Array(
        view.column_notices()
            .into_iter()
            .map(|n| {
                let mut item = json!({"kind":n.concern.code(), "source":source(n.source), "page":n.page});
                match n.concern {
                    ColumnConcern::UnknownFlow { value } => item["value"] = value.as_ref().into(),
                    ColumnConcern::TooNarrow { columns, width_px } => {
                        item["columns"] = columns.into();
                        item["widthPx"] = width_px.into();
                    }
                    _ => {}
                }
                item
            })
            .collect(),
    )
}

pub(super) fn slices(view: &Snapshot) -> Result<Value> {
    let item = |n: postext_engine::quality::SliceNotice| {
        json!({"kind":"imageSliceClamped","element":n.element,"resourceId":n.resource,"axis":n.axis.code(),
            "insetsMm":n.insets_mm,"availableMm":n.available_mm,"page":n.page})
    };
    Ok(view.slice_notices()?.into_iter().map(item).collect())
}

/// The warnings of 1.x, with their lengths as numbers of millimetres.
pub(super) fn overlaps(view: &Snapshot) -> Value {
    use postext_engine::quality::{FrameEdge, Overlap, OverlapChange as Change, OverlapNotice};
    let change = |c: &Change| match c {
        Change::Layer { path, value } => json!({"kind":"layer","path":path,"value":value}),
        Change::Push { path } => json!({"kind":"exclude","path":path,"value":"push"}),
        Change::Move { frame, dx, dy } => json!({"kind":"move","frame":frame,"dxMm":dx,"dyMm":dy}),
        Change::MaxHeight { path, value } => json!({"kind":"maxHeight","path":path,"valueMm":value}),
        Change::ContinueNextPage { path } => json!({"kind":"continueNextPage","path":path,"value":"next-page"}),
        Change::MinHeight { path, value, frame } => {
            json!({"kind":"minHeight","path":path,"valueMm":value,"frame":frame})
        }
    };
    let item = |n: OverlapNotice| {
        let detail = match &n.overlap {
            Overlap::Covered { by, by_path, area, text, picture } => {
                json!({"coveredBy":by,"coveredByPath":by_path,"overlapMm2":area,"text":text,"picture":picture})
            }
            Overlap::Outside { past, excess, sides: [top, right, bottom, left] } => {
                let (past, target) = match past {
                    FrameEdge::Trim => ("trim", None),
                    FrameEdge::Bleed => ("bleed", None),
                    FrameEdge::Frame(name) => ("frame", Some(name)),
                    FrameEdge::Group(name) => ("group", Some(name)),
                };
                json!({"past":past,"target":target,"excessMm":excess,
                    "sides":{"top":top,"right":right,"bottom":bottom,"left":left}})
            }
            Overlap::Decoration { element, element_path, words, text, area } => {
                json!({"element":element,"elementPath":element_path,"decorationText":words,"text":text,
                    "overlapMm2":area})
            }
            Overlap::Elements { element, element_path, other, other_path, area, direction, distance, distance_pt } => {
                json!({"element":element,"elementPath":element_path,"withElement":other,"withElementPath":other_path,
                    "overlapMm2":area,"direction":direction,"displacementMm":distance,"displacementPt":distance_pt})
            }
        };
        let mut out = json!({"kind":n.code(),"template":n.template,"fenceIndex":n.fence,"frame":n.frame,
            "configPath":n.path,"proposals":n.changes.iter().map(change).collect::<Vec<_>>(),
            "source":n.source.map(source),"page":n.page});
        if let (Some(out), Value::Object(detail)) = (out.as_object_mut(), detail) {
            out.extend(detail);
        }
        out
    };
    view.overlap_notices().into_iter().map(item).collect()
}

pub(super) fn furniture(view: &Snapshot) -> Value {
    let item = |n: postext_engine::quality::FurnitureNotice| {
        json!({"kind":n.code(),"template":n.template,"elementId":n.element,"slot":n.slot,"folio":n.folio,
            "side":if n.recto { "recto" } else { "verso" },"drawnOn":n.drawn_on,"siblings":n.siblings,
            "source":n.source.map(source),"page":n.page})
    };
    view.furniture_notices().into_iter().map(item).collect()
}

pub(super) fn content(view: &Snapshot) -> Value {
    use postext_engine::quality::ContentChange;
    Value::Array(
        view.content_notices()
            .into_iter()
            .map(|n| {
                let mut item = json!({"resourceId":n.resource,"source":source(n.source),"page":n.page});
                match n.change {
                    ContentChange::PipeTable | ContentChange::Image => {
                        item["kind"] = "gfmConverted".into();
                        item["construct"] = if n.change == ContentChange::PipeTable { "table" } else { "image" }.into();
                    }
                    ContentChange::EmptyCaption { label } => {
                        item["kind"] = "emptyCaption".into();
                        item["label"] = label.into();
                    }
                }
                item
            })
            .collect(),
    )
}

pub(super) fn media(view: &Snapshot) -> Value {
    use postext_engine::quality::MediaChange;

    Value::Array(
        view.media_notices()
            .into_iter()
            .map(|n| {
                let mut item = json!({"kind":n.change.code(),"resourceId":n.resource,
            "source":source(n.source),"page":n.page});
                match n.change {
                    MediaChange::VideoUrlInvalid { url } => item["url"] = json!(url),
                    MediaChange::EmptyCaption { label } => item["label"] = label.into(),
                    MediaChange::PictureBelowPrintSize { scale, print_width_px, width_px, page_width_px } => {
                        item["scale"] = scale.into();
                        item["printWidthPx"] = print_width_px.into();
                        item["widthPx"] = width_px.into();
                        item["pageWidthPx"] = page_width_px.into();
                    }
                    MediaChange::ResourceMoved { empty_px, empty_mm } => {
                        item["emptyPx"] = empty_px.into();
                        item["emptyMm"] = empty_mm.into();
                    }
                    _ => (),
                }
                item
            })
            .collect(),
    )
}

pub(crate) fn diagnostics(items: &[Diagnostic]) -> Value {
    Value::Array(items.iter().map(diagnostic).collect())
}

fn placed(view: &Snapshot, index: usize, item: &Diagnostic) -> Value {
    let mut value = diagnostic(item);
    if item.code == "calloutOverflow"
        && let Some(extra) = view.diagnostic_callout(index)
    {
        value["columnIndex"] = extra.column.into();
        value["overflowPx"] = extra.overflow_px.into();
    } else if item.code == "sideColumnPercentClamped"
        && let Some(issue) = view.diagnostic_side_column(index)
    {
        value["sideColumn"] = json!({"path":&issue.path,"value":&issue.value,"used":&issue.used});
    }
    value
}

pub(super) fn composition(view: &Snapshot) -> Value {
    Value::Array(view.diagnostics().iter().enumerate().map(|(i, d)| placed(view, i, d)).collect())
}

pub(super) fn indexed(view: &Snapshot, index: usize) -> Value {
    let Some(item) = view.diagnostic(index) else { return Value::Null };
    let mut value = placed(view, index, &item);
    value["line"] = view
        .diagnostic_line(index)
        .map_or(Value::Null, |id| json!({"page":id.location.page,"fragment":id.location.fragment,"line":id.line}));
    value
}

pub(super) fn word_fields(value: &mut Value, line: &Line) {
    if let Some(kind) = line.word_divided {
        value["wordDivided"] = json!(match kind {
            WordDivision::Character => "character",
            WordDivision::Syllable => "syllable",
        });
    }
    for (key, present) in [
        ("hardHyphen", line.hard_hyphen),
        ("wordOverflow", line.word_overflow),
        ("numberOverflow", line.number_overflow),
    ] {
        if present {
            value[key] = Value::Bool(true);
        }
    }
}

pub(super) fn preflight(view: &Snapshot, content: bool) -> Result<Value> {
    let r = view.preflight()?;
    let mut report = json!({
        "critical":r.has_critical(),
        "issues":r.issues.iter().map(|i|i.to_value()).collect::<Vec<_>>(),
        "images":r.images.iter().map(|i|i.to_value()).collect::<Vec<_>>(),
        "diagnostics":diagnostics(&r.diagnostics)
    });
    if content {
        report["content"] = composition(view);
    }
    Ok(report)
}

/// Check the retained print revision, keeping page indices in the same
/// book coordinates as the tree. Never materialize its pages for the host.
pub(super) fn print_checks(view: &Snapshot, request: &Value) -> Result<Value> {
    use crate::commands::{bad, text};
    use postext_engine::{
        CancellationToken, PreflightOptions,
        color::{IccProfile, OutputTransform},
    };
    let (press, cmyk) = match text(request, "scope")? {
        "office" => (false, false),
        "press" => (true, false),
        "cmyk" => (true, true),
        _ => return Err(bad("scope")),
    };
    let transform = if request.get("profileFile").is_some() {
        if !cmyk {
            return Err(bad("profileFile"));
        }
        let profile = view.document().file(text(request, "profileFile")?)?;
        Some(OutputTransform::new(IccProfile::parse(profile)?, view.styles().print().options)?)
    } else {
        None
    };
    let page_offset = view.styles().start.pages.unwrap_or(0);
    let options = PreflightOptions {
        transform: transform.as_ref(),
        cmyk: Some(cmyk),
        page_offset,
        read_files: press,
        ..Default::default()
    };
    let issues = view.tree_preflight(&options, !press, &CancellationToken::new())?;
    Ok(json!({
        "pageIndexOffset":page_offset,
        "pageNumbers":view.pages().map(|p| p.number).collect::<Vec<_>>(),
        "issues":issues
    }))
}
