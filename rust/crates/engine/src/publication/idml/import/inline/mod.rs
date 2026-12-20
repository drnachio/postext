//! Conversion of one paragraph with inline field, note and anchoring context.
mod face;
mod index;
mod nested;
use super::super::{Code, Error};
use super::{
    escape::JOIN,
    marks::{self, LINE, Segment},
    references::{Piece, Replacement},
    *,
};
use Severity::*;
pub(super) use face::FaceKey;
use face::Text;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub(super) enum Target {
    #[default]
    Flow,
    Frame,
    Box,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub(super) enum Place {
    #[default]
    Body,
    Heading,
    Snippet,
}
#[derive(Default, Debug)]
pub(super) struct Pending {
    pub notes: Vec<String>,
    pub carry: Vec<String>,
}
#[derive(Default)]
pub(super) struct Env<'p> {
    pub pending: Pending,
    pub target: Target,
    pub place: Place,
    pub look: usize,
    pub after: Vec<String>,
    pub before: Vec<String>,
    pub snippet_notes: Vec<String>,
    pub page_name: Option<&'p str>,
    pub heading_id: Option<String>,
    pub in_note: bool,
    pub lead: Option<nested::Lead>,
    pub depth: usize,
}
pub(super) struct Rendered {
    pub text: String,
    pub when: Option<String>,
}
fn literal(r: &Run) -> bool {
    r.content.iter().any(|i| matches!(i,Inline::Text{text}if !text.trim().is_empty()))
}
fn note_line(text: &str) -> &str {
    let mut s = text.trim();
    while let Some(t) = s.strip_prefix(":tab") {
        s = t.strip_prefix('{').and_then(|v| v.split_once('}')).map_or(t, |p| p.1).trim_start()
    }
    s
}
fn whole(segs: &mut [Segment], place: Place) -> Option<String> {
    if place == Place::Snippet {
        return None;
    }
    let mut words = segs.iter().filter(|s| !s.raw && !s.text.trim().is_empty());
    let condition = words.next()?.when.as_ref()?;
    if !words.all(|s| s.when.as_ref() == Some(condition)) {
        return None;
    }
    let when = condition.clone();
    for s in segs {
        s.when = None
    }
    Some(when)
}
impl<'p> Context<'p> {
    pub fn inline(&mut self, para: &'p Paragraph, env: &mut Env<'p>) -> Result<Rendered> {
        checkpoint(self.cancel)?;
        if env.depth > 32 {
            return Err(Error::new(Code::TooLarge, "IDML inline content is too deeply nested"));
        }
        let mut segs = Vec::new();
        let example = sample(para);
        let has_text = para.runs.iter().any(literal);
        let kept = has_text
            && para.runs.iter().all(|r| !literal(r) || self.looks.resolver.run(para, r).character_format().no_break);
        let refs = if para.runs.iter().any(|r| r.cross_reference.is_some()) {
            self.references(para, &example)
        } else {
            Default::default()
        };
        for (i, run) in para.runs.iter().enumerate() {
            if !self.shown(run, &example) {
                continue;
            }
            let fmt = self.looks.resolver.run(para, run).character_format();
            let when = if self.opt.conditions == Conditions::When { self.editions.when(&run.conditions) } else { None };
            let reference = refs.get(&i);
            let mut href = None;
            if run.link_source.as_ref().is_some_and(|s| !s.is_empty()) {
                if reference.is_none() {
                    href = self.href(run, &example)
                }
                if !matches!(reference, Some(Replacement::Covered)) {
                    self.counts.hyperlinks += 1
                }
            }
            if let Some(tag) = run.tags.last() {
                self.rep.add(
                    "xmlTags",
                    Info,
                    "XML tags on the text are not carried (Postext has no tagged structure of its own)",
                    Some(tag),
                );
            }
            let mut text = Text { fmt, run, index: env.look, sample: &example, when, href, marks: None, kept };
            if let Some(reference) = reference {
                if let Replacement::Live(pieces) = reference {
                    for piece in pieces {
                        match piece {
                            Piece::Raw(raw) => segs.push(Segment::raw(raw)),
                            Piece::Text(t, link) => {
                                text.href = if *link { self.href(run, &example) } else { None };
                                text.push(self, &mut segs, t)?;
                            }
                        }
                    }
                }
                continue;
            }
            for item in &run.content {
                match item {
                    Inline::Text { text: source } => {
                        for (n, part) in source.split('\t').enumerate() {
                            if n > 0 {
                                if env.place == Place::Body {
                                    segs.push(Segment::raw(" :tab "))
                                } else {
                                    text.push(self, &mut segs, " ")?;
                                    self.rep.add(
                                        "tabOutsideBody",
                                        Info,
                                        "A tab in a heading, a caption or a table cell is set as a space",
                                        Some(&example),
                                    );
                                }
                            }
                            text.push(self, &mut segs, part)?;
                        }
                    }
                    Inline::Special { character, code } => {
                        self.special(*character, code.as_deref(), env, &mut text, &mut segs)?
                    }
                    Inline::Footnote { paragraphs } => self.note(paragraphs, false, env, &mut segs, &example)?,
                    Inline::Endnote { paragraphs, .. } => self.note(paragraphs, true, env, &mut segs, &example)?,
                    Inline::Note { paragraphs } => {
                        let s = sample(paragraphs.first().unwrap_or(para));
                        self.rep.add(
                            "editorialNotes",
                            Info,
                            "Editorial notes (InCopy notes) are left out",
                            Some(if s.is_empty() { &example } else { &s }),
                        )
                    }
                    Inline::Table { table } => self.inline_table(table, env)?,
                    Inline::Item { item } => {
                        if let Some(mark) = self.inline_item(item, env, has_text)? {
                            segs.push(Segment::raw(mark))
                        }
                    }
                    Inline::IndexMark { topic, reference_type } => {
                        let Some(mark) = self.index_mark(topic, reference_type.as_deref()) else { continue };
                        if env.place == Place::Snippet {
                            env.pending.carry.push(mark);
                            self.rep.add("indexMarkMoved",Info,"An index mark in a table cell or a caption stands at the start of the paragraph after it",Some(&example));
                        } else if segs.last().is_some_and(|s| s.text.ends_with(':')) {
                            segs.push(Segment::raw(format!("{JOIN}{mark}")))
                        } else {
                            segs.push(Segment::raw(mark))
                        }
                    }
                    Inline::Variable { variable, result } => {
                        if let Some(name) = self.editions.variable(variable) {
                            segs.push(Segment::raw(format!(":var{{{name}}}")));
                            self.rep.add(
                                "customTextVariables",
                                Info,
                                "Custom text variables are variables of the book, printed with :var{name}",
                                Some(name),
                            );
                        } else {
                            text.push(self, &mut segs, result)?;
                            let name =
                                self.doc.design.text_variables.get(variable).map_or(result.as_str(), |v| &v.name);
                            self.rep.add(
                                "textVariables",
                                Info,
                                "A text variable is set as the text it showed when the document was saved",
                                Some(name),
                            );
                        }
                    }
                    Inline::Destination { id, .. } => {
                        let Some(id) = self.anchor.get(id.as_str()) else { continue };
                        match env.place {
                            Place::Heading => env.heading_id = Some(id.clone()),
                            Place::Snippet => env.pending.carry.push(format!(":anchor{{#{id}}}")),
                            Place::Body => segs.push(Segment::raw(format!(":anchor{{#{id}}}"))),
                        }
                    }
                }
            }
        }
        if let Some(lead) = &env.lead {
            lead.apply(&mut segs)
        }
        let when = whole(&mut segs, env.place);
        Ok(Rendered { text: marks::markdown(segs), when })
    }

