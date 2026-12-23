//! Directive ownership is logical. Source positions belong to a revision.
use postext_engine::{BlockId, Document, Edit, Engine, Location, Result};
use serde_json::json;

fn engine() -> Result<Engine> {
    let mut engine = Engine::new();
    let face: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    for name in ["EB Garamond", "Open Sans"] {
        engine.register_font(name, face)?;
    }
    Ok(engine)
}

#[test]
fn surviving_sources_are_ordered_and_bounded_by_content() -> Result<()> {
    let raw = ":::space\n\n:::pagebreak\n\nA 🐚.\n\n:::space{lines=5}\n\n:::pagebreak\n\n:::space\n\n:::pagebreak\n\n:::space{lines=9}\n\n:::columnbreak\n\n:::space{lines=١.٥}\n\n:::space{lines=۰.۲۵}\n\nB.\n\n:::pagebreak";
    let p = Document::markdown(raw).parse(0)?;
    let [edge] = p.authored_boundaries() else { panic!("unexpected boundaries") };
    assert_eq!(edge.owner, BlockId { chapter: 0, index: 11 });
    assert_eq!(p.boundary_before(edge.owner.index), Some(edge));
    assert!(p.boundary_before(2).is_none());
    assert!(p.boundary_before(usize::MAX).is_none());
    assert!(edge.page_break());
    assert_eq!(edge.space_lines, 1.75);
    let ordinals = |ids: Vec<BlockId>| ids.iter().map(|id| id.index).collect::<Vec<_>>();
    assert_eq!(ordinals(edge.page_breaks().collect()), [4, 6]);
    assert_eq!(ordinals(edge.spaces().collect()), [9, 10]);
    for id in edge.spaces().chain(edge.page_breaks()) {
        let range = p.range(id.index).unwrap();
        let value = &raw[range.start.utf8..range.end.utf8];
        assert!(value.starts_with(":::"));
        assert_eq!(range.start.utf16, raw[..range.start.utf8].encode_utf16().count());
        assert_eq!(range.end.utf16, raw[..range.end.utf8].encode_utf16().count());
    }
    Ok(())
}

#[test]
fn only_the_first_fragment_of_a_long_paragraph_owns_a_boundary() -> Result<()> {
    let e = engine()?;
    let raw = format!("A.\n\n:::space{{lines=2}}\n\n{}\n\nLast.", ["Verse."; 35].join("\\\n"));
    let cfg = json!({"layout":{"layoutType":"single"},"page":{"width":240,"height":184,"dpi":72,
        "margins":{"top":20,"right":20,"bottom":20,"left":20}},
        "bodyText":{"fontSize":{"value":10,"unit":"pt"},"lineHeight":{"value":12,"unit":"pt"}}});
    let v = e.compose(&Document::markdown(raw.as_str()).with_config(cfg)?)?;
    let id = BlockId { chapter: 0, index: 2 };
    let edge = v.boundary_before(id).unwrap();
    let locations = v.locations(id);
    assert!(locations.len() >= 3);
    assert_eq!(v.fragment_boundary(locations[0]), Some(edge));
    assert!(locations[1..].iter().all(|&l| v.fragment_boundary(l).is_none()));
    assert!(v.fragment_boundary(Location { page: usize::MAX, fragment: 0 }).is_none());
    assert_eq!(
        v.pages()
            .flat_map(|p| p.fragments.iter().enumerate().map(move |(fragment, _)| Location { page: p.index, fragment }))
            .filter(|&l| v.fragment_boundary(l).is_some())
            .count(),
        1
    );
    Ok(())
}

#[test]
fn editing_a_word_or_a_boundary_rebinds_only_the_current_revision() -> Result<()> {
    let e = engine()?;
    let raw = "Harbour.\n\n:::space{lines=2}\n\nDawn.";
    let mut session = e.session(Document::markdown(raw))?;
    let v = session.compose()?;
    let id = BlockId { chapter: 0, index: 2 };
    let space = v.boundary_before(id).unwrap().spaces().next().unwrap();
    let before = v.source(space).unwrap();
    let prefix = "Café ";
    let local = session.edit(Edit::new(&v, 0, 0..0, prefix))?.snapshot;
    let now = local.source(space).unwrap();
    assert_eq!(now.start.utf8, before.start.utf8 + prefix.len());
    assert_eq!(now.start.utf16, before.start.utf16 + prefix.encode_utf16().count());
    assert_eq!(local.boundary_before(id), v.boundary_before(id));
    let change = session.edit(Edit::new(&local, 0, now.start.utf8..now.end.utf8, ":::pagebreak"))?.snapshot;
    let edge = change.boundary_before(id).unwrap();
    assert!(edge.page_break());
    assert_eq!(edge.page_breaks().next(), Some(space));
    assert_eq!(edge.spaces().len(), 0);
    assert_eq!(edge.space_lines, 0.);
    let fresh = e.compose(change.document())?;
    assert_eq!(fresh.boundary_before(id), Some(edge));
    assert!(change.pages().eq(fresh.pages()));
    assert_eq!(v.source(space), Some(before));
    assert_eq!(v.boundary_before(id).unwrap().space_lines, 2.);
    Ok(())
}
