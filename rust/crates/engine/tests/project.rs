use postext_compress::{ZipEntryInput, zip};
use postext_engine::{Chapter, Document, Error, Limits, OpenOptions, Position, ResourceProvider, Result, merge_config};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const LANTERN: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");

type Memory = BTreeMap<String, Arc<[u8]>>;

fn files(manifest: Value, chapters: &[(&str, &str)]) -> Memory {
    let mut map: Memory = chapters.iter().map(|(k, v)| (k.to_string(), v.as_bytes().into())).collect();
    map.insert("preset.json".into(), manifest.to_string().into_bytes().into());
    map
}

fn read(manifest: Value, source: &str) -> Result<Document> {
    OpenOptions::default().from_provider(Arc::new(files(manifest, &[("a.md", source)])))
}

#[test]
fn actual_book_is_lazy_and_round_trips_source_and_artwork() -> Result<()> {
    let doc = Document::from_bundle(LANTERN)?;
    assert_eq!(doc.name(), "The Lantern");
    assert_eq!(doc.chapter_count(), 2);
    assert_eq!(doc.fonts().len(), 3);
    assert_eq!(doc.resources().len(), 2);
    assert_eq!(doc.resource("hours").unwrap().metadata()["table"]["model"]["rows"][2][1]["content"], "21:30");
    let file = doc.resource("lantern").unwrap().file().unwrap();
    let svg = doc.file(file)?;
    assert!(Arc::ptr_eq(&svg, &doc.file(file)?));
    assert_eq!(doc.config_version(), 0);
    assert_eq!(doc.config()["bodyText"]["shapingLanguage"], "host");
    assert_eq!(doc.config()["crossRefs"]["breakLabels"], false);
    let chapter = doc.chapter(1).unwrap();
    let original = chapter.source.text();
    let pos = original.find("Night").unwrap();
    let changed = doc.replace(1, pos..pos + 5, "星空🌌")?;
    assert_eq!(doc.revision(), 0);
    assert_eq!(changed.revision(), 1);
    assert!(doc.chapter(1).unwrap().source.text().contains("Night"));
    assert_eq!(changed.chapter_start(1)?, doc.chapter_start(1)?);
    let archive = changed.to_bundle()?;
    assert_eq!(changed.to_bundle()?, archive);
    let restored = Document::from_bundle(&archive)?;
    assert_eq!(restored.file(file)?, svg);
    assert_eq!(restored.file("preset.json")?, doc.file("preset.json")?);
    assert_eq!(restored.chapter(1).unwrap().source.text(), original.replacen("Night", "星空🌌", 1));
    assert_eq!(restored.file(&doc.fonts()[0].file)?, doc.file(&doc.fonts()[0].file)?);
    Ok(())
}

#[test]
fn edition_matches_script_before_region_and_preserves_unread_attachments() -> Result<()> {
    let data = files(
        json!({
            "version":1,"id":"v1","name":"Book","locale":"en","configVersion":29,
            "markdown":{"en":"en.md","zh-Hans":"cn.md","zh-Hant":"tw.md"},
            "localized":{"zh-Hant":{"name":"燈","config":{"bodyText":{"italic":true}},
            "resources":[{"id":"a","file":"tw.png"}]}},
            "resources":[{"id":"a","typeId":"figure","file":"en.png","width":40,"pdfFile":"en.pdf"}],
            "config":{"bodyText":{"fontSize":{"unit":"pt","value":12}}}
        }),
        &[("en.md", "English"), ("tw.md", "繁體"), ("cn.md", "简体"), ("unknown", "opaque")],
    );
    let opts = OpenOptions { locale: Some("zh_TW".into()), ..Default::default() };
    let doc = opts.from_provider(Arc::new(data))?;
    assert_eq!((doc.name(), doc.locale()), ("燈", "zh-Hant"));
    assert_eq!(doc.chapter(0).unwrap().source.text(), "繁體");
    assert_eq!(doc.config()["bodyText"]["fontSize"]["value"], 12);
    assert_eq!(doc.config()["bodyText"]["italic"], true);
    assert_eq!(doc.config()["resourceTypes"][0]["name"], "圖");
    let localized = doc.resource("a").unwrap();
    assert_eq!(localized.file(), Some("tw.png"));
    assert!(localized.metadata().get("width").is_none());
    assert!(localized.metadata().get("pdfFile").is_none());
    let other = Document::from_bundle(&doc.to_bundle()?)?;
    assert_eq!(other.chapter(0).unwrap().source.text(), "English");
    assert_eq!(&*other.file("unknown")?, b"opaque");
    Ok(())
}

