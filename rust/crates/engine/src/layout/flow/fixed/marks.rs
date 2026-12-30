//! A frame cut reserves space with an estimated page number. Only
//! the generated lines change once physical pages and labels exist.
use super::super::{Composer, Content, Control, Item, Job, Pages, Pagination, Plan, Statistics};
use crate::{
    Alignment, ComposedPage, ContinuationMark, Error, Paragraph, ParagraphStyle, PlacedLine, Rect, Result,
    vdt::LineRole,
};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone)]
pub(super) struct Mark {
    pub paragraph: Paragraph,
    incoming: bool,
    /// Its words, and how they are set.
    template: Arc<Template>,
    /// The frame that sent the story, with its chapter when it is another
    /// one. The frame with the mark need not be the first that received it.
    sender: Option<Sender>,
}
type Sender = (Arc<str>, Option<usize>);

struct Template {
    text: Arc<str>,
    guess: Box<str>,
    style: ParagraphStyle,
    measure: f64,
}

pub(super) struct Pending {
    template: Arc<Template>,
    sender: Option<Sender>,
    at: usize,
}

#[derive(Default)]
pub(super) struct Furniture {
    pub reservations: Vec<ContinuationMark>,
    pub pending: Vec<Pending>,
}

fn placed(p: &Paragraph, bounds: Rect, mut y: f64) -> impl Iterator<Item = PlacedLine> + '_ {
    p.lines.iter().map(move |line| {
        let area = line.writing.physical(bounds, line.offset, y, line.natural, line.height);
        y += line.height;
        PlacedLine::new(area, line.clone(), LineRole::Generated)
    })
}

impl Mark {
    pub fn measure(
        worker: &mut Composer,
        text: &str,
        incoming: bool,
        guessed: usize,
        style: ParagraphStyle,
        measure: f64,
    ) -> Result<Self> {
        let template = Template { text: text.into(), guess: guessed.to_string().into(), style, measure };
        Self::set(worker, incoming, template)
    }
    fn set(worker: &mut Composer, incoming: bool, template: Template) -> Result<Self> {
        let words = template.text.replace("{page}", &template.guess);
        let paragraph = worker.plain(&words, &template.style, template.measure)?;
        Ok(Self { paragraph, incoming, template: Arc::new(template), sender: None })
    }
    pub fn sent_by(mut self, frame: Option<Arc<str>>, chapter: Option<usize>) -> Self {
        self.sender = frame.map(|frame| (frame, chapter));
        self
    }
    /// The same mark in lines of another width.
    pub fn resized(self, worker: &mut Composer, measure: f64) -> Result<Self> {
        let old = &self.template;
        if (old.measure - measure).abs() <= 1e-8 {
            return Ok(self);
        }
        let (text, guess, style) = (old.text.clone(), old.guess.clone(), old.style.clone());
        let next = Self::set(worker, self.incoming, Template { text, guess, style, measure })?;
        Ok(Self { sender: self.sender, ..next })
    }
}

impl Furniture {
    pub fn place(&mut self, mark: &Mark, frame: usize, bounds: Rect, offset: f64, marks: &mut Vec<PlacedLine>) {
        let start = marks.len();
        let Some(line) = mark.paragraph.lines.first() else {
            return;
        };
        let mode = line.writing;
        marks.extend(placed(&mark.paragraph, bounds, offset));
        let paged = mark.template.text.contains("{page}");
        if paged {
            let (template, sender) = (mark.template.clone(), mark.sender.clone());
            self.pending.push(Pending { template, sender, at: self.reservations.len() });
        }
        self.reservations.push(ContinuationMark {
            frame,
            incoming: mark.incoming,
            template: paged.then(|| mark.template.text.trim().into()),
            lines: start..marks.len(),
            bounds: mode.physical(bounds, 0., offset, mode.measure(bounds), mark.paragraph.depth),
        });
    }
}

type Labels<'a> = BTreeMap<(usize, &'a str), Arc<str>>;

