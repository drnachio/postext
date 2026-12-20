//! Separate retained Rust requests from allocator and OS residency.
//! No printing or input buffering occurs between the two heap readings.
#[cfg(feature = "publication")]
#[path = "support/live.rs"]
mod live;
#[cfg(feature = "publication")]
mod driver {
    use super::live;
    use postext_engine::publication::idml::Document;
    use std::io::{self, Write};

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
        let base = live::current();
        for i in 1..=n {
            live::reset();
            let next = std::hint::black_box(Document::read(&bytes)?);
            let peak = live::peak();
            drop(prev.take());
            let live = live::current();
            if retain && i < n {
                prev = Some(next)
            } else {
                drop(next)
            }
            let remaining = live::current();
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