#[test]
fn layer_semantics_and_duplicate_resource_ids() -> Result<()> {
    let general = json!({"levels":[{"level":1,"bold":true},{"level":2}], "paint":{"hex":"#fff","profile":"a"},
        "weight":1, "customFonts":[{"name":"Book","weight":500}],"stack":["A","B"]});
    let local = json!({"levels":[{"level":1,"color":"red"},{"level":2,"$remove":true},{"level":4}],
        "paint":{"hex":"#000"},"weight":null,"customFonts":[{"name":"Book","weight":600}],"stack":["C"]});
    let merged = merge_config(&general, &local);
    assert_eq!(
        merged,
        json!({"levels":[{"level":1,"bold":true,"color":"red"},{"level":4}],
        "paint":{"hex":"#000"},"customFonts":[{"name":"Book","weight":600}],"stack":["C"]})
    );
    let doc = read(
        json!({"version":1,"name":"A","id":"a","markdown":"a.md","resources":[
        {"id":"a","typeId":"table"},{"typeId":"table","id":"a"},{"id":"a","typeId":"figure"},{"id":"a-2","typeId":"table"}]}),
        "",
    )?;
    assert_eq!(doc.diagnostics().len(), 2);
    assert_eq!(doc.resource("a").unwrap().type_id(), "table");
    assert_eq!(doc.resource("a-3").unwrap().type_id(), "figure");
    Ok(())
}

#[test]
fn versioning_and_source_offsets_are_independent() -> Result<()> {
    let mut preset = json!({"version":1,"name":"A","id":"a","markdown":"a.md","configVersion":8,"config":{
        "bodyText":{"bindCitations":true,"bindOperators":true,"operatorBreaks":"allow"},
        "chapterStyles":[{"config":{"bodyText":{"bindOperators":true}}}]}});
    let doc = read(preset.clone(), ":::verse\nب || ت\nق\n:::\n")?;
    let body = &doc.config()["bodyText"];
    assert_eq!(body["citationBreaks"], "avoid");
    assert_eq!(body["operatorBreaks"], "allow");
    assert_eq!(doc.config()["chapterStyles"][0]["config"]["bodyText"]["operatorBreaks"], "avoid");
    assert!(body.get("verse").is_none());
    assert_eq!(read(preset.clone(), ":::verse\nPlain poem\n:::")?.config()["bodyText"]["verse"]["layout"], "bayt");
    preset["configVersion"] = 30.into();
    assert!(matches!(read(preset, ""), Err(Error::Version(_))));
    let text = "\u{feff}🌌\r\n";
    let doc = Document::markdown(text);
    assert_eq!(doc.offset(Position::new(0, 7))?.utf16, 3);
    assert_eq!(doc.range(0, 3..7)?.utf16(), 1..3);
    assert!(doc.range(0, 3..6).is_err());
    assert_eq!(doc.replace(0, 4..5, "").unwrap_err(), Error::InvalidPosition);
    assert_eq!(Document::from_bundle(&doc.to_bundle()?)?.chapter(0).unwrap().source.text(), text);
    Ok(())
}

struct Spy {
    files: Memory,
    requests: Mutex<Vec<String>>,
}
impl ResourceProvider for Spy {
    fn read(&self, path: &str) -> Result<Arc<[u8]>> {
        self.requests.lock().unwrap().push(path.into());
        self.files.read(path)
    }
}

#[test]
fn provider_is_lazy_bounded_and_never_asked_for_unsafe_paths() -> Result<()> {
    let spy = Arc::new(Spy {
        files: files(
            json!({"version":1,"id":"a","name":"Book","markdown":{"en":"a.md","fr":"b.md"},
        "resources":[{"id":"art","typeId":"figure","file":"data.bin"}]}),
            &[("a.md", "hi"), ("data.bin", "binary")],
        ),
        requests: Mutex::default(),
    });
    let doc = OpenOptions::default().from_provider(spy.clone())?;
    for path in
        ["..", "a/../secret", "/tmp/x", "C:/secret", "https://example.test", "\\\\server", "././..", "a\0b", "a//b"]
    {
        assert!(matches!(doc.file(path), Err(Error::InvalidPath(_))));
    }
    assert_eq!(*spy.requests.lock().unwrap(), ["preset.json", "a.md"]);
    assert_eq!(doc.file("data.bin")?, doc.file("./data.bin")?);
    assert_eq!(spy.requests.lock().unwrap().len(), 3);
    assert!(matches!(doc.to_bundle(), Err(Error::Unsupported(_))));
    let opts = OpenOptions { limits: Limits { total_bytes: 1, ..Default::default() }, ..Default::default() };
    assert!(matches!(opts.open(LANTERN.into()), Err(Error::Limit(_))));
    assert!(matches!(opts.from_provider(spy), Err(Error::Limit(_))));
    Ok(())
}

