//! Formulas read aloud: a JSON list of `[tex, display]` in, and out, for each
//! language, the words of every one, with the time that they take.
use postext_engine::math::{Formula, SpeechStyle};
use std::{error::Error, fs, path::Path, time::Instant};

const LANGUAGES: [&str; 13] = ["en", "es", "ca", "fr", "de", "it", "da", "nb", "nn", "sv", "af", "hi", "ko"];

fn main() -> Result<(), Box<dyn Error>> {
    let [from, to] = [1, 2].map(|at| std::env::args().nth(at).ok_or("usage: speech_probe FORMULAS.json FOLDER"));
    let (from, to) = (from?, to?);
    let list: Vec<(String, bool)> = serde_json::from_str(&fs::read_to_string(from)?)?;
    let formulas: Vec<_> = list.iter().map(|(tex, display)| Formula::parse(tex, *display).ok()).collect();
    let mathml: Vec<_> = formulas.iter().map(|f| f.as_ref().map(Formula::mathml)).collect();
    fs::write(Path::new(&to).join("mathml.json"), serde_json::to_string(&mathml)?)?;
    let styles = LANGUAGES.map(|l| (l, "mathspeak", SpeechStyle::MathSpeak));
    for (language, name, style) in styles.into_iter().chain([("en", "clearspeak", SpeechStyle::ClearSpeak)]) {
        let start = Instant::now();
        Formula::parse("x", false)?.spoken(language, style).ok_or("no words")?;
        let first = start.elapsed();
        let mut slowest = (0, 0);
        let start = Instant::now();
        let mut words = vec![];
        for (at, formula) in formulas.iter().enumerate() {
            let start = Instant::now();
            words.push(formula.as_ref().and_then(|f| f.spoken(language, style)));
            slowest = slowest.max((start.elapsed().as_micros(), at));
        }
        let each = start.elapsed() / list.len().max(1) as u32;
        println!("{language} {name}: first {first:?}, then {each:?} each, at most {} us", slowest.0);
        fs::write(Path::new(&to).join(format!("{language}-{name}.json")), serde_json::to_string(&words)?)?;
    }
    Ok(())
}
