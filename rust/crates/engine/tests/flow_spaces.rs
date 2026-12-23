//! Authored space belongs to its flow. A new column starts clean.
use postext_engine::{Document, Edit, Engine, Rect, Result, Transform, vdt::Role};
use serde_json::{Value, json};

fn engine() -> Result<Engine> {
    let mut engine = Engine::new();
    engine.register_font(
        "Open Sans",
        include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf").as_slice(),
    )?;
    Ok(engine)
}

fn config() -> Value {
    json!({
        "page":{"dpi":72,"width":240,"height":184,"margins":{"top":20,"bottom":20,"left":20,"right":20}},
        "header":{"elements":[]},"footer":{"elements":[]},
        "layout":{"layoutType":"single"},
        "headings":{"fontFamily":"Open Sans","balancing":{"enabled":false}},
        "bodyText":{"fontFamily":"Open Sans","fontSize":{"value":10,"unit":"pt"},
            "lineHeight":{"value":12,"unit":"pt"},"firstLineIndent":0,
            "textAlign":"left","hyphenation":{"enabled":false}}
    })
}

#[test]
fn edit_an_explicit_gap_through_a_column_break_and_back() -> Result<()> {
    let e = engine()?;
    let mut cfg = config();
    cfg["page"]["width"] = json!(420);
    cfg["layout"]["layoutType"] = json!("double");
    let raw = ":::space{lines=2}\n\nArrival.\n\n:::space{lines=١.٥}\n\n:::space{lines=2}\n\nDeparture.\n\n:::space";
    let mut session = e.session(Document::markdown(raw).with_config(cfg)?)?;
    let original = session.compose()?;
    let p = original.page(0).unwrap();
    assert_eq!(p.fragments.len(), 2);
    assert_eq!(p.fragments[0].bounds.y, p.content.y);
    assert_eq!(p.fragments[1].bounds.y - p.content.y, 54.);
    assert_eq!(p.columns[0].used, 78.);
    let at = raw.find('١').unwrap();
    let changed = session.edit(Edit::new(&original, 0, at..at + "١.٥".len(), "20"))?.snapshot;
    let p = changed.page(0).unwrap();
    assert_eq!(p.columns[0].used, 144.);
    assert_eq!(p.columns[1].used, 24.);
    assert_eq!(p.fragments[1].bounds.y, p.content.y);
    assert_eq!(p.fragments[1].column, 1);
    let fresh = e.compose(changed.document())?;
    assert!(fresh.pages().eq(changed.pages()));
    assert_eq!(fresh.diagnostics(), changed.diagnostics());
    let undo = session.edit(Edit::new(&changed, 0, at..at + 2, "١.٥"))?.snapshot;
    assert!(original.pages().eq(undo.pages()));
    Ok(())
}

#[test]
fn a_box_keeps_its_own_leading_and_adds_space_to_child_margins() -> Result<()> {
    let e = engine()?;
    let mut cfg = config();
    cfg["page"]["height"] = json!(244);
    cfg["calloutStyles"] = json!([{"id":"board","title":"","keepTogether":false,
        "body":{"fontSize":{"value":10,"unit":"pt"},"lineHeight":{"value":16,"unit":"pt"},
                "paragraphSpacing":{"value":5,"unit":"pt"}}}]);
    for (children, ys, used) in [
        (":::space{lines=2}\n\nArrival.\n\nDeparture.", vec![96., 117.], 144.),
        ("Arrival.\n\nDeparture.\n\n:::space{lines=2}", vec![64., 85.], 144.),
        ("Arrival.\n\n:::space{lines=2}\n\n:::space{lines=۰.۵}\n\nDeparture.", vec![64., 125.], 156.),
        (":::space{lines=3}", vec![], 120.),
    ] {
        let raw = format!("Harbour.\n\n:::callout{{type=\"board\" title=\"Ships\"}}\n{children}\n:::\n\nTide.");
        let s = e.compose(&Document::markdown(raw.as_str()).with_config(cfg.clone())?)?;
        let p = s.page(0).unwrap();
        let actual = p.fragments.iter().filter(|f| f.parent.is_some()).map(|f| f.bounds.y).collect::<Vec<_>>();
        assert_eq!(actual, ys, "{children}");
        assert_eq!(p.columns[0].used, used);
    }
    Ok(())
}

