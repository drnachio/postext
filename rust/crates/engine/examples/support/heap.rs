//! Requested bytes, peak live bytes and calls since the start of a benchmark.
#[path = "meter.rs"]
mod meter;
use meter::{Measured, Meter};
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
