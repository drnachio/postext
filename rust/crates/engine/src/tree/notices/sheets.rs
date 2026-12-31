//! The findings of the designs and the composed pages.
use super::{text::*, *};

/// The designs of a page, with the template that a decoration belongs to.
pub(super) fn designs(page: &Value) -> impl Iterator<Item = (&Value, Option<&Value>)> {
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
pub(super) fn drawn(
    book: &Snapshot,
    pages: impl IntoIterator<Item = impl std::borrow::Borrow<Value>>,
    out: &mut Vec<Value>,
) {
    let mut seen = std::collections::BTreeSet::new();
    for page in pages {
        let page = page.borrow();
        let own = page["index"].as_u64().and_then(|n| book.page(n as usize));
        let chapter = own.and_then(|p| p.fragments.iter().find(|f| f.generated.is_none())).map(|f| f.block.chapter);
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
                        _ if line.get("wordOverflow").is_some() => "unbreakableWordOverflow",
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
                        // Offsets are those of one chapter.
                        row.some(CHAPTER, chapter.filter(|_| item.get("sourceStart").is_some()));
                        row.set("pageIndex", page["index"].clone());
                        out.push(row.into());
                    }
                }
            }
        }
    }
}

/// What meets on a composed page.
pub(super) fn overlaps(book: &Snapshot) -> impl Iterator<Item = Value> {
    let locale = locale(book);
    let notices = book.overlap_notices();
    notices.into_iter().map(move |n| {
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
        item.some("locale", if proposed { Some(text_locale(book)) } else { locale.as_deref() });
        if proposed {
            item.set("proposals", n.changes.iter().map(change).collect::<Vec<_>>());
        }
        item.into()
    })
}

pub(super) fn oversets(book: &Snapshot) -> impl Iterator<Item = Value> {
    book.overset_notices().into_iter().map(move |n| {
        let mut item = notice("frameOverflow", n.source, Some(n.page));
        item.set("template", n.template.as_ref()).set("frame", n.frame.as_ref()).set("fenceIndex", n.fence);
        item.set("overflowMm", n.excess).set("configPath", n.path.as_ref()).set("locale", text_locale(book));
        item.set("stepsTried", n.steps.iter().map(|s| s.code()).collect::<Vec<_>>());
        item.set("scale", n.scale).some("imageScale", n.pictures);
        let changes = n.changes.iter().map(|c| fit(c, n.source, n.template_source));
        item.set("proposals", changes.collect::<Vec<_>>());
        item.into()
    })
}

pub(super) fn fit(c: &FitChange, text: Option<SourceRange>, fence: Option<SourceRange>) -> Value {
    let mm = |value: &f64| json!({"value":value,"unit":"mm"});
    let at = |mut v: Value, source: Option<SourceRange>| {
        if let Some(s) = source {
            v["sourceStart"] = s.start.utf16.into();
            v["sourceEnd"] = s.end.utf16.into();
        }
        v
    };
    match c {
        FitChange::Text { path, scale, also, word } => {
            let mut v = json!({"kind":"allowShrink","path":path.as_ref(),"value":scale});
            if let Some(path) = also {
                v["also"] = json!([{"path":path.as_ref(),"value":true}]);
            }
            if let Some(whole) = word {
                v["word"] = if *whole { "whole" } else { "divided" }.into();
            }
            v
        }
        FitChange::Highest { path, height } => json!({"kind":"raiseMax","path":path.as_ref(),"value":mm(height)}),
        FitChange::Lowest { path, height, frame } => {
            json!({"kind":"lowerMin","path":path.as_ref(),"value":mm(height),"frame":frame.as_ref()})
        }
        FitChange::Continue { path } => {
            json!({"kind":"continueNextPage","path":path.as_ref(),"value":"next-page"})
        }
        FitChange::Template { id } => at(json!({"kind":"useTemplate","value":id.as_ref()}), fence),
        FitChange::Shorter { characters } => at(json!({"kind":"shortenText","value":characters}), text),
    }
}

pub(super) fn change(c: &OverlapChange) -> Value {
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
