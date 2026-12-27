//! Time of each step of a whole composition and of its PDF, for one book in
//! one new process. `migration/stage-costs.py` runs it many times, reads the
//! largest resident memory and writes the percentiles.
//!
//!     stage_cost BOOK [LANGUAGE] [options]
//!     stage_cost mixed:PAGES [options]
//!
//! BOOK is a folder with a `preset.json`, or a `.postext` archive. `mixed:500`
//! is a generated book of about 500 pages with contents, titles, notes, lists,
//! quotations, code, formulas, boxes, tables and drawings.
//!
//! `--warm N` composes and publishes N more times in the same session (3).
//! `--threads N` sets the number of threads, so that with 1 the times are also
//! those of the processor. `--heap` counts the memory asked for, which makes
//! every time longer: such a run has no times worth keeping.
//! `--check` also requires the same pages from a new session.
//!
//! The steps are those of `migration/COMPOSITION.md`, from the progress that
//! the engine reports: `read` parses the chapters, `number` counts titles,
//! figures and citations, `measure` divides paragraphs into lines, `place`
//! gives them their place in the pages, `build` makes the pages and reads the
//! folios back, and `finish` collects the findings after the last page of the
//! last pass. A trial in `place` can measure a paragraph again, and that time
//! is counted there. Shaping is not apart from the rest of `measure`.
#[cfg(feature = "pdf")]
#[path = "support/meter.rs"]
mod meter;
#[cfg(feature = "pdf")]
#[path = "support/mixed_book.rs"]
mod mixed_book;

#[cfg(feature = "pdf")]
mod heap {
    use super::meter::{Measured, Meter};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

    static ON: AtomicBool = AtomicBool::new(false);
    static LIVE: AtomicU64 = AtomicU64::new(0);
    static PEAK: AtomicU64 = AtomicU64::new(0);
    static REQUESTS: AtomicU64 = AtomicU64::new(0);
    static BYTES: AtomicU64 = AtomicU64::new(0);
    struct Count;
    #[global_allocator]
    static HEAP: Measured<Count> = Measured(Count);
    impl Meter for Count {
        fn allocated(before: usize, after: usize) {
            if !ON.load(Relaxed) {
                return;
            }
            if after != 0 {
                REQUESTS.fetch_add(1, Relaxed);
                BYTES.fetch_add(after as u64, Relaxed);
            }
            let change = (after as u64).wrapping_sub(before as u64);
            let now = LIVE.fetch_add(change, Relaxed).wrapping_add(change);
            // What was asked for before the count began can be given back.
            if now < u64::MAX / 2 {
                PEAK.fetch_max(now, Relaxed);
            }
        }
    }
    pub fn start() {
        ON.store(true, Relaxed);
    }
    /// The requests and their bytes so far, and the most that was held since
    /// the last call.
    pub fn read() -> [u64; 3] {
        let live = LIVE.load(Relaxed);
        [REQUESTS.load(Relaxed), BYTES.load(Relaxed), PEAK.swap(live, Relaxed)]
    }
}

#[cfg(feature = "pdf")]
mod steps {
    use postext_engine::{Progress, Stage};
    use serde_json::{Value, json};
    use std::time::Instant;

    const NAMES: [&str; 6] = ["read", "number", "measure", "place", "build", "finish"];

    /// Give the time between two reports to the step at work.
    pub struct Steps {
        start: Instant,
        last: Instant,
        now: usize,
        times: [f64; 6],
        /// From the last page on, which is `finish` if no other pass follows.
        tail: Option<f64>,
        pub first: Option<f64>,
        pass: usize,
    }
    impl Steps {
        pub fn new() -> Self {
            let now = Instant::now();
            Self { start: now, last: now, now: 0, times: [0.; 6], tail: None, first: None, pass: 0 }
        }
        pub fn see(&mut self, p: Progress<'_>) {
            let now = Instant::now();
            let ms = (now - self.last).as_secs_f64() * 1e3;
            self.last = now;
            self.times[self.now] += ms;
            if let Some(tail) = &mut self.tail {
                *tail += ms;
            }
            self.pass = self.pass.max(p.pass);
            match p.stage {
                Stage::Parse => self.now = usize::from(p.total == Some(p.completed)),
                Stage::Measure if self.now != 3 => self.now = 2,
                Stage::Paginate => self.now = if p.total == Some(p.completed) { 4 } else { 3 },
                Stage::Page => {
                    self.first.get_or_insert_with(|| (now - self.start).as_secs_f64() * 1e3);
                    if self.now == 4 {
                        self.tail = Some(0.);
                    }
                }
                Stage::References => {
                    self.now = 2;
                    self.tail = None;
                }
                Stage::Complete => {
                    let tail = self.tail.take().unwrap_or_default();
                    self.times[4] -= tail;
                    self.times[5] += tail;
                }
                _ => {}
            }
        }
        pub fn report(&self) -> Value {
            let mut all = json!({"total": (self.last - self.start).as_secs_f64() * 1e3,
                "firstPage": self.first, "passes": self.pass});
            for (name, ms) in NAMES.iter().zip(self.times) {
                all[*name] = ms.into();
            }
            all
        }
    }
}

