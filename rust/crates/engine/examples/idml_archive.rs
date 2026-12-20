//! Outer ZIP and packaged fonts. Outputs use numeric names independent
//! of member paths. File access is outside every timed region.
#[cfg(feature = "publication")]
#[path = "support/timings.rs"]
mod timings;
#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{
        font::FontCollection,
        publication::idml::{Archive, fonts::inspect},
    };
    use serde_json::json;
    use std::{
        fs,
        hint::black_box,
        io::{self, Write},
        path::PathBuf,
    };
    let mut args = std::env::args_os().skip(1);
    let src = PathBuf::from(args.next().unwrap());
    let out = PathBuf::from(args.next().unwrap());
    let n: usize = args.next().unwrap().to_str().unwrap().parse()?;
    assert!((1..=100_000).contains(&n));
    let bytes = fs::read(&src)?;
    let queries: Vec<(String, Option<String>, Option<String>)> =
        serde_json::from_slice(&fs::read(src.with_file_name("queries.json"))?)?;
    fs::create_dir(&out)?;
    let mut rec = timings::Recorder::default();
    macro_rules! measure {
        ($key:literal,$body:expr) => {{
            let mut last = None;
            for _ in 0..n {
                last = Some(rec.time($key, || $body));
            }
            last.unwrap()
        }};
    }
    let archive = measure!("open", Archive::open(black_box(&bytes)).unwrap());
    let links = measure!(
        "links",
        queries
            .iter()
            .map(|(name, uri, path)| archive.link_bytes(name, uri.as_deref(), path.as_deref()).unwrap())
            .collect::<Vec<_>>()
    );
    let cold = measure!("openAndRead", {
        let next = Archive::open(&bytes).unwrap();
        for path in next.documents() {
            black_box(next.document(path).unwrap());
        }
        for path in next.fonts() {
            black_box(next.bytes(path).unwrap().unwrap());
        }
        next
    });
    let packaged = archive.fonts().iter().map(|p| (p, archive.bytes(p).unwrap().unwrap())).collect::<Vec<_>>();
    let family = &packaged.iter().find(|(p, _)| p.ends_with(".ttc")).unwrap().1;
    let faces = measure!("split", {
        let collection = FontCollection::parse(family).unwrap();
        (0..collection.len()).map(|i| collection.face(i).unwrap()).collect::<Vec<_>>()
    });
    let metadata = measure!(
        "metadata",
        packaged
            .iter()
            .map(|(name, bytes)| inspect(name, bytes))
            .chain(faces.iter().map(|b| inspect("Amiri.ttf", b)))
            .collect::<Vec<_>>()
    );
    println!("@resident");
    io::stdout().flush()?;
    io::stdin().read_line(&mut String::new())?;
    let emit = |key: &str, i: usize, b: &[u8]| {
        let file = format!("{key}-{i}");
        fs::write(out.join(&file), b).unwrap();
        file
    };
    let files = archive.files().map(|p| (p, archive.size(p))).collect::<Vec<_>>();
    let selected = links.iter().enumerate().map(|(i, b)| b.as_ref().map(|b| emit("link", i, b))).collect::<Vec<_>>();
    let extracted = cold
        .documents()
        .iter()
        .chain(cold.fonts())
        .enumerate()
        .map(|(i, name)| emit("cold", i, &cold.bytes(name).unwrap().unwrap()))
        .collect::<Vec<_>>();
    let slots = faces.iter().enumerate().map(|(i, b)| json!({"index":i,"bytes":emit("face",i,b)})).collect::<Vec<_>>();
    let control = json!({"documents":archive.documents(),"indd":archive.indd(),"fonts":archive.fonts(),
        "files":files,"sizes":[archive.size(""),archive.size("absent")],"metadata":metadata,
        "links":selected,"cold":extracted,"faces":slots});
    fs::write(out.join("archive.json"), serde_json::to_vec(&control)?)?;
    println!(
        "{}",
        json!({"backend":"rust","iterations":n,"samples":rec.samples,"allocationRequests":rec.requests,"allocatedBytes":rec.bytes})
    );
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable publication for the IDML archive probe");
}
