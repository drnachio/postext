//! Walk a long book with a window, as a reader on the screen does: jump to a
//! place, scroll from there, and write a word on the page in view. It
//! measures the lists of drawing commands of the region, the tiles that the
//! CPU renderer draws from them, what its cache keeps, the areas an edit
//! damages and the memory of the process.
//!
//! ```sh
//! cargo run --release --features raster --example viewport -- 5000 101
//! ```
//! Arguments: pages, samples and points per inch of the screen (96). The
//! window has the width of a page and six tenths of its height, and the
//! pages follow each other with a gap, so that it can show two.
#[cfg(feature = "raster")]
#[path = "support/meter.rs"]
mod meter;
#[cfg(feature = "raster")]
#[allow(dead_code)]
mod support;

#[cfg(not(feature = "raster"))]
fn main() {
    eprintln!("enable the raster feature")
}
#[cfg(feature = "raster")]
fn main() -> postext_engine::Result<()> {
    let number = |n: usize, other: usize| std::env::args().nth(n).map_or(other, |s| s.parse().expect("a number"));
    walk::run(number(1, 5000), number(2, 101), number(3, 96) as f64)
}

#[cfg(feature = "raster")]
mod walk {
    use super::{
        meter::{Measured, Meter},
        support,
    };
    use postext_engine::{
        CONFIG_VERSION, CancellationToken, Chapter, Command, Edit, Engine, ExportOptions, OpenOptions, Rect, Result,
        Snapshot, publication::Rasterizer,
    };
    use serde_json::{Value, json};
    use std::{
        collections::BTreeMap,
        fmt::Write,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering::Relaxed},
        },
        time::Instant,
    };

    #[global_allocator]
    static HEAP: Measured<Live> = Measured(Live);
    static LIVE: AtomicUsize = AtomicUsize::new(0);
    struct Live;
    impl Meter for Live {
        fn allocated(old: usize, new: usize) {
            LIVE.fetch_add(new, Relaxed);
            LIVE.fetch_sub(old, Relaxed);
        }
    }
    fn mib(bytes: usize) -> f64 {
        (bytes as f64 / 1048576. * 10.).round() / 10.
    }
    /// Live bytes of the heap and the resident memory of the process, from
    /// `ps` where there is one.
    fn memory() -> Value {
        let id = std::process::id().to_string();
        let ps = std::process::Command::new("/bin/ps").args(["-o", "rss=", "-p", &id]).output().ok();
        let kib = ps.and_then(|p| String::from_utf8(p.stdout).ok()?.trim().parse::<usize>().ok());
        json!({"heap":mib(LIVE.load(Relaxed)),"resident":kib.map(|k| mib(k * 1024))})
    }

    const SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><path d="M5 80 Q100 0 195 80" fill="none" stroke="#404040" stroke-width="8"/><path d="M0 94 H200" stroke="#146078" stroke-width="8"/></svg>"##;
    /// Pages in the chapters, so that an edit has others to keep.
    const CHAPTER: usize = 50;

    fn book(pages: usize) -> Result<postext_engine::Document> {
        let words = "the river carries fine sand along the bank where the older houses stand and the road turns north ";
        let mut chapters = vec![];
        for first in (0..pages).step_by(CHAPTER) {
            let mut s = String::new();
            for i in first..(first + CHAPTER).min(pages) {
                if i > first {
                    s.push_str(":::pagebreak\n\n");
                }
                let _ = write!(s, "## Station {i}\n\n");
                for p in 0..5 {
                    let _ = write!(
                        s,
                        "Place {i} {p} marks *{}* {}.\n\n",
                        ["sand", "water"][p % 2],
                        words.repeat(1 + (i + p) % 4).trim_end()
                    );
                }
                match i % 3 {
                    0 => s.push_str("![An arch over a river](map.svg)\n\n"),
                    1 => {
                        let _ = write!(
                            s,
                            "| Stop | Minute |\n| --- | ---: |\n| River | {} |\n| Park | {} |\n\n",
                            i % 60,
                            (i + 7) % 60
                        );
                    }
                    _ => s.push_str("- first point about the **bridge**\n- second point\n\n"),
                }
            }
            chapters.push(s);
        }
        let name = |n: usize| format!("{n}.md");
        let list: Vec<_> = (0..chapters.len()).map(|n| json!({"file":name(n),"title":name(n)})).collect();
        let manifest = json!({"version":2,"id":"river","name":"Near the river","locale":"en","configVersion":CONFIG_VERSION,
            "config":{"layout":{"layoutType":"single"}},"chapters":list,
            "resources":[{"id":"map","kind":"svg","file":"map.svg","typeId":"figure","width":200,"height":100}]});
        let files = BTreeMap::from([("map.svg".into(), Arc::<[u8]>::from(SVG))]);
        let chapters = chapters.into_iter().enumerate().map(|(n, s)| Chapter::new(name(n), name(n), s)).collect();
        OpenOptions::default().from_parts(manifest, chapters, files)
    }

    /// Measures in the order in which they are printed.
    #[derive(Default)]
    struct Samples(Vec<(&'static str, Vec<f64>)>);
    impl Samples {
        fn add(&mut self, name: &'static str, value: f64) {
            match self.0.iter_mut().find(|s| s.0 == name) {
                Some(s) => s.1.push(value),
                None => self.0.push((name, vec![value])),
            }
        }
        fn time<T>(&mut self, name: &'static str, run: impl FnOnce() -> T) -> T {
            let now = Instant::now();
            let value = run();
            self.add(name, now.elapsed().as_secs_f64() * 1e3);
            value
        }
        fn print(self) {
            for (name, mut list) in self.0 {
                list.sort_unstable_by(f64::total_cmp);
                let q = |p: usize| (list[((list.len() - 1) * p).div_ceil(100)] * 1e4).round() / 1e4;
                println!("{}", json!({"measure":name,"n":list.len(),"p50":q(50),"p95":q(95),"p99":q(99),"max":q(100)}));
            }
        }
    }

    /// The pages in a window of a column of pages, and the part of each one.
    fn regions(view: &Snapshot, page: usize, top: f64, height: f64) -> Vec<(usize, Rect)> {
        const GAP: f64 = 40.;
        let (mut from, mut out) = (-top, vec![]);
        for p in view.pages().skip(page) {
            if from >= height {
                break;
            }
            let shown = Rect::new(0., -from, p.bounds.width, height);
            if let Some(part) = p.bounds.intersection(shown).filter(|r| r.width > 0. && r.height > 0.) {
                out.push((p.index, part));
            }
            from += p.bounds.height + GAP;
        }
        out
    }

    /// Lines, pictures and figures of a list, without its groups.
    fn drawn(commands: &[Command<'_>]) -> usize {
        commands.iter().filter(|c| !matches!(c, Command::Push(_) | Command::Pop)).count()
    }

    pub fn run(pages: usize, samples: usize, dpi: f64) -> Result<()> {
        println!("{}", json!({"stage":"start","MiB":memory()}));
        let engine = Engine::with_fonts(support::fonts()?);
        let mut session = engine.session(book(pages)?)?;
        let now = Instant::now();
        let mut view = session.compose()?;
        let compose = now.elapsed().as_secs_f64() * 1e3;
        let count = view.page_count();
        println!("{}", json!({"stage":"composed","pages":count,"ms":compose,"MiB":memory()}));
        let height = view.page(0).unwrap().bounds.height * 0.6;
        let cancel = CancellationToken::new();
        let options =
            |page: usize, region: Rect| ExportOptions { page, region: Some(region), dpi, ..Default::default() };
        let mut s = Samples::default();

        // Jump over the whole book and scroll from each place, a fifth of
        // the window at a time. One renderer goes along.
        let mut renderer = Rasterizer::new(&view);
        let (mut visits, mut kept) = (0, 0);
        for i in 0..samples {
            let start = i * (count - 2) / (samples - 1).max(1);
            for step in 0..5 {
                let top = height * (0.3 + 0.2 * step as f64);
                let parts = regions(&view, start, top, height);
                let (list, draw) = if step == 0 {
                    ("list, jump (ms)", "draw, jump (ms)")
                } else {
                    ("list, scroll (ms)", "draw, scroll (ms)")
                };
                let now = Instant::now();
                let lists = parts.iter().map(|&(p, r)| view.display_region(p, r)).collect::<Result<Vec<_>>>()?;
                s.add(list, now.elapsed().as_secs_f64() * 1e3);
                s.add("commands in the window", lists.iter().map(|l| drawn(&l.commands)).sum::<usize>() as f64);
                if step == 0 {
                    let whole = parts.iter().map(|&(p, _)| view.display_list(p)).collect::<Result<Vec<_>>>()?;
                    s.add("commands of its pages", whole.iter().map(|l| drawn(&l.commands)).sum::<usize>() as f64);
                }
                visits += parts.len();
                // The renderer draws the part of the window that a scroll
                // uncovers. The rest is on the screen.
                let fresh = if step == 0 { parts } else { regions(&view, start, top + height * 0.8, height * 0.2) };
                let before = renderer.cache_bytes();
                let now = Instant::now();
                for &(p, r) in &fresh {
                    std::hint::black_box(renderer.render(&options(p, r), &cancel)?);
                }
                s.add(draw, now.elapsed().as_secs_f64() * 1e3);
                kept += usize::from(renderer.cache_bytes() == before);
            }
        }
        println!(
            "{}",
            json!({"stage":"walked","windows":samples * 5,"regions":visits,"drawnFromTheCache":kept,
                "cacheKiB":renderer.cache_bytes() / 1024,"MiB":memory()})
        );
        // The same window without what the renderer keeps.
        for i in 0..samples {
            let parts = regions(&view, i * (count - 2) / (samples - 1).max(1), height * 0.3, height);
            let mut draw = |name, renderer: &mut Rasterizer<'_>| -> Result<Vec<_>> {
                s.time(name, || parts.iter().map(|&(p, r)| renderer.render(&options(p, r), &cancel)).collect())
            };
            let cold = draw("draw, empty cache (ms)", &mut Rasterizer::new(&view))?;
            let warm = draw("draw, warm cache (ms)", &mut renderer)?;
            assert!(cold == warm, "the cache changes the time and nothing else");
        }
        drop(renderer);

        // A word on the page in view. Only its damage is drawn again.
        for i in 0..samples {
            let page = i * (count - 2) / (samples - 1).max(1);
            let chapter = page / CHAPTER;
            let text = view.document().chapter(chapter).unwrap().source.text().into_owned();
            let name = format!("Place {page} 1 marks");
            let at = text.find(&name).expect("the page of a station") + name.len() - 5;
            let update = s.time("edit (ms)", || session.edit(Edit::new(&view, chapter, at..at + 5, "holds")))?;
            s.add(
                "pages damaged",
                update.damage.iter().map(|d| d.page).collect::<std::collections::BTreeSet<_>>().len() as f64,
            );
            let area: f64 = update.damage.iter().map(|d| d.bounds.width * d.bounds.height).sum();
            let sheet = view.page(page).unwrap().bounds;
            s.add("damage, % of a page", area / (sheet.width * sheet.height) * 100.);
            view = update.snapshot;
            // A renderer belongs to one revision, so this one starts empty.
            // It paints whole tiles of 512 pixels, however small the area.
            let mut renderer = Rasterizer::new(&view);
            let now = Instant::now();
            for d in &update.damage {
                std::hint::black_box(renderer.render(&options(d.page, d.bounds), &cancel)?);
            }
            s.add("draw, damage (ms)", now.elapsed().as_secs_f64() * 1e3);
        }
        println!("{}", json!({"stage":"edited","MiB":memory()}));
        s.print();
        Ok(())
    }
}
