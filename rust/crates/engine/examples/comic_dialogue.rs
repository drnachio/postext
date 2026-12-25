//! Word, dialogue and contour tests use the same engine in both targets.
#[path = "support/balloons.rs"]
mod balloons;
#[path = "support/catalogue.rs"]
mod catalogue;
#[path = "support/comic_drawing.rs"]
mod comic_drawing;
#[path = "support/comic_strip.rs"]
mod comic_strip;
#[path = "support/float_growth.rs"]
mod float_growth;
#[path = "support/illustrated.rs"]
mod illustrated;
#[path = "support/illustrated_input.rs"]
mod illustrated_input;
#[path = "support/letters.rs"]
mod letters;
#[path = "support/mixed.rs"]
mod mixed;
#[path = "support/placed.rs"]
mod placed;
#[path = "support/sheet_view.rs"]
mod sheet_view;
#[path = "support/utterance.rs"]
mod utterance;
use balloons::{point, rect};
use placement::{num as number, read_rect as input_rect};
#[path = "support/dialogue.rs"]
mod dialogue;
#[path = "support/display.rs"]
mod display;
#[path = "support/panels.rs"]
mod panels;
#[path = "support/placement.rs"]
mod placement;
#[path = "support/ranking.rs"]
mod ranking;
#[path = "support/scoring.rs"]
mod scoring;
#[path = "support/setting.rs"]
mod setting;
#[cfg(target_arch = "wasm32")]
#[path = "support/comic_wasm.rs"]
mod wasm;

fn project(
    row: &serde_json::Value,
    timer: &mut impl dialogue::Timer,
    solve: bool,
) -> postext_engine::Result<serde_json::Value> {
    if row.get("settings").is_some() {
        catalogue::project(row, timer)
    } else if solve || row.get("crossed").is_some() {
        scoring::solve(row, timer)
    } else if row.get("winners").is_some() {
        scoring::scores(row, timer)
    } else if row.get("panel").is_some() {
        placement::project(row, timer)
    } else if row.get("widths").is_some() {
        ranking::project(row, timer)
    } else if row.get("fontSizePx").is_some() || row.get("ink").is_some() {
        balloons::project(row, timer)
    } else {
        dialogue::project(row, timer)
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
#[path = "support/timings.rs"]
mod timings;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    native::run()
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::timings::Recorder;
    use postext_engine::language::CjkWords;
    use serde_json::{Value, json};
    use std::io::{self, BufRead};

    struct Repeat<'a> {
        rec: &'a mut Recorder,
        count: usize,
    }
    impl super::dialogue::Timer for Repeat<'_> {
        fn transition<T: PartialEq + std::fmt::Debug>(
            &mut self,
            key: &'static str,
            mut run: impl FnMut(bool) -> postext_engine::Result<T>,
        ) -> postext_engine::Result<T> {
            run(false)?;
            let expected = run(true)?;
            for _ in 1..5 {
                run(false)?;
                assert_eq!(run(true)?, expected);
            }
            for _ in 0..self.count {
                run(false)?;
                assert_eq!(self.rec.time(key, || run(true))?, expected);
            }
            Ok(expected)
        }
        fn sample<T: PartialEq + std::fmt::Debug>(
            &mut self,
            key: &'static str,
            mut f: impl FnMut() -> postext_engine::Result<T>,
        ) -> postext_engine::Result<T> {
            let value = f()?;
            for _ in 1..5 {
                assert_eq!(f()?, value);
            }
            for _ in 0..self.count {
                assert_eq!(self.rec.time(key, &mut f)?, value);
            }
            Ok(value)
        }
    }

    fn segments(s: &str, rec: &mut Recorder, count: usize) -> Value {
        let mut words = CjkWords::default();
        let first = rec.time("fresh", || words.segment(s)).to_vec();
        for _ in 1..5 {
            assert_eq!(words.segment(s), first);
        }
        for _ in 0..count {
            let w = rec.time("warm", || words.segment(s));
            assert_eq!(w, first);
            let mut new = CjkWords::default();
            assert_eq!(rec.time("new", || new.segment(s)), first);
        }
        first.iter().map(|w| json!([w.end.utf16, w.word])).collect()
    }

    pub(super) fn run() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let count = if std::env::args_os().any(|a| a == "--smoke") { 1 } else { 101 };
        let solve = std::env::args_os().any(|a| a == "--solve");
        let segment = std::env::args_os().any(|a| a == "--segments");
        let alternatives = std::env::args_os().any(|a| a == "--alternatives");
        let named = std::env::args_os().any(|a| a == "--named");
        let books = named || std::env::args_os().any(|a| a == "--illustrated");
        let panels = alternatives || std::env::args_os().any(|a| a == "--lettered" || a == "--panel-paint");
        let mut args = std::env::args_os();
        let mut replay = if args.any(|arg| {
            matches!(
                arg.to_str(),
                Some(
                    "--illustrated"
                        | "--named"
                        | "--widths"
                        | "--typeset"
                        | "--glyphs"
                        | "--lettered"
                        | "--alternatives"
                        | "--panel-paint"
                )
            )
        }) {
            let mut replay = super::setting::Replay::load(
                std::path::Path::new(&args.next().expect("font root")),
                panels,
                books,
                named,
            )?;
            replay.drawing = std::env::args_os().any(|a| a == "--drawing");
            replay.alternatives = alternatives;
            replay.typeset = std::env::args_os().any(|a| a == "--typeset");
            replay.glyphs = std::env::args_os().any(|a| a == "--glyphs" || a == "--panel-paint");
            Some(replay)
        } else {
            None
        };
        for line in io::stdin().lock().lines() {
            let v: Value = serde_json::from_str(&line?)?;
            let mut rec = Recorder::default();
            let control = if let Some(replay) = replay.as_mut() {
                replay.project(&v, &mut Repeat { rec: &mut rec, count })?
            } else if segment {
                segments(v["text"].as_str().unwrap(), &mut rec, count)
            } else {
                super::project(&v, &mut Repeat { rec: &mut rec, count }, solve)?
            };
            let first = if segment { rec.samples.remove("fresh").map(|v| v[0]) } else { None };
            let first_requests = if segment { rec.requests.remove("fresh").map(|v| v[0]) } else { None };
            let first_bytes = if segment { rec.bytes.remove("fresh").map(|v| v[0]) } else { None };
            println!(
                "{}",
                json!({"key":v["key"],"control":control,"ms":rec.samples,"requests":rec.requests,"bytes":rec.bytes,
            "first":first,"firstRequests":first_requests,"firstBytes":first_bytes})
            );
        }
        Ok(())
    }
}
