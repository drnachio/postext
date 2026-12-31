//! The room of a music score, before and after a host has drawn it.
#[path = "common/pages.rs"]
mod pages;
use pages::{STORY, document, engine, px};
use postext_engine::{EngravedSystem, Engraving, Page, Rect, Snapshot, vdt::Object};
use serde_json::{Value, json};

const TUNE: &str = "X:1\nT:Bees\nK:C\nCDEF GABc|";

fn score(before: usize, style: Value) -> postext_engine::Document {
    let lead = vec![STORY; before].join("\n\n");
    let mut own = json!({"staffSize":px(20.),"systemGap":px(10.),"marginTop":px(6.),"marginBottom":px(6.)});
    for (key, value) in style.as_object().unwrap() {
        own[key] = value.clone();
    }
    document(&format!("{lead}\n\n```abc {{alt=\"A tune\"}}\n{TUNE}\n```\n\n{STORY}"), json!({"scoreStyle":own}), &[])
}

fn drawn(source: &str, systems: usize, width: f64) -> Engraving {
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"480\" height=\"50\"><path d=\"M0 0h480\"/></svg>";
    Engraving {
        format: "abc".into(),
        source: source.into(),
        width,
        staff_size: 20.,
        systems: vec![EngravedSystem { width, height: 50., svg: svg.into() }; systems],
        ..Default::default()
    }
}

fn music(page: &Page) -> Vec<(Rect, String)> {
    page.fragments
        .iter()
        .filter_map(|f| match f.object.as_deref() {
            Some(Object::Vector { bounds, alt, .. }) => Some((*bounds, alt.to_string())),
            _ => None,
        })
        .collect()
}
fn per_page(v: &Snapshot) -> Vec<usize> {
    v.pages().map(|p| music(p).len()).collect()
}

#[test]
fn a_score_waits_for_its_notes_and_says_what_to_draw() {
    let doc = score(1, json!({}));
    let v = engine().compose(&doc).unwrap();
    assert!(v.diagnostics().iter().any(|d| d.code == "score-engraving"));
    let [request] = &v.score_requests()[..] else { panic!() };
    assert_eq!((&*request.format, request.source.trim()), ("abc", TUNE));
    assert_eq!((request.width, request.staff_size), (480., 20.));

    let v = engine().compose(&doc.with_engravings(vec![drawn(TUNE, 2, 480.)])).unwrap();
    assert!(v.score_requests().is_empty());
    assert!(!v.diagnostics().iter().any(|d| d.code == "score-engraving"));
    let systems = music(v.page(0).unwrap());
    let [first, second] = &systems[..] else { panic!("{systems:?}") };
    assert_eq!((first.0.width, first.0.height), (480., 50.));
    assert!((second.0.y - first.0.bottom() - 10.).abs() < 1e-6);
    assert!(systems.iter().any(|s| s.1.contains("A tune")));

    // A drawing of other music is no use here.
    let other = engine().compose(&doc.with_engravings(vec![drawn("X:2\nK:G\nG|", 2, 480.)])).unwrap();
    assert_eq!(other.score_requests().len(), 1);
}

#[test]
fn a_page_break_falls_between_systems_and_leaves_enough_of_them() {
    let pages = |least: usize| {
        let doc = score(3, json!({"minSystemsAtBreak":least})).with_engravings(vec![drawn(TUNE, 4, 480.)]);
        per_page(&engine().compose(&doc).unwrap())
    };
    let free = pages(1);
    assert_eq!(free.iter().sum::<usize>(), 4, "{free:?}");
    assert!(free[0] > 0 && free[0] < 4, "{free:?}");
    let kept = pages(2);
    assert_eq!(kept.iter().sum::<usize>(), 4);
    assert!(kept.iter().all(|&n| n != 1), "{kept:?}");
}

#[test]
fn the_closest_drawing_is_chosen_and_a_wide_one_is_reduced() {
    let doc = score(0, json!({}));
    let choose = |widths: &[f64]| {
        let list = widths.iter().map(|&w| drawn(TUNE, 1, w)).collect::<Vec<_>>();
        music(engine().compose(&doc.with_engravings(list)).unwrap().page(0).unwrap())[0].0
    };
    assert_eq!(choose(&[960., 480., 300.]).height, 50.);
    let reduced = choose(&[960.]);
    assert!((reduced.width - 480.).abs() < 1e-6 && (reduced.height - 25.).abs() < 1e-6, "{reduced:?}");
}

/// With three short paragraphs the heading leaves room for one system.
/// A minimum of two moves the heading with the first group.
#[test]
fn the_title_goes_with_the_first_group_of_systems() {
    let source = format!("Text.\n\nText.\n\nText.\n\n### River\n\n```abc\n{TUNE}\n```\n\nAfter.");
    for least in [1, 2] {
        let doc = document(&source, json!({
            "headings":{"fontFamily":"Open Sans","fontWeight":600,"balancing":{"enabled":false}},
            "scoreStyle":{"staffSize":px(20.),"systemGap":px(10.),"marginTop":px(6.),"marginBottom":px(6.),"minSystemsAtBreak":least}
        }), &[]).with_engravings(vec![drawn(TUNE, 4, 480.)]);
        let v = engine().compose(&doc).unwrap();
        let title = v.pages().position(|page| page.lines().any(|(_, l)| l.text().contains("River"))).unwrap();
        let systems = per_page(&v);
        assert_eq!(systems.iter().sum::<usize>(), 4);
        assert_eq!(title, least - 1);
        assert_eq!(systems[0], usize::from(least == 1));
        assert!(systems[title] >= least, "{systems:?}");
    }
}