impl Pagination {
    pub(in crate::layout::flow) fn printed_labels<'a>(
        &self,
        items: &'a [Item],
        plan: &Plan<'_>,
        job: &Job<'_>,
    ) -> Result<Labels<'a>> {
        let mut labels = Labels::new();
        if !self.fixed.values().any(|&(i, n)| {
            matches!(&items[i].content,
                Content::Control(Control::Sheets(set)) if set.pages[n].has_pending_marks()
            )
        }) {
            return Ok(labels);
        }
        // Only visit sheets with links and numbering boundaries. Count
        // text pages and parity blanks by distance, without laying them out.
        let mut pages = Pages::new(plan);
        let mut previous = 0;
        let mut changes = self.numbers.iter().peekable();
        for (&index, &(i, n)) in &self.fixed {
            job.cancel.check()?;
            if matches!(items[i].content, Content::Control(Control::Comic { .. })) {
                continue;
            }
            let Content::Control(Control::Sheets(set)) = &items[i].content else { return Err(Error::InvalidPosition) };
            let leaf = &set.pages[n];
            let mut label = None;
            for frame in leaf
                .info
                .frames
                .iter()
                .filter(|f| f.facing.is_none() && (f.continued_from.is_some() || f.continues_to.is_some()))
            {
                let name = label.get_or_insert_with(|| {
                    while let Some((&at, change)) = changes.next_if(|(at, _)| **at <= index) {
                        pages.number_at = pages.number_at.saturating_add((at - previous) as i64);
                        previous = at;
                        pages.change(change, plan.styles.numerals);
                    }
                    pages.number_at = pages.number_at.saturating_add((index - previous) as i64);
                    previous = index;
                    pages.sheet(leaf).label
                });
                labels.insert((leaf.info.first.chapter, frame.id.as_ref()), name.clone());
            }
        }
        Ok(labels)
    }
}

impl super::Sheet {
    pub(in crate::layout::flow) fn has_pending_marks(&self) -> bool {
        !self.pending.is_empty()
    }

    pub(in crate::layout::flow) fn resolve_marks(
        &self,
        labels: &Labels<'_>,
        worker: &mut Composer,
        stats: &mut Statistics,
        job: &Job<'_>,
    ) -> Result<Arc<ComposedPage>> {
        let mut info = self.info.clone();
        let chapter = info.first.chapter;
        // Working backwards keeps the ranges of earlier marks valid when
        // a long printed folio now occupies more (or fewer) lines.
        for pending in self.pending.iter().rev() {
            job.cancel.check()?;
            let mark = &info.reservations[pending.at];
            let k = mark.frame;
            let f = &info.frames[k];
            let t = &pending.template;
            let (other, owner) = if let Some((frame, chapter)) = &pending.sender {
                (&Some(frame.clone()), *chapter)
            } else if mark.incoming {
                (&f.continued_from, f.continued_from_chapter)
            } else {
                (&f.continues_to, f.continues_to_chapter)
            };
            let Some(label) = other.as_deref().and_then(|id| labels.get(&(owner.unwrap_or(chapter), id))) else {
                continue;
            };
            // The measure that it was set in, without the rounding of its place.
            let measure = Some(f.writing.measure(mark.bounds)).filter(|m| (m - t.measure).abs() >= 1e-8);
            if label.as_ref() == t.guess.as_ref() && measure.is_none() {
                continue;
            }
            let measure = measure.unwrap_or(t.measure);
            let value = t.text.replace("{page}", label);
            if value.trim().is_empty() {
                continue;
            }
            // The exchange layout infers alignment from the first line
            // of the box. If the estimate just fits, the left edge wins.
            let first = &f.marks[mark.lines.start].line;
            let mut style = t.style.clone();
            if first.alignment < 0.5 {
                style.align = Alignment::Left;
            }
            stats.measured += 1;
            let p = worker.plain(value.trim(), &style, measure)?;
            if p.lines.is_empty() {
                continue;
            }
            let mut lines = f.marks.to_vec();
            lines.splice(mark.lines.clone(), placed(&p, mark.bounds, 0.));
            let sheet = Arc::make_mut(&mut info);
            Arc::make_mut(&mut sheet.frames)[k].marks = lines.into();
            let (head, rest) = sheet.reservations.split_at_mut(pending.at + 1);
            let current = &mut head[pending.at].lines;
            current.end = current.start + p.lines.len();
            let mut next = current.end;
            for later in rest.iter_mut().take_while(|m| m.frame == k) {
                later.lines = next..next + later.lines.len();
                next = later.lines.end;
            }
        }
        Ok(info)
    }
}
