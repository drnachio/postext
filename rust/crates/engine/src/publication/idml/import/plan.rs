use super::super::{
    geometry::ItemIndex,
    resources::Margins,
    spreads::Side,
    story::{plain_len_utf16, plain_text},
};
use super::*;
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
};

/// A selected story and its reading-order frames. Paragraphs borrow the
/// original model unless an authored continuation had to be reconstructed.
#[derive(Debug)]
pub struct Thread<'a> {
    /// Original first story.
    pub story: &'a Story,
    /// All original IDs in this sequence.
    pub sources: Vec<&'a str>,
    /// Effective paragraphs, in document order.
    pub paragraphs: Cow<'a, [Paragraph]>,
    /// Frames in thread order, with page-local geometry.
    pub frames: Vec<FramePlace<'a>>,
    /// Nested thread anchors in the effective paragraph list.
    pub anchored: Vec<Anchor<'a>>,
    /// Visibility, placement and text-path information.
    pub flags: StoryFlags,
}
impl<'a> Thread<'a> {
    pub(super) fn from(entry: &OrderedStory<'a>) -> Self {
        Self {
            story: entry.story,
            sources: vec![&entry.story.id],
            paragraphs: Cow::Borrowed(&entry.story.paragraphs),
            frames: entry.frames.clone(),
            anchored: entry.anchored.clone(),
            flags: entry.flags,
        }
    }
    /// Full text after any paragraph joins.
    pub fn plain_text(&self) -> String {
        plain_text(&self.paragraphs)
    }
}

