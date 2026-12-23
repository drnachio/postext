//! The historical local-fence setting is independent of page capacity.
use postext_engine::{Chapter, Document, Edit, Engine};
use serde_json::json;

fn book(kind: &str, flow: bool, text: &str) -> Document {
    let pt = |value| json!({"unit":"pt","value":value});
    let config = json!({
        "page":{"dpi":72,"width":pt(540),"height":pt(162),
            "margins":{"top":pt(20),"bottom":pt(20),"left":pt(20),"right":pt(20)}},
        "layout":{"layoutType":kind,"columnCount":3,"gutterWidth":pt(12),"flowColumns":flow},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"Open Sans","fontSize":pt(10),"lineHeight":pt(13),
            "textAlign":"left","firstLineIndent":pt(0),"paragraphSpacing":false,"hyphenation":{"enabled":false}},
        "headings":{"balancing":{"enabled":false}}
    });
    Document::book("Columns", "en", vec![Chapter::new("x.md", "", text)], config).unwrap()
}

fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("Open Sans", include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf").as_slice())
        .unwrap();
    e
}

#[test]
fn disabling_local_groups_still_uses_every_principal_column() {
    let source = (1..=44).map(|i| format!("Shore {i} coast.")).collect::<Vec<_>>().join("\n\n");
    let e = engine();
    for (kind, count, pages) in [("single", 1, 5), ("double", 2, 3), ("multiple", 3, 2)] {
        let control = e.compose(&book(kind, true, &source)).unwrap();
        let mut session = e.session(book(kind, false, &source)).unwrap();
        let a = session.compose().unwrap();
        assert_eq!(a.page_count(), pages, "{kind}");
        assert_eq!(a.page(0).unwrap().columns.len(), count);
        for col in a.page(0).unwrap().columns.iter() {
            assert_eq!(col.fragments.len(), 9);
        }
        for (one, two) in a.pages().zip(control.pages()) {
            assert_eq!(one.fragments, two.fragments);
            assert_eq!(one.columns, two.columns);
        }
        let at = source.find("Shore 5").unwrap();
        let b = session.edit(Edit::new(&a, 0, at..at, "New context.\n\n")).unwrap().snapshot;
        let fresh = e.compose(&book(kind, true, &source.replace("Shore 5", "New context.\n\nShore 5"))).unwrap();
        assert_eq!(b.page_count(), fresh.page_count());
        for (one, two) in b.pages().zip(fresh.pages()) {
            assert_eq!(one.fragments, two.fragments);
            assert_eq!(one.columns, two.columns);
        }
    }
}

#[test]
fn a_note_keeps_its_anchor_in_the_second_column_under_either_setting() {
    let start = "By the sea.\n\n".repeat(10);
    let source = format!("{start}A light[^l].\n\nTwo ships.\n\n[^l]: At the coast.");
    for flow in [true, false] {
        let view = engine().compose(&book("double", flow, &source)).unwrap();
        let p = view.page(0).unwrap();
        let note = p.fragments.iter().find(|f| matches!(f.role, postext_engine::vdt::Role::Note(_))).unwrap();
        assert_eq!(note.column, 1);
        assert!(note.bounds.x >= p.columns[1].bounds.x);
    }
}

#[path = "principal_columns/side.rs"]
mod side;

#[path = "principal_columns/direct_notes.rs"]
mod direct_notes;