#[test]
fn archive_aliases_are_rejected_and_wrapped_editions_open() {
    fn archive(names: &[&str]) -> Vec<u8> {
        zip(&names
            .iter()
            .map(|s| ZipEntryInput {
                name: s.as_bytes(),
                data: if s.ends_with("preset.json") {
                    br#"{"version":1,"id":"a","name":"Book","markdown":"a.md"}"#
                } else {
                    b"hi"
                },
                level: 0,
                dos_time: 0,
                dos_date: 33,
            })
            .collect::<Vec<_>>())
    }
    for names in [
        vec!["preset.json", "./preset.json"],
        vec!["one/preset.json", "two/preset.json"],
        vec!["preset.json", "../a.md"],
        vec!["/preset.json"],
    ] {
        assert!(Document::from_bundle(&archive(&names)).is_err());
    }
    let original: Arc<[u8]> = archive(&["one/preset.json", "one/a.md", "one/extra.png", "other.md"]).into();
    assert_eq!(Document::from_bundle(&original).unwrap().name(), "Book");
    let opts = OpenOptions::default();
    let rewritten = opts
        .replace_bundle_files(
            original.clone(),
            &Memory::from([("a.md".into(), b"\xef\xbb\xbfHello\r\n".as_slice().into())]),
        )
        .unwrap();
    let raw: Memory = postext_compress::zip_index(&rewritten, 1024)
        .unwrap()
        .into_iter()
        .map(|entry| (std::str::from_utf8(entry.name()).unwrap().to_string(), entry.read(&rewritten).unwrap().into()))
        .collect();
    assert_eq!(raw.len(), 4);
    assert_eq!(&*raw["other.md"], b"hi");
    assert_eq!(&*raw["one/extra.png"], b"hi");
    assert_eq!(&*raw["one/a.md"], b"\xef\xbb\xbfHello\r\n");
    assert_eq!(Document::from_bundle(&rewritten).unwrap().chapter(0).unwrap().source.text(), "\u{feff}Hello\r\n");
    for key in ["./a.md", "one/a.md", "../other.md", "other.md", "extra.md", ""] {
        assert!(
            opts.replace_bundle_files(original.clone(), &Memory::from([(key.into(), Arc::from([]))])).is_err(),
            "{key}"
        );
    }
    let small = OpenOptions { limits: Limits { total_bytes: 128, ..Default::default() }, ..opts };
    assert!(matches!(
        small.replace_bundle_files(original, &Memory::from([("a.md".into(), vec![1; 128].into())])),
        Err(Error::Limit(_))
    ));
}

#[test]
fn exact_float_parsing_and_design_only_projects() -> Result<()> {
    let data = br#"{"version":2,"name":"A","id":"1","chapters":[],"design":{"parts":["page"]},
        "configVersion":29,"config":{"page":{"margin":21.638888888888886}}}"#;
    let map = Memory::from([("preset.json".into(), data.as_slice().into())]);
    let doc = OpenOptions::default().from_provider(Arc::new(map))?;
    assert_eq!(doc.config()["page"]["margin"].as_f64(), Some(21.638888888888886));
    assert_eq!(doc.chapter_count(), 0);
    assert!(Document::book("X", "en", vec![Chapter::new("../bad", "", "")], json!({})).is_err());
    Ok(())
}

#[test]
fn build_overrides_do_not_drop_omitted_edits_or_rewrite_the_edition() -> Result<()> {
    for doc in [
        Document::from_bundle(LANTERN)?,
        Document::book(
            "Short",
            "en",
            vec![Chapter::new("one.md", "One", "one"), Chapter::new("two.md", "Two", "two")],
            json!({}),
        )?,
    ] {
        let saved = doc.files()?;
        let files = doc.file_names()?;
        assert!(doc.select_chapters(&[]).is_err());
        assert!(doc.select_chapters(&[0, 0]).is_err());
        assert!(doc.select_chapters(&[2]).is_err());
        assert!(doc.with_config(Value::Null).is_err());
        let mut config = doc.config().clone();
        config["buildTest"] = true.into();
        let selected =
            doc.replace(0, 0..0, "A")?.with_config(config)?.select_chapters(&[1, 0])?.select_chapters(&[0])?;
        assert_eq!(selected.config()["buildTest"], true);
        assert_eq!(selected.chapter_count(), 1);
        assert_eq!(selected.chapter(0).unwrap().file, doc.chapter(1).unwrap().file);
        assert_eq!(selected.file_names()?, files);
        let reopened = Document::from_bundle(&selected.replace(0, 0..0, "B")?.to_bundle()?)?;
        assert_eq!(reopened.chapter_count(), doc.chapter_count());
        assert!(reopened.chapter(0).unwrap().source.text().starts_with('A'));
        assert!(reopened.chapter(1).unwrap().source.text().starts_with('B'));
        assert_eq!(reopened.manifest(), doc.manifest());
        // Some historical rule pins depend on the presence of headings.
        // Compare with the identical source edit without any build overrides.
        let control = doc.replace(0, 0..0, "A")?.replace(1, 0..0, "B")?.to_bundle()?;
        assert_eq!(reopened.to_bundle()?, control);
        assert_eq!(reopened.config(), Document::from_bundle(&control)?.config());
        assert_eq!(doc.files()?, saved);
    }
    Ok(())
}

