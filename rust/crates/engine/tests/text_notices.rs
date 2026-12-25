//! Findings of the lines, names, written forms, contents and settings.
use postext_engine::{
    CancellationToken, Document, Engine, Error, Result, Snapshot,
    quality::{NameProblem, Written},
};
use serde_json::{Value, json};

fn compose(text: &str, change: impl FnOnce(&mut Value)) -> Result<Snapshot> {
    let source: Value = serde_json::from_str(include_str!("../../../migration/composed/reflow.json")).unwrap();
    let mut config = source["config"].clone();
    config["page"]["height"]["value"] = 224.into();
    change(&mut config);
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(family, &include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf")[..])?;
    }
    engine.compose(&Document::markdown(text).with_config(config)?)
}

#[test]
fn names_point_to_the_mark_that_has_them() -> Result<()> {
    let text = "Alba.\n\nLa :span[mar]{style=ola} y :ref{id=\"isla\"}, con nota[^una].\n\n[^dos]: Suelta.";
    let view = compose(text, |_| ())?;
    let found = view.name_notices();
    let has = |problem: NameProblem, name: &str, mark: &str| {
        let n = found.iter().find(|n| n.problem == problem).unwrap_or_else(|| panic!("{problem:?} in {found:?}"));
        assert_eq!(&*n.name, name);
        assert!(text[n.source.bytes()].contains(mark), "{}", &text[n.source.bytes()]);
        // A note that nothing calls is on no page.
        assert_eq!(n.page, (problem != NameProblem::UnusedNote).then_some(0));
    };
    has(NameProblem::UnknownCharacterStyle, "ola", "ola");
    has(NameProblem::UnknownReference, "isla", "isla");
    has(NameProblem::UndefinedNote, "una", "[^una]");
    has(NameProblem::UnusedNote, "dos", "Suelta");
    assert_eq!(found.len(), 4);
    Ok(())
}

#[test]
fn a_ladder_of_hyphens_names_its_lines_and_can_be_allowed() -> Result<()> {
    let text = "Extraordinariamente responsabilidades internacionalización. ".repeat(12);
    let ladders = |rule: &str| -> Result<Vec<_>> {
        let view = compose(&text, |config| {
            config["locale"] = "es".into();
            config["bodyText"]["textAlign"] = "justify".into();
            config["bodyText"]["hyphenation"] =
                json!({"enabled": true, "locale": "es", "maxConsecutive": 1, "ladders": rule});
        })?;
        Ok(view.line_notices().into_iter().filter(|n| n.fault.code() == "hyphenLadder").collect())
    };
    let found = ladders("warn")?;
    assert!(!found.is_empty());
    for n in &found {
        assert!(n.lines.len() > 1 && n.lines.iter().all(|line| line.ends_with('-')), "{:?}", n.lines);
        assert!(n.source.is_some());
    }
    assert!(ladders("allow")?.is_empty());
    Ok(())
}

#[test]
fn converted_forms_and_settings_are_told_apart() -> Result<()> {
    let text = "Alba.\n\n* * *\n\nVer <https://example.org>.";
    let view = compose(text, |config| config["bodyText"]["stacks"] = "warm".into())?;
    let forms: Vec<_> = view.written_notices().into_iter().map(|n| (n.form, &text[n.source.bytes()])).collect();
    assert_eq!(forms.len(), 2);
    assert_eq!(forms[0], (Written::SectionBreak, "* * *"));
    assert_eq!(forms[1].0, Written::Autolink);
    let settings = view.setting_notices();
    let align = settings.iter().find(|n| n.path == "bodyText.stacks").unwrap();
    assert_eq!((align.value.as_str(), align.suggestion.as_deref()), ("warm", None));
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(matches!(view.written_notices_with(&cancel), Err(Error::Cancelled)));
    assert!(matches!(view.name_notices_with(&cancel), Err(Error::Cancelled)));
    Ok(())
}

#[test]
fn a_language_without_a_dictionary_and_a_term_without_an_entry_are_reported() -> Result<()> {
    let view = compose("Sněží na :gls{hora}.\n\n:::terms\nles:\n  term: Les\n:::", |config| {
        config["locale"] = "cs".into();
        config["bodyText"]["hyphenation"] = json!({"enabled": true});
        config["glossary"] = json!({"enabled": true});
    })?;
    let found = |code: &str| view.diagnostics().iter().find(|d| d.code == code).and_then(|d| d.details.clone());
    assert_eq!(found("hyphenationFallback").unwrap()["locale"], "cs");
    assert_eq!(found("glossaryUndefinedTerm").unwrap()["id"], "hora");
    Ok(())
}
