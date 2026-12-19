use postext_engine::{CancellationToken, Dictionary, Engine, Error, Languages, OpenOptions, Stage};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;
const PROJECT: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

#[test]
fn independent_workers_share_resolved_immutable_inputs() {
    let engine = Engine::new();
    let doc = engine.open(PROJECT).unwrap();
    let mut tasks = Vec::new();
    for _ in 0..4 {
        let e = engine.clone();
        let d = doc.clone();
        tasks.push(std::thread::spawn(move || {
            let view = e.compose(&d).unwrap();
            let styles = d.resolved_styles().unwrap();
            let mut worker = e;
            let en = worker.languages().dictionary("en-US").unwrap().unwrap();
            (view, styles, en)
        }));
    }
    let (a, styles, en) = tasks.pop().unwrap().join().unwrap();
    for task in tasks {
        let (b, c, d) = task.join().unwrap();
        assert!(a.pages().eq(b.pages()));
        assert!(Arc::ptr_eq(&styles, &c));
        assert!(Arc::ptr_eq(&en, &d));
        assert!(std::ptr::eq(a.fonts().iter().next().unwrap().1, b.fonts().iter().next().unwrap().1));
    }
    let edit = doc.replace(0, 0..0, "A preface.\n\n").unwrap();
    assert!(Arc::ptr_eq(&styles, &edit.resolved_styles().unwrap()));
    assert!(!Arc::ptr_eq(&styles, &engine.open(PROJECT).unwrap().resolved_styles().unwrap()));
    assert!(engine.fonts().is_empty());
}

#[test]
fn custom_dictionaries_do_not_escape_their_owner() {
    let mut common = Languages::new();
    let mut a = common.clone();
    let mut b = common.clone();
    let dictionary = common.dictionary("en").unwrap().unwrap();
    assert!(Arc::ptr_eq(&dictionary, &a.dictionary("en-US").unwrap().unwrap()));
    a.register("en", Dictionary::new("a1b", 1, 1).unwrap());
    assert!(!Arc::ptr_eq(&dictionary, &a.dictionary("en").unwrap().unwrap()));
    assert!(Arc::ptr_eq(&dictionary, &b.dictionary("en").unwrap().unwrap()));
    assert_eq!(common.word_breaks("ภาษาไทย").unwrap(), b.word_breaks("ภาษาไทย").unwrap());
}

#[test]
fn cancelling_during_font_resolution_does_not_publish_a_partial_library() {
    let e = Engine::new();
    let d = e.open(PROJECT).unwrap();
    let token = CancellationToken::new();
    let mut events = vec![];
    let result = e.compose_with(&d, &token, |p| {
        events.push((p.stage, p.completed, p.total));
        if p.stage == Stage::Resources && p.completed == 1 {
            token.cancel()
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(events, [(Stage::Resources, 0, Some(3)), (Stage::Resources, 1, Some(3))]);
    let v = e.compose(&d).unwrap();
    assert_eq!(v.fonts().len(), 3);
    let mut seen = vec![];
    e.session_with(d, &CancellationToken::new(), |p| seen.push(p.completed)).unwrap();
    assert_eq!(seen, [0, 3]);
}

#[test]
fn a_permissive_result_cannot_mask_a_later_strict_error() {
    let preset = json!({"name":"Example","version":1,"id":"edition","locale":"en","markdown":"a.md",
        "fonts":[{"name":"Private","variants":[{"weight":400,"file":"missing.ttf"}]}]});
    let provider = BTreeMap::from([
        ("preset.json".to_owned(), Arc::<[u8]>::from(preset.to_string().into_bytes())),
        ("a.md".to_owned(), Arc::from("Body text.".as_bytes())),
    ]);
    let d = OpenOptions::default().from_provider(Arc::new(provider)).unwrap();
    let mut e = Engine::new();
    e.register_font("EB Garamond", ROMAN).unwrap();
    assert!(e.compose(&d).unwrap().diagnostics().iter().any(|d| d.code == "font-resource"));
    e.options_mut().strict_fonts = true;
    assert!(e.session(d.clone()).is_err());
    e.options_mut().project_fonts = false;
    assert!(e.session(d).is_ok());
}
