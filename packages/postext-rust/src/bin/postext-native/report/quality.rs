//! Project the engine's typed findings into the established CLI protocol.
use super::{Book, Report, Result, Snapshot};
use postext::engine::{
    SourceRange,
    quality::{ContrastProblem, ContrastReport, Interruption, ReadingOrderIssue, ReferenceProblem, Review},
};
use serde_json::json;
use std::collections::BTreeMap;

pub(super) struct Sources<'a> {
    book: &'a Book,
    view: &'a Snapshot,
    breaks: BTreeMap<usize, Vec<usize>>,
}
impl<'a> Sources<'a> {
    pub(super) fn new(view: &'a Snapshot, book: &'a Book) -> Self {
        Self { book, view, breaks: BTreeMap::new() }
    }
    pub(super) fn at(&mut self, source: SourceRange) -> Result<String> {
        let id = source.chapter;
        let chapter = self.view.document().chapter(id).ok_or(postext::engine::Error::InvalidPosition)?;
        let original = self.book.chapters.as_ref().map_or(id, |s| s[id]);
        let name = self.book.sources.get(original).map_or(chapter.file.as_ref(), String::as_str);
        let breaks = self
            .breaks
            .entry(id)
            .or_insert_with(|| chapter.source.text().match_indices('\n').map(|(i, _)| i).collect());
        let line = 1 + breaks.partition_point(|&i| i < source.start.utf8);
        Ok(format!("{name}:{line}"))
    }
}
impl Report {
    pub(super) fn reading(&mut self, review: Review, places: &mut Sources<'_>) -> Result<()> {
        let refs = review.references;
        self.data["crossRefs"] = json!({"issues":refs.len()});
        for issue in refs {
            let (kind, verb) = match issue.kind {
                ReferenceProblem::NumberMismatch => ("numberMismatch", "the book numbers"),
                ReferenceProblem::TypeMismatch => ("typeMismatch", "is"),
            };
            let message = format!("“{}” links to #{}, which {verb} {}", issue.written, issue.id, issue.expected);
            self.warn(json!({"kind":format!("crossRef.{kind}"),"severity":"warning","message":message,
                "at":places.at(issue.source)?,"data":{"id":issue.id,"written":issue.written,"expected":issue.expected}}));
        }
        let issues = review.reading_order;
        self.data["readingOrder"] = json!({"issues":issues.len()});
        for issue in issues {
            let at = places.at(issue.source())?;
            let (kind, message, data) = match issue {
                ReadingOrderIssue::HeadingSkip { from, to, text, .. } => {
                    let next = from + 1;
                    (
                        "headingSkip",
                        format!(
                            "heading “{text}” (level {to}) follows a level-{from} heading: a reflowable EPUB writes it as a level-{next} heading; give it level {next} or add the level it skips"
                        ),
                        json!({"from":from,"to":to,"text":text}),
                    )
                }
                ReadingOrderIssue::InterruptedParagraph { interruption, before, after, .. } => {
                    let (key, description) = match interruption {
                        Interruption::Table => ("table", "a table"),
                        Interruption::Box => ("box", "a box"),
                        Interruption::Figure => ("figure", "a figure"),
                        Interruption::MarginNote => ("marginNote", "a margin note"),
                    };
                    (
                        "interruptedParagraph",
                        format!(
                            "{description} is read in the middle of a sentence in a reflowable EPUB (“{before}” | “{after}”): move it after the paragraph, or join the two parts"
                        ),
                        json!({"interruption":key,"before":before,"after":after}),
                    )
                }
            };
            self.warn(json!({"kind":format!("readingOrder.{kind}"),"severity":"warning","message":message,"data":data,"at":at}));
        }
        Ok(())
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
fn color_hex(c: postext::engine::Color) -> String {
    if c.a == 255 { c.hex() } else { format!("{}{:02x}", c.hex(), c.a) }
}
impl Report {
    pub(super) fn contrast(&mut self, report: &ContrastReport, places: &mut Sources<'_>) -> Result<()> {
        if !report.enabled {
            return Ok(());
        }
        let mut accepted = 0usize;
        for issue in &report.issues {
            let p = &issue.pair;
            let mut face = format!("{} pt", p.size_pt);
            if p.weight != 400 {
                face.push_str(&format!(" {}", p.weight));
            }
            if p.italic {
                face.push_str(" italic");
            }
            let (fg, bg) = (p.color.hex(), p.background.hex());
            let runs = format!("{} run{}", p.count, plural(p.count));
            let (kind, mut message) = match issue.problem {
                ContrastProblem::LowContrast { .. } => {
                    let round = |n: f64| (n * 100.).floor() / 100.;
                    let mut ratios = vec![];
                    if report.media.screen() {
                        ratios.push(format!("{}:1 on screen", round(p.screen)));
                    }
                    if report.media.print()
                        && let Some(r) = p.print
                    {
                        ratios.push(format!("{}:1 in print", round(r)));
                    }
                    (
                        "lowContrast",
                        format!(
                            "{fg} on {bg}, {face}: {}; {} asks for {}:1 ({runs}): “{}”",
                            ratios.join(", "),
                            report.level.name(),
                            p.required,
                            p.text
                        ),
                    )
                }
                ContrastProblem::ReversedText(r) => (
                    "reversedText",
                    format!(
                        "{fg} reversed out of {bg} ({} ink{}), {face}: under {} pt it can fill in on press ({runs}): “{}”",
                        r.inks,
                        plural(r.inks),
                        r.minimum_pt,
                        p.text
                    ),
                ),
            };
            let mut record = json!({"kind":format!("contrast.{kind}"),"severity":"warning"});
            if let Some(a) = &p.accepted {
                accepted += 1;
                let mut label = String::from("accepted");
                let mut data = json!({"reason":a.reason});
                if let Some(c) = a.fg {
                    data["fg"] = color_hex(c).into();
                }
                if let Some(c) = a.bg {
                    data["bg"] = color_hex(c).into();
                }
                if let Some(id) = &a.style {
                    label.push_str(&format!(" in {id}"));
                    data["style"] = id.clone().into();
                }
                if !a.reason.is_empty() {
                    label.push_str(&format!(" ({})", a.reason));
                }
                message = format!("{label}: {message}");
                record["severity"] = "info".into();
                record["data"] = json!({"accepted":data});
            }
            record["message"] = message.into();
            if let Some(s) = p.source {
                record["at"] = places.at(s)?.into();
            }
            if let Some(page) = places.view.page(p.page) {
                record["page"] = page.label.as_ref().into();
            }
            self.warn(record);
        }
        self.data["contrast"] =
            json!({"level":report.level.name(),"issues":report.issues.len()-accepted,"accepted":accepted});
        Ok(())
    }
}

impl Report {
    pub(super) fn fonts_and_content(&mut self, view: &Snapshot, book: &Book, args: &super::Args) -> Result<()> {
        use postext::engine::quality::{ContentChange, MarkupKind, MediaChange};
        let mut places = Sources::new(view, book);
        let style = |italic: bool| if italic { "italic" } else { "normal" };
        let label = |n: usize| view.page(n).map(|p| p.label.as_ref());
        let bundled = postext::engine::FontLibrary::bundled()?;
        let resolved = |face: &postext::engine::FontFace| {
            let d = face.descriptor();
            let source = if bundled.iter().any(|(_, f)| std::sync::Arc::ptr_eq(f.bytes(), face.bytes())) {
                "embedded"
            } else if book.doc.fonts().iter().any(|f| f.family == d.family.as_ref()) {
                "book"
            } else {
                "font-dir"
            };
            json!({"family":d.family.as_ref(),"weight":d.weight,"style":style(d.italic),"source":source})
        };
        use super::fonts::Variant;
        let mut variants = Vec::new();
        for sub in view.face_substitutions() {
            let Some(face) = view.fonts().get(sub.resolved) else { continue };
            let detail = json!({
                "kind":"faceSubstituted","expected":true,
                "requested":{"family":sub.family.as_ref(),"weight":sub.weight,"style":style(sub.italic)},
                "resolved":resolved(face),
                "at":places.at(sub.source)?,"page":label(sub.page)
            });
            variants.push(Variant {
                page: sub.page,
                family: sub.family,
                weight: sub.weight,
                italic: sub.italic,
                record: detail,
            });
        }
        for (page, sub) in view.running_font_issues() {
            use postext::engine::quality::RunningFontProblem as Problem;
            let Some(face) = view.fonts().get(sub.resolved) else { continue };
            let kind = match sub.problem {
                Problem::Face => "faceSubstituted",
                Problem::Family => "faceNotLoaded",
                Problem::Fallback | Problem::Missing => "glyph",
                _ => continue,
            };
            let expected = sub.problem == Problem::Face;
            let mut record = json!({
                "kind":kind,"expected":expected,
                "requested":{"family":sub.family.as_ref(),"weight":sub.weight,"style":style(sub.italic)},
                "page":label(page)
            });
            if sub.problem != Problem::Missing {
                record["resolved"] = resolved(face);
            }
            if kind == "glyph" {
                record["characters"] = json!(&*sub.characters);
                record["count"] = sub.characters.len().into();
            }
            if expected {
                variants.push(Variant {
                    page,
                    family: sub.family.clone(),
                    weight: sub.weight,
                    italic: sub.italic,
                    record,
                });
            } else {
                self.fallback(record);
            }
        }
        self.variants(args, variants);
        for item in view.markup_notices() {
            let name = &item.name;
            let text = match item.kind {
                MarkupKind::UnknownDirective => format!("Unknown directive \":::{name}\" — the line is set as text"),
                MarkupKind::MalformedEmbed => format!(
                    "The embed line \"::{name}\" is set as text — write ::resource{{id=\"…\"}} alone on its line, after a blank line"
                ),
                _ => format!("Warning \"{}\"", item.kind.code()),
            };
            let page = item.page.map(|i| format!("page {}, ", i + 1)).unwrap_or_default();
            let mut record = json!({"at":places.at(item.source)?,"kind":item.kind.code(),"severity":"warning",
                "message":format!("{text} ({page}offset {})", item.source.start.utf16)});
            if let Some(page) = item.page.and_then(label) {
                record["page"] = page.into();
            }
            self.warn(record);
        }
        let resources = view.resource_review_with(&postext::engine::CancellationToken::new())?;
        for item in resources.conversions {
            let id = item.resource.as_ref();
            let page = label(item.page).unwrap_or_default();
            let at = places.at(item.source)?;
            let mut record = json!({"at":at,"page":page,"severity":"info"});
            let text = match item.change {
                ContentChange::EmptyCaption { .. } => continue,
                ContentChange::PipeTable | ContentChange::Image => {
                    let (key, what) = if item.change == ContentChange::PipeTable {
                        ("table", "A pipe table is set as the table")
                    } else {
                        ("image", "An image is set as the picture")
                    };
                    record["kind"] = "gfmConverted".into();
                    record["data"] = json!({"construct":key,"resourceId":id});
                    format!("{what} resource \"{id}\"")
                }
            };
            record["message"] = format!("{text} (page {page}, offset {})", item.source.start.utf16).into();
            self.warn(record);
        }
        for item in resources.media {
            let id = item.resource.as_ref();
            let kind = item.change.code();
            let mut record = json!({"at":places.at(item.source)?,"kind":kind,"severity":"warning"});
            if let Some(page) = item.page.and_then(label) {
                record["page"] = page.into();
            }
            let text = match item.change {
                MediaChange::EmptyCaption { label } => {
                    record["severity"] = "info".into();
                    format!(
                        "The resource \"{id}\" has no caption, so its caption line prints \"{label}\" alone — write its caption, or leave it as a numbered label if that is meant"
                    )
                }
                MediaChange::PictureBelowPrintSize { scale, print_width_px, width_px, page_width_px } => {
                    let percent = (scale * 100.).round();
                    format!(
                        "The picture \"{id}\" is set at {percent} % of its print size: its column is {width_px} px wide, the picture {print_width_px} px at its resolution, the text block {page_width_px} px. A picture in the flow is never wider than its column, and the default page has two. Span the page (placement.span: 'page'), set the page in one column (layout.layoutType: 'single'), or give the picture a higher resolution if this size is the one you want"
                    )
                }
                MediaChange::ResourceMoved { empty_mm, .. } => {
                    record["data"] = json!({"resourceId":id,"emptyMm":empty_mm});
                    format!(
                        "The resource \"{id}\" set in the text is too tall for the room left in its column and moved on to the next, leaving {empty_mm} mm of the column empty — make it smaller, move its ::resource line, or float it (placement.position: 'auto')"
                    )
                }
                // The public 1.x formatter has no extended prose for
                // video or rotation warnings. Keep its exact spelling.
                _ => format!("Warning \"{kind}\""),
            };
            let page = item.page.map(|i| format!("page {}, ", i + 1)).unwrap_or_default();
            record["message"] = format!("{text} ({page}offset {})", item.source.start.utf16).into();
            self.warn(record);
        }
        Ok(())
    }
}