/// Borrowed preview of the layout decision and the selected editorial
/// threads. No resource lookup, project serialization or composition.
pub struct Plan<'a> {
    /// Requested or inferred layout.
    pub layout: Layout,
    /// Explanation including the frame and page coverage for auto mode.
    pub reason: String,
    pub(super) doc: &'a Document,
    pub(super) options: Options,
    pub(super) items: ItemIndex<'a>,
    pub(super) order: ReadingOrder<'a>,
    pub(super) stories: Vec<Thread<'a>>,
    pub(super) main: Option<usize>,
    pub(super) aliases: HashMap<&'a str, usize>,
    pub(super) nested: HashMap<&'a str, Vec<Paragraph>>,
    pub(super) reporter: Reporter,
}
impl<'a> Plan<'a> {
    /// Read the original item geometry index.
    pub fn items(&self) -> &ItemIndex<'a> {
        &self.items
    }
    /// Full order before visibility filtering.
    pub fn order(&self) -> &ReadingOrder<'a> {
        &self.order
    }
    /// Included top-level threads in reading order.
    pub fn stories(&self) -> &[Thread<'a>] {
        &self.stories
    }
    /// Longest selected story with nonempty plain text.
    pub fn main_story(&self) -> Option<&Thread<'a>> {
        self.main.map(|i| &self.stories[i])
    }
    /// Locate a selected thread by any of its original IDs.
    pub fn thread(&self, id: &str) -> Option<&Thread<'a>> {
        self.aliases.get(id).map(|&i| &self.stories[i])
    }
    /// Effective paragraphs, including anchored stories and master items.
    pub fn paragraphs(&self, id: &str) -> Option<&[Paragraph]> {
        if let Some(t) = self.thread(id) {
            return Some(&t.paragraphs);
        }
        if let Some(p) = self.nested.get(id) {
            return Some(p);
        }
        self.order.get(id).map(|o| o.story.paragraphs.as_slice())
    }
    /// Findings known at this point, sorted by severity then reason.
    pub fn findings(&self) -> Vec<&Finding> {
        self.reporter.sorted()
    }
}
pub(super) fn has_content(story: &Story) -> bool {
    story.paragraphs.iter().flat_map(|p| &p.runs).flat_map(|r| &r.content).any(|i| match i {
        Inline::Text { text } => !text.trim().is_empty(),
        Inline::Special { .. } | Inline::Destination { .. } => false,
        _ => true,
    })
}
fn include(entry: &OrderedStory<'_>, opt: &Options, rep: &mut Reporter) -> bool {
    let f = entry.flags;
    if f.master || f.endnotes || !has_content(entry.story) {
        return false;
    }
    if let Some((id, message)) = exclusion(f, opt) {
        let text = flat(&entry.story.plain_text());
        let sample = Some(prefix(&text, 60));
        rep.add(id, Severity::Info, message, sample);
        return false;
    }
    true
}
pub(super) fn exclusion(f: StoryFlags, opt: &Options) -> Option<(&'static str, &'static str)> {
    if f.unplaced {
        Some(("unplacedStories", "A story no frame holds (text left over in the document) is left out"))
    } else if f.hidden_layer && !opt.hidden_layers {
        Some(("hiddenLayers", r#"Text on hidden layers is left out (hiddenLayers: "include" keeps it)"#))
    } else if f.hidden && !opt.hidden_objects {
        Some(("hiddenObjects", r#"Hidden objects are left out (hiddenObjects: "include" keeps them)"#))
    } else if f.nonprinting && !opt.non_printing {
        Some(("nonPrinting", r#"Non-printing objects are left out (nonPrinting: "include" keeps them)"#))
    } else if f.pasteboard && !opt.pasteboard {
        Some(("pasteboard", r#"Objects on the pasteboard are left out (pasteboard: "include" keeps their text)"#))
    } else {
        None
    }
}

pub(super) fn widths(m: &Margins, area: f64) -> impl Iterator<Item = f64> + '_ {
    let n = m.column_count.max(1);
    let custom = m.columns_positions.len() == n.saturating_mul(2);
    m.columns_positions
        .as_chunks::<2>()
        .0
        .iter()
        .take(if custom { n } else { 0 })
        .map(|s| s[1] - s[0])
        .chain((!custom).then_some((area - m.column_gutter * (n - 1) as f64) / n as f64))
}
fn decide(request: Option<Layout>, doc: &Document, main: Option<&Thread<'_>>, share: f64) -> (Layout, String) {
    if let Some(l) = request {
        return (l, format!("The layout was asked for: {}.", if l == Layout::Pages { "pages" } else { "flow" }));
    }
    let pages = doc.layout.pages().count();
    let Some(main) = main.filter(|_| pages > 0) else {
        return (Layout::Pages, "The document holds no story of text: its pages are kept as they are.".into());
    };
    let mut on = HashSet::new();
    let (mut count, mut follow) = (0, 0);
    for f in &main.frames {
        let (Some(p), Some(b)) = (f.page, f.bounds) else {
            continue;
        };
        count += 1;
        on.insert(f.page_index);
        let m = &p.margins;
        let width = p.bounds.width();
        let (a, z) = if p.side == Side::Left { (width - m.left, m.right) } else { (m.left, width - m.right) };
        let (left, right) = (a.min(z), a.max(z));
        let within = b.left >= left - 4.
            && b.right <= right + 4.
            && b.top >= m.top - 4.
            && b.bottom <= p.bounds.height() - m.bottom + 4.;
        if within
            && b.height() > 0.
            && ((b.width() - (right - left)).abs() < 6. || widths(m, right - left).any(|w| (w - b.width()).abs() < 6.))
        {
            follow += 1;
        }
    }
    let following = if count == 0 { 0. } else { f64::from(follow) / f64::from(count) };
    let pct = |n: f64| (n * 100.).round() as u32;
    let facts = format!(
        "its longest story holds {}% of the text, runs over {} of {pages} pages, and {}% of its frames follow the margins",
        pct(share),
        on.len(),
        pct(following)
    );
    if share >= 0.6 && on.len() as f64 / pages as f64 >= 0.6 && following >= 0.7 && main.frames.len() >= 2 {
        (Layout::Flow, format!("A flowing book: {facts}."))
    } else {
        (
            Layout::Pages,
            format!(
                "Composed pages: {facts} (a flowing book needs 60%, 60% of the pages and 70%, in a thread of two frames or more)."
            ),
        )
    }
}
impl Document {
    /// Preview the choice of page design or reflow and all selected stories.
    pub fn plan_import(&self, opt: &Options) -> Result<Plan<'_>> {
        self.plan_import_with(opt, &CancellationToken::new())
    }
    /// Preview conversion with cancellation between stories.
    pub fn plan_import_with(&self, opt: &Options, cancel: &CancellationToken) -> Result<Plan<'_>> {
        checkpoint(cancel)?;
        let items = self.item_index();
        let order = items.reading_order();
        let mut reporter = Reporter::default();
        for w in &self.warnings {
            reporter.add(&format!("reader.{}", w.code), Severity::Warning, &w.message, w.part.as_deref());
        }
        let mut selected = Vec::new();
        for e in order.iter() {
            checkpoint(cancel)?;
            if include(e, opt, &mut reporter) {
                selected.push(Thread::from(e));
            }
        }
        let mut stories = threads::continued(self, selected, &mut reporter, cancel)?;
        let (mut total, mut most, mut main) = (0usize, 0, None);
        let mut aliases = HashMap::new();
        for (i, t) in stories.iter().enumerate() {
            checkpoint(cancel)?;
            let n = plain_len_utf16(&t.paragraphs);
            total = total.saturating_add(n);
            if n > most {
                most = n;
                main = Some(i);
            }
            for &id in &t.sources {
                aliases.insert(id, i);
            }
        }
        let (layout, reason) = decide(opt.layout, self, main.map(|i| &stories[i]), most as f64 / total.max(1) as f64);
        let mut nested = HashMap::new();
        if layout == Layout::Flow {
            for t in stories.iter().filter(|t| t.flags.text_path) {
                let text = flat(&t.story.plain_text());
                reporter.add(
                    "textOnPath",
                    Severity::Loss,
                    "Text set on a path is set as straight text",
                    Some(prefix(&text, 60)),
                );
            }
            threads::rejoin(&order, &mut stories, &mut nested, &mut reporter, cancel)?;
        }
        Ok(Plan {
            doc: self,
            options: opt.clone(),
            items,
            order,
            stories,
            main,
            aliases,
            nested,
            reporter,
            layout,
            reason,
        })
    }
}
