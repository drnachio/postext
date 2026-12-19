//! Differential projection for the assessment corpus.
use postext_engine::{
    CancellationToken, Parser, Source, Styles,
    exercises::{AnswerPolicy, Exercises},
};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut parser = Parser::new();
    let mut output = io::BufWriter::new(io::stdout().lock());
    let cancel = CancellationToken::new();
    for line in io::stdin().lock().lines() {
        let data: Value = serde_json::from_str(&line?)?;
        let cfg = &data["config"];
        let lang = data["locale"].as_str().or_else(|| cfg["locale"].as_str()).unwrap_or("en");
        let chapter = parser.read(0, &Source::new(data["markdown"].as_str().unwrap()), cfg)?;
        let styles = Styles::resolve(cfg, lang)?;
        let exercises = Exercises::read(&chapter, &styles, lang, &cancel)?;
        let records = |policy| {
            exercises
                .all()
                .iter()
                .map(|r| {
                    r.interchange(
                        policy,
                        Some(chapter.range(r.start.index).unwrap().start.utf16 - chapter.front.body.utf16),
                    )
                })
                .collect::<Vec<_>>()
        };
        let public = if exercises.digital.interactive && !exercises.all().is_empty() {
            Some(records(exercises.digital.answers))
        } else {
            None
        };
        let points: Vec<_> = exercises.all().iter().map(|r| r.points()).collect();
        serde_json::to_writer(
            &mut output,
            &json!({
                "exercises":records(AnswerPolicy::Include),"points":points,
                "public":public,"digital":exercises.digital.interchange()
            }),
        )?;
        writeln!(&mut output)?;
    }
    Ok(())
}