    fn special(
        &mut self,
        c: Special,
        code: Option<&str>,
        env: &Env<'p>,
        text: &mut Text<'_>,
        segs: &mut Vec<Segment>,
    ) -> Result<()> {
        use Special::*;
        let s = Some(text.sample);
        match c {
            ForcedLineBreak => segs.push(Segment::raw(LINE)),
            DiscretionaryHyphen => segs.push(Segment::raw("\u{ad}")),
            NonbreakingHyphen => segs.push(Segment::raw("‑")),
            DiscretionaryLineBreak => segs.push(Segment::raw("\u{200b}")),
            PageNumber | NextPageNumber | PreviousPageNumber => {
                text.push(self, segs, env.page_name.unwrap_or(""))?;
                self.rep.add("pageNumberInText",Warning,"An automatic page number typed in the text is set as the number its page had in InDesign; it does not follow the book's pages",s);
            }
            SectionMarker => {
                text.push(self, segs, self.doc.design.sections.first().map_or("", |s| &s.marker))?;
                self.rep.add(
                    "sectionMarkerInText",
                    Warning,
                    "A section marker typed in the text is set as the first section's marker",
                    s,
                );
            }
            RightIndentTab if env.place == Place::Body => segs.push(Segment::raw(" :tab{at=end align=end} ")),
            RightIndentTab => text.push(self, segs, " ")?,
            IndentHere => self.rep.add(
                "indentToHere",
                Warning,
                "An \"indent to here\" character is left out: the lines after it start at the paragraph's indent",
                s,
            ),
            Unknown => self.rep.add(
                "unknownSpecialCharacter",
                Loss,
                "A special character the importer does not know is left out: the text about it closes up",
                Some(&format!("code {}: {}", code.unwrap_or("?"), text.sample)),
            ),
            FootnoteNumber | EndNestedStyle | ColumnBreak | FrameBreak | PageBreak | OddPageBreak | EvenPageBreak => {}
        }
        Ok(())
    }

