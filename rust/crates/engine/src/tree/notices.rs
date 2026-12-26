//! The findings of a book under the names that 1.x gives them.
use super::Record;
use crate::tree::value::{Value, json};
use crate::{
    BlockId, BlockKind, Diagnostic, FitChange, Snapshot, SourceRange,
    paragraph::number,
    quality::{
        ColumnConcern, ComicConcern, ContentChange, ExerciseConcern, Finding, FrameEdge, LabelConcern, LabelNeighbour,
        LineFault, MarkProblem, MediaChange, MissingCharacters, NameProblem, OpeningConcern, Overlap, OverlapChange,
        OverlayConcern, Written,
    },
    vdt::{Decoration, HeadingContent, Image, LineRole, Page, ReferenceKind, Role},
};

fn notice(kind: &str, source: Option<SourceRange>, page: Option<usize>) -> Record {
    let mut out = Record::default();
    out.set("kind", kind);
    if let Some(source) = source {
        out.set("sourceStart", source.start.utf16).set("sourceEnd", source.end.utf16);
        out.set(CHAPTER, source.chapter);
    }
    out.some("pageIndex", page);
    out
}

/// The chapter of the offsets, which 1.x does not need: it has a document
/// for each one.
pub(super) const CHAPTER: &str = "chapterIndex";

/// Whether a diagnostic of the composition is among the findings, by itself
/// or as one of the lists of the review.
fn listed(d: &Diagnostic) -> bool {
    const REVIEWED: &[&str] = &[
        "calloutOverflow",
        "contentInConfig",
        "duplicate-anchor",
        "glossarySeeUnknown",
        "glossaryUndefinedTerm",
        "gfm-image-unresolved",
        "glyphFallback",
        "invalidDefinitions",
        "math-unknown-macro",
        "missing-resource",
        "partStyleMidChapter",
        "resourceMoved",
        "rotateIgnoredVertical",
        "unknownBoxStyle",
        "unknownConfigKey",
        "unknownNumerals",
        "unknown-citation-key",
        "unreadableReferences",
        "unresolved-reference",
        "unresolved-note",
        "unsupported-directive",
    ];
    KINDS.contains(&d.code) || REVIEWED.contains(&d.code)
}

/// The pages whose designs [drawn] looks into.
pub(super) fn marked(book: &Snapshot, names: &super::block::Names) -> impl Iterator<Item = Value> {
    let clamped = |i: &Image| i.slices.as_ref().is_some_and(|s| s.clamped.is_some());
    let shown = move |page: &&Page| {
        let bands = page.heading_bands.iter().flat_map(|b| b.elements.iter());
        let art = page.fragments.iter().filter_map(|f| f.callout.as_ref()?.art.as_ref());
        let words = page.fragments.iter().flat_map(|f| f.lines.iter()).chain(art.clone().flat_map(|a| a.lines.iter()));
        page.decorations.iter().any(|d| match d {
            Decoration::Text(l) => l.line.word_divided.is_some(),
            Decoration::Image(i) => clamped(i),
            _ => false,
        }) || words.into_iter().any(|l| l.line.word_divided.is_some())
            || bands.chain(art.flat_map(|a| a.elements.iter())).any(|e| match &e.content {
                HeadingContent::Image(i) => clamped(i),
                _ => false,
            })
    };
    book.pages().filter(shown).map(move |page| super::page::write(book, page, names))
}

impl Snapshot {
    /// Everything that the composition found out about the text, the pages
    /// and the settings, under the names and with the fields of 1.x. The
    /// reviews of contrast, references and reading order are apart.
    pub fn findings(&self) -> Vec<Finding> {
        let pages: Vec<_> = marked(self, &super::block::Names::of(self)).collect();
        let written = write(self, &pages).into_iter().map(|mut details| {
            let chapter = details.as_object_mut().and_then(|d| d.shift_remove(CHAPTER));
            Finding { chapter: chapter.and_then(|n| usize::try_from(n.as_u64()?).ok()), details: details.into() }
        });
        written
            .chain(settings(self).into_iter().map(|details| Finding { chapter: None, details: details.into() }))
            .collect()
    }

