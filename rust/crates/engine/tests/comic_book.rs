//! Actual pagination of authored script pages, including retained edits.
use postext_engine::{
    CancellationToken, DesignRole, Document, Edit, Engine, Error, FontFallback, Result, comics::Side, vdt::BlankReason,
};
use serde_json::json;

const ONE: &str = ":::page\n::panel\nAlex: Hi!\n:::";
const PAIR: &str = ":::page{spread split=\"25 | 50 | *\" gutter=2mm}\n::panel\n::panel\nAlex: Across the sea.\n::panel\ncaption: Sunset.\n:::";
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font(
        "Comic Neue",
        include_bytes!("../../../../apps/web/public/presets/pepper-carrot/fonts/ComicNeue-Regular.woff2").as_slice(),
    )
    .unwrap();
    e
}
fn book(text: &str, right: bool, running: bool) -> Result<Document> {
    Document::markdown(text).with_config(json!({
        "page":{"binding":if right{"right"}else{"left"},"sizePreset":"17x24","dpi":144,
            "margins":{"mirror":true,"left":{"value":22,"unit":"mm"},"right":{"value":8,"unit":"mm"}}},
        "bodyText":{"fontFamily":"Comic Neue","hyphenation":{"enabled":false}},
        "comics":{"lettering":{"fontFamily":"Comic Neue"},"runningHeads":running},
        "layout":{"layoutType":"double"}}))
}

#[test]
fn dedicated_sheet_owns_one_fragment_and_returns_to_body_columns() -> Result<()> {
    let e = engine();
    let raw = format!("Before.\n\n:::pagebreak\n\n{ONE}\n\n:::pagebreak\n\nAfter.");
    for running in [true, false] {
        let doc = e.compose(&book(&raw, false, running)?)?;
        assert_eq!(doc.page_count(), 3);
        assert_eq!(doc.pages().map(|p| p.columns.len()).collect::<Vec<_>>(), [2, 1, 2]);
        let p = doc.page(1).unwrap();
        assert_eq!(doc.design_role(1), Some(DesignRole::Comic));
        assert_eq!(!p.running.is_empty(), running);
        assert_eq!(p.number, 2);
        assert_eq!(p.content.x, p.bounds.width - (doc.page(0).unwrap().content.x + p.content.width));
        assert_eq!(p.fragments.len(), 1);
        let f = &p.fragments[0];
        let c = p.comic().unwrap();
        assert!(std::ptr::eq(f.comic().unwrap(), c));
        assert!(c.spread().is_none() && p.facing_page().is_none());
        assert_eq!(f.bounds, c.sheet().frame);
        assert_eq!(&raw[doc.page_source(1).unwrap().bytes()], ONE);
        let (b, g) = c.balloons().next().unwrap();
        assert_eq!(b.panel.index(), 0);
        assert_eq!(c.ink(0, b.index), Some(g));
        assert!(c.ink(1, 0).is_none());
        assert!(!g.glyphs().is_empty());
        for glyph in g.glyphs() {
            let source = doc.source_units(f.block, glyph.source()).unwrap();
            assert!(source.start.utf8 >= raw.find("Hi!").unwrap());
            assert!(!source.bytes().is_empty());
            assert!("Hi!".contains(&raw[source.bytes()]));
        }
        assert!(doc.diagnostics().iter().all(|d| d.code != "unsupported-directive"));
    }
    Ok(())
}

