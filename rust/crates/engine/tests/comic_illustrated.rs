//! Authoring through complete panels with only font bytes and metadata.
use postext_engine::{
    CancellationToken, Error, Point, Rect, Result, Typesetter,
    comics::{
        Edge, FrameLayout, Paper, Picture, Script, Side, SpreadLayout,
        lettering::{
            Catalogue,
            panel::{Join, JoinMode, Letterer, Voice},
            placement::{ArtKind, PanelSide},
            sheet::*,
        },
    },
};
use serde_json::{Value, json};

fn worker() -> Result<Typesetter> {
    let mut t = Typesetter::default();
    t.register_font(
        "Comic Neue",
        include_bytes!("../../../../apps/web/public/presets/pepper-carrot/fonts/ComicNeue-Regular.woff2").as_slice(),
    )?;
    Ok(t)
}

fn script(source: &str) -> Script {
    Script::parse(source).unwrap().unwrap()
}

fn page() -> Result<FrameLayout> {
    FrameLayout::page(&Value::Null, "en", 96., Paper::slot(Rect::new(0., 0., 384., 192.)))
}

fn picture(id: &str) -> Option<Picture> {
    Picture::read(&json!({"id":id,"kind":"bitmap","file":"a.png","width":300,"height":200,
        "safeArea":{"x":0.2,"y":0.1,"width":0.3,"height":0.1}}))
}

#[test]
fn mirrored_art_has_page_relative_anchors_pins_and_clearance() -> Result<()> {
    let source = script(":::page\n::panel{art=portrait mirror}\nA{at=\"20% 30%\" tail=left join=no}: Here!\n:::");
    let layout = page()?;
    let sheet = layout.layout(&source, 0, picture)?;
    let b = Catalogue::resolve(&Value::Null, "en", sheet.dpi)?;
    let placement = &sheet.panels[0].art.as_ref().unwrap().placement;
    assert!(placement.mirrored);
    let lookup = |key: &str| {
        assert_eq!(key, "portrait");
        ArtNotes::read(&json!({
            "anchors":[{"id":"A","x":0.75,"y":0.65,"head":{"x":0.75,"y":0.55}},
                {"id":"sfx","x":0.95,"y":0.6}],
            "faces":[{"x":0.3,"y":0.25,"width":0.15,"height":0.12}],
            "avoid":[{"x":0.8,"y":0.75,"width":0.1,"height":0.05}]
        }))
    };
    let mut seen = false;
    let text = SheetPlan::new(&source, &sheet, &layout, &b).compose_with(
        &mut worker()?,
        &mut Letterer::default(),
        lookup,
        &CancellationToken::new(),
        |area, items, policy| {
            seen = true;
            assert_eq!(area.anchors.len(), 2);
            assert!(area.anchors[0].visible);
            assert_eq!(area.anchors[0].mouth, placement.point(Point::new(0.75, 0.65)));
            assert_eq!(area.anchors[0].head, Some(placement.point(Point::new(0.75, 0.55))));
            assert_eq!(area.faces.len(), 1);
            assert_eq!(area.avoid.iter().map(|r| r.guard).collect::<Vec<_>>(), [false, true, true]);
            assert_eq!(area.soft.len(), 2);
            assert_eq!(area.soft[1].owner.as_deref(), Some("bystander face 0"));
            let o = &items[0].options;
            assert_eq!(o.pin, Some(placement.point(Point::new(0.2, 0.3))));
            assert_eq!(o.voice, Voice::Side(PanelSide::Edge(Edge::Right)));
            assert_eq!(o.join, Join::Mode(JoinMode::Separate));
            assert_eq!(policy.group_base, 0);
        },
    )?;
    assert!(seen);
    assert_eq!(text.panel(0).unwrap().balloons().len(), 1);
    Ok(())
}

