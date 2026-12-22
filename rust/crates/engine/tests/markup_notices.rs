//! Source warnings for lines which actually reach a paragraph.
use postext_engine::{CancellationToken, Document, Edit, Engine, Error, Result, Session, quality::MarkupKind};
use serde_json::Value;

fn book(text: &str) -> Result<Session> {
    let source: Value = serde_json::from_str(include_str!("../../../migration/composed/reflow.json")).unwrap();
    let mut config = source["config"].clone();
    config["page"]["height"]["value"] = 224.into();
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(family, &include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf")[..])?;
    }
    engine.session(Document::markdown(text).with_config(config)?)
}

#[test]
fn literal_edits_relocate_both_units_and_leave_old_results_intact() -> Result<()> {
    let source = "Alba.\r\n\r\n  :::zona  \r\n::figure{x}\r\n\r\nFin.";
    let mut session = book(source)?;
    let before = session.compose()?;
    let old = before.markup_notices();
    assert_eq!(old.len(), 2);
    assert_eq!(old[0].kind, MarkupKind::UnknownDirective);
    assert_eq!(old[1].kind, MarkupKind::MalformedEmbed);
    assert_eq!(&source[old[0].source.bytes()], ":::zona");
    assert_eq!(&source[old[1].source.bytes()], "::figure{x}");
    let after = session.edit(Edit::new(&before, 0, 0..4, "Bahía 🌅"))?.snapshot;
    let new = after.markup_notices();
    assert_eq!(new, book(&source.replace("Alba", "Bahía 🌅"))?.compose()?.markup_notices());
    for (a, b) in old.iter().zip(&new) {
        assert_eq!(b.source.start.utf8, a.source.start.utf8 + "Bahía 🌅".len() - 4);
        assert_eq!(b.source.start.utf16, a.source.start.utf16 + "Bahía 🌅".encode_utf16().count() - 4);
    }
    let repaired = session.edit(Edit::new(&after, 0, new[1].source.bytes(), "Fin"))?.snapshot;
    assert_eq!(repaired.markup_notices(), new[..1]);
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(matches!(after.markup_notices_with(&cancel), Err(Error::Cancelled)));
    assert_eq!(before.markup_notices(), old);
    assert_eq!(after.markup_notices(), new);
    Ok(())
}

#[test]
fn a_split_paragraph_uses_the_physical_sheet_of_each_line() -> Result<()> {
    let text =
        format!("Alba.\n\n:::salto\n{}\n:::isla\n::figure{{x}}\n\nSur.", "Ría de Vigo y luz del mar. ".repeat(27));
    let view = book(&text)?.compose()?;
    let found = view.markup_notices();
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].page, Some(0));
    assert_eq!(found[1].page, Some(2));
    assert_eq!(found[2].page, Some(2));
    Ok(())
}

#[test]
fn code_and_pseudo_elements_are_prose_and_fences_use_ascii_boundaries() -> Result<()> {
    let text = "~~~text\n::resource{x}\n:::zone\n~~~\n\n> :::zone\n\n\\:::zone\n\n::before and ::after\n::figure\n::resource\n::figure{costa}\n:::año\n:::zona-\n:::zona-A\n:::bad_name\n:::badName\n:::module\n";
    let view = book(text)?.compose()?;
    assert_eq!(
        view.markup_notices().iter().map(|n| n.name.as_ref()).collect::<Vec<_>>(),
        ["resource", "figure", "a", "zona", "zona-"]
    );
    assert!(view.media_notices().is_empty());
    Ok(())
}
