//! Public SDK test. Run the compiled executable with an empty PATH,
//! absent POSTEXT_BIN and a read-only working directory.
use postext::{
    Document, Engine,
    engine::{Error, Position},
};

#[test]
fn memory_model_needs_no_client_or_font() -> postext::engine::Result<()> {
    let e = Engine::new();
    let md = "First.\r\n\r\nA 😀 note.";
    let input = Document::markdown(md);
    let reopened = e.open(input.to_bundle()?)?;
    assert_eq!(reopened.chapter(0).unwrap().source.text(), md);
    let pos = md.find('😀').unwrap();
    assert!(matches!(reopened.offset(Position::new(0, pos + 1)), Err(Error::InvalidPosition)));
    assert!(matches!(e.open(&[0x80_u8][..]), Err(Error::Manifest(_))));
    assert!(e.fonts().is_empty());
    Ok(())
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn direct_calls_are_transactional_and_share_immutable_faces() -> postext::engine::Result<()> {
    use postext::{
        CancellationToken, Edit,
        engine::{Affinity, FontId, Stage},
    };
    let engine = Engine::with_bundled_fonts()?;
    assert_eq!(engine.fonts().len(), 9);
    let a: FontId = engine.fonts().select("Open Sans", 600, false).unwrap();
    let other = Engine::with_bundled_fonts()?;
    assert!(std::sync::Arc::ptr_eq(engine.fonts().get(a).unwrap().bytes(), other.fonts().get(a).unwrap().bytes()));
    let mut session = engine.session(Document::markdown("A blue sea."))?;
    let token = CancellationToken::new();
    let mut pages = 0;
    let snapshot = session.compose_with(&token, |p| {
        if p.stage == Stage::Page {
            pages += 1;
        }
    })?;
    assert!(pages > 0);
    let pos = Position::new(0, 2);
    let caret = snapshot.caret(pos, Affinity::Downstream).unwrap();
    assert_eq!(caret.position(), pos);
    let local = Edit::utf16(&snapshot, 0, 2..6, "warm")?;
    let stop = CancellationToken::new();
    stop.cancel();
    assert!(matches!(session.edit_with(local.clone(), &stop, |_| {}), Err(Error::Cancelled)));
    let change = session.edit(local.clone())?;
    assert_eq!(change.snapshot.revision(), 1);
    assert!(!change.damage.is_empty());
    assert!(matches!(session.edit(local), Err(Error::StaleRevision)));
    assert_eq!(snapshot.document().chapter(0).unwrap().source.text(), "A blue sea.");
    let current = session.snapshot().unwrap();
    let full = engine.compose(current.document())?;
    assert_eq!(current.page(0), full.page(0));
    assert_eq!(current.preflight()?, full.preflight()?);
    #[cfg(feature = "publication")]
    for fmt in [postext::Format::Svg, postext::Format::Html, postext::Format::Epub] {
        assert!(current.export(fmt)?.bytes == full.export(fmt)?.bytes)
    }
    Ok(())
}