#[test]
fn chapter_names_preserve_scripts_and_skip_fenced_headings() {
    assert_eq!(Chapter::title_from("~~~\n# Skip\n~~~\n# **Un título** {#intro} ##", 2), "Un título");
    assert_eq!(Chapter::title_from("## Subheading", 2), "Chapter 2");
    assert_eq!(Chapter::slug("   Época nº 3…  第一回 👀"), "epoca-no-3-第一回");
    assert_eq!(Chapter::slug("✨ & 🚢"), "");
}

#[test]
fn metadata_overlays_follow_the_source_without_changing_ranges_or_bundled_files() -> Result<()> {
    let source = "---\ntitle: Printed\nauthor: Ana\n---\n# Notes\n";
    let original = Document::book(
        "Book",
        "en",
        vec![Chapter::new("one.md", "", source), Chapter::new("two.md", "", "Text")],
        json!({}),
    )?;
    assert_eq!(original.with_chapter_metadata(2, json!({})).unwrap_err(), Error::InvalidPosition);
    assert!(matches!(original.with_chapter_metadata(0, json!(4)), Err(Error::Configuration(_))));
    let fields = json!({"title":"Online","article":{"fpage":181}});
    let overlay = original.with_chapter_metadata(0, fields.clone())?;
    assert_eq!(overlay.revision(), 1);
    assert_eq!(overlay.with_chapter_metadata(0, fields.clone())?.revision(), 1);
    let parsed = overlay.parse(0)?;
    assert_eq!(parsed.front.metadata["title"], "Online");
    assert_eq!(parsed.front.metadata["author"], "Ana");
    assert!(parsed.front.fields.contains_key("author"));
    assert!(!parsed.front.fields.contains_key("title"));
    assert_eq!(parsed.range(0), original.parse(0)?.range(0));
    assert_eq!(overlay.to_bundle()?, original.to_bundle()?);
    let edited = overlay.select_chapters(&[1, 0])?.replace(1, source.len()..source.len(), "More")?;
    assert_eq!(edited.chapter_metadata(0), None);
    assert_eq!(edited.chapter_metadata(1), Some(&fields));
    assert_eq!(edited.parse(1)?.front.metadata["article"]["fpage"], 181);
    let cleared = edited.with_chapter_metadata(1, json!({}))?;
    assert_eq!(cleared.parse(1)?.front.metadata["title"], "Printed");
    assert_eq!(original.parse(0)?.front.metadata["title"], "Printed");
    Ok(())
}