    /// The diagnostics that [Self::findings] does not have: missing fonts and
    /// glyphs, files of the project, and formulas with an error.
    pub fn other_diagnostics(&self) -> impl Iterator<Item = &Diagnostic> {
        let places = self.missing_characters();
        let told = move |d: &Diagnostic| {
            let within = |s: SourceRange| {
                let holds = |p: &SourceRange| p.chapter == s.chapter && s.bytes().contains(&p.start.utf8);
                places.iter().filter_map(|p| p.source).any(|p| holds(&p))
            };
            d.code == "missing-glyphs" && d.source.is_none_or(within)
        };
        // The frames of composed pages are among the findings, with more to say.
        let framed = |d: &Diagnostic| {
            let composed = |page: usize| self.page(page).is_some_and(|p| p.composed.is_some());
            d.code == "frame-overflow" && d.page.is_some_and(composed)
        };
        self.diagnostics().iter().filter(move |d| !listed(d) && !told(d) && !framed(d))
    }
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
            UnknownTableStyle => "styleId",
            RaggedTable { .. } => "resourceId",
            _ => "style",
        };
        let within = if n.problem == UnknownTableStyle { "resourceId" } else { "inResource" };
        item.set(key, n.name.as_ref()).some(within, n.within.as_deref());
        match n.problem {
            UnknownReference => _ = item.set("usage", "ref"),
            UnknownEmbed => _ = item.set("usage", if n.within.is_some() { "cellImage" } else { "embed" }),
            UnknownHeadingStyle(level) => _ = item.set("level", level),
            RaggedTable { missing, row, column, count } => {
                item.set("reason", if missing { "missingCells" } else { "spanOverlap" });
                item.set("row", row).set("col", column).set("count", count);
            }
            // The place where it is only cited is in the text, not on a page.
            HereNotEmbedded => _ = item.0.shift_remove("pageIndex"),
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

/// Listings with rows that are longer than their box.
fn listings(book: &Snapshot) -> impl Iterator<Item = Value> {
    let parts = book.pages().flat_map(|p| p.fragments.iter().map(move |f| (p.index, f)));
    let first = parts.filter(|(_, f)| f.role == Role::Code && f.first_line == 0 && f.generated.is_none());
    first.filter_map(move |(page, f)| {
        let fit = super::block::fit(book, f.block)?;
        let BlockKind::Code(info) = &book.block(f.block)?.kind else { return None };
        let own = || f.lines.iter().filter(|l| l.role == LineRole::Body);
        let mut source = book.exchange_line_source(f, own().next()?)?;
        source.end = book.exchange_line_source(f, own().next_back()?)?.end;
        let mut item = notice("codeOverflow", Some(source), Some(page));
        item.set("mode", fit["mode"].clone()).set("lines", fit["lines"].clone());
        let lang = info.split(|c: char| c.is_whitespace() || c == '{').next().filter(|l| !l.is_empty());
        item.some("lang", lang);
        Some(item.into())
    })
}

/// Forms of Markdown set in another way, and listings with their marks.
fn written(book: &Snapshot) -> impl Iterator<Item = Value> {
    book.written_notices().into_iter().map(|n| {
        let problem = n.form.problem();
        let code = match n.form {
            Written::InlineImage(_) => "gfmInlineImage",
            _ if problem.is_some() => "codeCallout",
            _ => "gfmConverted",
        };
        let mut item = notice(code, Some(n.source), n.page);
        item.some("problem", problem).some("lang", n.language.as_deref());
        match n.form {
            Written::SectionBreak => _ = item.set("construct", "break"),
            Written::Autolink => _ = item.set("construct", "autolink"),
            Written::ReferenceLink => _ = item.set("construct", "referenceLink"),
            Written::MarkWithoutItem(n) | Written::ItemWithoutMark(n) | Written::MarkOutOfOrder(n) => {
                item.set("number", n);
            }
            Written::InlineImage(address) => _ = item.set("src", address.as_ref()),
            Written::MarkPastEnd(line) => _ = item.set("line", line),
            _ => (),
        }
        item.into()
    })
}

/// A number without a fraction as an integer, as JavaScript writes it.
fn number(v: f64) -> Value {
    if v.fract() == 0. && v.abs() < 1e15 { json!(v as i64) } else { json!(v) }
}

/// The language that the settings name.
fn locale(book: &Snapshot) -> Option<String> {
    book.styles().settings["locale"].as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}

/// Words on pictures that cannot be set as written.
fn labels(book: &Snapshot) -> impl Iterator<Item = Value> {
    let locale = locale(book);
    book.label_notices().into_iter().map(move |n| {
        let mut item = notice(n.concern.code(), Some(n.source), Some(n.page));
        item.set("resourceId", n.resource.as_ref()).some("locale", locale.as_deref());
        match n.concern {
            LabelConcern::UnknownAnchor { anchor, known } => {
                item.set("anchor", anchor.as_ref());
                item.set("known", known.iter().map(|n| n.as_ref()).collect::<Vec<_>>());
            }
            LabelConcern::Overflow { text, anchor, percent, scale } => {
                item.set("text", text.as_ref()).some("anchor", anchor.as_deref());
                item.set("widthPct", number(percent)).set("scale", number(scale));
            }
            LabelConcern::Overlap { text, anchor, with, count } => {
                item.set("text", text.as_ref()).some("anchor", anchor.as_deref());
                match with {
                    LabelNeighbour::Label { text, anchor } => {
                        item.set("with", text.as_ref()).some("withAnchor", anchor.as_deref());
                    }
                    LabelNeighbour::Symbol(n) => _ = item.set("with", format!("symbol {n}")).set("withSymbol", n),
                }
                item.set("count", count);
            }
            LabelConcern::Unlabelled { anchor, style } => {
                item.set("anchor", anchor.as_ref()).set("style", style.as_ref());
            }
        }
        item.into()
    })
}

/// Comic pages that cannot be shown as written.
fn comics(book: &Snapshot) -> impl Iterator<Item = Value> {
    book.comic_notices().into_iter().map(|n| {
        let mut item = notice(n.concern.code(), Some(n.source), n.page);
        match n.concern {
            ComicConcern::SplitSyntax { message } => item.set("message", message.as_ref()),
            ComicConcern::SplitOverflow { total } => item.set("total", total),
            ComicConcern::PanelCount { panels, cells } => item.set("panels", panels).set("cells", cells),
            ComicConcern::StrayText { text } => item.set("text", text.as_ref()),
            ComicConcern::UnknownBalloonStyle { style } => item.set("style", style.as_ref()),
            ComicConcern::UnknownArt { resource } => item.set("resourceId", resource.as_ref()),
            ComicConcern::AnchorOutsideSafeArea { resource, anchor } => {
                item.set("resourceId", resource.as_ref()).set("anchorId", anchor.as_ref())
            }
            ComicConcern::UnknownSpeaker { speaker } => item.set("speaker", speaker.as_ref()),
            ComicConcern::UnknownBox { panel, style } => {
                item.set("reason", "unknownBox").set("panel", panel).set("style", style.as_ref())
            }
            ComicConcern::TextOverflow { panel, tenths } => {
                item.set("reason", "textOverflow").set("panel", panel).set("overflowMm", f64::from(tenths) / 10.)
            }
            ComicConcern::Letterbox { resource, panel } => {
                item.set("resourceId", resource.as_ref()).set("panel", panel)
            }
            ComicConcern::BalloonOverflow { panel, reasons, fallbacks } => {
                item.set("panel", panel).set("reasons", reasons).set("fallbacks", fallbacks)
            }
        };
        item.into()
    })
}

/// Names and marks of the text that lead nowhere.
fn marks(book: &Snapshot) -> impl Iterator<Item = Value> {
    book.mark_notices().into_iter().map(|n| {
        let mut item = notice(n.problem.code(), Some(n.source), n.page);
        match n.problem {
            MarkProblem::InvalidAttribute(key) | MarkProblem::UnknownCitation(key) => {
                item.set("key", key.as_ref());
            }
            MarkProblem::DuplicateAnchor(id) => _ = item.set("anchorId", id.as_ref()),
            MarkProblem::UnresolvedImage { file, resource } => {
                item.set("src", file.as_ref()).set("resourceId", resource.as_ref());
            }
            MarkProblem::UnmarkedUse { id, text } => _ = item.set("id", id.as_ref()).set("text", text.as_ref()),
            MarkProblem::UnreadableGlossary(message) => {
                item.set("problem", "unreadable").set("message", message.as_ref());
            }
            MarkProblem::UnnamedEntry => _ = item.set("problem", "noId"),
            MarkProblem::DuplicateEntry(id) => _ = item.set("problem", "duplicateId").set("id", id.as_ref()),
            MarkProblem::UnreadableReferences(message) => _ = item.set("message", message.as_ref()),
            MarkProblem::FullwidthMarkup { typed, ascii } => {
                item.set("typed", typed.as_ref()).set("ascii", ascii.as_ref());
            }
            MarkProblem::UnknownChapterStyle { style, part } => {
                item.set("style", style.as_ref()).set("source", if part { "part" } else { "frontmatter" });
            }
            MarkProblem::StyleMidChapter { style, section } => {
                item.set("style", style.as_ref()).some("source", section.then_some("section"));
            }
            _ => (),
        }
        item.into()
    })
}

/// Short lists whose items stand in more than one column.
fn short_lists(book: &Snapshot) -> Vec<Value> {
    let body = &book.styles().settings["bodyText"];
    if !matches!(body["shortListSplit"].as_str(), Some("warn" | "avoid")) {
        return vec![];
    }
    let most = body["shortListMaxItems"].as_u64().unwrap_or(3) as usize;
    let mut out = vec![];
    for (chapter, blocks) in (0..).map_while(|n| Some((n, book.chapter(n)?))) {
        let mut items = vec![];
        for index in 0..=blocks.len() {
            match blocks.block(index).map(|b| &b.kind) {
                Some(BlockKind::ListItem(..)) => items.push(BlockId { chapter, index }),
                Some(BlockKind::Begin(_) | BlockKind::End(_)) => (),
                _ => out.extend(divided_list(book, &std::mem::take(&mut items), most)),
            }
        }
    }
    out
}

fn divided_list(book: &Snapshot, items: &[BlockId], most: usize) -> Option<Value> {
    let (first, last) = items.first().zip(items.last()).filter(|_| items.len() <= most)?;
    // The items of a box are not looked at.
    let places = |id: &BlockId| {
        let places = book.locations(*id).iter().filter_map(|l| {
            let f = book.fragment(*l)?;
            let text = matches!(f.role, Role::ListItem(_)) && f.parent.is_none() && !f.floating;
            (text && book.page(l.page)?.composed.is_none()).then_some((l.page, f.column))
        });
        places.collect::<Vec<_>>()
    };
    let page = places(first).first()?.0;
    let mut columns: Vec<_> = items.iter().flat_map(places).collect();
    columns.sort_unstable();
    columns.dedup();
    let source = SourceRange { end: book.source(*last)?.end, ..book.source(*first)? };
    let mut item = notice("shortListSplit", Some(source), Some(page));
    item.set("items", items.len());
    (columns.len() > 1).then(|| item.into())
}

/// Exercises that cannot be used as written.
fn exercises(book: &Snapshot) -> impl Iterator<Item = Value> {
    book.exercise_notices().into_iter().map(|n| {
        let mut item = notice(n.concern.code(), Some(n.source), n.page);
        match n.concern {
            ExerciseConcern::UnknownType(name) => _ = item.set("type", name.as_ref()),
            ExerciseConcern::UnknownStyle(name) => _ = item.set("style", name.as_ref()),
            ExerciseConcern::UnreadItem(text) => _ = item.set("text", text.as_ref()),
            ExerciseConcern::NoAnswer(kind) => _ = item.set("exerciseKind", kind),
            ExerciseConcern::WordUnplaced(word) => _ = item.set("word", word.as_ref()),
            ExerciseConcern::Overflow(o) => {
                item.set("part", if o.area { "area" } else { "grid" });
                item.set("overflowPt", o.tenths as f64 / 10.);
                item.set("exerciseKind", o.kind).set("ordinal", o.ordinal);
                if !o.number.is_empty() {
                    item.set("number", o.number.as_ref());
                }
            }
            _ => (),
        }
        item.into()
    })
}

/// Exercises laid over a composed page.
fn overlays(book: &Snapshot) -> impl Iterator<Item = Value> {
    book.overlays().1.into_iter().map(|n| {
        let mut item = notice(n.concern.code(), Some(n.source), n.page);
        if let Some((template, index)) = &n.template {
            item.set("template", template.as_ref()).set("fenceIndex", *index);
        }
        match &n.concern {
            OverlayConcern::Outside { exercise, anchor } => {
                item.set("exercise", *exercise).some("anchor", anchor.as_deref());
            }
            OverlayConcern::UnknownFrame { frame, slot, known } => {
                item.set("frame", frame.as_ref()).some("slot", slot.as_deref());
                item.set("known", known.iter().map(|n| n.as_ref()).collect::<Vec<_>>());
            }
            OverlayConcern::NoRegion { slot } => _ = item.set("slot", slot.as_ref()),
            OverlayConcern::OutOfPage { slot, excess_mm } => {
                item.set("slot", slot.as_ref()).set("excessMm", *excess_mm);
            }
            OverlayConcern::Shared { slot, with, area_mm2 } => {
                item.set("slot", slot.as_ref()).set("withSlot", with.as_ref()).set("overlapMm2", *area_mm2);
            }
        }
        item.into()
    })
}

/// The diagnostics that 1.x reports under the same name.
const KINDS: &[&str] = &[
    "afterText",
    "continueTargetMissing",
    "diagram",
    "dieCutUnknown",
    "dropCap",
    "duplicatePageId",
    "duplicatePageLabel",
    "figureWordsShared",
    "floatCropped",
    "floatPinMissed",
    "floatShrunk",
    "frameContinuationLimit",
    "glossaryMarginUnplaced",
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
    "unplaced",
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
        item.some("locale", locale.as_deref());
        if proposed {
            item.set("proposals", n.changes.iter().map(change).collect::<Vec<_>>());
        }
        item.into()
    })
}

