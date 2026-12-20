//! Separate retained Rust requests from allocator and OS residency.
//! No printing or input buffering occurs between the two heap readings.
#[cfg(feature = "publication")]
#[path = "support/meter.rs"]
mod meter;
#[cfg(feature = "publication")]
mod driver {
    use super::meter::{Measured, Meter};
    use postext_engine::publication::idml::Document;
    use std::{
        io::{self, Write},
        sync::atomic::{AtomicU64, Ordering::Relaxed},
    };

    struct Live;
    static BYTES: AtomicU64 = AtomicU64::new(0);
    static PEAK: AtomicU64 = AtomicU64::new(0);
    #[global_allocator]
    static ALLOC: Measured<Live> = Measured(Live);
    impl Meter for Live {
        fn allocated(before: usize, after: usize) {
            if after >= before {
                let add = (after - before) as u64;
                let now = BYTES.fetch_add(add, Relaxed).wrapping_add(add);
                PEAK.fetch_max(now, Relaxed);
            } else {
                BYTES.fetch_sub((before - after) as u64, Relaxed);
            }
        }
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let mut args = std::env::args_os().skip(1);
        let bytes = std::fs::read(args.next().ok_or("missing input")?)?;
        let n = args.next().ok_or("missing count")?.to_string_lossy().parse::<usize>()?;
        let retain = args.next().is_some_and(|s| s == "--retain");
        let mut input = String::with_capacity(16);
        let mut prev = None;
        let mut output = io::stdout().lock();
        writeln!(output, "ready")?;
        output.flush()?;
        io::stdin().read_line(&mut input)?;
        let base = BYTES.load(Relaxed);
        for i in 1..=n {
            PEAK.store(BYTES.load(Relaxed), Relaxed);
            let next = std::hint::black_box(Document::read(&bytes)?);
            let peak = PEAK.load(Relaxed);
            drop(prev.take());
            let live = BYTES.load(Relaxed);
            if retain && i < n {
                prev = Some(next)
            } else {
                drop(next)
            }
            let remaining = BYTES.load(Relaxed);
            writeln!(output, "{i} {} {} {}", live - base, peak - base, remaining - base)?;
            output.flush()?;
            input.clear();
            io::stdin().read_line(&mut input)?;
        }
        Ok(())
    }
}
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    driver::run()
}
#[cfg(not(feature = "publication"))]
fn main() {}