#[cfg(feature = "pdf")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{
        CancellationToken, Engine, ExportOptions, FontDescriptor, Format, OpenOptions, set_worker_limit,
    };
    use serde_json::json;
    use std::time::Instant;

    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let mut flag = |name: &str| args.iter().position(|a| a == name).map(|i| args.remove(i)).is_some();
    let (counted, checked) = (flag("--heap"), flag("--check"));
    let mut number = |name: &str| -> Option<usize> {
        let at = args.iter().position(|a| a == name)?;
        let value = args.get(at + 1)?.parse().ok()?;
        args.drain(at..at + 2);
        Some(value)
    };
    let warm = number("--warm").unwrap_or(3);
    set_worker_limit(number("--threads").unwrap_or(0));
    let book = args.first().ok_or("name a book, or mixed:PAGES")?.clone();
    let options = OpenOptions { locale: args.get(1).cloned(), ..Default::default() };

    // The generated project is not part of what is measured.
    let generated = book.strip_prefix("mixed:").map(|n| n.parse().map(mixed_book::project)).transpose()?;
    let faces = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/");
    let mut files = vec![];
    for (family, file) in [("EB Garamond", "EBGaramond"), ("Open Sans", "OpenSans")] {
        for (weight, italic, name) in
            [(400, false, "400"), (400, true, "400i"), (600, false, "600"), (700, false, "700"), (700, true, "700i")]
        {
            if let Ok(bytes) = std::fs::read(format!("{faces}{file}-{name}.ttf")) {
                files.push((FontDescriptor::new(family).style(weight, italic), bytes));
            }
        }
    }
    let mut heap = serde_json::Map::new();
    let mut before = [0; 3];
    if counted {
        heap::start();
    }
    let mut held = |name: &str| {
        let now = heap::read();
        if counted {
            heap.insert(
                name.into(),
                json!({"requests": now[0] - before[0], "bytes": now[1] - before[1], "peak": now[2]}),
            );
        }
        before = now;
    };

    let clock = Instant::now();
    let lap = |from: Instant| from.elapsed().as_secs_f64() * 1e3;
    let mut engine = Engine::new();
    for (face, bytes) in files {
        engine.register_font(face, bytes)?;
    }
    let fonts = lap(clock);
    let start = Instant::now();
    let doc = match generated {
        Some(files) => options.from_provider(std::sync::Arc::new(files))?,
        None if std::path::Path::new(&book).is_dir() => options.from_directory(&book)?,
        None => options.open(std::fs::read(&book)?.into())?,
    };
    let open = lap(start);
    let start = Instant::now();
    let mut session = engine.session(doc)?;
    let ready = lap(start);
    held("open");

    let cancel = CancellationToken::new();
    let mut compositions = vec![];
    let mut view = None;
    for round in 0..=warm {
        let mut steps = steps::Steps::new();
        let next = session.compose_with(&cancel, |p| steps.see(p))?;
        held(if round == 0 { "cold" } else { "warm" });
        if let Some(old) = view.replace(next.clone())
            && !old.pages().eq(next.pages())
        {
            return Err("the second composition has other pages".into());
        }
        compositions.push(steps.report());
    }
    let view = view.expect("one composition");
    if checked && !engine.compose(view.document())?.pages().eq(view.pages()) {
        return Err("a new session has other pages".into());
    }
    let settings = ExportOptions::default();
    let mut exports = vec![];
    let mut size = 0;
    for round in 0..=warm {
        let start = Instant::now();
        let file = view.export_with(Format::Pdf, &settings, &cancel, |_| {})?;
        exports.push(lap(start));
        size = file.bytes.len();
        drop(file);
        held(if round == 0 { "pdf" } else { "pdfAgain" });
    }
    let stats = view.statistics();
    println!(
        "{}",
        json!({"book": book, "pages": view.page_count(), "chapters": view.document().chapter_count(),
            "blocks": stats.parsed_blocks, "converged": stats.converged, "findings": view.diagnostics().len(),
            "pdfBytes": size, "fonts": fonts, "open": open, "session": ready, "cold": compositions[0],
            "warm": &compositions[1..], "pdf": exports, "heap": heap})
    );
    Ok(())
}
#[cfg(not(feature = "pdf"))]
fn main() {
    eprintln!("enable pdf");
}