    fn note(
        &mut self,
        paragraphs: &'p [Paragraph],
        end: bool,
        env: &mut Env<'p>,
        segs: &mut Vec<Segment>,
        sample: &str,
    ) -> Result<()> {
        self.counts.footnotes += 1;
        if self.note_paragraph.is_none() {
            self.note_paragraph = paragraphs.iter().find(|p| !p.runs.is_empty());
        }
        if end {
            self.rep.add(
                "endnotes",
                Info,
                "Endnotes are set as notes of the book (see footnotes.placement in the configuration)",
                Some(sample),
            )
        }
        let mut lines = Vec::new();
        for p in paragraphs {
            let mut child = Env {
                look: self.looks.ensure(p),
                pending: std::mem::take(&mut env.pending),
                target: env.target,
                page_name: env.page_name,
                in_note: true,
                depth: env.depth + 1,
                ..Default::default()
            };
            let r = self.inline(p, &mut child)?;
            env.pending = child.pending;
            env.after.extend(child.after);
            env.before.extend(child.before);
            let line = note_line(&r.text);
            if !line.is_empty() {
                lines.push(line.to_owned());
            }
        }
        if lines.len() > 1 {
            self.rep.add(
                "noteParagraphs",
                Info,
                "A note of several paragraphs is one paragraph with forced line breaks",
                Some(&lines[0]),
            );
        }
        let body = marks::line_breaks(lines.join("\u{2028}"), true);
        if env.in_note {
            segs.push(Segment::raw(format!(" ({body}) ")))
        } else if env.place == Place::Snippet {
            env.snippet_notes.push(body);
            segs.push(Segment::raw(format!("^{}^", env.snippet_notes.len())));
            self.rep.add("noteInTable",Warning,"A note in a table cell or a caption is numbered by hand and set under its table: Postext reads note markers only in running text",Some(sample));
        } else {
            self.note_seq += 1;
            let marker = format!("[^n{}]", self.note_seq);
            env.pending.notes.push(format!("{marker}: {}", if body.is_empty() { "\u{a0}" } else { &body }));
            if env.place == Place::Heading {
                env.pending.carry.push(marker);
                self.rep.add("noteOnHeading",Warning,"A note on a heading is cited at the start of the paragraph after it: a heading prints a note marker as text",Some(sample));
            } else {
                segs.push(Segment::raw(marker))
            }
        }
        Ok(())
    }
}
