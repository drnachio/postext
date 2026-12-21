//! A neutral word has to look for a letter in the paragraph. Long
//! sequences of numbers deliberately put that letter far away.
use crate::timings::Recorder;
use postext_engine::{Composer, Engine, Result, Styles};
use serde_json::json;

pub fn series(engine: &Engine, smoke: bool) -> Result<()> {
    for case in ["prefix", "suffix", "isolated", "words"] {
        let config = json!({"direction":"rtl","bodyText":{
            "fontFamily":"Noto Naskh Arabic","fontSize":{"unit":"px","value":25},
            "firstLineIndent":{"unit":"px","value":0},"textAlign":"left",
            "hyphenation":{"enabled":false},"scriptContext":case!="isolated","optimalLineBreaking":false
        }});
        let style = Styles::resolve(&config, "ar")?.body;
        let mut composer = Composer::new(engine.fonts().clone());
        for count in [128, 512, 2048] {
            let word = if case == "words" { "Book" } else { "4.0" };
            let numbers = std::iter::repeat_n(word, count).collect::<Vec<_>>().join(" ");
            let text = if case == "suffix" { format!("{numbers} CC") } else { format!("CC {numbers}") };
            let reference = composer.plain(&text, &style, 642.)?;
            let runs = reference
                .lines
                .iter()
                .flat_map(|l| l.runs.iter())
                .filter(|r| r.script_context == Some(*b"Latn"))
                .count();
            assert_eq!(runs, if matches!(case, "prefix" | "suffix") { count } else { 0 });
            let mut work = Recorder::default();
            for i in 0..if smoke { 2 } else { 106 } {
                if i == 5 {
                    work = Recorder::default();
                }
                let next = work.time("compose", || composer.plain(&text, &style, 642.))?;
                assert_eq!(reference.lines, next.lines);
            }
            println!(
                "{}",
                json!({"key":case,"words":count,"contexts":runs,"lines":reference.lines.len(),
              "geometry": reference.lines.iter().map(|l|(l.source.start,l.source.end,l.natural)).collect::<Vec<_>>(),
              "times":work.samples["compose"],"requests":work.requests["compose"],"bytes":work.bytes["compose"]})
            );
        }
    }
    Ok(())
}
