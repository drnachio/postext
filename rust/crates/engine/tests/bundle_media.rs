//! Bundle files and editor resources take different input paths.
use postext_engine::{CancellationToken, Chapter, Document, Error, OpenOptions, ResourceProvider, Result};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

type Memory = BTreeMap<String, Arc<[u8]>>;

fn preset(item: Value) -> Value {
    json!({"name":"Port","id":"p","version":1,"configVersion":postext_engine::CONFIG_VERSION,
        "locale":"en","markdown":"one.md","resources":[item]})
}
fn store(spec: &Value) -> Memory {
    BTreeMap::from([
        ("preset.json".into(), spec.to_string().into_bytes().into()),
        ("one.md".into(), "Sea.".as_bytes().into()),
    ])
}

struct Late {
    files: Memory,
    reads: Mutex<Vec<String>>,
}
impl ResourceProvider for Late {
    fn read(&self, path: &str) -> Result<Arc<[u8]>> {
        self.reads.lock().unwrap().push(path.into());
        self.files.read(path)
    }
}

fn open(item: Value) -> Result<Document> {
    OpenOptions::default().from_provider(Arc::new(store(&preset(item))))
}

#[test]
fn unused_required_pictures_fail_even_when_a_similarly_named_file_exists() -> Result<()> {
    for name in ["ship.png", "ship.SVG", "movie.MP4"] {
        let mut files = store(&preset(json!({"id":"art","typeId":"figure","file":name})));
        files.insert(format!("old-{name}"), Arc::from(&b"data"[..]));
        let doc = OpenOptions::default().from_provider(Arc::new(files))?;
        assert!(doc.diagnostics().is_empty());
        assert!(matches!(doc.resolve_bundle_media(), Err(Error::Resource(s)) if s == name));
    }
    Ok(())
}

#[test]
fn deferred_provider_is_only_asked_on_demand_and_a_probe_falls_back_to_one_cached_read() -> Result<()> {
    let mut files = store(&preset(json!({"id":"art","typeId":"figure","file":"./art/image.png"})));
    files.insert("art/image.png".into(), Arc::from(&b"data"[..]));
    let late = Arc::new(Late { files, reads: Mutex::default() });
    let deferred = OpenOptions::default().from_provider(late.clone())?;
    let token = CancellationToken::new();
    token.cancel();
    assert!(matches!(deferred.clone().resolve_bundle_media_with(&token), Err(Error::Cancelled)));
    assert_eq!(*late.reads.lock().unwrap(), ["preset.json", "one.md"]);
    let checked = deferred.clone().resolve_bundle_media()?.resolve_bundle_media()?;
    assert_eq!(deferred.file("./art/image.png")?, checked.file("art/image.png")?);
    assert_eq!(*late.reads.lock().unwrap(), ["preset.json", "one.md", "art/image.png"]);
    Ok(())
}

#[test]
fn expanded_resources_keep_their_files_and_saving_preserves_the_original_spec() -> Result<()> {
    let original = preset(json!({"id":"clip","typeId":"figure","kind":"video","file":"new.mp4",
        "poster":"new.png","width":120,"height":80,"extension":{"x":1},
        "video":{"source":"file","fileId":"old.mp4","poster":{"fileId":"old.png","width":20,"height":40}}}));
    let parts =
        OpenOptions::default().from_parts(original.clone(), vec![Chapter::new("one.md", "", "Sea.")], Memory::new())?;
    let typed = |doc: &Document| doc.resource("clip").unwrap().metadata()["video"].clone();
    assert_eq!(typed(&parts), original["resources"][0]["video"]);
    let deferred = OpenOptions::default().from_provider(Arc::new(store(&original)))?;
    let checked = deferred.clone().resolve_bundle_media()?.resolve_bundle_media()?;
    assert_eq!(typed(&deferred), typed(&parts));
    assert_eq!(typed(&checked), json!({"source":"file"}));
    assert_eq!(checked.diagnostics().iter().map(|d| d.code).collect::<Vec<_>>(), ["bundle-video", "bundle-poster"]);
    assert_eq!(checked.manifest(), &original);
    assert_eq!(checked.resource("clip").unwrap().metadata()["extension"]["x"], 1);
    assert_eq!(Document::from_bundle(&checked.to_bundle()?)?.manifest(), &original);
    let mut files = store(&original);
    for path in ["new.mp4", "new.png"] {
        files.insert(path.into(), Arc::from(&b"data"[..]));
    }
    let complete = OpenOptions::default().from_provider(Arc::new(files))?.resolve_bundle_media()?;
    let projected = complete.resource("clip").unwrap().editorial(&complete);
    assert_eq!(projected["video"]["fileId"], "new.mp4");
    assert_eq!(projected["video"]["poster"]["fileId"], "new.png");
    assert_eq!(projected["video"]["poster"]["width"], 120);
    assert!(complete.diagnostics().is_empty());
    Ok(())
}

#[test]
fn an_optional_member_cannot_hide_a_path_or_budget_error() -> Result<()> {
    for (field, name) in
        [("poster", "../outside.png"), ("file", "/tmp/x.mp4"), ("poster", "C:/poster.jpg"), ("poster", "../raw.txt")]
    {
        let mut clip = json!({"id":"clip","typeId":"figure","kind":"video"});
        clip[field] = name.into();
        assert!(matches!(open(clip).and_then(Document::resolve_bundle_media), Err(Error::InvalidPath(_))));
    }
    let mut files = store(&preset(json!({"id":"clip","typeId":"figure","kind":"video","poster":"frame.png"})));
    files.insert("frame.png".into(), vec![0; 1025].into());
    let mut options = OpenOptions::default();
    options.limits.file_bytes = 1024;
    assert!(matches!(options.from_provider(Arc::new(files))?.resolve_bundle_media(), Err(Error::Limit(_))));
    Ok(())
}
