//! Structural and physical invariants for the comic authoring API.
use postext_engine::{
    Error, Point, Rect, Result,
    comics::{Axis, Direction, Edge, Edges, Grid, Size, Split, merge_cells, move_divider, split_cell},
};

fn grid(dir: Direction, gutter: f64) -> Grid {
    Grid {
        frame: Rect::new(0., 0., 200., 120.),
        bleed: Rect::new(-8., -6., 218., 134.),
        direction: dir,
        row_gutter: gutter,
        column_gutter: gutter,
    }
}

#[test]
fn syntax_recovery_keeps_both_coordinates_and_sorts_diagnostics() -> Result<()> {
    let source = "🍎 | 43 / 70";
    let p = Split::parse(source)?;
    assert_eq!(p.tree.axis, Some(Axis::Columns));
    assert_eq!(p.issues.len(), 3);
    assert_eq!(p.issues[0].source.end.utf16, 3);
    assert_eq!(p.issues[0].source.end.utf8, 5);
    assert_eq!(p.issues[2].total, Some(113.));
    assert_eq!(p.tree.items[1].token.start.utf8, 7);
    assert_eq!(p.tree.items[1].token.start.utf16, 5);
    assert_eq!(p.tree.panels(), 3);
    assert_eq!(p.tree.to_string(), "* | 43 | 70");
    let over = Split::parse("80 / 80 / *")?;
    assert_eq!(over.tree.lines(), [[47.5; 2], [95.; 2]]);
    assert_eq!(over.issues[0].total, Some(160.));
    assert!(matches!(Split::parse("")?.tree.items[0].size, Size::Auto { implicit: true }));
    Ok(())
}

#[test]
fn a_drag_preserves_unrelated_tokens_including_spaces_and_percent_signs() -> Result<()> {
    let source = "30 [  30%|20%  | * ] / *";
    let value = move_divider(source, &[0], 0, 39., None)?;
    assert_eq!(value, "30 [  39%|11%  | * ] / *");
    assert_eq!(move_divider(source, &[7], 0, 40., None)?, source);
    assert_eq!(move_divider(source, &[0], usize::MAX, 0., None)?, source);
    assert_eq!(move_divider("34 / *", &[], 0, 43.25, None)?, "43.3 / *");
    assert_eq!(move_divider("34 / *", &[], 0, -2., Some(99.5))?, "5~95 / *");
    assert_eq!(move_divider("30~60 / *", &[], 0, 90., None)?, "65~95 / *");
    assert!(matches!(move_divider(source, &[], 0, f64::NAN, None), Err(Error::Configuration(_))));
    assert_eq!(split_cell("34 / *", &[0], Axis::Columns)?, "34 [* | *] / *");
    assert_eq!(merge_cells("34 [* | *] / *", &[0], 0)?, "34 / *");
    Ok(())
}

#[test]
fn handle_constraints_cover_both_sides_of_a_slanted_gutter() -> Result<()> {
    let p = Split::parse("30~60 / *")?;
    let g = grid(Direction::Ltr, 8.).layout(&p.tree, |_| Edges::NONE)?;
    assert_eq!(g.lines[0].limits, [5., 65.]);
    let line = &g.lines[0];
    let [a, b] = line.segment;
    let centre = Point::new((a.x + b.x) / 2., (a.y + b.y) / 2.);
    assert_eq!(g.hit(centre), None);
    let at = |delta: f64| {
        let len = (b.x - a.x).hypot(b.y - a.y);
        g.hit(Point::new(centre.x - delta * (b.y - a.y) / len, centre.y + delta * (b.x - a.x) / len))
    };
    assert_eq!(at(-4.1), Some(0));
    assert_eq!(at(3.9), None);
    assert_eq!(at(4.1), Some(1));
    Ok(())
}

#[test]
fn logical_order_survives_reflection_and_bleed_stops_at_an_internal_edge() -> Result<()> {
    let p = Split::parse("30 | * [50 / *]")?;
    assert!(p.issues.is_empty());
    let g = grid(Direction::Rtl, 4.).layout(&p.tree, |i| if i == 0 { Edges::ALL } else { Edges::NONE })?;
    assert_eq!(g.cells[0].path, [0]);
    assert_eq!(g.cells[1].path, [1, 0]);
    assert_eq!(g.cells[2].path, [1, 1]);
    assert_eq!(g.cells[0].bounds, Rect::new(142., -6., 68., 134.));
    assert_eq!(g.cells[1].bounds, Rect::new(0., 0., 138., 58.));
    assert_eq!(g.cells[0].touches.iter().collect::<Vec<_>>(), [Edge::Top, Edge::Bottom, Edge::Right]);
    assert_eq!(g.hit(Point::new(140., 30.)), None);
    assert_eq!(g.hit(Point::new(208., 25.)), Some(0));
    assert_eq!(Direction::Rtl.edge("start"), Some(Edge::Right));
    assert_eq!(Direction::Ltr.edge("end"), Some(Edge::Right));
    Ok(())
}

#[test]
fn excessive_gutters_and_zero_cells_cannot_capture_a_page() -> Result<()> {
    let p = Split::parse("0 / 0 / 0")?;
    let g = grid(Direction::Ltr, 9.).layout(&p.tree, |_| Edges::NONE)?;
    assert!(g.cells[0].polygon.is_empty());
    assert_eq!(g.hit(Point::new(20., 50.)), Some(2));
    assert_eq!(g.hit(Point::ZERO), None);
    let mut bad = grid(Direction::Rtl, 0.);
    bad.frame.x = f64::INFINITY;
    assert!(matches!(bad.layout(&p.tree, |_| Edges::ALL), Err(Error::Layout(_))));
    Ok(())
}

#[test]
fn generated_dividers_round_trip_and_mirror_the_hit_target() -> Result<()> {
    for i in (10..=90).step_by(5) {
        for j in (10..=90).step_by(5) {
            let text = format!("{i}~{j}% | *");
            let parsed = Split::parse(&text)?;
            let again = Split::parse(&parsed.tree.to_string())?;
            assert_eq!(parsed.tree.lines(), again.tree.lines());
            let left = grid(Direction::Ltr, 6.).layout(&parsed.tree, |_| Edges::NONE)?;
            let right = grid(Direction::Rtl, 6.).layout(&parsed.tree, |_| Edges::NONE)?;
            for k in 0..=20 {
                let p = Point::new(k as f64 * 10., 55.);
                assert_eq!(left.hit(p), right.hit(Point::new(200. - p.x, p.y)), "{i} {j} {k}");
            }
            let a = split_cell(&text, &[0], Axis::Rows)?;
            let back = merge_cells(&a, &[0], 0)?;
            assert_eq!(Split::parse(&back)?.tree.lines(), parsed.tree.lines());
        }
    }
    Ok(())
}

#[test]
fn input_limits_are_structured_and_do_not_discard_ordinary_errors() {
    assert!(matches!(Split::parse(&"[".repeat(65)), Err(Error::Limit(_))));
    assert!(matches!(Split::parse(&"9".repeat(400)), Err(Error::Limit(_))));
    assert!(matches!(
        Split::parse(&[format!("1{}", "0".repeat(307)), format!("1{}", "0".repeat(307))].join("/")),
        Err(Error::Limit(_))
    ));
    let p = Split::parse("32~ [* /*] / 70").unwrap();
    assert_eq!(p.issues.len(), 3);
    assert!(p.issues[0].message.contains("slant"));
    assert!(p.issues[1].message.contains("axis"));
    assert_eq!(p.issues[2].total, Some(102.));
}