#[test]
fn even_spreads_share_the_uncut_board_in_either_binding() -> Result<()> {
    let e = engine();
    for right in [true, false] {
        let doc = e.compose(&book(PAIR, right, false)?)?;
        assert_eq!(doc.page_count(), 3);
        assert_eq!(doc.page(0).unwrap().blank_reason, Some(BlankReason::Parity));
        let p = doc.page(1).unwrap();
        let q = doc.page(2).unwrap();
        let a = p.comic().unwrap();
        let b = q.comic().unwrap();
        assert_eq!([p.number, q.number], [2, 3]);
        assert_eq!([p.facing_page(), q.facing_page()], [Some(2), Some(1)]);
        assert!(!p.fragments[0].last && q.fragments[0].last);
        let block = p.fragments[0].block;
        assert_eq!(q.fragments[0].block, block);
        assert_eq!(doc.locations(block).iter().map(|x| x.page).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(doc.page_source(1), doc.page_source(2));
        assert_eq!(a.sheet().side, Some(if right { Side::Right } else { Side::Left }));
        assert_ne!(a.sheet().side, b.sheet().side);
        assert!(std::ptr::eq(a.spread().unwrap(), b.spread().unwrap()));
        assert!(std::ptr::eq(a.text().panels(), b.text().panels()));
        assert_eq!(a.text().panels().len(), 2);
        for i in [1, 2] {
            assert!(std::ptr::eq(a.ink(i, 0).unwrap(), b.ink(i, 0).unwrap()));
        }
        assert!(a.ink(0, 0).is_none());
    }
    Ok(())
}

#[test]
fn an_edit_moves_a_whole_script_then_changes_only_its_dialogue() -> Result<()> {
    let e = engine();
    let raw = format!("One.\n\nTwo.\n\n{ONE}\n\n{PAIR}\n\nTail.");
    let mut session = e.session(book(&raw, false, true)?)?;
    let old = session.compose()?;
    let a = old.page_source(1).unwrap();
    let shifted = session.edit(Edit::new(&old, 0, 0..3, "Préface"))?.snapshot;
    let b = shifted.page_source(1).unwrap();
    assert_eq!(b.start.utf16, a.start.utf16 + 4);
    assert_eq!(b.start.utf8, a.start.utf8 + 5);
    assert_eq!(old.page(1).unwrap().comic(), shifted.page(1).unwrap().comic());
    let at = shifted.document().chapter(0).unwrap().source.text().find("Hi!").unwrap();
    let edited = session.edit(Edit::new(&shifted, 0, at..at + 2, "Hello"))?.snapshot;
    let full = e.compose(edited.document())?;
    assert!(full.pages().eq(edited.pages()));
    assert_eq!(full.diagnostics(), edited.diagnostics());
    assert_ne!(old.page(1).unwrap().comic(), edited.page(1).unwrap().comic());
    assert_eq!(old.page(3).unwrap().comic(), edited.page(3).unwrap().comic());
    assert_eq!(&raw[old.page_source(1).unwrap().bytes()], ONE);
    Ok(())
}

#[test]
fn cancelling_a_spread_edit_or_exceeding_the_limit_keeps_the_old_snapshot() -> Result<()> {
    let mut e = engine();
    e.options_mut().max_pages = 2;
    assert!(matches!(e.compose(&book(PAIR, false, false)?), Err(Error::Limit("pages"))));
    e.options_mut().max_pages = 3;
    let mut session = e.session(book(ONE, false, false)?)?;
    let old = session.compose()?;
    let stop = CancellationToken::new();
    let failed = session.edit_with(Edit::new(&old, 0, 0..ONE.len(), PAIR), &stop, |step| {
        if step.page.is_some_and(|p| p.comic().is_some()) {
            stop.cancel()
        }
    });
    assert!(matches!(failed, Err(Error::Cancelled)));
    assert_eq!(session.snapshot().unwrap().revision(), old.revision());
    assert!(session.snapshot().unwrap().pages().eq(old.pages()));
    let updated = session.edit(Edit::new(&old, 0, 0..ONE.len(), PAIR))?.snapshot;
    assert_eq!(updated.page_count(), 3);
    Ok(())
}

#[test]
fn missing_art_preserves_the_panel_and_font_policy_is_explicit() -> Result<()> {
    let raw = ONE.replace("::panel", "::panel{art=lost}");
    let doc = Document::markdown(raw)
        .with_config(json!({"bodyText":{"fontFamily":"Comic Neue"},"comics":{"lettering":{"fontFamily":"Absent"}}}))?;
    let mut e = engine();
    let proof = e.compose(&doc)?;
    assert!(proof.diagnostics().iter().any(|d| d.code == "missing-resource"));
    assert!(proof.diagnostics().iter().any(|d| d.code == "font-substitution"));
    assert!(proof.page(0).unwrap().comic().unwrap().sheet().panels[0].art.is_none());
    e.options_mut().strict_fonts = true;
    assert!(matches!(e.compose(&doc), Err(Error::MissingFont(_))));
    let mut library = e.fonts().clone();
    library.set_fallback(FontFallback::Declared);
    let doc = Document::markdown(ONE)
        .with_config(json!({"bodyText":{"fontFamily":"Unavailable"},"comics":{"lettering":{"fontFamily":"Absent"}}}))?;
    assert!(matches!(Engine::with_fonts(library).compose(&doc), Err(Error::MissingFont(_))));
    Ok(())
}
