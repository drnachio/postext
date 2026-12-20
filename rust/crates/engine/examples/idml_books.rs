//! Measure typed import, project adoption, saving and reopening
//! independently. Test protocol, input loading and checks are untimed.
#[cfg(feature = "publication")]
#[path = "support/idml_request.rs"]
mod request;
#[cfg(feature = "publication")]
#[path = "support/timings.rs"]
mod timings;
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{Document, publication::idml::Document as Source};
    use serde_json::{Value, json};
    use std::{
        fs,
        io::{self, Write},
        path::PathBuf,
    };
    let mut args = std::env::args_os().skip(1);
    let req: Value = serde_json::from_slice(&fs::read(args.next().unwrap())?)?;
    let out = PathBuf::from(args.next().unwrap());
    let iterations = args.next().unwrap().to_str().unwrap().parse::<usize>()?;
    assert!((1..=100_000).contains(&iterations));
    let bytes = fs::read(req["path"].as_str().unwrap())?;
    let options = request::policy(&req["policy"]);
    let mut rec = timings::Recorder::default();
    let book = request::resources(&bytes, &options, &req)?;
    // The existing 1.x timing includes only the automatic policy.
    if req["key"].as_str().unwrap().ends_with(".auto") {
        let model = Source::read(&bytes)?;
        let mut last = None;
        for _ in 0..iterations {
            last = Some(rec.time("convert", || model.import(&options))?);
        }
        assert_eq!(last.take().as_ref(), Some(&book));
        for _ in 0..iterations {
            last = Some(rec.time("import", || Source::read(&bytes)?.import(&options))?);
        }
        assert_eq!(last.as_ref(), Some(&book));
    }
    let mut project = None;
    for _ in 0..iterations {
        let owned = book.clone();
        project = Some(rec.time("adopt", || owned.into_project())?);
    }
    let doc = project.unwrap();
    let mut payload = None;
    for _ in 0..iterations {
        let data = rec.time("save", || doc.to_bundle())?;
        assert_eq!(payload.get_or_insert_with(|| data.clone()), &data);
    }
    let payload = payload.unwrap();
    for _ in 0..iterations {
        let owned = book.clone();
        let data = rec.time("adoptAndSave", || owned.into_project()?.to_bundle())?;
        assert_eq!(data, payload);
    }
    let mut last = None;
    for _ in 0..iterations {
        last = Some(rec.time("open", || Document::from_bundle(&payload))?);
    }
    let saved = last.unwrap();
    assert_eq!(saved.manifest(), doc.manifest());
    assert_eq!(saved.files()?, doc.files()?);
    println!("@resident");
    io::stdout().flush()?;
    io::stdin().read_line(&mut String::new())?;
    fs::write(out, &payload)?;
    println!(
        "{}",
        json!({"backend":"rust","iterations":iterations,"size":payload.len(),"samples":rec.samples,
        "allocationRequests":rec.requests,"allocatedBytes":rec.bytes})
    );
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable publication for the Adobe project probe");
}