#[test]
fn a_heading_has_its_own_top_and_can_pass_the_grid_to_its_text() -> Result<()> {
    let e = engine()?;
    for (path, top, regain, at, used) in [
        ("global", false, false, 49.5, 93.),
        ("level", false, true, 49.5, 96.),
        ("named", false, false, 49.5, 93.),
        ("named", true, true, 60., 108.),
    ] {
        let mut cfg = config();
        let rule = json!({"snapTopToGrid":top,"snapToGrid":false,"regainGrid":regain});
        let mut h = cfg["headings"].take();
        let mut heading = "## Port";
        if path == "global" {
            h.as_object_mut().unwrap().extend(rule.as_object().unwrap().clone());
        } else {
            h["snapTopToGrid"] = json!(!top);
            h["snapToGrid"] = json!(true);
            h["regainGrid"] = json!(!regain);
            let mut local = rule;
            if path == "level" {
                local["level"] = json!(2);
                h["levels"] = json!([local]);
            } else {
                local["id"] = json!("harbour");
                local["name"] = json!("Harbour");
                cfg["headingStyles"] = json!([local]);
                heading = "## Port {style=\"harbour\"}";
            }
        }
        cfg["headings"] = h;
        let raw = format!("Arrival.\n\n:::space{{lines=١.٢٥}}\n\n{heading}\n\n:::space{{lines=۰.۵}}\n\nDeparture.");
        let s = e.compose(&Document::markdown(raw.as_str()).with_config(cfg)?)?;
        let p = s.page(0).unwrap();
        let head = &p.fragments[1];
        assert_eq!(head.role, Role::Heading(2));
        assert_eq!(head.bounds.y - p.content.y, at);
        assert_eq!(head.bounds.height, 18.);
        assert_eq!(p.columns[0].used, used, "{path} {top} {regain}");
    }
    Ok(())
}

#[test]
fn a_heading_keep_accounts_for_the_complete_space_run() -> Result<()> {
    let e = engine()?;
    let mut cfg = config();
    cfg["bodyText"]["snapTopToGrid"] = json!(true);
    for (gap, pages, used) in [(":::space{lines=2}", 1, 96.), (":::space{lines=4}\n\n:::space{lines=3}", 2, 132.)] {
        let raw = format!("Arrival.\n\n## Port\n\n{gap}\n\nDeparture.");
        let s = e.compose(&Document::markdown(raw.as_str()).with_config(cfg.clone())?)?;
        assert_eq!(s.page_count(), pages);
        let last = s.page(pages - 1).unwrap();
        assert_eq!(last.columns[0].used, used);
        assert_eq!(last.fragments[last.fragments.len() - 2].role, Role::Heading(2));
        if pages == 1 {
            assert_eq!(last.fragments[1].bounds.y - last.content.y, 34.5);
        } else {
            assert_eq!(s.page(0).unwrap().columns[0].used, 12.);
        }
    }
    Ok(())
}

#[test]
fn exchanging_page_axes_preserves_even_a_subpixel_rule() {
    for inline in [-1., 1.] {
        for block in [-1., 1.] {
            let axes = Transform([0., block, inline, 0., 214., 184.]);
            for depth in [1.2 * 12., 0., 1e-16] {
                let r = Rect::new(73.25, 22.75, depth, 25.142578125);
                let b = axes.bounds(r);
                assert_eq!((b.width, b.height), (r.height, r.width));
                let other = axes.inverse().unwrap().bounds(b);
                assert_eq!((other.width, other.height), (r.width, r.height));
                assert!((other.x - r.x).abs() < 1e-12 && (other.y - r.y).abs() < 1e-12);
            }
        }
    }
}