#[test]
fn protect_the_art_of_a_later_unlettered_panel_beneath_an_inset() -> Result<()> {
    let s = script(
        ":::page{split=\"* | *\" gutter=0}\n::panel\nA{break}: Look.\n::panel{art=b}\n::panel{inset=\".2 .2 .3 .3\"}\n:::",
    );
    let layout = page()?;
    let sheet = layout.layout(&s, 4, picture)?;
    let b = Catalogue::resolve(&Value::Null, "en", 96.)?;
    let notes = |_: &str| ArtNotes::read(&json!({"faces":[{"x":0.35,"y":0.35,"width":0.15,"height":0.15}]}));
    let text = SheetPlan::new(&s, &sheet, &layout, &b).compose_with(
        &mut worker()?,
        &mut Letterer::default(),
        notes,
        &CancellationToken::new(),
        |p, _, _| {
            assert_eq!(p.foreign_art.len(), 2);
            assert_eq!(p.foreign_art[0].kind, ArtKind::Face);
            assert_eq!(p.foreign_art[1].kind, ArtKind::Guard);
            for art in &p.foreign_art {
                assert_eq!(art.within, sheet.panels[1].polygon);
                assert_eq!(art.under.as_slice(), std::slice::from_ref(&sheet.panels[2].polygon));
            }
        },
    )?;
    assert_eq!(text.panels().len(), 1);
    assert!(text.panel(1).is_none());
    Ok(())
}

#[test]
fn visits_can_cancel_and_an_interrupted_result_is_never_returned() -> Result<()> {
    let s = script(":::page\n::panel{art=a}\nA: Gone.\n:::");
    let layout = page()?;
    let sheet = layout.layout(&s, 0, picture)?;
    let b = Catalogue::resolve(&Value::Null, "en", 96.)?;
    let cancel = CancellationToken::new();
    let mut plan = SheetPlan::new(&s, &sheet, &layout, &b);
    let mut t = worker()?;
    let mut cache = Letterer::default();
    let lookup = |_: &str| Ok(ArtNotes::default());
    let res = plan.compose_with(&mut t, &mut cache, lookup, &cancel, |p, _, _| {
        assert_eq!(p.soft.len(), 1);
        assert_eq!(p.soft[0].weight, None);
        cancel.cancel();
    });
    assert!(matches!(res, Err(Error::Cancelled)));
    let res =
        plan.compose_with(&mut t, &mut cache, |_| panic!("cancelled before lookup"), &cancel, |_, _, _| unreachable!());
    assert!(matches!(res, Err(Error::Cancelled)));
    plan.policy.limits.units = 1;
    assert!(matches!(plan.compose(&mut t, &mut cache, lookup), Err(Error::Limit(_))));
    assert!(ArtNotes::read(&json!({"anchors":[{"id":"a","x":1}]})).is_err());
    assert!(ArtNotes::read(&json!({"avoid":4})).is_err());
    assert!(ArtNotes::read(&json!({"faces":[{"x":0,"y":0,"width":-1,"height":8}]})).is_err());
    Ok(())
}

#[test]
fn shared_panels_can_relocate_while_neighbours_are_rechecked() -> Result<()> {
    let layout = page()?;
    let b = Catalogue::resolve(&Value::Null, "en", 96.)?;
    let mut t = worker()?;
    let mut cache = Letterer::default();
    let mut compose = |prefix: &str, word: &str, left: &str| {
        let s = script(&format!(
            ":::page{{split=\"10 | * | *\" gutter=0}}\n{prefix}::panel\nA{{at=\"{left} 50%\" break}}: {word}\n::panel\nB: Again.\n::panel\nC: Done.\n:::"
        ));
        let sheet = layout.layout(&s, 2, |_| None)?;
        let mut neighbouring = vec![];
        let text = SheetPlan::new(&s, &sheet, &layout, &b).compose_with(
            &mut t,
            &mut cache,
            |_| Ok(ArtNotes::default()),
            &CancellationToken::new(),
            |area, _, _| {
                neighbouring.push(area.foreign.len());
            },
        )?;
        let reaches = text.panel(0).unwrap().balloons()[0].bounds.intersects(sheet.panels[1].bounds);
        assert_eq!(reaches, word == "WAAAA!");
        Ok::<_, Error>((text, neighbouring))
    };
    let (a, c1) = compose("", "WAAAA!", "99%")?;
    let prefix = "<!-- 🪶 -->\n";
    let (z, c2) = compose(prefix, "WAAAA!", "99%")?;
    assert_eq!(c1, c2);
    assert_eq!(c1, [0, 1, 0]);
    for i in 0..3 {
        let first = a.panel(i).unwrap();
        let other = z.panel(i).unwrap();
        assert!(first.shares_layout(other));
        assert_eq!(
            first.input_source_at(0, 0).unwrap() + prefix.encode_utf16().count(),
            other.input_source_at(0, 0).unwrap()
        );
    }
    let (edit, counts) = compose(prefix, "Hi", "45%")?;
    assert_eq!(counts, [0, 0, 0]);
    assert!(!edit.panel(0).unwrap().shares_layout(z.panel(0).unwrap()));
    assert!(!edit.panel(1).unwrap().shares_layout(z.panel(1).unwrap()));
    assert!(edit.panel(2).unwrap().shares_layout(z.panel(2).unwrap()));
    Ok(())
}

