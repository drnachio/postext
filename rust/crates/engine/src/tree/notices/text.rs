//! The findings of the text: its lines, names, listings, figures and boxes.
use super::*;

/// The figure or table whose words have the fault.
pub(super) fn object(item: &mut Record, name: &str, role: LineRole) {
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

pub(super) fn lines(book: &Snapshot) -> impl Iterator<Item = Value> {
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
pub(super) fn names(book: &Snapshot) -> impl Iterator<Item = Value> {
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
pub(super) fn listings(book: &Snapshot) -> impl Iterator<Item = Value> {
    let parts = book.pages().flat_map(|p| p.fragments.iter().map(move |f| (p.index, f)));
    let first = parts.filter(|(_, f)| f.role == Role::Code && f.first_line == 0 && f.generated.is_none());
    first.filter_map(move |(page, f)| {
        let fit = super::super::block::fit(book, f.block)?;
        let BlockKind::Code(info) = &book.block(f.block)?.kind else { return None };
        let own = || f.lines.iter().filter(|l| l.role == LineRole::Body);
        let mut source = book.exchange_line_source(f, own().next()?)?;
        source.end = book.exchange_line_source(f, own().next_back()?)?.end;
        let mut item = notice("codeOverflow", Some(source), Some(page));
        item.set("mode", fit["mode"].clone()).set("lines", fit["lines"].clone());
        if fit["mode"] == "shrink" {
            item.set("scale", fit["scale"].clone());
        }
        let lang = info.split(|c: char| c.is_whitespace() || c == '{').next().filter(|l| !l.is_empty());
        item.some("lang", lang);
        Some(item.into())
    })
}

/// Forms of Markdown set in another way, and listings with their marks.
pub(super) fn written(book: &Snapshot) -> impl Iterator<Item = Value> {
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
pub(super) fn number(v: f64) -> Value {
    if v.fract() == 0. && v.abs() < 1e15 { json!(v as i64) } else { json!(v) }
}

/// The language that the settings name.
pub(super) fn locale(book: &Snapshot) -> Option<String> {
    book.document().config()["locale"].as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}

/// The language of the text, which the frames of a composed page tell.
pub(super) fn text_locale(book: &Snapshot) -> &str {
    crate::style::text_locale(book.document().config(), "en-us")
}

/// Words on pictures that cannot be set as written.
pub(super) fn labels(book: &Snapshot) -> impl Iterator<Item = Value> {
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
        item.some("labelId", crate::tree::label::named(book, n.source));
        item.into()
    })
}

/// Comic pages that cannot be shown as written.
pub(super) fn comics(book: &Snapshot) -> impl Iterator<Item = Value> {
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
pub(super) fn marks(book: &Snapshot) -> impl Iterator<Item = Value> {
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
            MarkProblem::UnreadableReferences(message) | MarkProblem::UnreadableFrontMatter(message) => {
                item.set("message", message.as_ref());
            }
            MarkProblem::ArticleValue { code, path, value, message } => {
                item.set("code", code).set("path", path.as_ref()).some("value", value.as_deref());
                item.set("message", message.as_ref());
            }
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
pub(super) fn short_lists(book: &Snapshot) -> Vec<Value> {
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

pub(super) fn divided_list(book: &Snapshot, items: &[BlockId], most: usize) -> Option<Value> {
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
pub(super) fn exercises(book: &Snapshot) -> impl Iterator<Item = Value> {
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
pub(super) fn overlays(book: &Snapshot) -> impl Iterator<Item = Value> {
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
