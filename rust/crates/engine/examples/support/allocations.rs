//! Count requested bytes, including the new size on realloc. These are
//! cumulative successful requests, not live bytes.
#[path = "meter.rs"]
mod meter;
use meter::{Measured, Meter};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[global_allocator]
static HEAP: Measured<Counting> = Measured(Counting);
static REQUESTS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
struct Counting;
impl Meter for Counting {
    fn allocated(_: usize, new: usize) {
        if new != 0 {
            REQUESTS.fetch_add(1, Relaxed);
            BYTES.fetch_add(new as u64, Relaxed);
        }
    }
}
pub fn totals() -> (u64, u64) {
    (REQUESTS.load(Relaxed), BYTES.load(Relaxed))
}