#[test]
fn expand_bundle_media_without_rewriting_original_metadata() -> Result<()> {
    let mut entries = files(
        json!({"version":1,"id":"media","name":"Media","markdown":"a.md",
        "resources":[
            {"id":"logo","typeId":"figure","file":"a.SVG","kind":"svg","pdfFile":"a.ai","inlineFonts":false,
             "createdAt":120,"updatedAt":130,"custom":{"a":4}},
            {"id":"spot","typeId":"figure","file":"scan.JPG","kind":"bitmap","width":120,"height":80,
             "fileResolution":90,"resolution":300,"printFile":"scan.tif","altText":"Sea"},
            {"id":"video","typeId":"figure","kind":"video","file":"intro.m4v","poster":"frame.png",
             "video":{"autoplay":false},"width":420,"height":210},
            {"id":"missing","typeId":"figure","file":"lost.png","kind":"bitmap"},
            {"id":"inline","typeId":"figure","kind":"svg","svg":{"width":11,"height":21,"fileId":"embedded"}}
        ]}),
        &[("a.md", "A.")],
    );
    entries.insert(
        "a.SVG".into(),
        Arc::from(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 42 21"/>"#.as_slice()),
    );
    let doc = OpenOptions::default().from_provider(Arc::new(entries))?;
    let saved = doc.file("preset.json")?;
    let value = |id| doc.resource(id).unwrap().editorial(&doc);
    let logo = value("logo");
    assert_eq!(logo["svg"], json!({"width":42,"height":21,"fileId":"a.SVG","pdfFileId":"a.ai","inlineFonts":false}));
    assert_eq!(logo["createdAt"], 120);
    assert_eq!(logo["updatedAt"], 130);
    assert_eq!(logo["custom"]["a"], 4);
    assert!(logo.get("file").is_none());
    let spot = value("spot");
    assert_eq!(
        spot["bitmap"],
        json!({"width":120,"height":80,"fileId":"scan.JPG","format":"jpeg","fileResolution":90,
        "resolution":300,"printFileId":"scan.tif","printFormat":"tiff"})
    );
    assert_eq!(spot["altText"], "Sea");
    let video = value("video");
    assert_eq!(
        video["video"],
        json!({"source":"file","autoplay":false,"fileId":"intro.m4v","format":"mp4",
        "poster":{"fileId":"frame.png","format":"png","width":420,"height":210}})
    );
    assert_eq!(value("missing")["bitmap"], json!({"fileId":"lost.png","width":0,"height":0,"format":"png"}));
    assert!(matches!(value("inline"), std::borrow::Cow::Borrowed(_)));
    assert_eq!(doc.resource("logo").unwrap().metadata()["file"], "a.SVG");
    assert_eq!(doc.file("preset.json")?, saved);
    Ok(())
}

#[test]
fn resource_sources_preserve_locale_ownership_and_cell_properties() -> Result<()> {
    use postext_engine::{ResourceField as Field, ResourceTarget as Target};
    let manifest = json!({
        "version":1,"id":"a","name":"Book","locale":"en","configVersion":29,
        "markdown":{"en":"en.md","es":"es.md","pt":"pt.md"},
        "localized":{"en":{"name":"Sample","resources":[{"id":"a","note":"Own note"}]},
            "es":{"resources":[{"id":"a","caption":"Título","displayName":"visible"}]}},
        "resources":[{"typeId":"table","id":"a","kind":"table","caption":"Shared","note":"Shared note",
            "table":{"model":{"rows":[[{"content":"🐦 **Azul**","span":2},{"content":123}]]},"extension":7}}],
        "x-extra":{"preserve":true}
    });
    let content = Arc::new(files(manifest, &[("en.md", "English"), ("es.md", "Español"), ("pt.md", "Livro")]));
    let selected =
        |tag: &str| OpenOptions { locale: Some(tag.into()), ..Default::default() }.from_provider(content.clone());
    let original = selected("es")?;
    let at = Target::new("a", Field::Cell { row: 0, column: 0 });
    let title = Target::new("a", Field::Caption);
    let note = Target::new("a", Field::Note);
    let alt = Target::new("a", Field::Alt);
    assert_eq!(title.text(&original), Some("Título"));
    assert_eq!(alt.text(&original), Some(""));
    assert_eq!(at.field.to_string(), "cell:0:0");
    assert_eq!(at.text(&original), Some("🐦 **Azul**"));
    assert_eq!(Target::new("a", Field::Cell { row: 0, column: 1 }).text(&original), None);
    assert!(matches!(original.replace_resource(&at, 1..2, ""), Err(Error::InvalidPosition)));
    assert!(original.with_resource_texts([(&at, "a"), (&at, "b")]).is_err());
    let first = original.replace_resource(&at, 7..11, "Verde")?;
    let edited = first.with_resource_texts([(&note, "Nota"), (&title, "Título"), (&alt, "Vencejo")])?;
    assert_eq!(edited.revision(), original.revision() + 2);
    assert_eq!(edited.replace_resource(&at, 0..0, "")?.revision(), edited.revision());
    assert_eq!(at.text(&edited), Some("🐦 **Verde**"));
    assert_eq!(note.text(&original), Some("Shared note"));
    assert_eq!(at.text(&original), Some("🐦 **Azul**"));
    let local = &edited.manifest()["localized"]["es"]["resources"][0];
    assert_eq!(local["altText"], "Vencejo");
    assert_eq!(local["displayName"], "visible");
    assert_eq!(local["table"]["model"]["rows"][0][0]["span"], 2);
    assert_eq!(local["table"]["extension"], 7);
    assert_eq!(edited.manifest()["resources"], original.manifest()["resources"]);
    assert_eq!(edited.file("preset.json")?, original.file("preset.json")?);
    let archive: Arc<[u8]> = edited.to_bundle()?.into();
    let reopen = |tag: &str| OpenOptions { locale: Some(tag.into()), ..Default::default() }.open(archive.clone());
    assert_eq!(reopen("es")?.manifest(), edited.manifest());
    let home = reopen("en")?.with_resource_texts([(&note, "Home"), (&title, "Birds")])?;
    assert_eq!(home.manifest()["resources"][0]["caption"], "Birds");
    assert_eq!(home.manifest()["resources"][0]["note"], "Shared note");
    assert_eq!(home.manifest()["localized"]["en"]["resources"][0]["note"], "Home");
    assert_eq!(at.text(&home), Some("🐦 **Azul**"));
    let new_layer = selected("pt")?.with_resource_texts([(&title, "Ave")])?;
    assert_eq!(new_layer.manifest()["localized"]["pt"]["resources"][0]["caption"], "Ave");
    assert_eq!(new_layer.manifest()["resources"][0]["caption"], "Shared");
    assert_eq!(new_layer.manifest()["x-extra"]["preserve"], true);
    Ok(())
}

#[test]
fn ambiguous_resource_sources_reject_batches_without_changing_the_project() -> Result<()> {
    use postext_engine::{ResourceField as Field, ResourceTarget as Target};
    let doc = read(
        json!({"version":1,"name":"A","id":"a","markdown":"a.md","resources":[
        {"id":"a","typeId":"table"},{"id":"a","typeId":"figure"},{"id":"b","typeId":"figure"}]}),
        "",
    )?;
    let b = Target::new("b", Field::Caption);
    for id in ["a", "a-2", "absent"] {
        assert!(doc.with_resource_texts([(&b, "first"), (&Target::new(id, Field::Note), "next")]).is_err());
        assert_eq!(b.text(&doc), Some(""));
    }
    Ok(())
}

#[test]
fn an_implicit_home_does_not_absorb_a_selected_override() -> Result<()> {
    use postext_engine::{ResourceField, ResourceTarget};
    let caption = ResourceTarget::new("fig", ResourceField::Caption);
    let mut manifest = json!({"version":1,"id":"a","name":"A","markdown":"a.md",
        "resources":[{"id":"fig","typeId":"figure","caption":"Shared"}]});
    let shared = read(manifest.clone(), "")?.with_resource_texts([(&caption, "Updated")])?;
    assert_eq!(shared.manifest()["resources"][0]["caption"], "Updated");
    assert!(shared.manifest().get("localized").is_none());
    manifest["localized"] = json!({"en":{"name":"English"},"it":{"name":"Italiano"}});
    let local = read(manifest, "")?.with_resource_texts([(&caption, "Updated")])?;
    assert_eq!(local.manifest()["resources"][0]["caption"], "Shared");
    assert_eq!(local.manifest()["localized"]["en"]["resources"][0]["caption"], "Updated");
    assert_eq!(
        caption.text(&OpenOptions { locale: Some("it".into()), ..Default::default() }.open(local.to_bundle()?.into())?),
        Some("Shared")
    );
    Ok(())
}

#[test]
fn adopt_lantern_uses_shared_sources_and_keeps_originals_after_edits() -> Result<()> {
    use postext_engine::{ResourceField, ResourceTarget};
    let src = Document::from_bundle(LANTERN)?;
    let mut attachments = src.files()?;
    attachments.remove("preset.json");
    let chapters = src.chapters().cloned().collect::<Vec<_>>();
    for ch in &chapters {
        attachments.remove(&*ch.file);
    }
    let doc = OpenOptions::default().from_parts(src.manifest().clone(), chapters, attachments)?;
    assert_eq!(doc.config(), src.config());
    assert_eq!(doc.file_names()?, src.file_names()?);
    assert_eq!(doc.diagnostics(), src.diagnostics());
    assert_eq!(doc.fonts(), src.fonts());
    assert_eq!(doc.resources().len(), src.resources().len());
    for (a, b) in doc.chapters().zip(src.chapters()) {
        assert_eq!(a.source.text().as_ptr(), b.source.text().as_ptr());
    }
    let file = doc.chapter(1).unwrap().file.clone();
    let original = doc.file(&file)?;
    let original_manifest = doc.file("preset.json")?;
    let target = ResourceTarget::new("hours", ResourceField::Cell { row: 2, column: 1 });
    let after = doc.replace(1, 0..0, "🌕\r\n")?.replace_resource(&target, 0..5, "00:15")?;
    assert_eq!(target.text(&doc), Some("21:30"));
    assert_eq!(target.text(&after), Some("00:15"));
    assert_eq!(after.file(&file)?, original);
    assert_eq!(after.file("preset.json")?, original_manifest);
    let restored = Document::from_bundle(&after.select_chapters(&[0])?.to_bundle()?)?;
    assert_eq!(restored.chapter_count(), 2);
    assert_eq!(restored.chapter(1).unwrap().source.text(), after.chapter(1).unwrap().source.text());
    assert_eq!(target.text(&restored), Some("00:15"));
    Ok(())
}

#[test]
fn prepared_editions_keep_other_locales_and_reject_mismatched_paths_titles_and_counts() -> Result<()> {
    let spec = json!({"name":"B","id":"b","version":2,"locale":"en","chapters":{
        "en":[{"title":"June","file":"en.md"}],"es":[{"title":"Junio","file":"es.md"}]},
        "localized":{"es":{"name":"Meses"}},"unknown":12});
    let opts = OpenOptions { locale: Some("es".into()), ..Default::default() };
    let selected = Chapter::new("es.md", "Junio", "Día");
    let extras = Memory::from([("en.md".into(), Arc::from(&b"Day"[..]))]);
    let doc = opts.from_parts(spec.clone(), vec![selected.clone()], extras)?;
    assert_eq!(doc.name(), "Meses");
    let other = Document::from_bundle(&doc.to_bundle()?)?;
    assert_eq!(other.chapter(0).unwrap().source.text(), "Day");
    assert_eq!(other.manifest()["unknown"], 12);
    for chapters in [
        vec![],
        vec![Chapter::new("en.md", "June", "Day")],
        vec![Chapter::new("es.md", "June", "Day")],
        vec![selected.clone(), selected.clone()],
    ] {
        assert!(opts.from_parts(spec.clone(), chapters, Memory::new()).is_err());
    }
    for key in ["es.md", "preset.json", "./es.md", "../resource", "./other"] {
        let files = Memory::from([(key.into(), Arc::from(&b"x"[..]))]);
        assert!(matches!(opts.from_parts(spec.clone(), vec![selected.clone()], files), Err(Error::InvalidPath(_))));
    }
    let duplicate = json!({"name":"B","id":"b","version":2,"chapters":[{"title":"Junio","file":"es.md"},{"title":"Junio","file":"es.md"}]});
    assert!(matches!(
        opts.from_parts(duplicate, vec![selected.clone(), selected], Memory::new()),
        Err(Error::InvalidPath(_))
    ));
    Ok(())
}

#[test]
fn prepared_chapters_are_charged_at_admission_and_manifest_at_emission() -> Result<()> {
    let spec = json!({"name":"A","id":"a","version":1,"markdown":"a.md"});
    let chapters = vec![Chapter::new("a.md", "", "🐦")];
    let files = Memory::from([("art".into(), Arc::from(&b"abc"[..]))]);
    let open =
        |limits| OpenOptions { limits, ..Default::default() }.from_parts(spec.clone(), chapters.clone(), files.clone());
    for limits in [
        Limits { files: 2, ..Default::default() },
        Limits { total_bytes: 6, ..Default::default() },
        Limits { file_bytes: 3, ..Default::default() },
    ] {
        assert!(matches!(open(limits), Err(Error::Limit(_))));
    }
    let doc = open(Limits { manifest_bytes: 1, ..Default::default() })?;
    assert!(matches!(doc.files(), Err(Error::Limit("manifest size"))));
    assert!(matches!(doc.file("preset.json"), Err(Error::Limit("manifest size"))));
    let token = postext_engine::CancellationToken::new();
    token.cancel();
    assert!(matches!(OpenOptions::default().from_parts_with(spec, chapters, files, &token), Err(Error::Cancelled)));
    Ok(())
}

#[test]
fn unknown_keys_follow_the_selected_configuration_through_save_and_edit() -> Result<()> {
    let source = files(
        json!({
            "version":1,"id":"edition","name":"Settings","locale":"en","configVersion":29,
            "markdown":{"en":"en.md","fr":"fr.md"},
            "config":{"$schema":"settings.json","layout":{"layoutType":"single"}},
            "localized":{"fr":{"config":{"bodyText":{"fontSzie":17},"diagrams":{"fontFamily":"Sans"}}}}
        }),
        &[("en.md", "Hello."), ("fr.md", "Bonjour.")],
    );
    let files = Arc::new(source);
    let english = OpenOptions::default().from_provider(files.clone())?;
    assert!(english.unknown_config_keys().is_empty());
    let options = OpenOptions { locale: Some("fr".into()), ..Default::default() };
    let doc = options.from_provider(files)?;
    let found = doc.unknown_config_keys();
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].path, "diagrams.fontFamily");
    assert_eq!(found[0].suggestion.as_deref(), Some("font.family"));
    assert_eq!(found[1].path, "bodyText.fontSzie");
    assert_eq!(found[1].suggestion.as_deref(), Some("fontSize"));
    let edited = doc.replace(0, 0..1, "b")?;
    assert!(std::ptr::eq(edited.unknown_config_keys(), found));
    let reopened = options.open(edited.to_bundle()?.into())?;
    assert_eq!(reopened.unknown_config_keys(), found);
    let fixed = edited.with_config(english.config().clone())?;
    assert!(fixed.unknown_config_keys().is_empty());
    assert_eq!(edited.unknown_config_keys(), found);
    assert_eq!(doc.unknown_config_keys(), found);
    Ok(())
}

