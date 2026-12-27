//! Books saved with older rules, and archives that lost their end.
use postext_engine::{Document, OpenOptions, ResourceProvider, Result};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

const LANTERN: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
/// Stamp, language, settings, text and the settings that 1.x gives them.
/// Written from the generated cases of rust/migration/stamp-cases.py.
const CASES: &str = include_str!("../../../migration/old-stamps.json");

#[test]
fn an_older_stamp_keeps_the_rules_that_the_text_needs() -> Result<()> {
    let cases: Vec<(Value, String, Value, String, Value)> = serde_json::from_str(CASES).unwrap();
    assert!(cases.len() > 600);
    for (stamp, locale, config, text, expected) in cases {
        let mut manifest =
            json!({"version":1,"id":"stamp","name":"Stamp","locale":locale,"config":config,"markdown":"one.md"});
        if !stamp.is_null() {
            manifest["configVersion"] = stamp.clone();
        }
        let mut files: BTreeMap<String, Arc<[u8]>> = BTreeMap::new();
        files.insert("preset.json".into(), manifest.to_string().into_bytes().into());
        files.insert("one.md".into(), text.as_bytes().into());
        let files: Arc<dyn ResourceProvider> = Arc::new(files);
        let doc = OpenOptions::default().from_provider(files)?;
        assert_eq!(*doc.config(), expected, "{stamp} {text:?}");
    }
    Ok(())
}

#[test]
fn an_archive_without_its_end_is_refused() {
    assert!(Document::from_bundle(LANTERN).is_ok());
    let step = LANTERN.len() / 97;
    for end in (0..LANTERN.len()).step_by(step).chain([LANTERN.len() - 1]) {
        assert!(Document::from_bundle(&LANTERN[..end]).is_err(), "{end} bytes");
    }
}
