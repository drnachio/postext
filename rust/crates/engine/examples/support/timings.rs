//! Record operation timing and allocation deltas before recording the sample.
#[path = "allocations.rs"]
mod allocations;
use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::Instant;

#[derive(Default)]
pub struct Recorder {
    pub samples: BTreeMap<&'static str, Vec<f64>>,
    pub requests: BTreeMap<&'static str, Vec<u64>>,
    pub bytes: BTreeMap<&'static str, Vec<u64>>,
}
impl Recorder {
    pub fn time<T>(&mut self, name: &'static str, f: impl FnOnce() -> T) -> T {
        let start = allocations::totals();
        let clock = Instant::now();
        let result = black_box(f());
        let ms = clock.elapsed().as_secs_f64() * 1000.0;
        let end = allocations::totals();
        self.samples.entry(name).or_default().push((ms * 1e6).round() / 1e6);
        self.requests.entry(name).or_default().push(end.0 - start.0);
        self.bytes.entry(name).or_default().push(end.1 - start.1);
        result
    }
}
