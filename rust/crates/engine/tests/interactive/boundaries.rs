use super::pos;
use postext_engine::{Affinity, Chapter, Document, Engine, Highlight, Point, Result, Selection, Snapshot, Target};
use serde_json::json;

const PLEX: &[u8] =
    include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf");

fn view(s: &str, direction: &str, width: f64) -> Result<Snapshot> {
    let mut e = Engine::new();
    e.register_font("Plex Arabic", PLEX)?;
    let px = |n: f64| json!({"unit":"px","value":n});
    let config = json!({
        "direction":direction, "layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "page":{"width":px(width+40.),"height":px(740.),"margins":{"top":px(20.),"bottom":px(20.),"left":px(20.),"right":px(20.)}},
        "bodyText":{"fontFamily":"Plex Arabic","fontSize":px(25.),"lineHeight":px(42.),
            "firstLineIndent":px(0.),"textAlign":"justify","optimalLineBreaking":false,"hyphenation":{"enabled":false}}
    });
    e.compose(&Document::book("Atlas", "ar", vec![Chapter::new("one.md", "", s)], config)?)
}

fn check_hit(v: &Snapshot, p: Point, unit: usize) {
    let caret = v.caret_at(0, p).expect("missing caret");
    assert_eq!(caret.offset.utf16, unit);
    let hit = v.hit_test(0, p).expect("missing hit");
    assert!(matches!(hit.target,Target::Text(c) if c==caret), "{:?}", hit.target);
}

#[test]
fn the_side_of_a_shared_boundary_matters_even_at_the_same_embedding_parity() -> Result<()> {
    for (source, dir, needle, left, exact, right) in [
        ("كتاب ABC 2026 يعود المسافر", "rtl", "ABC", 13, 5, 5),
        ("ABC كتاب المسافر 2026 ABC", "ltr", "2026", 4, 4, 17),
        ("ABC كتاب المسافر 2026 ABC", "rtl", "ABC", 3, 0, 0),
    ] {
        for width in [296., 380., 652.] {
            let v = view(source, dir, width)?;
            let index = source.find(needle).unwrap();
            let at = v.caret(pos(index), Affinity::Downstream).unwrap();
            let p = at.center();
            check_hit(&v, p, exact);
            check_hit(&v, Point::new(p.x - 1e-5, p.y), left);
            check_hit(&v, Point::new(p.x + 1e-5, p.y), right);
            if index > 0 && dir == "rtl" {
                let other = v.caret(pos(index), Affinity::Upstream).unwrap();
                assert_ne!(other.center(), p);
                assert_eq!(other.position(), at.position());
            }
        }
    }
    Ok(())
}

#[test]
fn roundoff_at_a_justified_edge_does_not_make_the_margin_editable() -> Result<()> {
    let source = "يقول، «نعم!» يعود المسافر إلى بيته في المساء تتبعه الطيور عبر السهول الواسعة بين التلال البعيدة.";
    let v = view(source, "rtl", 296.)?;
    let at = v.caret(pos(source.find("بيته").unwrap() - 1), Affinity::Upstream).unwrap();
    let p = at.center();
    assert!((p.x - 20.).abs() < 1e-9, "{p:?}");
    check_hit(&v, p, at.offset.utf16);
    let outside = Point::new(p.x - 1e-6, p.y);
    assert!(v.caret_at(0, outside).is_none());
    assert!(v.hit_test(0, outside).is_none());
    assert!(v.nearest_caret(0, outside).is_some());
    Ok(())
}

