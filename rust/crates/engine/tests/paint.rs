use postext_engine::{
    Brush, Color, Command, Document, Engine, Error, GlyphCache, Owner, Path, PathElement, Point, Rect, Snapshot,
    paint::{self, PaintOutput},
};
use std::sync::Arc;
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const BOOK: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
fn simple() -> Snapshot {
    let mut e = Engine::new();
    e.register_font("EB Garamond", ROMAN).unwrap();
    e.compose(&Document::markdown("An awesome office.\n\nAnother line.\n\n:::pagebreak\n\nA different page.")).unwrap()
}

#[test]
fn the_display_list_borrows_positioned_runs_and_replays_balanced_groups() {
    let view = simple();
    let mut count = 0usize;
    for page in view.pages() {
        let display = view.display_list(page.index).unwrap();
        let mut depth = 0;
        let mut current = None;
        let mut from_vdt = 0;
        display
            .replay(|command| -> Result<(), ()> {
                match command {
                    Command::Push(g) => {
                        if let Owner::Line(line, _) = g.owner {
                            current = Some((depth, line))
                        }
                        depth += 1;
                    }
                    Command::Pop => {
                        assert!(depth > 0);
                        depth -= 1;
                        if current.is_some_and(|(level, _)| level == depth) {
                            current = None
                        }
                    }
                    Command::Glyphs(group) => {
                        count += group.glyphs.len();
                        if let Some((_, Some(id))) = current {
                            let line = view.line(id).unwrap();
                            let original = line.line.run_glyphs(group.run).unwrap();
                            assert!(std::ptr::eq(original, group.glyphs));
                            assert_eq!(group.text, line.line.run_text(group.run).unwrap());
                            from_vdt += original.len();
                            for g in group.glyphs {
                                let matrix = group.placement(g);
                                assert_eq!(matrix.apply(Point::ZERO), group.origin + g.origin);
                                assert!(matrix.inverse().is_some());
                            }
                        }
                    }
                    _ => {}
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(depth, 0);
        let expected: usize = page.lines().map(|(_, l)| l.line.glyphs.len()).sum();
        assert_eq!(from_vdt, expected);
    }
    assert!(count > 20);
}

#[test]
fn culling_and_interruption_work_without_a_surface() {
    let view = simple();
    let page = view.page(0).unwrap();
    let (_, line) = page.lines().next().unwrap();
    let b = line.ink_bounds().unwrap();
    assert!(b.width > 1.0 && b.height > 1.0);
    let list = view.display_region(0, Rect::new(b.x, b.y, 1.0, 1.0)).unwrap();
    assert!(list.commands.len() < view.display_list(0).unwrap().commands.len());
    assert!(list.commands.iter().any(|c| matches!(c, Command::Glyphs(_))));
    assert!(view.display_region(0, Rect::new(-50.0, 0.0, 1.0, 1.0)).unwrap().commands.is_empty());
    assert!(view.display_region(0, Rect::new(0.0, f64::NAN, 1.0, 1.0)).is_err());
    assert!(matches!(view.display_list(200), Err(Error::InvalidPosition)));
    let mut count = 0;
    let err = view.paint(0, None, |_| {
        count += 1;
        if count == 3 { Err(Error::Cancelled) } else { Ok(()) }
    });
    assert_eq!(err, Err(Error::Cancelled));
    assert_eq!(count, 3);
}

#[test]
fn outline_cache_has_an_explicit_budget_and_preserves_design_axes() {
    let view = simple();
    let line = &view.page(0).unwrap().fragments[0].lines[0];
    let font = line.line.runs[0].font;
    let id = line.line.glyphs[0].id;
    let mut cache = GlyphCache::new(view.fonts(), 64 * 1024);
    let path = cache.outline(font, id).unwrap();
    assert!(matches!(path[0], PathElement::Move(_)));
    assert!(path.iter().any(|e| matches!(e, PathElement::Close)));
    assert!(Arc::ptr_eq(&path, &cache.outline(font, id).unwrap()));
    assert_eq!(cache.len(), 1);
    let mut packed = PaintOutput::default();
    cache.color_glyph(font, id, 0, Color::BLACK, &mut packed).unwrap();
    for g in line.line.glyphs.iter() {
        cache.outline(font, g.id).unwrap();
    }
    assert!(cache.bytes() <= 64 * 1024);
    cache.clear();
    assert!(cache.is_empty());
    assert_eq!(cache.bytes(), 0);
    let mut none = GlyphCache::new(view.fonts(), 0);
    assert_eq!(none.outline(font, id).unwrap(), path);
    assert!(none.is_empty());
    for (ops, coordinates) in
        [(vec![0], vec![0.0]), (vec![5], vec![]), (vec![0], vec![f32::NAN, 0.0]), (vec![4], vec![0.0])]
    {
        assert!(paint::contours(&ops, &coordinates).is_err());
    }
}

#[test]
fn image_and_table_ink_are_distinct_from_body_text() {
    let engine = Engine::new();
    let view = engine.compose(&engine.open(BOOK).unwrap()).unwrap();
    let mut figures = 0;
    let mut cells = 0;
    for page in view.pages() {
        view.paint(page.index, None, |op| {
            match op {
                Command::Image(_) => figures += 1,
                Command::Path(Path::Rect(_), Brush::Stroke(_, _)) => cells += 1,
                _ => {}
            }
            Ok(())
        })
        .unwrap();
    }
    assert_eq!(figures, 1);
    assert_eq!(cells, 6);
}
