//! Time recorded shorter settings with no text shaping or pagination.
//! Every call is checked against the independently recorded JS result.
#[path = "../src/corpus.rs"]
mod corpus;
#[path = "../../crates/engine/examples/support/timings.rs"]
mod timings;
use postext_linebreak::{Breaker, LoosenessMode};
use serde_json::json;

fn main() -> Result<(), String> {
    let path = std::env::args().nth(1).ok_or("Pass a recorded line-break corpus")?;
    let smoke = std::env::args().any(|a| a == "--smoke");
    let single = std::env::args().any(|a| a == "--single");
    let count = if smoke { 2 } else { 101 };
    if std::env::args().any(|a| a == "--shorter") {
        if single {
            return Err("The paired mode compares both strategies".into());
        }
        return books(&path, count);
    }
    for (id, mut call) in corpus::load(&path)?.into_iter().enumerate() {
        let o = &mut call.options;
        o.looseness_mode = if single { LoosenessMode::Single } else { LoosenessMode::TwoPass };
        let mut time = timings::Recorder::default();
        let mut b = Breaker::new();
        let actual = time.time("cold", || b.breakpoints(&call.items, o));
        assert_eq!(actual, call.breaks, "cold replay {id}");
        for _ in 0..5 {
            assert_eq!(b.breakpoints(&call.items, o), call.breaks, "warmup {id}");
        }
        for _ in 0..count {
            let actual = time.time("search", || b.breakpoints(&call.items, o));
            assert_eq!(actual, call.breaks, "recording {id}");
        }
        println!(
            "{}",
            json!({"id":id,"items":call.items.len(),"looseness":o.looseness,"breaks":call.breaks,
            "times":time.samples,"requests":time.requests,"bytes":time.bytes})
        );
    }
    Ok(())
}

/// Alternate complete and bounded sweeps over the same recorded inputs.
/// The books share a warm breaker within each mode. The comparison is
/// cheap and deliberately included in every timed sweep.
fn books(path: &str, count: usize) -> Result<(), String> {
    let calls = corpus::load(path)?.into_iter().filter(|c| c.options.looseness < 0).collect::<Vec<_>>();
    if calls.is_empty() {
        return Err("No shorter settings in the corpus".into());
    }
    let mut time = timings::Recorder::default();
    let mut full = Breaker::new();
    full.set_short_cut(false);
    let mut bounded = Breaker::new();
    let mut calls = calls;
    for c in &mut calls {
        c.options.looseness_mode = LoosenessMode::TwoPass;
    }
    let sweep = |b: &mut Breaker| {
        for (i, c) in calls.iter().enumerate() {
            assert_eq!(b.breakpoints(&c.items, &c.options), c.breaks, "recording {i}");
        }
    };
    for trial in 0..count + 5 {
        if trial == 5 {
            time = timings::Recorder::default();
        }
        if trial % 2 == 0 {
            time.time("full", || sweep(&mut full));
            time.time("bounded", || sweep(&mut bounded));
        } else {
            time.time("bounded", || sweep(&mut bounded));
            time.time("full", || sweep(&mut full));
        }
    }
    println!("{}", json!({"calls":calls.len(),"times":time.samples,"requests":time.requests,"bytes":time.bytes}));
    Ok(())
}