#[test]
fn a_paint_band_borrows_the_three_directions_of_a_parenthesized_word() -> Result<()> {
    let source = "كتاب (ABC) جديد";
    let v = view(source, "rtl", 296.)?;
    let start = source.find('(').unwrap();
    let sel = Selection::new(pos(start), pos(start + 5));
    let regions = v.highlights(&[sel])?;
    assert_eq!(regions.iter().map(|p| p.rtl).collect::<Vec<_>>(), [true, false, true]);
    let mut paint = Highlight::regions(&regions);
    let first = paint.next().unwrap();
    assert_eq!(first.pieces.as_ptr(), regions.as_ptr());
    assert_eq!(first.pieces.len(), 3);
    assert!(paint.next().is_none());
    assert!((first.bounds.width - regions.iter().map(|p| p.bounds.width).sum::<f64>()).abs() < 1e-8);
    let both = v.visible_highlights(&[sel, sel], 0..1)?;
    assert_eq!(Highlight::regions(&both).map(|p| p.selection).collect::<Vec<_>>(), [0, 1]);
    let mut gap = regions.clone();
    gap[1].bounds.x += 0.1;
    assert_eq!(Highlight::regions(&gap).count(), 3);
    Ok(())
}
#[test]
fn mirrored_selection_regions_reverse_only_the_islands_of_each_horizontal_line() -> Result<()> {
    let source = "Αθήνα 4.0. الخرائط";
    let at = source.find("4.0.").unwrap();
    let sel = Selection::new(pos(at), pos(at + 4));
    let v = view(source, "rtl", 428.)?;
    let both = v.highlights(&[sel, Selection::new(sel.focus, sel.anchor)])?;
    let physical = Highlight::regions(&both).collect::<Vec<_>>();
    assert_eq!(physical.len(), 4);
    let flow = v.flow_regions(&both).collect::<Vec<_>>();
    assert_eq!(flow, [physical[1], physical[0], physical[3], physical[2]]);
    assert!(flow[0].bounds.x > flow[1].bounds.right());
    assert_eq!(flow[0].pieces.as_ptr(), physical[1].pieces.as_ptr());
    assert_eq!(v.flow_regions(&[]).count(), 0);
    let window = v.visible_highlights(&[sel], 0..1)?;
    assert!(v.flow_regions(&window).eq(flow[..2].iter().copied()));
    let other = view(source, "ltr", 428.)?;
    let boxes = other.highlights(&[sel])?;
    assert!(other.flow_regions(&boxes).eq(Highlight::regions(&boxes)));
    Ok(())
}
#[test]
fn the_first_selection_region_on_a_mirrored_page_stays_on_the_first_line() -> Result<()> {
    let row = "Αθήνα 4.0. الخرائط";
    let source = format!("{row}\n\n{row}");
    let v = view(&source, "rtl", 428.)?;
    let sel = Selection::new(pos(source.find("4.0.").unwrap()), pos(source.rfind("4.0.").unwrap() + 4));
    let pieces = v.highlights(&[sel])?;
    let physical = Highlight::regions(&pieces).collect::<Vec<_>>();
    let flow = v.flow_regions(&pieces).collect::<Vec<_>>();
    assert_eq!(flow.len(), physical.len());
    assert!(flow.len() >= 2);
    assert!(flow.first().unwrap().bounds.y < flow.last().unwrap().bounds.y);
    for (a, b) in flow.windows(2).map(|p| (&p[0], &p[1])) {
        if a.pieces[0].block == b.pieces[0].block {
            assert!(a.bounds.x > b.bounds.x)
        }
    }
    Ok(())
}
#[test]
fn overwide_digits_can_be_selected_but_cannot_be_clicked_beyond_the_sheet() -> Result<()> {
    for direction in ["ltr", "rtl"] {
        let source = "Book 12345678901234567890";
        let v = view(source, direction, 92.)?;
        let p = v.page(0).unwrap();
        let start = source.find('1').unwrap();
        let mut outside = 0;
        for i in start..=source.len() {
            let at = v.caret(pos(i), Affinity::Downstream).unwrap().center();
            if p.bounds.contains(at) {
                continue;
            }
            outside += 1;
            assert!(v.caret_at(0, at).is_none());
            assert!(v.hit_test(0, at).is_none(), "{direction} at {at:?}");
            assert!(v.chapter_position_at(0, at).is_none());
            assert!(v.nearest_caret(0, at).is_some());
        }
        assert!(outside > 0);
        let selected = v.highlights(&[Selection::new(pos(start), pos(source.len()))])?;
        assert!(selected.iter().any(|h| h.bounds.width > p.bounds.width));
    }
    Ok(())
}
