//! Measure adoption of a parsed manuscript. Setup, retained inputs,
//! saving, output comparison and reporting are outside the timed region.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{CONFIG_VERSION, Chapter, Document, OpenOptions};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    hint::black_box,
    io::{self, Write},
    sync::Arc,
};

#[derive(Clone)]
struct Parts {
    manifest: Value,
    chapters: Vec<Chapter>,
    files: BTreeMap<String, Arc<[u8]>>,
}
fn input(count: usize) -> Parts {
    let mut listing = Vec::new();
    let mut chapters = Vec::new();
    for i in 1..=count {
        let file = format!("chapters/{i:05}.md");
        let title = format!("Leaf {i}");
        listing.push(json!({"title":title,"file":file}));
        let body = "The almanac records the length of the day in Málaga. تحرير. Édition 試験 🪶.\r\n\r\n".repeat(12);
        chapters.push(Chapter::new(file, &*title, format!("# {title}\r\n\r\n{body}")));
    }
    let manifest = json!({"version":2,"id":"almanac","locale":"en","name":"Almanac","configVersion":CONFIG_VERSION,
        "config":{"bodyText":{"fontFamily":"Lora"},"layout":{"columns":2}},"chapters":listing,
        "resources":[{"id":"seal","typeId":"figure","kind":"svg","file":"resources/seal.svg"}]});
    let files =
        BTreeMap::from([("resources/seal.svg".into(), Arc::<[u8]>::from(&b"<svg width=\"1\" height=\"1\"/>"[..]))]);
    Parts { manifest, chapters, files }
}
fn provider(Parts { manifest, chapters, mut files }: Parts) -> postext_engine::Result<Document> {
    for c in chapters {
        files.insert(c.file.to_string(), Arc::from(c.source.text().as_bytes()));
    }
    files.insert("preset.json".into(), serde_json::to_vec(&manifest).unwrap().into());
    OpenOptions::default().from_provider(Arc::new(files))
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let count = args.next().ok_or("chapter count required")?.parse::<usize>()?;
    let dest = args.next().ok_or("output file required")?;
    let n = args.next().ok_or("observation count required")?.parse::<usize>()?;
    assert!((1..=5000).contains(&count) && (1..=1001).contains(&n));
    let convert = match args.next().as_deref().unwrap_or("provider") {
        "provider" => provider,
        "direct" => |Parts { manifest, chapters, files }| OpenOptions::default().from_parts(manifest, chapters, files),
        _ => return Err("unknown mode".into()),
    };
    let original = input(count);
    let mut rec = timings::Recorder::default();
    let mut last = None;
    for _ in 0..n {
        let parts = black_box(original.clone());
        last = Some(rec.time("adopt", || convert(parts))?);
    }
    let book = last.unwrap();
    println!("@resident");
    io::stdout().flush()?;
    io::stdin().read_line(&mut String::new())?;
    assert_eq!(book.chapter_count(), count);
    assert_eq!(book.manifest(), &original.manifest);
    assert_eq!(book.file("resources/seal.svg")?, original.files["resources/seal.svg"]);
    let mut source = 0;
    for (a, b) in book.chapters().zip(&original.chapters) {
        assert_eq!(a.source.text(), b.source.text());
        source += a.source.len().utf8;
    }
    let zip = book.to_bundle()?;
    let copy = Document::from_bundle(&zip)?;
    assert_eq!(copy.chapters().count(), count);
    assert_eq!(copy.files()?, book.files()?);
    assert_eq!(copy.config(), book.config());
    std::fs::write(&dest, &zip)?;
    println!(
        "{}",
        json!({"chapters":count,"sourceBytes":source,"outputBytes":zip.len(),
        "samples":rec.samples,"allocationRequests":rec.requests,"allocatedBytes":rec.bytes})
    );
    Ok(())
}
