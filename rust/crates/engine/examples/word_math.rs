//! Standalone editable Office Math controls. Source only, no Word package.
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use serde_json::{Value, json};
    use std::{
        io::{self, BufRead, Write},
        time::Instant,
    };
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line?)?;
        let tex = input["tex"].as_str().ok_or("missing tex")?;
        let display = input["display"] == true;
        let size = u16::try_from(input["size"].as_u64().unwrap_or(22))?;
        let start = Instant::now();
        let omml = postext_engine::publication::word::tex_to_omml(tex, display, size);
        let ms = start.elapsed().as_secs_f64() * 1000.;
        let error = omml.as_ref().err().map(|e| e.to_string());
        writeln!(out, "{}", json!({"tex":tex,"display":display,"size":size,"omml":omml.ok(),"error":error,"ms":ms}))?;
    }
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {}
