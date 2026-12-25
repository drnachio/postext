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

    /// The file and line of an offset that counts UTF-16 units.
    pub(super) fn line(&mut self, chapter: usize, start: usize) -> Option<String> {
        let start = self.view.document().chapter(chapter)?.source.at_utf16(start).ok()?;
        self.at(SourceRange { chapter, start, end: start }).ok()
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
    /// The faces that the pages are set in instead of those asked for.
    /// `list` also gives them as data.
    pub(super) fn faces(&mut self, view: &Snapshot, book: &Book, args: &super::Args, list: bool) -> Result<()> {
        use super::fonts::{Problem, Request};
        use postext::engine::quality::RunningFontProblem;
        let mut places = Sources::new(view, book);
        let style = |italic: bool| if italic { "italic" } else { "normal" };
        let label = |n: usize| view.page(n).map(|p| p.label.as_ref());
        let bundled = postext::engine::FontLibrary::bundled()?;
        let resolved = |face: &postext::engine::FontFace, problem: Problem| {
            let d = face.descriptor();
            let source = if problem == Problem::Family {
                "fallback"
            } else if bundled.iter().any(|(_, f)| std::sync::Arc::ptr_eq(f.bytes(), face.bytes())) {
                "embedded"
            } else if book.doc.fonts().iter().any(|f| f.family == d.family.as_ref()) {
                "book"
            } else {
                "font-dir"
            };
            json!({"family":d.family.as_ref(),"weight":d.weight,"style":style(d.italic),"source":source})
        };
        let mut requests = Vec::new();
        let text = view.missing_faces().into_iter().map(|sub| (Problem::Family, sub));
        for (problem, sub) in text.chain(view.face_substitutions().into_iter().map(|sub| (Problem::Face, sub))) {
            let Some(face) = view.fonts().get(sub.resolved) else { continue };
            let record = json!({
                "requested":{"family":sub.family.as_ref(),"weight":sub.weight,"style":style(sub.italic)},
                "resolved":resolved(face, problem),
                "at":places.at(sub.source)?,"page":label(sub.page)
            });
            requests.push(Request {
                page: sub.page,
                problem,
                cut: (sub.weight, sub.italic),
                family: sub.family,
                record,
            });
        }
        for (page, sub) in view.running_font_issues() {
            let Some(face) = view.fonts().get(sub.resolved) else { continue };
            let problem = match sub.problem {
                RunningFontProblem::Face => Problem::Face,
                RunningFontProblem::Family => Problem::Family,
                // Those are among the faces below.
                _ => continue,
            };
            let record = json!({
                "requested":{"family":sub.family.as_ref(),"weight":sub.weight,"style":style(sub.italic)},
                "resolved":resolved(face, problem),"page":label(page)
            });
            let family = sub.family.clone();
            // A running head is painted before the text of its page.
            requests.insert(0, Request { page, problem, cut: (sub.weight, sub.italic), family, record });
        }
        self.requests(args, requests, list);
        self.absent(view, args);
        for face in view.incomplete_faces() {
            let requested = json!({"family":face.family.as_ref(),"weight":face.weight,"style":style(face.italic)});
            let (characters, count) = (json!(face.characters), face.count);
            let mut record =
                json!({"kind":"glyph","expected":false,"requested":requested,"characters":characters,"count":count});
            let mut data = requested.clone();
            for (key, value) in [("characters", characters), ("count", count.into())] {
                data[key] = value;
            }
            if let Some(name) = &face.supplier {
                data["supplier"] = name.as_ref().into();
                record["resolved"] = json!({"family":name.as_ref()});
            }
            let mut told = data.clone();
            told["kind"] = "glyphFallback".into();
            data["requested"] = requested;
            if let Some(resolved) = record.get("resolved") {
                data["resolved"] = resolved.clone();
            }
            let mut warning = json!({"kind":"glyphFallback","severity":"warning",
                "message":postext::engine::quality::describe(&told),"data":data});
            for item in [&mut record, &mut warning] {
                if let Some(source) = face.source {
                    item["at"] = places.at(source)?.into();
                }
                if let Some(page) = label(face.page) {
                    item["page"] = page.into();
                }
            }
            if list {
                self.fallback(record);
            }
            self.warn(warning);
        }
        Ok(())
    }
}