#[test]
fn the_edition_selects_files_and_the_editorial_language_selects_text_rules() -> Result<()> {
    for (config, lang, keep) in [
        (json!({}), "en-us", false),
        (json!({"locale":"ko_kr"}), "ko_kr", true),
        (json!({"bodyText":{"hyphenation":{"locale":"ko"}}}), "ko", true),
        (json!({"locale":"ja","bodyText":{"hyphenation":{"locale":"ko"}}}), "ja", false),
    ] {
        let manifest = json!({"version":2,"id":"kr","name":"Ink","locale":"de","configVersion":29,
            "chapters":{"de":[{"file":"d.md","title":"D"}],"ko":[{"file":"k.md","title":"한지"}]},"config":config});
        let open = OpenOptions { locale: Some("ko-KR".into()), ..Default::default() };
        let doc = open.from_provider(Arc::new(files(manifest, &[("d.md", "D"), ("k.md", "한지.")])))?;
        assert_eq!(doc.locale(), "ko");
        assert_eq!(doc.chapter(0).unwrap().file.as_ref(), "k.md");
        let s = doc.resolved_styles()?;
        assert_eq!(s.locale.as_ref(), lang);
        assert_eq!(s.body.text.shaping_language(), lang);
        assert_eq!(s.headings[0].text.shaping_language(), lang);
        assert_eq!(s.body.cjk["wordBreak"] == "keep-all", keep);
        assert_eq!(open.open(doc.to_bundle()?.into())?.resolved_styles()?.body, s.body);
    }
    Ok(())
}

