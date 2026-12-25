//! Paragraphs that several workers set at the same time.
//!
//! The walk over the blocks gives each paragraph its style and its width,
//! which takes a hundredth of the time of setting it. A paragraph of the
//! main text whose lines nothing in the walk looks at is left empty and goes
//! to the crew. The lines are put in place when the walk ends.
//!
//! A paragraph with something to report breaks the order of the findings.
//! The walk is then made again in one worker, with the paragraphs that are
//! already set, so the result never depends on the number of workers.
use super::super::{
    Content, Item, ListMarker, Working,
    opening::{self, Rule},
    reuse::{Input, Measured, Poem},
};
use crate::{
    BlockId, CancellationToken, Composer, FontLibrary, Languages, Measures, Paragraph, ParagraphStyle, Result,
    Statistics,
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread::JoinHandle,
};

/// UTF-16 units that a worker takes at once.
const BUNDLE: usize = 4_000;
/// Units under which threads cost more than they give.
const ENOUGH: usize = 24_000;

enum Task {
    Paragraph(BlockId, Input, Option<Arc<Rule>>),
    Poem(BlockId, Poem, Arc<ParagraphStyle>, f64),
}
impl Task {
    fn run(self, worker: &mut Composer, out: &mut Vec<(BlockId, Arc<Measured>)>) -> Result<()> {
        match self {
            Self::Paragraph(id, Input { text, length, style, width }, rule) => {
                let measures = Measures::uniform(&width);
                let p = opening::first(worker, &text, length, &style, &measures, rule.as_deref())?;
                out.push((id, Arc::new(Measured::new(text, length, style, width, p).with_opening(rule))));
            }
            Self::Poem(first, poem, style, width) => {
                let records = Measured::poem(poem, &style, width, worker)?;
                let id = |n| BlockId { index: first.index + n, ..first };
                out.extend(records.into_iter().enumerate().map(|(n, r)| (id(n), r)));
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Queue {
    bundles: VecDeque<Vec<Task>>,
    /// Nothing else will come.
    closed: bool,
    failed: bool,
    done: Vec<(BlockId, Arc<Measured>)>,
}
#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    news: Condvar,
}
impl Shared {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Work until the queue is closed and empty.
    fn work(&self, worker: &mut Composer, cancel: &CancellationToken) {
        let mut out = Vec::new();
        let mut queue = self.lock();
        loop {
            let Some(bundle) = queue.bundles.pop_front() else {
                if queue.closed {
                    break;
                }
                queue = self.news.wait(queue).unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            drop(queue);
            let whole = bundle.into_iter().all(|t| !cancel.is_cancelled() && t.run(worker, &mut out).is_ok());
            queue = self.lock();
            if !whole {
                queue.failed = true;
                queue.bundles.clear();
            }
        }
        queue.done.append(&mut out);
    }
}

/// What a deferred paragraph still lacks.
struct Pending {
    marker: Option<ListMarker>,
    /// Its lines are read as one.
    joined: bool,
}

pub(in crate::layout) struct Crew {
    fonts: FontLibrary,
    languages: Languages,
    cancel: CancellationToken,
    helpers: usize,
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
    bundle: Vec<Task>,
    units: usize,
    total: usize,
    pending: BTreeMap<BlockId, Pending>,
}

impl Crew {
    /// None when there is one worker alone.
    pub fn new(worker: &mut Composer, workers: usize, cancel: &CancellationToken) -> Option<Self> {
        let helpers = workers.checked_sub(1).filter(|n| *n > 0 && !cfg!(target_family = "wasm"))?;
        Some(Self {
            fonts: worker.fonts().clone(),
            languages: worker.languages().clone(),
            cancel: cancel.clone(),
            helpers,
            shared: Arc::default(),
            threads: Vec::new(),
            bundle: Vec::new(),
            units: 0,
            total: 0,
            pending: BTreeMap::new(),
        })
    }

    pub fn paragraph(&mut self, id: BlockId, input: Input, rule: Option<Arc<Rule>>) {
        self.push(input.length, Task::Paragraph(id, input, rule));
    }

    pub fn poem(&mut self, first: BlockId, poem: Poem, style: Arc<ParagraphStyle>, width: f64) {
        for n in 0..poem.stanzas.len() {
            self.wait(BlockId { index: first.index + n, ..first }, None, false);
        }
        self.push(poem.stanzas.iter().map(|s| s.length).sum(), Task::Poem(first, poem, style, width));
    }

    /// Whether the crew sets this paragraph.
    pub fn has(&self, id: BlockId) -> bool {
        self.pending.contains_key(&id)
    }

    /// The paragraph that stands for it until the walk ends.
    pub fn wait(&mut self, id: BlockId, marker: Option<ListMarker>, joined: bool) -> Paragraph {
        self.pending.insert(id, Pending { marker, joined });
        Paragraph {
            opening: None,
            lines: Arc::default(),
            depth: 0.,
            substituted: false,
            emergency: false,
            runt: false,
            tightened: None,
        }
    }

    fn push(&mut self, units: usize, task: Task) {
        self.bundle.push(task);
        self.units += units;
        self.total += units;
        if self.units >= BUNDLE {
            self.send();
        }
        if self.threads.is_empty() && self.total >= ENOUGH {
            for _ in 0..self.helpers {
                let (shared, cancel) = (self.shared.clone(), self.cancel.clone());
                let (fonts, languages) = (self.fonts.clone(), self.languages.clone());
                let work = move || shared.work(&mut Composer::with_languages(fonts, languages), &cancel);
                // Without a thread the walk does the work itself.
                self.threads.extend(std::thread::Builder::new().name("postext-set".into()).spawn(work));
            }
        }
    }

    fn send(&mut self) {
        self.units = 0;
        let bundle = std::mem::take(&mut self.bundle);
        if !bundle.is_empty() {
            self.shared.lock().bundles.push_back(bundle);
            self.shared.news.notify_one();
        }
    }

    /// Help until every paragraph is set and put them in their places. False
    /// when the walk has to be made again.
    pub fn settle(
        mut self,
        list: &mut [Item],
        worker: &mut Composer,
        work: &mut Working<'_>,
        stats: &mut Statistics,
    ) -> Result<bool> {
        self.send();
        self.shared.lock().closed = true;
        self.shared.news.notify_all();
        self.shared.work(worker, &self.cancel);
        let lost = self.threads.drain(..).filter_map(|thread| thread.join().err()).count();
        self.cancel.check()?;
        let (done, failed) = {
            let mut queue = self.shared.lock();
            (std::mem::take(&mut queue.done), queue.failed)
        };
        stats.measured += done.len();
        for (id, record) in done {
            work.measured[id.chapter][id.index] = Some(record);
        }
        if failed || lost > 0 {
            return Ok(false);
        }
        for item in list {
            let Content::Text { paragraph, marker, .. } = &mut item.content else { continue };
            if !paragraph.lines.is_empty() {
                continue;
            }
            let Some(pending) = self.pending.remove(&item.id) else { return Ok(false) };
            let record = work.measured[item.id.chapter][item.id.index].as_ref();
            let Some(record) = record.filter(|r| r.silent()) else { return Ok(false) };
            *paragraph = record.paragraph.clone();
            if pending.joined {
                super::join(paragraph);
            }
            *marker = pending.marker.map(|m| m.place(paragraph));
        }
        Ok(self.pending.is_empty())
    }
}

impl Drop for Crew {
    /// An error or a cancellation in the walk leaves nobody at work.
    fn drop(&mut self) {
        {
            let mut queue = self.shared.lock();
            queue.closed = true;
            queue.bundles.clear();
        }
        self.shared.news.notify_all();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}