#[test]
fn both_sides_borrow_one_geometry_and_keep_source_positions() -> Result<()> {
    let script = script(":::page{spread}\n::panel\nA{at=\"25% 35%\"}: Left.\nB{at=\"75% 60%\"}: Right.\n:::");
    let layout = SpreadLayout::new(page()?, &page()?, 384.)?;
    let spread = layout.layout(&script, 2, |_| None)?;
    let c = Catalogue::resolve(&Value::Null, "en", 96.)?;
    let text =
        SheetPlan::spread(&script, &spread, &layout, &c)
            .compose(&mut worker()?, &mut Letterer::default(), |_| Ok(ArtNotes::default()))?;
    let left = text.side(&spread, Side::Left);
    let right = text.side(&spread, Side::Right);
    assert_eq!(left.balloons().count(), 1);
    assert_eq!(right.balloons().count(), 1);
    let placed = right.balloons().next().unwrap();
    let group = text.panel(0).unwrap();
    assert!(std::ptr::eq(placed.balloon, &group.balloons()[1]));
    assert_eq!(placed.offset, Point::new(-384., 0.));
    assert_eq!(placed.bounds(), placed.balloon.bounds.translate(placed.offset));
    assert_eq!(placed.panel.input_source_at(1, 0), Some(script.panels[0].items[1].content.start));
    assert!(placed.path().count() > 2);
    let moved = right.translated(Point::new(401., -29.)).balloons().next().unwrap();
    assert_eq!(moved.offset, Point::new(17., -29.));
    assert_eq!(moved.bounds(), placed.balloon.bounds.translate(moved.offset));
    assert_eq!(left.conflicts().count() + right.conflicts().count(), group.conflicts().len());
    assert!(left.conflicts().next().is_none());
    Ok(())
}

#[test]
fn implicit_halos_respect_explicit_zero_and_local_ink() -> Result<()> {
    let s = script(
        ":::page\n::panel\nA{style=label color=#eee}: Yes.\nA{style=label color=#111}: No.\nA{style=zero}: None.\n:::",
    );
    let sheet = page()?.layout(&s, 0, |_| None)?;
    let c = Catalogue::resolve(
        &json!({"comics":{"balloonStyles":[
            {"id":"label","shape":"none"},{"id":"zero","shape":"none","halo":{"value":0,"unit":"px"}}
        ]}}),
        "en",
        96.,
    )?;
    let styles = s.panels[0]
        .items
        .iter()
        .enumerate()
        .map(|(i, u)| Ok(c.item(&sheet.panels[0], i, u)?.style))
        .collect::<Result<Vec<_>>>()?;
    assert_eq!(styles[0].halo_color.as_deref(), Some("#000000"));
    assert_eq!(styles[1].halo_color.as_deref(), Some("#ffffff"));
    assert!(styles[1].outline.halo >= 1.);
    assert_eq!(styles[2].outline.halo, 0.);
    Ok(())
}