#[test]
fn direct_text_defaults_survive_an_in_memory_archive_and_temporary_overrides() -> Result<()> {
    for locale in ["ar", "es", "ko", "ja", "pt-BR"] {
        let book = Document::book(
            "Direct",
            locale,
            vec![Chapter::new("x.md", "", "Text.")],
            json!({"bodyText":{"hyphenation":{"enabled":false}}}),
        )?;
        let initial = book.resolved_styles()?;
        assert_eq!(initial.locale.as_ref(), locale);
        assert_eq!(initial.body.rtl, locale == "ar");
        assert_eq!(initial.body.cjk["wordBreak"] == "keep-all", locale == "ko");
        assert_eq!(book.with_config(json!({}))?.resolved_styles()?.locale, initial.locale);
        let reopened = Document::from_bundle(&book.to_bundle()?)?;
        assert_eq!(reopened.manifest(), book.manifest());
        assert_eq!(reopened.resolved_styles()?.body, initial.body);
        assert_eq!(reopened.resolved_styles()?.page.right_binding, initial.page.right_binding);
        // A more specific setting replaces this default.
        let temporary = book.with_config(json!({"locale":"de"}))?;
        assert_eq!(temporary.resolved_styles()?.locale.as_ref(), "de");
        assert_eq!(temporary.to_bundle()?, book.to_bundle()?);
    }
    Ok(())
}

