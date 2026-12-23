//! Use the same grid and authored groups as the closing-prose comparison.
use super::{Rect, balance, book, engine, rows};
use postext_engine::{Edit, Snapshot, vdt::Role};

fn depth(view: &Snapshot, expected: f64) {
    assert!(view.statistics().converged);
    assert_eq!(view.page_count(), 1);
    let page = view.page(0).unwrap();
    assert_eq!(page.columns.len(), 2);
    for column in page.columns.iter() {
        assert_eq!(column.flow_bounds.height, expected);
    }
}

#[test]
fn closing_prose_counts_the_list_gap_without_requiring_ink_there() {
    for (count, height) in [(2, 52.), (8, 52.), (9, 65.)] {
        let src = format!("1. Sail\n2. Rope\n3. Anchor\n4. Oar\n\n:::columns{{count=2}}\n{}\n:::", rows(count));
        let view = engine().compose(&book(&src, balance())).unwrap();
        depth(&view, height);
        let page = view.page(0).unwrap();
        let tail = &page.fragments[3];
        assert_eq!(tail.column, 0);
        assert_eq!(tail.lines.last().unwrap().bounds.bottom(), 72.);
        assert_eq!(page.columns[0].used, 78.);
        assert_eq!(page.fragments[4].bounds.y, 20.);
        assert_eq!(page.fragments[4].column, 1);
    }
}

#[test]
fn closing_prose_keeps_a_heading_with_the_required_number_of_following_lines() {
    let src = format!("{}\n\n## The bay\n\n:::columns{{count=2 breaks=4}}\n{}\n:::", rows(4), rows(10));
    let at = src.find("breaks=4}\n").unwrap() + "breaks=4}\n".len();
    let mut cfg = balance();
    cfg["headings"]["fontFamily"] = "Open Sans".into();
    let mut session = engine().session(book(&src, cfg)).unwrap();
    let before = session.compose().unwrap();
    let edited = session.edit(Edit::new(&before, 0, at..at, "New context.\n\n")).unwrap().snapshot;
    for (view, height, column, bounds) in
        [(&before, 117., 1, Rect::new(276., 46., 244., 91.)), (&edited, 130., 0, Rect::new(20., 124., 244., 26.))]
    {
        depth(view, height);
        let page = view.page(0).unwrap();
        assert!(matches!(page.fragments[4].role, Role::Heading(_)));
        assert_eq!(page.fragments[4].column, column);
        assert_eq!(page.fragments[5].column, column);
        assert_eq!(page.fragments[5].bounds, bounds);
    }
}

#[test]
fn closing_prose_can_balance_above_a_note_from_an_earlier_paragraph() {
    for (count, height) in [(2, 26.), (3, 39.), (8, 52.), (26, 104.), (27, 117.)] {
        let src = format!("Road[^m].\n\n{}\n\n:::columns{{count=2}}\n{}\n:::\n\n[^m]: Next.", rows(2), rows(count));
        let view = engine().compose(&book(&src, balance())).unwrap();
        depth(&view, height);
        let page = view.page(0).unwrap();
        let note = page.notes().next().unwrap();
        assert_eq!(note.column, 0);
        assert_eq!(view.interchange_index(note), 0);
        assert_eq!(page.note_areas.len(), 1);
        assert!(page.note_areas[0].bounds.y >= page.columns[0].flow_bounds.bottom());
    }
}

#[test]
fn closing_prose_can_break_the_previous_group_to_fit_the_last_one() {
    let src = format!(":::columns{{count=2}}\n{}\n:::\n\n:::columns{{count=2}}\n{}\n:::", rows(5), rows(2));
    let view = engine().compose(&book(&src, balance())).unwrap();
    depth(&view, 26.);
    let page = view.page(0).unwrap();
    let frames: Vec<_> =
        page.fragments.iter().filter(|f| f.column_group().is_some()).map(|f| (f.block, f.bounds)).collect();
    assert_eq!(frames.len(), 3);
    assert_eq!(frames[0].0, frames[1].0);
    assert_ne!(frames[1].0, frames[2].0);
    assert_eq!(frames[0].1, Rect::new(20., 20., 244., 26.));
    assert_eq!(frames[1].1, Rect::new(276., 20., 244., 13.));
    assert_eq!(frames[2].1, Rect::new(276., 33., 244., 13.));
}
