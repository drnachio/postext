//! Live and high-water requested bytes of the benchmark process.
#[path = "meter.rs"]
mod meter;
use meter::{Measured, Meter};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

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

pub fn current() -> u64 {
    BYTES.load(Relaxed)
}
pub fn peak() -> u64 {
    PEAK.load(Relaxed)
}
pub fn reset() -> u64 {
    let start = current();
    PEAK.store(start, Relaxed);
    start
}