#[test]
fn trim_defaults_follow_the_selected_edition_without_modifying_the_bundle() -> Result<()> {
    let source = files(
        json!({
            "version":1,"id":"atlas","name":"Atlas","locale":"en","configVersion":29,
            "markdown":{"en":"east.md","fr":"west.md"},
            "config":{"page":{"dpi":150,"sizePreset":"12x19","width":{"value":15,"unit":"cm"}}},
            "localized":{"fr":{"config":{"page":{"sizePreset":"84x108/16"}}}}
        }),
        &[("east.md", "The channel."), ("west.md", "La Manche.")],
    );
    let opts = OpenOptions { locale: Some("fr".into()), ..Default::default() };
    let book = opts.from_provider(Arc::new(source))?;
    let before = book.to_bundle()?;
    let sheet = postext_engine::Styles::for_document(&book)?;
    assert_eq!(sheet.page.width, 15. / 2.54 * 150.);
    assert_eq!(sheet.page.height, 260. / 25.4 * 150.);
    assert!(book.config()["page"].get("height").is_none());
    assert_eq!(before, book.to_bundle()?);
    let english = Document::from_bundle(&before)?;
    assert_eq!(postext_engine::Styles::for_document(&english)?.page.height, 19. / 2.54 * 150.);
    Ok(())
}
