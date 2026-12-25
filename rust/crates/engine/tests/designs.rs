//! A design taken from a book, written to a file and put on another.
use postext_engine::{
    CONFIG_VERSION, Chapter, Document, Engine, OpenOptions, Result,
    designs::{Design, DesignFile, DesignPart},
};
use serde_json::{Value, json};
use std::sync::Arc;

const FACE: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");

fn model(redistributable: bool) -> Result<Document> {
    let pt = |value: f64| json!({"value": value, "unit": "pt"});
    let config = json!({
        "locale": "es",
        "page": {"width": pt(200.), "height": pt(160.)},
        "bodyText": {"fontFamily": "Isla", "fontSize": pt(14.)},
        "print": {"customProfile": {"name": "Papel mate", "fileId": "profiles/a.icc"}},
    });
    let fonts = json!([{"name": "Isla", "redistributable": redistributable,
        "variants": [{"weight": 400, "style": "normal", "file": "fonts/isla.ttf"}]}]);
    let manifest = json!({"id": "model", "name": "Casa Norte", "version": 2, "locale": "es",
        "configVersion": CONFIG_VERSION, "chapters": [{"file": "a.md", "title": "A"}], "config": config, "fonts": fonts});
    let files = [("fonts/isla.ttf", FACE), ("profiles/a.icc", &b"icc"[..]), ("other.png", &b"x"[..])];
    let files = files.map(|(name, data)| (name.to_owned(), Arc::from(data)));
    OpenOptions::default().from_parts(manifest, vec![Chapter::new("a.md", "A", "Luz.")], files.into())
}

fn engine() -> Engine {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FACE).unwrap();
    engine.register_font("Open Sans", FACE).unwrap();
    engine
}

#[test]
fn a_design_file_sets_another_book_with_its_fonts() -> Result<()> {
    let taken = DesignFile::of(&model(true)?, DesignPart::ALL)?;
    assert!(taken.warnings.is_empty());
    let bytes = taken.to_bundle(None, Some("Una casa"), Some("es"))?;
    assert_eq!(bytes, taken.to_bundle(None, Some("Una casa"), Some("es"))?);
    let file = DesignFile::open(bytes.into(), None)?;
    assert!(!file.from_book);
    assert_eq!((file.name.as_str(), file.design.parts.len()), ("Casa Norte", DesignPart::ALL.len()));
    assert_eq!(file.files.keys().collect::<Vec<_>>(), ["fonts/isla.ttf", "profiles/papel-mate.icc"]);
    assert_eq!(file.design.config.get("locale"), None);
    assert_eq!(file.design.config.get("colorPalette"), None);

    let book = Document::markdown("# Sur\n\nMar y luz.").with_config(json!({"locale": "en"}))?;
    let set = book.with_design(&file, None)?;
    let view = engine().compose(&set)?;
    assert_eq!(view.page(0).unwrap().bounds.width, set_width(&model(true)?)?);
    assert_eq!(set.config()["locale"], "en");
    assert_eq!(&*set.file("design/profiles/papel-mate.icc")?, b"icc");
    // The build has the design and the project does not.
    assert_eq!(set.manifest()["config"], book.manifest()["config"]);
    assert!(set.file_names()?.iter().all(|name| !name.starts_with("design/")));
    let text = book.with_design(&file, Some(&[DesignPart::Text]))?;
    assert!(text.config()["page"].is_null() && text.config()["bodyText"]["fontFamily"] == "Isla");
    Ok(())
}

fn set_width(model: &Document) -> Result<f64> {
    Ok(engine().compose(model)?.page(0).unwrap().bounds.width)
}

#[test]
fn a_private_font_stays_and_other_files_are_refused() -> Result<()> {
    let taken = DesignFile::of(&model(false)?, &[DesignPart::Text])?;
    assert_eq!(taken.warnings.len(), 1);
    assert!(taken.files.is_empty());
    let whole = DesignFile::open(model(true)?.to_bundle()?.into(), None)?;
    assert!(whole.from_book && whole.files.len() == 2);

    let mut manifest: Value = json!({"id": "d", "name": "D", "version": 2, "configVersion": CONFIG_VERSION,
        "chapters": [], "config": {"bodyText": {"stacks": "avoid"}}, "design": {"parts": ["text", "unknown"]}});
    let pack = |manifest: &Value, extra: &[(&str, &[u8])]| {
        let mut files = std::collections::BTreeMap::new();
        files.insert("preset.json".to_owned(), Arc::from(manifest.to_string().into_bytes()));
        files.extend(extra.iter().map(|(name, data)| ((*name).to_owned(), Arc::from(*data))));
        OpenOptions::default().from_provider(Arc::new(files))?.to_bundle()
    };
    // Files written before 1.80 have the composition rules in the text part.
    let old = DesignFile::open(pack(&manifest, &[])?.into(), None)?;
    assert_eq!(old.design, Design { parts: vec![DesignPart::Text, DesignPart::Composition], ..old.design.clone() });
    let error = DesignFile::open(pack(&manifest, &[("a.js", b"x")])?.into(), None).unwrap_err();
    assert!(error.to_string().contains("a.js"));
    manifest["design"]["parts"] = json!([]);
    assert!(DesignFile::open(pack(&manifest, &[])?.into(), None).is_err());
    Ok(())
}
