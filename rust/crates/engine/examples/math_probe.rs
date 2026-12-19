//! Differential projection of the native formula tree. See migration/math-diff.py.
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{
        math::Formula,
        publication::braille::{ascii, nemeth},
    };
    use serde_json::{Value, json};
    use std::{
        io::{self, BufRead, Write},
        time::Instant,
    };
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let mut v: Value = serde_json::from_str(&line?)?;
        let tex = v["tex"].as_str().unwrap();
        let display = v["display"] == true;
        let start = Instant::now();
        let c = Formula::inspect(tex, display);
        let ml = c.as_ref().map(Formula::mathml);
        let mid = Instant::now();
        let braille = c.as_ref().ok().and_then(|f| nemeth(f).ok());
        let end = Instant::now();
        let strict = c.as_ref().is_ok_and(|f| f.unknown_macros().is_empty());
        v["directNemeth"] = json!(strict && braille.is_some());
        let ms = |b: Instant, a: Instant| (b - a).as_nanos() as f64 / 1e6;
        v["mathMs"] = json!(ms(mid, start));
        v["brailleMs"] = json!(ms(end, mid));
        match ml {
            Ok(xml) => {
                v["mathml"] = xml.into();
                v["unsupported"] = json!(c.as_ref().unwrap().unsupported());
                v["unknownMacros"] = json!(c.as_ref().unwrap().unknown_macros());
                v["labels"] = json!(c.unwrap().labels())
            }
            Err(e) => v["error"] = e.to_string().into(),
        }
        v["ascii"] = json!(braille.as_deref().map(ascii));
        v["braille"] = json!(braille);
        writeln!(out, "{v}")?;
    }
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {}
