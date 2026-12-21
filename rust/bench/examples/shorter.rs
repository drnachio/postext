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
