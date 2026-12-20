//! Measure native IDML production separately from the VDT producer.
//! Accept a frozen writer input. Fail on any unstable result.
#[cfg(feature = "publication")]
#[path = "support/timings.rs"]
mod timings;
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{
        CancellationToken, ExportOptions, Metadata,
        publication::idml::{Layout, LineBreaks, Spreads, TextMode},
    };
    use serde_json::json;
    use std::{
        io::{self, Write},
        path::PathBuf,
    };
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(args.next().ok_or("missing trace")?);
    let dest = PathBuf::from(args.next().ok_or("missing output directory")?);
    let repeats = args.next().ok_or("missing iterations")?.to_string_lossy().parse::<usize>()?;
    let mut options = ExportOptions {
        metadata: Metadata { title: "Postext IDML test".into(), ..Default::default() },
        embed_fonts: false,
        ..Default::default()
    };
    for arg in args {
        match arg.to_str() {
            Some("--frames") => {
                options.idml.text = TextMode::Frames;
                options.idml.spreads = Spreads::Facing;
            }
            Some("--reflow") => options.idml.line_breaks = LineBreaks::Reflow,
            _ => return Err("unknown IDML option".into()),
        }
    }
    let layout: Layout = serde_json::from_slice(&std::fs::read(path)?)?;
    let cancel = CancellationToken::new();
    let mut rec = timings::Recorder::default();
    let mut publish = || rec.time("publish", || layout.export(&options, &cancel, |_| {}));
    let first = publish()?;
    for _ in 1..repeats {
        let next = publish()?;
        if first.bytes != next.bytes || first.diagnostics != next.diagnostics || first.files != next.files {
            return Err("unstable IDML package".into());
        }
    }
    println!("@resident");
    io::stdout().flush()?;
    io::stdin().read_line(&mut String::new())?;
    std::fs::write(dest.join("out.idml"), &first.bytes)?;
    let warnings: Vec<_> = first.diagnostics.iter().map(|w| json!({"code":w.code,"message":w.message})).collect();
    let files: Vec<_> = first.files.iter().map(|f| &f.name).collect();
    println!(
        "{}",
        json!({"backend":"rust","pages":layout.len(),"warnings":warnings,"files":files,
        "samples":rec.samples,"allocationRequests":rec.requests,"allocatedBytes":rec.bytes})
    );
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable publication to run the IDML writer probe")
}
