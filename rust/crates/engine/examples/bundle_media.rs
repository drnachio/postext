//! Measure complete projects separately from editor and deferred access.
#[path = "support/timings.rs"]
mod timings;
use postext_compress::{ZipEntryInput, zip};
use postext_engine::{Chapter, Error, OpenOptions, ResourceProvider, Result};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::Relaxed},
};

#[derive(Default)]
struct Provider {
    files: BTreeMap<String, Arc<[u8]>>,
    reads: AtomicUsize,
    bytes: AtomicUsize,
    probes: AtomicUsize,
}

impl ResourceProvider for Provider {
    fn file_size(&self, path: &str) -> Result<Option<usize>> {
        self.probes.fetch_add(1, Relaxed);
        self.files.file_size(path)
    }

    fn read(&self, path: &str) -> Result<Arc<[u8]>> {
        self.reads.fetch_add(1, Relaxed);
        let value = self.files.get(path).ok_or_else(|| Error::Resource(path.into()))?;
        self.bytes.fetch_add(value.len(), Relaxed);
        Ok(value.clone())
    }
}

fn probe(count: usize, supplied: bool, times: usize) -> Result<Value> {
    let source = "Alba.\n\n::resource{id=\"clip-0\"}\n\nSur.";
    let mut store = Provider::default();
    let mut items = vec![];
    // Distinct names and a shared in-memory buffer. The archive stores
    // all members. The virtual provider tracks complete payload reads.
    let payload: Arc<[u8]> =
        include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png").as_slice().into();
    for n in 0..count {
        let poster = format!("art/{n}.png");
        store.files.insert(poster.clone(), payload.clone());
        items.push(json!({"id":format!("clip-{n}"),"kind":"video","typeId":"figure",
            "poster":poster,"width":64,"height":46,"video":{"source":"vimeo","url":"vimeo.com/12"}}));
    }
    let manifest = json!({"name":"Puerto","id":"puerto","version":1,"configVersion":postext_engine::CONFIG_VERSION,
        "locale":"es","markdown":"one.md","resources":items});
    let preset = manifest.to_string();
    store.files.insert("preset.json".into(), preset.as_bytes().into());
    store.files.insert("one.md".into(), source.as_bytes().into());
    if !supplied {
        store.files.remove("art/0.png");
    }
    let data: Arc<[u8]> = zip(&store
        .files
        .iter()
        .map(|(key, value)| ZipEntryInput { name: key.as_bytes(), data: value, level: 0, dos_date: 33, dos_time: 0 })
        .collect::<Vec<_>>())
    .into();
    let store = Arc::new(store);
    let options = OpenOptions::default();
    let mut rec = timings::Recorder::default();
    let mut issues = 0;
    for i in 0..times + 5 {
        let indexed = rec.time("archive", || options.open(data.clone())?.resolve_bundle_media())?;
        let deferred = rec.time("deferred", || options.from_provider(store.clone()))?;
        let checked = rec.time("provider", || options.from_provider(store.clone())?.resolve_bundle_media())?;
        let parts = rec.time("parts", || {
            options.from_parts(manifest.clone(), vec![Chapter::new("one.md", "", source)], BTreeMap::new())
        })?;
        issues = checked.diagnostics().len();
        assert_eq!(indexed.diagnostics(), checked.diagnostics());
        assert_eq!(checked.resources().len(), count);
        assert!(deferred.diagnostics().is_empty() && parts.diagnostics().is_empty());
        if i == 4 {
            rec = timings::Recorder::default();
            store.reads.store(0, Relaxed);
            store.bytes.store(0, Relaxed);
            store.probes.store(0, Relaxed);
        }
    }
    assert_eq!(issues, usize::from(!supplied));
    assert_eq!(store.probes.load(Relaxed), count * times);
    assert_eq!(store.reads.load(Relaxed), 4 * times);
    assert_eq!(store.bytes.load(Relaxed), (preset.len() + source.len()) * 2 * times);
    Ok(json!({"count":count,"supplied":supplied,"issues":issues,"archiveBytes":data.len(),
        "reads":store.reads.load(Relaxed)/times,"bytesRead":store.bytes.load(Relaxed)/times,
        "probes":store.probes.load(Relaxed)/times,
        "ms":rec.samples,"requests":rec.requests,"bytes":rec.bytes}))
}

fn main() -> Result<()> {
    let times = if std::env::args().any(|a| a == "--smoke") { 2 } else { 101 };
    for count in [1, 100, 1000, 5000] {
        for supplied in [true, false] {
            println!("{}", probe(count, supplied, times)?);
        }
    }
    Ok(())
}