fn oversets(book: &Snapshot) -> impl Iterator<Item = Value> {
    let locale = locale(book);
    book.overset_notices().into_iter().map(move |n| {
        let mut item = notice("frameOverflow", n.source, Some(n.page));
        item.set("template", n.template.as_ref()).set("frame", n.frame.as_ref()).set("fenceIndex", n.fence);
        item.set("overflowMm", n.excess).set("configPath", n.path.as_ref()).some("locale", locale.as_deref());
        item.set("stepsTried", n.steps.iter().map(|s| s.code()).collect::<Vec<_>>());
        item.set("scale", n.scale).some("imageScale", n.pictures);
        let changes = n.changes.iter().map(|c| fit(c, n.source, n.template_source));
        item.set("proposals", changes.collect::<Vec<_>>());
        item.into()
    })
}

fn fit(c: &FitChange, text: Option<SourceRange>, fence: Option<SourceRange>) -> Value {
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
    for (i, d) in book.diagnostics().iter().enumerate() {
        if let Some(o) = book.diagnostic_callout(i) {
            let mut item = notice(d.code, d.source, d.page);
            item.set("columnIndex", o.column).set("overflowPx", o.overflow_px);
            out.push(item.into());
        }
    }
    for (n, page) in book.condition_notices() {
        let mut item = notice("condition", Some(n.source), page);
        item.0.extend((&n.fields()).into());
        out.push(item.into());
    }
    drawn(pages, &mut out);
    out.extend(oversets(book));
    out.extend(overlaps(book));
    for n in book.design_text_notices() {
        let mut item = notice("designTextTruncated", n.source, Some(n.page));
        item.set("slot", n.slot).set("elementId", n.element.as_deref().unwrap_or_default());
        item.set("text", n.cut.text.as_ref()).set("mode", n.cut.mode.code());
        out.push(item.into());
    }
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
    for n in book.spacing_notices() {
        let mut item = notice(n.concern.code(), n.source, Some(n.page));
        item.set("text", n.text.as_ref());
        out.push(item.into());
    }
    out.extend(lines(book));
    out.extend(names(book));
    out.extend(written(book));
    out.extend(listings(book));
    out.extend(labels(book));
    out.extend(comics(book));
    out.extend(marks(book));
    out.extend(exercises(book));
    out.extend(short_lists(book));
    out.extend(overlays(book));
    for n in book.opening_notices() {
        let mut item = notice(n.concern.code(), n.source, Some(n.page));
        match &n.concern {
            OpeningConcern::ClaimsColumn { level, element } => {
                item.set("level", *level).some("element", element.as_deref());
            }
            OpeningConcern::FloatOnOpener { resource } => _ = item.some("resourceId", resource.as_deref()),
        }
        out.push(item.into());
    }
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
    let drawn = out.len();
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
            d.details.iter().for_each(|m| item.0.extend(m.as_ref().into()));
            out.push(item.into());
            continue;
        }
        // The other findings have no name in 1.x, or one of the lists
        // above has them with more to say.
        if !KINDS.contains(&d.code) {
            continue;
        }
        let page = d.page.or_else(|| {
            // What is on no page has a source in the text around it.
            let source = d.source.filter(|_| d.code != "unplaced")?;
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
                && out[..drawn]
                    .iter()
                    .any(|v| v["kind"] == d.code && v["text"] == line.text() && v["pageIndex"] == at.location.page)
            {
                continue;
            }
            if d.code == "numberOverflow" {
                item.set("text", number::overflowing(line.text()));
                object(&mut item, f.anchor.as_deref().unwrap_or_default(), line.role);
            } else if text {
                item.set("text", book.exchange_line_text(f, line).as_ref());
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
        d.details.iter().for_each(|m| item.0.extend(m.as_ref().into()));
        out.push(item.into());
    }
    for n in book.formula_notices() {
        let mut item = notice("math", n.source, Some(n.page));
        item.set("problem", n.problem.code()).set("name", n.name);
        item.some("text", n.tex.as_deref());
        out.push(item.into());
    }
    for n in book.interlinear_notices() {
        let mut item = notice(n.kind.code(), n.source, Some(n.page));
        item.set("text", n.text.as_ref()).set("gapEm", n.gap_em).set("neededEm", n.needed_em);
        out.push(item.into());
    }
    for n in book.vowel_notices() {
        let mut item = notice("arabicMarksExceedLeading", n.source, Some(n.page));
        item.set("text", n.text.as_ref()).set("lineHeightEm", n.pitch_em).set("neededEm", n.needed_em);
        out.push(item.into());
    }
    let (places, faces) = book.characters();
    let lost = |item: &mut Record, n: &MissingCharacters| {
        item.set("family", n.family.as_ref()).set("weight", n.weight);
        item.set("style", if n.italic { "italic" } else { "normal" });
        item.set("characters", n.characters.iter().map(char::to_string).collect::<Vec<_>>());
        item.some("supplier", n.supplier.as_deref());
    };
    for n in &faces {
        let mut item = notice("glyphFallback", None, None);
        lost(&mut item, n);
        item.set("count", n.count);
        out.push(item.into());
    }
    for n in &places {
        let mut item = notice("glyphFallbackAt", n.source, Some(n.page));
        lost(&mut item, n);
        out.push(item.into());
    }
    out
}

/// Settings not used as written, then texts the design holds instead of the
/// Markdown.
pub(super) fn settings(book: &Snapshot) -> Vec<Value> {
    let texts = book.content_in_config().iter().map(crate::config::ContentInConfig::exchange);
    book.setting_notices().iter().map(crate::config::SettingNotice::exchange).chain(texts).map(Value::from).collect()
}
