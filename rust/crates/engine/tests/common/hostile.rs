//! Damaged copies of valid files, taken from a seed, for the readers of files
//! that come from outside. A reader may refuse them. It may not panic, go on
//! without an end or ask for memory out of proportion to the file.
//!
//! `POSTEXT_HOSTILE_SECONDS` is the time for each reader, and
//! `POSTEXT_HOSTILE_SEED` starts from other copies. Each input is in the folder
//! for temporary files of the target while it is read, so one that fails is
//! left there, even when it ends the process.
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering::Relaxed},
        mpsc,
    },
    time::{Duration, Instant},
};

#[path = "../../examples/support/meter.rs"]
mod meter;
use meter::{Measured, Meter};

#[global_allocator]
static HEAP: Measured<Live> = Measured(Live);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
struct Live;
impl Meter for Live {
    fn allocated(old: usize, new: usize) {
        LIVE.fetch_sub(old, Relaxed);
        let now = LIVE.fetch_add(new, Relaxed) + new;
        // Another thread can free what was counted before. The peak of the
        // one reader at work is what counts here.
        if now < usize::MAX / 2 {
            PEAK.fetch_max(now, Relaxed);
        }
    }
}

/// No single input takes this long, even in a build without optimizations
/// on a busy machine.
const STUCK: Duration = Duration::from_secs(60);

pub struct Random(u64);
impl Random {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n.max(1)
    }
    pub fn pick<'a, T: ?Sized>(&mut self, list: &[&'a T]) -> &'a T {
        list[self.below(list.len())]
    }
}

/// The numbers that make one input.
pub fn random(seed: u64) -> Random {
    Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5eed)
}

/// Numbers at the edges of the types that a header may hold.
const EDGES: &[u32] = &[0, 1, 0x7f, 0x80, 0xff, 0x100, 0x7fff, 0x8000, 0xffff, 0x7fff_ffff, 0x8000_0000, 0xffff_ffff];

/// One to four changes of `data`: bits, bytes, numbers, and stretches cut,
/// repeated or taken from another place. `words` are the signs of a format.
pub fn damage(random: &mut Random, data: &mut Vec<u8>, words: &[&str]) {
    for _ in 0..=random.below(4) {
        if data.is_empty() {
            data.extend(words.first().map_or("0", |w| w).bytes());
        }
        let at = random.below(data.len());
        let end = (at + 1 + random.below(64)).min(data.len());
        match random.below(if words.is_empty() { 7 } else { 10 }) {
            0 => data[at] ^= 1 << random.below(8),
            1 => data[at] = random.below(256) as u8,
            2 => {
                let bytes = EDGES[random.below(EDGES.len())].to_le_bytes();
                let width = [1, 2, 4][random.below(3)].min(data.len() - at);
                data[at..at + width].copy_from_slice(&bytes[..width]);
            }
            3 => drop(data.drain(at..end)),
            4 => {
                let part = data[at..end].repeat(1 + random.below(20));
                data.splice(at..at, part);
            }
            5 => {
                let part = data[at..end].to_vec();
                let to = random.below(data.len());
                data.splice(to..to, part);
            }
            6 => data.truncate(at),
            _ => {
                let word = random.pick(words);
                let part = word.repeat(if random.below(12) == 0 { 40 + random.below(400) } else { 1 });
                let cut = if random.below(2) == 0 { at } else { end };
                data.splice(at..cut, part.bytes());
            }
        }
    }
}

/// Read `count` damaged inputs, or as many as fit in the time.
/// `peak` is the memory, in MiB, that one of them may take.
pub fn endure(
    name: &'static str,
    count: usize,
    peak: usize,
    make: impl Fn(&mut Random) -> Vec<u8> + Send + 'static,
    read: impl Fn(&[u8]) + Send + 'static,
) {
    static ONE: Mutex<()> = Mutex::new(());
    let _alone = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let number = |key: &str| std::env::var(key).ok().and_then(|s| s.parse::<u64>().ok());
    let time = number("POSTEXT_HOSTILE_SECONDS");
    // A longer time asks for more copies too.
    let count = if time.is_some() { usize::MAX } else { count };
    let time = Duration::from_secs(time.unwrap_or(12));
    let first = number("POSTEXT_HOSTILE_SEED").unwrap_or(0);
    let (send, news) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let start = Instant::now();
        let mut slowest = (Duration::ZERO, 0);
        let mut largest = (0, 0);
        let mut done = 0;
        while done < count && start.elapsed() < time {
            let seed = first + done as u64;
            let input = make(&mut random(seed));
            let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("hostile-{name}-{seed}"));
            // An overflow of the stack is not a panic and leaves no message.
            std::fs::write(&file, &input).unwrap();
            send.send((seed, file.clone())).unwrap();
            let before = LIVE.load(Relaxed);
            PEAK.store(before, Relaxed);
            let now = Instant::now();
            if catch_unwind(AssertUnwindSafe(|| read(&input))).is_err() {
                panic!("{name}: input {seed} stops the reader, see {}", file.display());
            }
            slowest = slowest.max((now.elapsed(), seed));
            let used = PEAK.load(Relaxed).saturating_sub(before);
            largest = largest.max((used, seed));
            if used > peak << 20 {
                panic!(
                    "{name}: input {seed} of {} bytes takes {} MiB, see {}",
                    input.len(),
                    used >> 20,
                    file.display()
                );
            }
            std::fs::remove_file(&file).unwrap();
            done += 1;
        }
        println!(
            "{name}: {done} inputs in {:.1?}, the slowest {:.1?} ({}), the largest {} KiB ({})",
            start.elapsed(),
            slowest.0,
            slowest.1,
            largest.0 >> 10,
            largest.1
        );
        done
    });
    let mut last = (0, std::path::PathBuf::new());
    loop {
        match news.recv_timeout(STUCK) {
            Ok(input) => last = input,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                panic!("{name}: input {} does not end, see {}", last.0, last.1.display());
            }
        }
    }
    match worker.join() {
        Ok(done) => assert!(done >= 20, "{name}: only {done} inputs"),
        Err(why) => std::panic::resume_unwind(why),
    }
}
